//! The one set of commands both the desktop app and the web builds answer
//! for history, snapshots, the archive, the recycle bin and files.

use serde::Deserialize;
use serde_json::{json, Value};

use super::{compare, osm, snapshot, Shelf, Why, FORMAT};
use crate::{history::key, views, Error, Item, Tournament};

/// How long a deleted event waits in the recycle bin.
const TRASH_DAYS: u64 = 30;
const DAY: u64 = 86_400_000;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Call {
    // Looking, which changes nothing.
    History { index: usize },
    Preview { index: usize, seq: u64, before: bool },
    Warnings { index: usize, seq: u64 },
    /// `data` is the copy the platform read for `id`.
    PreviewSnapshot { index: usize, id: String, data: String },
    Export { index: usize, contacts: bool },
    ImportPeek { bytes: Vec<u8> },
    Compare { index: usize, bytes: Vec<u8> },
    /// Who the steps to come are noted as.
    Operator { who: String, device: String },
    /// The operation log of an event (S31).
    Log { index: usize },
    // Changing.
    Undo,
    Redo,
    GoTo { index: usize, seq: u64, before: bool },
    Revert { index: usize, seq: u64 },
    Label { seq: u64, name: String },
    /// The clock takes every event; by hand, the one in front.
    Snapshot { index: Option<usize> },
    Restore { index: usize, id: String, data: String },
    Archive { index: usize, archived: bool },
    Group { index: usize, group: String },
    Trash { index: usize },
    Untrash { index: usize },
    DeleteForGood { index: usize, typed: String },
    /// `over` replaces the event of the same number; else it comes in beside it.
    Import { bytes: Vec<u8>, over: bool },
    Merge { index: usize, bytes: Vec<u8>, picks: Vec<String> },
    Purge,
    Born { index: usize },
}

impl Call {
    pub fn is_read(&self) -> bool {
        use Call::*;
        matches!(self, History { .. } | Preview { .. } | Warnings { .. } | PreviewSnapshot { .. } | Export { .. } | ImportPeek { .. } | Compare { .. } | Operator { .. })
    }
}

fn get(all: &[Tournament], index: usize) -> Result<&Tournament, Error> {
    all.get(index).ok_or(Error::NoSuchEntry)
}

fn view(t: &Tournament) -> Value {
    json!(views(std::slice::from_ref(t))[0])
}

/// Archived and newer-format events take no change to what is in them.
fn writable(t: &Tournament) -> Result<(), Error> {
    if t.format > FORMAT {
        Err(Error::NewerFormat)
    } else if t.archived {
        Err(Error::Archived)
    } else {
        Ok(())
    }
}

impl Shelf {
    /// Answers a call: what was asked for, or every event after a change.
    pub fn run(&mut self, call: Call, all: &mut Vec<Tournament>) -> Result<Value, Error> {
        use Call::*;
        match call {
            Log { index } => {
                let t = get(all, index)?;
                return Ok(json!(self.operations(key(t))));
            }
            History { index } => {
                let t = get(all, index)?;
                let groups: Vec<Value> = self
                    .history
                    .list(all, index)
                    .into_iter()
                    .map(|l| {
                        let mut kinds: Vec<&str> = l.items.iter().map(Item::group).collect();
                        kinds.dedup();
                        let rounds: Vec<u32> = l.items.iter().map(Item::round).filter(|&r| r > 0).collect();
                        let mut value = json!(l);
                        value["groups"] = json!(kinds);
                        value["rounds"] = json!(rounds);
                        value
                    })
                    .collect();
                return Ok(json!({ "steps": groups, "snapshots": self.snapshots_of(key(t)), "damaged": self.damaged }));
            }
            Preview { index, seq, before } => {
                let now = get(all, index)?;
                let then = self.history.state_at(all, index, seq, before).ok_or(Error::NoSuchEntry)?;
                let (steps, rounds) = self.history.withdrawn(all, index, seq, before);
                let report = compare::compare(now, &then);
                return Ok(json!({ "view": view(&then), "differences": report.differences, "steps": steps, "rounds": rounds }));
            }
            Warnings { index, seq } => return Ok(json!(self.history.warnings(all, index, seq))),
            PreviewSnapshot { index, id, data } => {
                let then = self.copy(&id, &data)?;
                let report = compare::compare(get(all, index)?, &then);
                return Ok(json!({ "view": view(&then), "differences": report.differences, "steps": 0, "rounds": [] }));
            }
            Export { index, contacts } => return Ok(json!(self.export(get(all, index)?, contacts)?)),
            ImportPeek { bytes } => {
                let opened = osm::open(&bytes)?;
                let same = all.iter().position(|t| !opened.event.id.is_empty() && t.id == opened.event.id);
                return Ok(json!({ "name": opened.event.name, "same": same, "newer": opened.event.format > FORMAT }));
            }
            Compare { index, bytes } => {
                let ours = get(all, index)?;
                return Ok(json!(compare::compare(ours, &osm::open(&bytes)?.event)));
            }
            Operator { who, device } => {
                (self.history.stamp.who, self.history.stamp.device) = (who.trim().to_owned(), device.trim().to_owned());
                return Ok(Value::Null);
            }
            Undo => {
                self.undo(all);
            }
            Redo => {
                self.redo(all);
            }
            GoTo { index, seq, before } => {
                writable(get(all, index)?)?;
                self.take(&all[index], Why::BeforeRestore);
                if self.history.go_to(all, index, seq, before) {
                    self.noted();
                }
            }
            Revert { index, seq } => {
                writable(get(all, index)?)?;
                if !self.history.revert(all, index, seq) {
                    return Err(Error::LaterRounds);
                }
                self.noted();
            }
            Label { seq, name } => self.label(seq, &name),
            Snapshot { index: Some(index) } => {
                let t = get(all, index)?.clone();
                self.take(&t, Why::Manual);
            }
            Snapshot { index: None } => {
                for t in all.iter().filter(|t| !t.archived && t.trashed.is_none()) {
                    self.take(t, Why::Auto);
                }
            }
            Restore { index, id, data } => {
                writable(get(all, index)?)?;
                let then = self.copy(&id, &data)?;
                let at = self.snapshots.iter().find(|m| m.id == id).map_or(0, |m| m.at);
                self.replace(all, index, then, Why::BeforeRestore, Item::Restored { at });
            }
            Archive { index, archived } => {
                get(all, index)?;
                self.edit(all, index, |t| t.archived = archived);
            }
            Group { index, group } => {
                get(all, index)?;
                self.edit(all, index, |t| t.group = group.trim().to_owned());
            }
            Trash { index } => {
                get(all, index)?;
                let at = self.history.stamp.at.max(1);
                self.take(&all[index], Why::BeforeDelete);
                self.edit(all, index, |t| t.trashed = Some(at));
            }
            Untrash { index } => {
                get(all, index)?;
                self.edit(all, index, |t| t.trashed = None);
            }
            DeleteForGood { index, typed } => {
                let t = get(all, index)?;
                let wanted: String = t.name.chars().take(2).collect();
                if t.trashed.is_none() || typed != wanted {
                    return Err(Error::NotConfirmed);
                }
                self.forget(all, index);
            }
            Import { bytes, over } => self.import(all, &bytes, over)?,
            Merge { index, bytes, picks } => {
                writable(get(all, index)?)?;
                let merged = compare::merge(&all[index], &osm::open(&bytes)?.event, &picks)?;
                self.replace(all, index, merged, Why::BeforeMerge, Item::Merged { count: picks.len() });
            }
            Born { index } => {
                if let Some(t) = all.get(index) {
                    self.born(&crate::history::key(t).to_owned());
                }
            }
            Purge => {
                let now = self.history.stamp.at;
                while let Some(index) = all.iter().position(|t| t.trashed.is_some_and(|at| now.saturating_sub(at) >= TRASH_DAYS * DAY)) {
                    self.forget(all, index);
                }
            }
        }
        Ok(json!(views(all)))
    }

    fn copy(&self, id: &str, data: &str) -> Result<Tournament, Error> {
        let meta = self.snapshots.iter().find(|m| m.id == id).ok_or(Error::NoSuchEntry)?;
        if !snapshot::sound(meta, data) {
            return Err(Error::BadFile);
        }
        Tournament::from_json(data)
    }

    fn edit(&mut self, all: &mut [Tournament], index: usize, change: impl FnOnce(&mut Tournament)) {
        let before = all.to_vec();
        change(&mut all[index]);
        if self.history.record(before, all).is_some() {
            self.noted();
        }
    }

    /// Puts another state in an event's place as one step, keeping a copy first.
    fn replace(&mut self, all: &mut [Tournament], index: usize, mut next: Tournament, why: Why, said: Item) {
        self.take(&all[index], why);
        let before = all.to_vec();
        next.id = all[index].id.clone();
        all[index] = next;
        if self.history.record_as(before, all, Some(said)).is_some() {
            self.noted();
        }
    }

    fn forget(&mut self, all: &mut Vec<Tournament>, index: usize) {
        let event = key(&all.remove(index)).to_owned();
        for meta in self.snapshots_of(&event) {
            self.drop_snapshot(&meta.id);
        }
    }

    fn import(&mut self, all: &mut Vec<Tournament>, bytes: &[u8], over: bool) -> Result<(), Error> {
        let mut opened = osm::open(bytes)?;
        let same = all.iter().position(|t| !opened.event.id.is_empty() && t.id == opened.event.id);
        if let (true, Some(index)) = (over, same) {
            writable(&all[index])?;
            let at = self.history.stamp.at;
            self.replace(all, index, opened.event, Why::BeforeRestore, Item::Restored { at });
            return Ok(());
        }
        if same.is_some() {
            opened.event.id = super::fresh(&format!("{}-{}", opened.event.id, self.history.stamp.at));
        }
        opened.event.trashed = None;
        let before = all.clone();
        all.push(opened.event.clone());
        self.number(all);
        let id = all[all.len() - 1].id.clone();
        if self.history.record(before, all).is_some() {
            self.noted();
        }
        if !opened.steps.is_empty() {
            self.graft(opened, &id);
        }
        Ok(())
    }
}
