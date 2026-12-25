//! S27: why a round was paired as it was. The record is taken when the engine
//! answers, from what the engine was given; reading it changes nothing.

mod compare;
mod view;

pub(crate) use compare::why_differs;
pub use compare::{Candidate, WhyNot};
pub use view::{Explanation, Manual, Side};

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use op_pairing::{Color, Float, Round as Played, Strength};
use serde::{Deserialize, Serialize};

use crate::{ByeType, System, Tournament};

thread_local! {
    static OFF: Cell<bool> = const { Cell::new(false) };
}

/// For tests only: pairs without taking the record.
#[doc(hidden)]
pub fn set_recording(on: bool) {
    OFF.set(!on);
}

/// One player as the engine saw them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Seen {
    pub tpn: u32,
    /// The pairing score in half points, virtual points included.
    pub score: u32,
    /// Games played with each colour.
    pub white: u32,
    pub black: u32,
    /// "w", "b" or empty.
    pub preference: String,
    /// 0 none, 1 mild, 2 strong, 3 absolute.
    pub strength: u8,
    /// +1 down, -1 up: in the last round, then in the one before.
    pub floats: [i8; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScoreGroup {
    pub score: u32,
    pub players: Vec<u32>,
    pub downfloaters: Vec<u32>,
    pub upfloaters: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TraceBoard {
    pub board: u32,
    pub white: Seen,
    pub black: Seen,
    /// The higher of the two scores, in half points.
    pub score_group: u32,
    /// The number of the player who floated down here, 0 for none.
    pub float_info: u32,
    /// The article of C.04.3 that gave out the colours.
    pub color_reason: String,
    /// The halves of the score group met in order, with no exchange.
    pub standard: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TraceBye {
    pub tpn: u32,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PairingTrace {
    pub round: u32,
    pub score_groups: Vec<ScoreGroup>,
    pub boards: Vec<TraceBoard>,
    pub bye: Option<TraceBye>,
    /// The quality criteria (C10 to C17) the round could not keep in full.
    pub criteria_relaxed: Vec<String>,
}

impl PairingTrace {
    pub(crate) fn renumber(&mut self, new: impl Fn(&mut u32)) {
        for group in &mut self.score_groups {
            group.players.iter_mut().chain(&mut group.downfloaters).chain(&mut group.upfloaters).for_each(&new);
        }
        for board in &mut self.boards {
            new(&mut board.white.tpn);
            new(&mut board.black.tpn);
            if board.float_info > 0 {
                new(&mut board.float_info);
            }
        }
        if let Some(bye) = &mut self.bye {
            new(&mut bye.tpn);
        }
    }
}

impl Tournament {
    /// The players as the engine sees them before `round` is paired.
    pub(crate) fn seen_before(&self, round: u32) -> Vec<Seen> {
        let mut before = self.clone();
        before.rounds.truncate(round as usize - 1);
        let histories = before.histories();
        let acceleration = self.acceleration(round);
        let states = op_pairing::player_states(&histories, self.rounds_planned, acceleration.clone(), self.scoring.pairing());
        let points = before.round_points();
        histories
            .iter()
            .zip(states)
            .enumerate()
            .map(|(i, (history, state))| {
                let colours = |wanted: Color| history.iter().filter(|r| matches!(r, Played::Game { color, forfeit: false, .. } if *color == wanted)).count() as u32;
                let virtual_halves = acceleration.get(i).and_then(|p| p.last()).copied().unwrap_or(0);
                Seen {
                    tpn: i as u32 + 1,
                    score: (points.get(i).map_or(0.0, |p| p.iter().sum::<f64>()) * 2.0).round() as u32 + virtual_halves,
                    white: colours(Color::White),
                    black: colours(Color::Black),
                    preference: match state.preference {
                        Some(Color::White) => "w",
                        Some(Color::Black) => "b",
                        None => "",
                    }
                    .into(),
                    strength: match state.strength {
                        Strength::None => 0,
                        Strength::Mild => 1,
                        Strength::Strong => 2,
                        Strength::Absolute => 3,
                    },
                    floats: state.floats.map(|f| match f {
                        Some(Float::Down) => 1,
                        Some(Float::Up) => -1,
                        None => 0,
                    }),
                }
            })
            .collect()
    }

    /// The article of C.04.3 5.2 that gives these colours.
    fn colour_reason(&self, round: u32, white: &Seen, black: &Seen) -> &'static str {
        match (white.preference.as_str(), black.preference.as_str()) {
            ("", "") => "5.2.5",
            (a, b) if a != b => "5.2.1",
            _ if white.strength != black.strength => "5.2.2",
            _ if white.strength == 3 && white.white.abs_diff(white.black) != black.white.abs_diff(black.black) => "5.2.2",
            _ => {
                let histories = self.histories();
                let of = |n: u32| histories.get(n as usize - 1).map_or(&[][..], |h| &h[..(round as usize - 1).min(h.len())]);
                let colour = |r: &Played| match r {
                    Played::Game { color, forfeit: false, .. } => Some(*color),
                    _ => None,
                };
                let apart = of(white.tpn).iter().zip(of(black.tpn)).any(|(a, b)| matches!((colour(a), colour(b)), (Some(x), Some(y)) if x != y));
                if apart {
                    "5.2.3"
                } else {
                    "5.2.4"
                }
            }
        }
    }

    /// The record of `pairs` (white, black; black 0 for the bye) as the answer
    /// for `round`.
    pub(crate) fn trace_of(&self, round: u32, pairs: &[(u32, u32)]) -> PairingTrace {
        let swiss = self.system == System::Swiss;
        let seen = self.seen_before(round);
        let of = |n: u32| seen[n as usize - 1].clone();
        let mut groups: BTreeMap<std::cmp::Reverse<u32>, ScoreGroup> = BTreeMap::new();
        let in_round: BTreeSet<u32> = pairs.iter().flat_map(|&(w, b)| [w, b]).filter(|&n| n > 0).collect();
        for &n in &in_round {
            let score = of(n).score;
            let group = groups.entry(std::cmp::Reverse(score)).or_insert_with(|| ScoreGroup { score, ..ScoreGroup::default() });
            group.players.push(n);
        }
        let mut boards = Vec::new();
        let mut bye = None;
        let mut floating = BTreeSet::new();
        for &(w, b) in pairs {
            if b == 0 {
                let reason = if swiss { "lowest" } else { "berger" };
                bye = Some(TraceBye { tpn: w, reason: reason.into() });
                floating.insert(w);
                continue;
            }
            let (white, black) = (of(w), of(b));
            let (high, low) = if white.score >= black.score { (&white, &black) } else { (&black, &white) };
            let float_info = if swiss && high.score != low.score { high.tpn } else { 0 };
            if float_info > 0 {
                floating.extend([high.tpn, low.tpn]);
                for (score, n, down) in [(high.score, high.tpn, true), (low.score, low.tpn, false)] {
                    if let Some(group) = groups.get_mut(&std::cmp::Reverse(score)) {
                        if down { group.downfloaters.push(n) } else { group.upfloaters.push(n) }
                    }
                }
            }
            boards.push(TraceBoard {
                board: boards.len() as u32 + 1,
                score_group: high.score,
                float_info,
                color_reason: if swiss { self.colour_reason(round, &white, &black).into() } else { "berger".into() },
                standard: false,
                white,
                black,
            });
        }
        if swiss {
            // S1 against S2 among those who stay in their group.
            for group in groups.values() {
                let mut stay: Vec<u32> = group.players.iter().copied().filter(|n| !floating.contains(n)).collect();
                stay.sort_unstable();
                let (first, second) = stay.split_at(stay.len() / 2);
                for (&a, &b) in first.iter().zip(second) {
                    if let Some(board) = boards.iter_mut().find(|g| [g.white.tpn, g.black.tpn] == [a, b] || [g.black.tpn, g.white.tpn] == [a, b]) {
                        board.standard = true;
                    }
                }
            }
        }
        let criteria_relaxed = if swiss { compare::relaxed(self, round, &seen, pairs) } else { Vec::new() };
        PairingTrace { round, score_groups: groups.into_values().collect(), boards, bye, criteria_relaxed }
    }

    /// Keeps the record of the last round as it has just been paired.
    pub(crate) fn note_trace(&mut self) {
        let number = self.rounds.len() as u32;
        if OFF.get() || self.system == System::RoundRobin && number == 0 {
            return;
        }
        let pairs = match self.desk.engine.get(&number) {
            Some(engine) => engine.clone(),
            None => self.current_pairs(number),
        };
        let trace = self.trace_of(number, &pairs);
        self.desk.traces.insert(number, trace);
    }

    pub(crate) fn current_pairs(&self, round: u32) -> Vec<(u32, u32)> {
        let Some(round) = self.rounds.get(round as usize - 1) else { return Vec::new() };
        let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
        round.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect()
    }

    /// How many conditions each round had to give up, by round.
    pub fn relaxed_by_round(&self) -> Vec<u32> {
        (1..=self.rounds.len() as u32).map(|r| self.desk.traces.get(&r).map_or(0, |t| t.criteria_relaxed.len() as u32)).collect()
    }
}
