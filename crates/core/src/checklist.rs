//! What an arbiter has settled before the first round (S32 R59). The facts of
//! the event are read from its settings; only what no setting holds is kept.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::Tournament;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Checklist {
    /// Items ticked by hand.
    pub ticked: BTreeSet<String>,
    /// How late a player may arrive, in minutes.
    pub late_minutes: Option<u32>,
    /// Lists that have been printed or saved.
    pub printed: BTreeSet<String>,
}

impl Checklist {
    pub fn is_unused(&self) -> bool {
        *self == Self::default()
    }
}

impl Tournament {
    pub fn set_checklist(&mut self, checklist: Checklist) {
        self.checklist = checklist;
    }
}
