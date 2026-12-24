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
    #[serde(rename = "roundPoints")]
    round_points: Vec<Vec<f64>>,
}

pub fn views(all: &[Tournament]) -> Vec<View> {
    all.iter()
        .map(|t| View { tournament: without_scores(t), tie_break_list: t.tie_break_list(), dropped_tie_breaks: t.dropped_tie_breaks(), standings: t.standings(), arrangement: t.arrangement(), round_points: t.round_points() })
        .collect()
}

/// Scores can run to megabytes; the screens ask for one when it is opened.
fn without_scores(t: &Tournament) -> Tournament {
    let mut t = t.clone();
    t.publication = None;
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
