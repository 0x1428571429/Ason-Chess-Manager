//! Undo and redo, shared by the desktop app and the web builds. Every change is
//! a step holding only what it changed; nothing is ever thrown away, so a step
//! taken back can still be gone to. What keeps the steps on disk is `shelf`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Tournament;

mod items;
mod patch;
mod travel;
pub use items::Item;
pub(crate) use items::items;
pub(crate) use patch::{apply, diff};
pub use patch::{Change, Seg};
pub use travel::Warning;

/// Events are told apart by their number; one not yet numbered by its name.
pub(crate) fn key(t: &Tournament) -> &str {
    if t.id.is_empty() { &t.name } else { &t.id }
}

fn value_key(value: &Value) -> &str {
    value["id"].as_str().or_else(|| value["name"].as_str()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "d", rename_all = "camelCase")]
pub enum Delta {
    Changed { id: String, changes: Vec<Change> },
    Added { id: String, index: usize, value: Value },
    Removed { id: String, index: usize, value: Value },
}

impl Delta {
    pub fn id(&self) -> &str {
        match self {
            Delta::Changed { id, .. } | Delta::Added { id, .. } | Delta::Removed { id, .. } => id,
        }
    }
}

/// When a change was made and by whom.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    /// Milliseconds since 1970.
    pub at: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub seq: u64,
    /// The step it was made on top of; 0 for none.
    pub parent: u64,
    #[serde(flatten)]
    pub stamp: Stamp,
    /// What it did, by event.
    pub items: Vec<(String, Item)>,
    pub deltas: Vec<Delta>,
}

impl Step {
    pub fn touches(&self, id: &str) -> bool {
        self.deltas.iter().any(|d| d.id() == id)
    }

    pub fn items_of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Item> {
        self.items.iter().filter(move |(of, _)| of == id).map(|(_, item)| item)
    }
}

/// What one step did to an event, and whether it has been taken back.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub undone: bool,
    pub items: Vec<Item>,
    pub seq: u64,
    pub at: u64,
    pub who: String,
    pub device: String,
    /// The name it was given.
    pub label: String,
    /// The one the event stands at.
    pub current: bool,
}

#[derive(Default)]
pub struct History {
    pub(crate) steps: Vec<Step>,
    /// The step the events stand at; 0 before any.
    pub(crate) head: u64,
    /// Steps taken back with undo, the next to do again last.
    pub(crate) redo: Vec<u64>,
    pub(crate) labels: std::collections::BTreeMap<u64, String>,
    /// The last step of the making of each event.
    pub(crate) born: std::collections::BTreeMap<String, u64>,
    places: HashMap<u64, usize>,
    /// Who and when the next step is noted as.
    pub stamp: Stamp,
}

impl History {
    pub fn new() -> Self {
        History::default()
    }

    pub(crate) fn step(&self, seq: u64) -> Option<&Step> {
        self.places.get(&seq).map(|&i| &self.steps[i])
    }

    pub(crate) fn push(&mut self, step: Step) {
        self.head = step.seq;
        self.redo.clear();
        self.places.insert(step.seq, self.steps.len());
        self.steps.push(step);
    }

    pub(crate) fn next_seq(&self) -> u64 {
        self.steps.iter().map(|s| s.seq).max().unwrap_or(0) + 1
    }

    /// The steps in force, the first one first.
    pub(crate) fn path(&self, from: u64) -> Vec<u64> {
        let mut path = Vec::new();
        let mut at = from;
        while let Some(step) = self.step(at) {
            path.push(at);
            at = step.parent;
        }
        path.reverse();
        path
    }

    pub fn head(&self) -> u64 {
        self.head
    }

    /// Notes a change that has been made; a change of nothing is not a step.
    pub fn record(&mut self, before: Vec<Tournament>, after: &[Tournament]) -> Option<u64> {
        self.record_as(before, after, None)
    }

    /// The same, saying what was done where that is not to be read off the data.
    pub(crate) fn record_as(&mut self, before: Vec<Tournament>, after: &[Tournament], said: Option<Item>) -> Option<u64> {
        let mut deltas = Vec::new();
        let mut found = Vec::new();
        let value = |t: &Tournament| serde_json::to_value(t).unwrap_or(Value::Null);
        for (index, old) in before.iter().enumerate() {
            if !after.iter().any(|t| key(t) == key(old)) {
                deltas.push(Delta::Removed { id: key(old).to_owned(), index, value: value(old) });
            }
        }
        for (index, new) in after.iter().enumerate() {
            let id = key(new).to_owned();
            match before.iter().find(|t| key(t) == key(new)) {
                Some(old) if old == new => {}
                Some(old) => {
                    let (a, b) = differing(old, new);
                    let changes = diff(&value(&a), &value(&b));
                    if changes.is_empty() {
                        continue;
                    }
                    match &said {
                        Some(item) => found.push((id.clone(), item.clone())),
                        None => found.extend(items(old, new).into_iter().map(|item| (id.clone(), item))),
                    }
                    deltas.push(Delta::Changed { id, changes });
                }
                None => deltas.push(Delta::Added { id, index, value: value(new) }),
            }
        }
        if deltas.is_empty() {
            return None;
        }
        let seq = self.next_seq();
        let step = Step { seq, parent: self.head, stamp: self.stamp.clone(), items: found, deltas };
        self.push(step);
        Some(seq)
    }

    pub fn undo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let Some(step) = self.step(self.head) else { return false };
        let parent = step.parent;
        play(all, &step.deltas, false);
        self.redo.push(self.head);
        self.head = parent;
        true
    }

    pub fn redo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let Some(step) = self.redo.last().and_then(|&seq| self.step(seq)) else { return false };
        play(all, &step.deltas, true);
        self.head = step.seq;
        self.redo.pop();
        true
    }

    /// Registrations that arrived from phones are not the arbiter's to undo:
    /// an event kept whole in a step gets them too.
    pub fn arrived(&mut self, name: &str, registrations: &[crate::Player]) {
        let Ok(more) = serde_json::to_value(registrations) else { return };
        for delta in self.steps.iter_mut().flat_map(|s| &mut s.deltas) {
            if let Delta::Added { value, .. } | Delta::Removed { value, .. } = delta {
                if value["name"] == name {
                    if let (Some(list), Some(more)) = (value["registrations"].as_array_mut(), more.as_array()) {
                        list.extend(more.iter().cloned());
                    }
                }
            }
        }
    }

    /// The steps that touched one event, the latest first: those not in force,
    /// then those in force.
    pub fn list(&self, all: &[Tournament], index: usize) -> Vec<Listed> {
        let Some(now) = all.get(index) else { return Vec::new() };
        let id = key(now);
        let held: std::collections::HashSet<u64> = self.path(self.head).into_iter().collect();
        let current = self.path(self.head).into_iter().rev().find(|&seq| self.step(seq).is_some_and(|s| s.touches(id)));
        let mut out: Vec<Listed> = self
            .steps
            .iter()
            .filter(|s| s.items_of(id).next().is_some())
            // Its coming into being is no operation on it (S14-B02).
            .filter(|s| !s.deltas.iter().any(|d| d.id() == id && matches!(d, Delta::Added { .. })))
            .filter(|s| self.born.get(id).is_none_or(|&born| s.seq > born))
            .map(|s| Listed {
                undone: !held.contains(&s.seq),
                items: s.items_of(id).cloned().collect(),
                seq: s.seq,
                at: s.stamp.at,
                who: s.stamp.who.clone(),
                device: s.stamp.device.clone(),
                label: self.labels.get(&s.seq).cloned().unwrap_or_default(),
                current: Some(s.seq) == current,
            })
            .collect();
        out.sort_by_key(|l| (!l.undone, std::cmp::Reverse(l.seq)));
        out
    }

    pub fn clear(&mut self) {
        let stamp = std::mem::take(&mut self.stamp);
        *self = History { stamp, ..History::default() };
    }
}

/// The two without the big lists they share, which would only be written out
/// to be found equal.
fn differing(old: &Tournament, new: &Tournament) -> (Tournament, Tournament) {
    let (mut a, mut b) = (old.clone(), new.clone());
    if a.players == b.players {
        a.players = Vec::new();
        b.players = Vec::new();
    }
    if a.rounds.len() == b.rounds.len() {
        for (a, b) in a.rounds.iter_mut().zip(&mut b.rounds) {
            if a == b {
                (*a, *b) = Default::default();
            }
        }
    }
    (a, b)
}

/// Does a step's changes to the events, or takes them back.
pub(crate) fn play(all: &mut Vec<Tournament>, deltas: &[Delta], forward: bool) {
    let mut one = |delta: &Delta| match delta {
        Delta::Changed { id, changes } => {
            let Some(t) = all.iter_mut().find(|t| key(t) == id) else { return };
            let Ok(mut value) = serde_json::to_value(&*t) else { return };
            apply(&mut value, changes, forward);
            if let Ok(next) = serde_json::from_value(value) {
                *t = next;
            }
        }
        Delta::Added { id, index, value } | Delta::Removed { id, index, value } => {
            let put = matches!(delta, Delta::Added { .. }) == forward;
            if !put {
                all.retain(|t| key(t) != id && value_key(value) != key(t));
            } else if let Ok(t) = serde_json::from_value(value.clone()) {
                all.insert((*index).min(all.len()), t);
            }
        }
    };
    if forward {
        deltas.iter().for_each(&mut one);
    } else {
        deltas.iter().rev().for_each(&mut one);
    }
}

#[cfg(test)]
mod tests;
