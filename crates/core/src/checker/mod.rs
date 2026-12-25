//! S19: the pairing checker. Every round is paired again from what stood before
//! it and compared with what was played, and the event is held against the
//! absolute conditions of C.04. Only facts: the interface puts them into words.

mod absolute;
mod calls;
mod input;
mod replay;
mod roster;
mod scale;

pub use absolute::{Absolute, ColourBreak, Repeat, SecondBye};
pub use calls::Call;
pub use input::EngineFiles;
#[cfg(feature = "reference")]
pub use scale::bbp;
pub use scale::{fuzz, run, stress, Reference, ScaleReport};
pub use replay::{RoundCheck, Status};
pub use roster::{SeatProblem, SeatTrouble};

use serde::Serialize;

use crate::{System, Tournament};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport {
    /// Empty where there is no engine to compare with: not an individual Swiss.
    pub rounds: Vec<RoundCheck>,
    pub absolute: Absolute,
    /// Who was left out or seated twice, in any round.
    pub seats: Vec<SeatProblem>,
}

impl CheckReport {
    /// Rounds that differ with no change by hand to explain it.
    pub fn differing(&self) -> usize {
        self.rounds.iter().filter(|r| r.status == Status::Differs).count()
    }

    /// Broken rules, the differing rounds not counted.
    pub fn violations(&self) -> usize {
        let a = &self.absolute;
        a.repeats.len() + a.thrice.len() + a.balance.len() + a.second_byes.len() + self.seats.len()
    }

    pub fn passed(&self) -> bool {
        self.differing() == 0 && self.violations() == 0
    }
}

impl Tournament {
    /// The engine can be asked about these rounds.
    pub(crate) fn replayable(&self) -> bool {
        self.system == System::Swiss && self.teams.is_none() && self.knockout.is_none() && !self.two_games
    }

    pub fn check_pairings(&self) -> CheckReport {
        let rounds = if self.replayable() { (1..=self.rounds.len() as u32).map(|r| self.check_round(r)).collect() } else { Vec::new() };
        CheckReport { rounds, absolute: self.absolute_conditions(), seats: self.seat_problems() }
    }
}
