//! S28: results that arrive from phones and electronic boards. They wait in a
//! queue beside the pairings; nothing here counts until it is a board's result.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Error, GameResult, Tournament};

mod intake;
pub mod network;
mod queue;
pub mod crew;
pub use intake::{DeputyBoard, DeputyView, Incoming, Submitted, PLAYER_RESULTS};
pub use queue::{Action, Kind, Row};

/// How many times one side of one game may report (S28 3).
pub const PER_SIDE: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Player,
    Deputy,
    /// An electronic board (S29 4).
    Board,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    White,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Pending,
    Accepted,
    Rejected,
    Superseded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: u64,
    /// From 1.
    pub round: u32,
    /// The game's place in the round, from 0.
    pub board: u32,
    /// Who played: a report of a game since re-paired is not this game's.
    pub white: u32,
    pub black: u32,
    pub source: Source,
    pub side: Option<Side>,
    /// The player's or the deputy's name.
    pub by: String,
    pub result: GameResult,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The sender's own mark, so that an upload repeated is taken once.
    pub key: String,
    pub status: Status,
    pub held: bool,
}

/// An assistant arbiter the organizer gave a code and a range of tables.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Deputy {
    pub name: String,
    pub from: u32,
    pub to: u32,
    pub code: String,
}

/// Every field is always written: a list that appeared in a step would be
/// taken away whole, with what arrived since, when that step is undone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Phone {
    /// Players report by the code on their table (off unless switched on).
    pub self_report: bool,
    /// A table code's report without a conflict goes straight in (off).
    pub card_direct: bool,
    /// A deputy's entries wait in the queue instead of going straight in.
    pub deputy_review: bool,
    pub deputies: Vec<Deputy>,
    pub reports: Vec<Report>,
    /// When the computer's own results were entered, by "round.board".
    pub entered: BTreeMap<String, u64>,
    /// The people working with the chief arbiter (S31).
    pub crew: crew::Crew,
    #[serde(skip)]
    fresh: Vec<(u32, u32)>,
}

impl Phone {
    pub fn is_unused(&self) -> bool {
        *self == Phone::default()
    }

    fn in_use(&self) -> bool {
        self.self_report || !self.deputies.is_empty() || !self.reports.is_empty()
    }
}

/// What the organizer sets (S28 6).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub self_report: bool,
    pub card_direct: bool,
    pub deputy_review: bool,
    pub deputies: Vec<Deputy>,
}

/// The longest code, name and list taken from the settings screen.
const DEPUTIES: usize = 50;
const NAME: usize = 80;
/// Short codes can be guessed over a local network.
const CODE: std::ops::RangeInclusive<usize> = 10..=64;

impl Tournament {
    pub fn set_phone(&mut self, settings: Settings) -> Result<(), Error> {
        let good = |d: &Deputy| {
            !d.name.trim().is_empty()
                && d.name.chars().count() <= NAME
                && d.from >= 1
                && d.from <= d.to
                && CODE.contains(&d.code.len())
                && d.code.chars().all(|c| c.is_ascii_alphanumeric())
        };
        let mut codes: Vec<&str> = settings.deputies.iter().map(|d| d.code.as_str()).collect();
        codes.sort_unstable();
        codes.dedup();
        if settings.deputies.len() > DEPUTIES || !settings.deputies.iter().all(good) || codes.len() != settings.deputies.len() {
            return Err(Error::BadDeputy);
        }
        (self.phone.self_report, self.phone.card_direct, self.phone.deputy_review) =
            (settings.self_report, settings.card_direct, settings.deputy_review);
        self.phone.deputies = settings.deputies;
        Ok(())
    }

    /// Notes which result the computer's own entry changed, to be timed.
    pub(crate) fn note_local(&mut self, round: usize, board: usize) {
        if self.phone.in_use() {
            self.phone.fresh.push((round as u32 + 1, board as u32));
        }
    }

    pub(crate) fn stamp_entries(&mut self, now: u64) -> bool {
        let fresh = std::mem::take(&mut self.phone.fresh);
        if now == 0 {
            return false;
        }
        for &(round, board) in &fresh {
            self.phone.entered.insert(format!("{round}.{board}"), now);
        }
        !fresh.is_empty()
    }
}
