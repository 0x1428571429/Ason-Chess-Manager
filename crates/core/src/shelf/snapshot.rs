//! Whole copies of an event at the moments that matter (S14 §3).

use serde::{Deserialize, Serialize};

use super::{Line, Shelf};
use crate::Tournament;

/// How many of the copies taken by the clock and by hand are kept.
const AUTO_KEPT: usize = 24;
const MANUAL_KEPT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    BeforePairing,
    ResultsDone,
    BeforePublish,
    BeforeDelete,
    BeforeRestore,
    BeforeMerge,
    /// A file of an earlier format, as it was found.
    BeforeUpgrade,
    Auto,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub id: String,
    pub event: String,
    pub at: u64,
    pub why: Why,
    /// The round paired last, or about to be; and the games it has and has in.
    pub round: u32,
    pub entered: usize,
    pub boards: usize,
    pub players: usize,
    /// The step the event stood at, and a hash of the copy.
    pub seq: u64,
    pub hash: String,
}

impl Shelf {
    /// Puts a copy of the event away. One taken by the clock is left out when
    /// nothing has changed since the last copy.
    pub fn take(&mut self, t: &Tournament, why: Why) -> Option<String> {
        let data = serde_json::to_string(t).ok()?;
        let hash = super::fresh(&data);
        let event = crate::history::key(t).to_owned();
        if why == Why::Auto && self.snapshots.iter().rev().find(|m| m.event == event).is_some_and(|m| m.hash == hash) {
            return None;
        }
        let at = self.history.stamp.at;
        let number = self.snapshots.iter().filter(|m| m.event == event && m.at == at).count();
        let last = t.rounds.last();
        let meta = Meta {
            id: format!("{event}-{at}-{}-{number}", self.history.next_seq()),
            event: event.clone(),
            at,
            why,
            round: t.rounds.len() as u32 + u32::from(why == Why::BeforePairing),
            entered: last.map_or(0, |r| r.boards.iter().filter(|b| b.result.is_some()).count()),
            boards: last.map_or(0, |r| r.boards.len()),
            players: t.players.len(),
            seq: self.history.head(),
            hash,
        };
        let id = meta.id.clone();
        self.out.blobs.push((id.clone(), data));
        self.note(&Line::Snapshot(meta.clone()));
        self.snapshots.push(meta);
        self.prune(&event);
        Some(id)
    }

    fn prune(&mut self, event: &str) {
        for (why, kept) in [(Why::Auto, AUTO_KEPT), (Why::Manual, MANUAL_KEPT)] {
            let ids: Vec<String> = self.snapshots.iter().filter(|m| m.event == event && m.why == why).map(|m| m.id.clone()).collect();
            for id in ids.iter().take(ids.len().saturating_sub(kept)) {
                self.drop_snapshot(id);
            }
        }
    }

    pub(super) fn drop_snapshot(&mut self, id: &str) {
        self.snapshots.retain(|m| m.id != id);
        self.out.blobs.retain(|(of, _)| of != id);
        self.out.dropped.push(id.to_owned());
        self.note(&Line::Drop { id: id.to_owned() });
    }

    /// The copies of one event, the latest first.
    pub fn snapshots_of(&self, event: &str) -> Vec<Meta> {
        self.snapshots.iter().rev().filter(|m| m.event == event).cloned().collect()
    }
}

/// Whether what was read back is what was put away.
pub fn sound(meta: &Meta, data: &str) -> bool {
    super::fresh(data) == meta.hash
}
