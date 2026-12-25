//! What the arbiter does to a pairing by hand (S04): manual changes and their
//! record, pairings set before the engine runs, players who may not meet, the
//! order of the tables and two rounds traded.

use std::collections::{BTreeMap, BTreeSet};

pub use deviation::Deviation;
use serde::{Deserialize, Serialize};

use crate::{Board, ByeType, Round};

mod comments;
mod desk_pairing;
mod marks;
mod ops;
mod deviation;
mod review;

/// Same-club avoidance stops after this many rounds unless told otherwise.
pub const CLUB_ROUNDS: u32 = 2;

/// What the change in hand made public. It is no part of the event, so two
/// events that differ only here are the same one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Unstamped(pub(crate) Vec<u32>);

impl PartialEq for Unstamped {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Everything S04 keeps beside the rounds. Keyed by round where it belongs to
/// one, so that deleting and pairing again finds it (T-C-63).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Desk {
    /// Not rated by FIDE: changes by hand are nobody's business.
    pub casual: bool,
    /// Starting numbers that are never paired with each other.
    pub forbidden: Vec<[u32; 2]>,
    /// Players who carry the same tag never meet.
    pub avoid_tags: bool,
    /// Tags forbidden for the whole event (`rounds` 0) or the first rounds.
    pub tag_rules: Vec<TagRule>,
    /// How many rounds one club is kept apart; 0 is every round.
    pub club_rounds: Option<u32>,
    /// The warning about forbidding in a rated event has been answered.
    pub warned: bool,
    /// What `protect_club` keeps apart by: "club" (also when empty), "federation" or "group".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub avoid_by: String,
    /// The forbidden pairs are kept but not used.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forbidden_off: bool,
    /// First round paired without virtual points, once acceleration is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acceleration_stopped: Option<u32>,
    /// A group A of another size than C.04.7's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_a: Option<u32>,
    /// Tables to pair now; only during a pairing.
    #[serde(skip)]
    pub split: u32,
    /// Boards and byes set before a round is paired.
    pub presets: BTreeMap<u32, Preset>,
    /// What the engine answered, black 0 for a bye.
    pub engine: BTreeMap<u32, Vec<(u32, u32)>>,
    pub published: BTreeSet<u32>,
    /// When and how each of those was made public (S26).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub publication: BTreeMap<u32, crate::Publication>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub reviewed: BTreeSet<u32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub review_before_publish: bool,
    /// Players may read why they were paired as they were (S27 2.3).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub public_explanations: bool,
    /// Why each round was paired as it was (S27).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub traces: BTreeMap<u32, crate::PairingTrace>,
    /// Rounds made public by the change in hand, still waiting for the time.
    #[serde(skip)]
    pub(crate) fresh_publications: Unstamped,
    /// Oldest first.
    pub log: Vec<Change>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TagRule {
    pub tag: String,
    pub rounds: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub boards: Vec<(u32, u32)>,
    pub byes: Vec<u32>,
}

impl Preset {
    fn has(&self, number: u32) -> bool {
        self.byes.contains(&number) || self.boards.iter().any(|&(w, b)| w == number || b == number)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    #[default]
    Safe,
    Deviation,
    Illegal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    #[default]
    Swap,
    Flip,
    Unpair,
    Pair,
    Bye,
    MoveBoard,
    SetBoard,
    Resort,
    RepairRound,
    SwapRounds,
    /// A round was paired with players forbidden to meet (R21).
    Forbidding,
    /// No pairing kept the clubs apart, so they were not.
    ClubDropped,
    /// The arbiter went on past a warning (S06).
    Ignored,
    /// Starting numbers changed after play began: `after` has old and new (S07).
    Renumber,
    /// Late entries took the numbers their ratings give them.
    LateEntry,
    /// Accelerated pairings were switched off during the accelerated rounds.
    AccelerationStopped,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub round: u32,
    /// When, as the interface's clock had it.
    pub at: String,
    pub action: Action,
    /// The table it happened at, 0 when it is about the whole round.
    pub board: u32,
    pub players: Vec<u32>,
    pub before: Vec<(u32, u32)>,
    pub after: Vec<(u32, u32)>,
    pub reason: String,
    pub severity: Severity,
}

/// One thing done to a round. `board` counts from 0 down the list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    /// Two players trade places; one of them may be waiting for a game.
    Swap { a: u32, b: u32 },
    Flip { board: usize },
    Unpair { board: usize },
    Pair { a: u32, b: u32 },
    Bye { player: u32 },
    /// The table number goes to the neighbour above or below.
    Move { board: usize, down: bool },
    Number { board: usize, number: u32 },
    Resort,
    /// Everyone waiting is paired among themselves.
    PairWaiting,
}

/// What the arbiter has agreed to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Consent {
    pub force: bool,
    pub reason: String,
    pub at: String,
}

/// Why a board is marked, for the interface to put into words.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    Met { a: u32, b: u32, round: u32 },
    /// Third game in a row with one colour, or three more of one than the other.
    Colour { player: u32, white: bool, run: bool },
    Forbidden { a: u32, b: u32 },
    ByeTwice { player: u32 },
    TwoByes,
    /// Differs from what the engine answered, which was this.
    Engine { white: u32, black: u32 },
    Club { club: String },
    Manual,
}

impl Mark {
    pub fn illegal(&self) -> bool {
        matches!(self, Mark::Met { .. } | Mark::Colour { .. } | Mark::Forbidden { .. } | Mark::ByeTwice { .. } | Mark::TwoByes)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub severity: Severity,
    pub marks: Vec<Mark>,
    pub published: bool,
}

/// What the pairing screen shows of the rounds that can still be changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrangement {
    /// Per board of the last paired round.
    pub marks: Vec<Vec<Mark>>,
    /// Without a game in the last paired round.
    pub waiting: Vec<u32>,
    /// The same for the round still to be paired.
    pub next_waiting: Vec<u32>,
    /// Same-club avoidance is on but its rounds are over.
    pub clubs_over: bool,
}

/// One engine answer that the round does not have, and what it has instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    pub white: u32,
    pub black: u32,
    pub engine_white: u32,
    pub engine_black: u32,
}

impl Desk {
    /// Starting numbers changed: `to[old - 1]` is the new one, 0 for gone.
    pub(crate) fn renumber(&mut self, to: &[u32]) {
        let new = |n: u32| (n as usize).checked_sub(1).and_then(|i| to.get(i)).copied().unwrap_or(0);
        self.forbidden = self.forbidden.iter().map(|&[a, b]| [new(a), new(b)]).filter(|p| !p.contains(&0)).collect();
        for preset in self.presets.values_mut() {
            preset.boards = preset.boards.iter().map(|&(w, b)| (new(w), new(b))).filter(|&(w, b)| w != 0 && b != 0).collect();
            preset.byes = preset.byes.iter().map(|&n| new(n)).filter(|&n| n != 0).collect();
        }
    }

    pub(crate) fn forget_round(&mut self, round: u32) {
        self.engine.remove(&round);
        self.traces.remove(&round);
        self.published.remove(&round);
        self.publication.remove(&round);
        self.reviewed.remove(&round);
    }

    pub fn club_rounds(&self) -> u32 {
        self.club_rounds.unwrap_or(CLUB_ROUNDS)
    }
}

fn table_count(round: &Round) -> u32 {
    round.boards.len().checked_sub(1).map_or(0, |last| round.board_number(last))
}

/// Puts the boards at these table numbers, leaving the others empty.
fn seat_at(round: &mut Round, mut tables: Vec<(u32, Board)>) {
    tables.sort_by_key(|t| t.0);
    let used: BTreeSet<u32> = tables.iter().map(|t| t.0).collect();
    let last = used.last().copied().unwrap_or(0);
    round.vacated = (1..=last).filter(|n| !used.contains(n)).collect();
    round.boards = tables.into_iter().map(|t| t.1).collect();
}

fn pairs_of(round: &Round) -> Vec<(u32, u32)> {
    let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
    round.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect()
}
