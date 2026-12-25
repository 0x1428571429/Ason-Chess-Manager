//! The operation log (S31): one entry for each step that can be undone, and
//! one for each undo or redo. Entries are only ever added. No contact details
//! are copied into them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Line, Shelf};
use crate::{history::key, Item, Step, Tournament};

/// Fields of a player whose values stay out of the log.
const PRIVATE: [&str; 7] = ["contact", "answers", "reference", "nationalId", "birth", "signup", "requestNotes"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub seq: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    /// A member's id, or "local" for the chief arbiter's computer.
    pub by: String,
    pub device: String,
    /// The internal id of the event.
    pub event: String,
    pub action: String,
    pub round: u32,
    pub target: String,
    pub before: String,
    pub after: String,
    pub reason: String,
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The words of one step: its first item, and how many came with it.
fn describe(event: &str, item: &Item, count: usize) -> Entry {
    let value = serde_json::to_value(item).unwrap_or_default();
    let kind = value["kind"].as_str().unwrap_or("other").to_owned();
    let number = |name: &str| value[name].as_u64();
    let mut target = match (number("board"), number("number")) {
        (Some(board), _) => format!("B{}", board + 1),
        (None, Some(n)) => format!("#{n}"),
        _ => String::new(),
    };
    let field = value["field"].as_str().unwrap_or_default();
    if !field.is_empty() {
        target = format!("{target} {field}");
    }
    if count > 1 {
        target = format!("{target} (+{})", count - 1);
    }
    let private = PRIVATE.contains(&field);
    Entry {
        event: event.to_owned(),
        action: match kind.as_str() {
            "result" => "result.set".to_owned(),
            "paired" => "round.pair".to_owned(),
            "unpaired" => "round.unpair".to_owned(),
            "player" => "player.change".to_owned(),
            other => other.to_owned(),
        },
        round: item.round(),
        target: target.trim().to_owned(),
        before: if private { String::new() } else { text(&value["was"]) },
        after: if private { String::new() } else { text(&value["now"]) },
        ..Entry::default()
    }
}

impl Shelf {
    /// The entries of one event, oldest first.
    pub fn operations(&self, event: &str) -> Vec<&Entry> {
        self.ops.iter().filter(|e| e.event == event).collect()
    }

    fn append(&mut self, mut entry: Entry) {
        entry.seq = self.ops.last().map_or(1, |e| e.seq + 1);
        entry.at = self.history.stamp.at;
        if entry.by.is_empty() {
            entry.by = "local".to_owned();
        }
        self.ops.push(entry.clone());
        self.note(&Line::Op(entry));
    }

    /// Called when a step has just been recorded.
    pub(crate) fn log_step(&mut self, before: &[Tournament], after: &[Tournament]) {
        let Some(step) = self.history.steps.last() else { return };
        let mut seen: Vec<&str> = Vec::new();
        let mut made = Vec::new();
        for (event, item) in &step.items {
            if seen.contains(&event.as_str()) {
                continue;
            }
            seen.push(event);
            let count = step.items.iter().filter(|(e, _)| e == event).count();
            let mut entry = describe(event, item, count);
            entry.by.clone_from(&step.stamp.who);
            entry.device.clone_from(&step.stamp.device);
            let old = before.iter().find(|t| key(t) == event);
            let new = after.iter().find(|t| key(t) == event);
            if let (Some(old), Some(new)) = (old, new) {
                // What a member did from their own device is noted as theirs.
                if old.phone.crew.acts != new.phone.crew.acts {
                    entry.by.clone_from(&new.phone.crew.actor);
                    entry.device = "remote".to_owned();
                }
                if let Some(change) = new.desk.log.get(old.desk.log.len()..).and_then(<[_]>::last) {
                    let action = serde_json::to_value(change.action).map(|v| text(&v)).unwrap_or_default();
                    entry.action = format!("pairing.{action}");
                    entry.round = change.round;
                    entry.target = if change.board > 0 { format!("B{}", change.board) } else { entry.target };
                    entry.before = change.before.iter().map(|(w, b)| format!("{w}-{b}")).collect::<Vec<_>>().join(" ");
                    entry.after = change.after.iter().map(|(w, b)| format!("{w}-{b}")).collect::<Vec<_>>().join(" ");
                    entry.reason.clone_from(&change.reason);
                }
                if new.desk.published.len() > old.desk.published.len() {
                    let round = new.desk.published.iter().copied().max().unwrap_or(0);
                    // A first result also publishes its round: both are noted.
                    if entry.action == "result.set" {
                        made.push(Entry { action: "round.publish".to_owned(), round, target: String::new(), before: String::new(), after: String::new(), ..entry.clone() });
                    } else {
                        (entry.action, entry.round) = ("round.publish".to_owned(), round);
                    }
                }
            }
            made.push(entry);
        }
        for entry in made {
            self.append(entry);
        }
    }

    /// An undo or a redo is an entry of its own.
    pub(crate) fn log_moved(&mut self, step: Option<Step>, action: &str) {
        let Some(step) = step else { return };
        let Some((event, item)) = step.items.first() else { return };
        let mut entry = describe(event, item, step.items.len());
        entry.target = format!("{} {}", entry.action, entry.target).trim().to_owned();
        entry.action = action.to_owned();
        if action == "undo" {
            std::mem::swap(&mut entry.before, &mut entry.after);
        }
        entry.by.clone_from(&self.history.stamp.who);
        entry.device.clone_from(&self.history.stamp.device);
        self.append(entry);
    }
}
