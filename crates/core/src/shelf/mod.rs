//! What keeps an event safe (S14): the journal of steps, snapshots, the
//! archive and the recycle bin. No file access: what is to be kept is handed to
//! the desktop or the browser as lines to append and copies to put away.

pub mod oplog;
use serde::{Deserialize, Serialize};

use crate::{history::key, Delta, Error, History, Item, Step, Tournament};

mod commands;
pub mod compare;
mod osm;
pub(crate) use osm::stored_zip;
mod snapshot;
pub use commands::Call;
pub use snapshot::{Meta, Why};

/// The format of the files this program writes.
pub const FORMAT: u32 = 1;
pub(crate) fn current_format(format: &u32) -> bool {
    *format <= FORMAT
}

/// One line of the journal. Replaying the lines in order gives the shelf back.
#[derive(Serialize, Deserialize)]
#[serde(tag = "j", rename_all = "camelCase")]
enum Line {
    Step(Step),
    /// Undo and redo moved the place.
    Head { head: u64, redo: Vec<u64> },
    Snapshot(Meta),
    Drop { id: String },
    Label { seq: u64, name: String },
    /// What was noted of an event up to here was the making of it.
    Born { id: String, seq: u64 },
    /// An entry of the operation log (S31).
    Op(oplog::Entry),
}

/// What is waiting to be written.
#[derive(Debug, Default, Serialize)]
pub struct Out {
    /// To be appended to the journal of steps.
    pub lines: Vec<String>,
    /// To be appended to the list of snapshots, kept apart so that the
    /// snapshots outlast a journal that cannot be read.
    pub copies: Vec<String>,
    /// Snapshots to put away, and those no longer kept.
    pub blobs: Vec<(String, String)>,
    pub dropped: Vec<String>,
}

#[derive(Default)]
pub struct Shelf {
    pub history: History,
    pub snapshots: Vec<Meta>,
    ops: Vec<oplog::Entry>,
    out: Out,
    /// Part of the journal could not be read; the snapshots still can.
    pub damaged: bool,
}

impl Shelf {
    pub fn new() -> Self {
        Shelf::default()
    }

    /// Replays the journal and the list of snapshots against their events.
    pub fn load(&mut self, journal: &[String], copies: &[String], all: &[Tournament]) {
        let stamp = std::mem::take(&mut self.history.stamp);
        *self = Shelf::default();
        self.history.stamp = stamp;
        for (step, line) in journal.iter().map(|l| (true, l)).chain(copies.iter().map(|l| (false, l))).filter(|(_, l)| !l.trim().is_empty()) {
            match serde_json::from_str::<Line>(line) {
                // A line written twice, after a write that failed, counts once.
                Ok(Line::Step(step)) if self.history.step(step.seq).is_some() => {}
                Ok(Line::Step(step)) => self.history.push(step),
                Ok(Line::Head { head, redo }) => (self.history.head, self.history.redo) = (head, redo),
                Ok(Line::Snapshot(meta)) => self.snapshots.push(meta),
                Ok(Line::Drop { id }) => self.snapshots.retain(|m| m.id != id),
                Ok(Line::Label { seq, name }) => {
                    if name.is_empty() {
                        self.history.labels.remove(&seq);
                    } else {
                        self.history.labels.insert(seq, name);
                    }
                }
                Ok(Line::Born { id, seq }) => {
                    self.history.born.insert(id, seq);
                }
                Ok(Line::Op(entry)) if self.ops.last().is_some_and(|last| last.seq >= entry.seq) => {}
                Ok(Line::Op(entry)) => self.ops.push(entry),
                Err(_) => self.damaged |= step,
            }
        }
        self.reconcile(all);
    }

    /// The program may have died between noting a step and storing its result:
    /// a last step the events do not show is stepped back over.
    fn reconcile(&mut self, all: &[Tournament]) {
        let Some(step) = self.history.step(self.history.head) else { return };
        let missing = step.deltas.iter().any(|delta| match delta {
            Delta::Changed { id, changes } => all.iter().find(|t| key(t) == id).is_some_and(|t| {
                let Ok(now) = serde_json::to_value(t) else { return false };
                let mut again = now.clone();
                crate::history::apply(&mut again, changes, false);
                crate::history::apply(&mut again, changes, true);
                again != now
            }),
            Delta::Added { id, .. } => !all.iter().any(|t| key(t) == id),
            Delta::Removed { id, .. } => all.iter().any(|t| key(t) == id),
        });
        if missing {
            self.history.head = step.parent;
        }
    }

    fn note(&mut self, line: &Line) {
        if let Ok(text) = serde_json::to_string(line) {
            let to = if matches!(line, Line::Snapshot(_) | Line::Drop { .. }) { &mut self.out.copies } else { &mut self.out.lines };
            to.push(text);
        }
    }

    pub fn take_out(&mut self) -> Out {
        std::mem::take(&mut self.out)
    }

    /// Puts back what could not be written, ahead of anything newer.
    pub fn put_back(&mut self, mut out: Out) {
        out.lines.append(&mut self.out.lines);
        out.copies.append(&mut self.out.copies);
        out.blobs.append(&mut self.out.blobs);
        out.dropped.append(&mut self.out.dropped);
        self.out = out;
    }

    /// Events from before they were numbered are copied as they were found,
    /// then numbered.
    pub fn upgrade(&mut self, all: &mut [Tournament]) -> bool {
        let old: Vec<usize> = (0..all.len()).filter(|&i| all[i].id.is_empty()).collect();
        if old.is_empty() {
            return false;
        }
        let was: Vec<Tournament> = old.iter().map(|&i| all[i].clone()).collect();
        self.number(all);
        for (t, &i) in was.into_iter().zip(&old) {
            let mut t = t;
            t.id = all[i].id.clone();
            self.take(&t, Why::BeforeUpgrade);
        }
        true
    }

    /// The newest snapshot of each event, and when the newest of all was
    /// taken: what a damaged file is put back from.
    pub fn newest(&self) -> (Vec<String>, u64) {
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for meta in self.snapshots.iter().rev() {
            if !seen.iter().any(|(event, _)| *event == meta.event) {
                seen.push((&meta.event, &meta.id));
            }
        }
        let at = self.snapshots.iter().map(|m| m.at).max().unwrap_or(0);
        (seen.into_iter().rev().map(|(_, id)| id.to_owned()).collect(), at)
    }

    /// Gives a number to every event that has none, or that shares one.
    pub fn number(&self, all: &mut [Tournament]) -> bool {
        let mut any = false;
        for i in 0..all.len() {
            if all[i].id.is_empty() || all[..i].iter().any(|t| t.id == all[i].id) {
                all[i].id = fresh(&format!("{}-{i}-{}-{}", self.history.stamp.at, self.history.next_seq(), all[i].name));
                any = true;
            }
        }
        any
    }

    /// Whether a change may be made: archived events and files of a later
    /// version are only read.
    pub fn guard(before: &[Tournament], after: &[Tournament]) -> Result<(), Error> {
        for new in after {
            let Some(old) = before.iter().find(|t| key(t) == key(new)) else { continue };
            if (old.archived || old.format > FORMAT) && old != new {
                let mut same = new.clone();
                (same.archived, same.trashed, same.group) = (old.archived, old.trashed, old.group.clone());
                if same != *old {
                    return Err(if old.format > FORMAT { Error::NewerFormat } else { Error::Archived });
                }
            }
        }
        Ok(())
    }

    /// Notes a change that has been made, and takes the snapshots it calls for.
    pub fn changed(&mut self, before: Vec<Tournament>, after: &[Tournament]) {
        self.changed_as(before, after, None);
    }

    pub(crate) fn changed_as(&mut self, before: Vec<Tournament>, after: &[Tournament], said: Option<Item>) {
        for new in after {
            let Some(old) = before.iter().find(|t| key(t) == key(new)) else { continue };
            if old == new {
                continue;
            }
            if new.rounds.len() > old.rounds.len() {
                self.take(old, Why::BeforePairing);
            } else if new.rounds.len() < old.rounds.len() {
                self.take(old, Why::BeforeDelete);
            } else if complete(new) && !complete(old) {
                self.take(new, Why::ResultsDone);
            }
            if new.desk.published.len() > old.desk.published.len() {
                self.take(old, Why::BeforePublish);
            }
        }
        if self.history.record_as(before.clone(), after, said).is_some() {
            self.noted();
            self.log_step(&before, after);
        }
    }

    /// The step the history has just taken is put down.
    pub(crate) fn noted(&mut self) {
        if let Some(step) = self.history.steps.last() {
            let line = Line::Step(step.clone());
            self.note(&line);
        }
    }

    pub fn moved(&mut self) {
        let line = Line::Head { head: self.history.head, redo: self.history.redo.clone() };
        self.note(&line);
    }

    pub fn undo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let step = self.history.step(self.history.head).cloned();
        let moved = self.history.undo(all);
        if moved {
            self.moved();
            self.log_moved(step, "undo");
        }
        moved
    }

    pub fn redo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let moved = self.history.redo(all);
        if moved {
            self.moved();
            self.log_moved(self.history.step(self.history.head).cloned(), "redo");
        }
        moved
    }

    /// An event just made: the settings its card filled in are no operation on
    /// it.
    pub fn born(&mut self, id: &str) {
        let (id, seq) = (id.to_owned(), self.history.head());
        self.history.born.insert(id.clone(), seq);
        self.note(&Line::Born { id, seq });
    }

    pub fn label(&mut self, seq: u64, name: &str) {
        let name = name.trim().to_owned();
        if name.is_empty() {
            self.history.labels.remove(&seq);
        } else {
            self.history.labels.insert(seq, name.clone());
        }
        self.note(&Line::Label { seq, name });
    }
}

/// Whether the last round paired has all its results.
fn complete(t: &Tournament) -> bool {
    t.rounds.last().is_some_and(|r| r.boards.iter().all(|b| b.result.is_some()))
}

pub(crate) fn fresh(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(seed.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}
