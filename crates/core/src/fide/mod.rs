//! What the FIDE regulations make of an event: the estimated rating changes
//! (B.02), title norms (B.01) and the figures of the reports to hand in.
//! Thresholds are in `data/fide-rules.json`, not here.

use std::sync::LazyLock;

use serde::Deserialize;

mod change;
mod norms;
mod report;

pub(crate) use change::elo_change;
pub use change::{Changed, GameChange};
pub use norms::{Missed, Norm, NormRow, Needed};
pub use report::{Arbiter, PostReport};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    /// The year of the regulations these values are from.
    pub version: u32,
    pub cap: i64,
    /// Only for players rated below this is a difference held to `cap` (B.02 8.3.1).
    pub cap_below: u32,
    pub min_games: usize,
    pub min_score_percent: usize,
    pub foreign_federations: usize,
    /// Shares, as [numerator, denominator].
    pub own_federation_max: [usize; 2],
    pub one_federation_max: [usize; 2],
    pub titled_min: [usize; 2],
    pub level_min: [usize; 2],
    pub level_count: usize,
    pub unrated_counts: u32,
    pub norms: Vec<Threshold>,
}

#[derive(Debug, Deserialize)]
pub struct Threshold {
    pub title: String,
    pub women: bool,
    pub performance: u32,
    pub average: u32,
    pub floor: u32,
    /// The titles that count as "of the level applied for".
    pub level: Vec<String>,
}

pub static RULES: LazyLock<Rules> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/fide-rules.json")).expect("the shipped rules"));
