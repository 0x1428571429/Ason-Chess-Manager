//! One round: its games, byes and table numbers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{pgn, Board, Bye};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub boards: Vec<Board>,
    pub byes: Vec<Bye>,
    /// Table numbers left empty after the round was paired, so that the other
    /// games keep theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vacated: Vec<u32>,
    /// Only the top tables are paired; the rest follow (S10 2.3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    /// Imported game scores, by the white player's number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub games: BTreeMap<u32, pgn::StoredGame>,
}

impl Round {
    /// The table the game at `index` is played on.
    pub fn board_number(&self, index: usize) -> u32 {
        let mut empty = self.vacated.clone();
        empty.sort_unstable();
        empty.iter().fold(index as u32 + 1, |n, &v| n + u32::from(v <= n))
    }
}
