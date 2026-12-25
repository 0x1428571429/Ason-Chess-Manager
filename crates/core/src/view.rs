//! What an interface is told about the tournaments, shared by the desktop app
//! and the web demo.

use serde::Serialize;

use crate::adjust::Arrangement;
use crate::{Error, Standing, TieBreakSpec, Tournament};

#[derive(Serialize)]
pub struct View {
    #[serde(flatten)]
    tournament: Tournament,
    /// The tie-breaks in force, defaults included.
    #[serde(rename = "tieBreakList")]
    tie_break_list: Vec<TieBreakSpec>,
    #[serde(rename = "droppedTieBreaks")]
    dropped_tie_breaks: Vec<TieBreakSpec>,
    standings: Vec<Standing>,
    arrangement: Arrangement,
    #[serde(rename = "roundStates")]
    round_states: Vec<crate::RoundState>,
    /// How many conditions each round gave up (S27).
    #[serde(rename = "relaxedByRound")]
    relaxed_by_round: Vec<u32>,
    #[serde(rename = "roundPoints")]
    round_points: Vec<Vec<f64>>,
    /// Virtual points of accelerated pairings, in half points, by player and round.
    #[serde(rename = "accelerationPoints", skip_serializing_if = "Vec::is_empty")]
    acceleration_points: Vec<Vec<u32>>,
    /// Matches of a double Swiss, by player (S16).
    #[serde(rename = "matchPoints", skip_serializing_if = "Vec::is_empty")]
    match_points: Vec<u32>,
    /// Players left out of a round or seated twice (S19).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    seats: Vec<crate::checker::SeatProblem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "knockoutView")]
    knockout_view: Option<crate::knockout::KnockoutView>,
}

pub fn views(all: &[Tournament]) -> Vec<View> {
    all.iter()
        .map(|t| View { seats: t.seat_problems(), knockout_view: t.knockout_view(), match_points: t.match_points(), tournament: without_scores(t), tie_break_list: t.tie_break_list(), dropped_tie_breaks: t.dropped_tie_breaks(), standings: t.standings(), arrangement: t.arrangement(), round_states: t.round_states(), relaxed_by_round: t.relaxed_by_round(), round_points: t.round_points(), acceleration_points: if t.accelerated { t.acceleration(t.rounds.len() as u32) } else { Vec::new() } })
        .collect()
}

/// Scores can run to megabytes; the screens ask for one when it is opened.
fn without_scores(t: &Tournament) -> Tournament {
    let mut t = t.clone();
    if let Some(planned) = t.knockout_planned() {
        t.rounds_planned = planned;
    }
    // The records of the pairings are asked for one game at a time.
    t.desk.traces.clear();
    for game in t.rounds.iter_mut().flat_map(|r| r.games.values_mut()) {
        game.pgn = Default::default();
    }
    t
}

impl Error {
    /// The error's serialized name, which the interface translates.
    pub fn code(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "engine".into())
    }
}
