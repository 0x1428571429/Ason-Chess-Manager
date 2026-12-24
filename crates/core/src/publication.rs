//! Who a tournament is to the phones that follow it. Kept with the tournament,
//! so that it is saved in the same step and moves along to another computer.
//! Filled in by the `op-publish` crate; empty until something is published.

use serde::{Deserialize, Serialize};

use crate::Tournament;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Published {
    pub id: String,
    pub revision: u64,
    pub updated_at: String,
    /// Of what was published last, to tell whether anything is new.
    pub digest: String,
    /// The id the next new player gets. Never goes back, so that no id is ever
    /// given to someone else.
    pub next: u32,
    /// Whether a round was paired, and so whether starting numbers were fixed.
    pub started: bool,
    /// Taken down. Whatever hands the event out says only that, until the
    /// arbiter publishes it again.
    pub withdrawn: bool,
    /// Ids of the players published without name, rating or FIDE ID.
    pub hidden: std::collections::BTreeSet<u32>,
    /// Hidden players who left the list, so that they are still hidden if
    /// they come back.
    pub away: Vec<Known>,
    /// In starting order. Not published: only for finding the same people again.
    pub players: Vec<Known>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Known {
    pub id: u32,
    pub name: String,
    pub fide_id: Option<u64>,
    pub birth: String,
    pub club: String,
}

/// Undo takes back what the arbiter did, not what phones have already been
/// given: a revision that went back would be refused by them as old.
pub(crate) fn keep(old: &mut Tournament, now: &Tournament) {
    if now.publication.is_some() {
        old.publication.clone_from(&now.publication);
    }
}

/// The same tournament in another state of the list. Two can have one name, so
/// a name counts only when it is the only one on both sides.
pub(crate) fn find<'a>(old: &Tournament, names: usize, all: &'a [Tournament]) -> Option<&'a Tournament> {
    if let Some(published) = &old.publication {
        return all.iter().find(|t| t.publication.as_ref().is_some_and(|p| p.id == published.id));
    }
    let mut same = all.iter().filter(|t| t.name == old.name);
    let found = same.next()?;
    (names == 1 && same.next().is_none()).then_some(found)
}
