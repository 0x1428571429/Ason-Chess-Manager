//! The formulas. Elo is the same as the FIDE estimate (S18) with a federation's
//! own values. DWZ follows the DSB-Wertungsordnung in force from 8 June 2026:
//! §3.5.2, appendix 1.2 (defaults) and 1.3 (the factor K), schachbund.de.
//! Only rated players are evaluated by DWZ; a first DWZ (§3.4) and the special
//! valuation of an exceptional player (§3.6.3) are not implemented.

use serde::{Deserialize, Serialize};

use crate::fide::elo_change;
use crate::standings::rating_tables::rating_difference;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemKind {
    #[default]
    Elo,
    Dwz,
    Glicko2,
    Custom,
}

/// One row of the K table; the first that fits wins. Nothing given always fits.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KRow {
    pub games_below: Option<u32>,
    pub rating_from: Option<u32>,
    pub k: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Params {
    pub k_table: Vec<KRow>,
    pub max_diff: i64,
    /// The difference is held to `max_diff` only for players below this.
    pub max_diff_below: u32,
    /// Games against rated players an unrated one needs for a first rating.
    pub min_games: u32,
    pub floor: u32,
}

impl Default for Params {
    /// K and the 400 point rule as FIDE B.02 8.3 has them (effective 1 March
    /// 2024, 8.3.1 amended 1 October 2025); the initial rating is the
    /// federation's own business.
    fn default() -> Self {
        let row = |games_below, rating_from, k| KRow { games_below, rating_from, k };
        Params {
            k_table: vec![row(Some(30), None, 40), row(None, Some(2400), 10), row(None, None, 20)],
            max_diff: 400,
            max_diff_below: 2650,
            min_games: 5,
            floor: 1000,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RatingSystem {
    pub kind: SystemKind,
    pub params: Params,
    /// The first period these rules hold for, such as "2027-01".
    pub version: String,
}

/// What a period does to one member.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub national_id: String,
    pub name: String,
    pub before: Option<u32>,
    pub after: Option<u32>,
    pub games: u32,
    pub score: f64,
    pub k: f64,
}

/// A game seen by one side: the opponent's rating and the points made.
pub(super) type Scored = (u32, f64);

impl Params {
    pub(super) fn k(&self, games: u32, rating: u32) -> u32 {
        let fits = |r: &&KRow| r.games_below.is_none_or(|g| games < g) && r.rating_from.is_none_or(|from| rating >= from);
        self.k_table.iter().find(fits).map_or(20, |r| r.k)
    }

    /// The new rating and the K used.
    pub(super) fn elo(&self, own: u32, games_before: u32, played: &[Scored]) -> (u32, u32) {
        let k = self.k(games_before, own);
        let sum: f64 = played.iter().map(|&(other, score)| elo_change(own, other, score, k, self.max_diff, self.max_diff_below).0).sum();
        (((f64::from(own) + sum).round().max(0.0) as u32).max(self.floor), k)
    }

    /// A first rating from the performance, when there are games enough.
    pub(super) fn initial(&self, played: &[Scored]) -> Option<u32> {
        if played.is_empty() || (played.len() as u32) < self.min_games {
            return None;
        }
        let games = played.len() as f64;
        let average = (played.iter().map(|g| f64::from(g.0)).sum::<f64>() / games).round();
        let score = played.iter().map(|g| g.1).sum::<f64>() / games;
        Some(((average + rating_difference(score) as f64).max(0.0) as u32).max(self.floor))
    }
}

/// The complementary error function (Numerical Recipes, error below 2e-7).
fn erfc(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let polynomial = [-1.26551223, 1.00002368, 0.37409196, 0.09678418, -0.18628806, 0.27886807, -1.13520398, 1.48851587, -0.82215223, 0.17087277]
        .iter()
        .rev()
        .fold(0.0, |sum, c| sum * t + c);
    let answer = t * (-z * z + polynomial).exp();
    if x >= 0.0 { answer } else { 2.0 - answer }
}

/// DWZ §3.3: the expected score at a difference, to three places as the
/// appendix's table has it: a normal distribution with sigma 200·√2.
pub fn dwz_expected(difference: i64) -> f64 {
    let sigma = 200.0 * std::f64::consts::SQRT_2;
    let p = 0.5 * erfc(-(difference as f64) / (sigma * std::f64::consts::SQRT_2));
    (p * 1000.0).round() / 1000.0
}

/// Appendix 1.3: K = K0 · b + a, to one place and at most 80.
pub fn dwz_factor(rating: u32, index: u32, age: u32, points: f64, expected: f64) -> f64 {
    const YOUNG: [u32; 11] = [60, 60, 48, 46, 44, 42, 40, 38, 36, 34, 32];
    const ADULT: [u32; 11] = [60, 60, 44, 42, 40, 38, 36, 34, 32, 30, 28];
    const STRONG: [u32; 11] = [60, 60, 41, 39, 37, 35, 33, 31, 29, 27, 25];
    let young = age <= 25;
    let row = if (young && rating >= 2200) || (!young && rating >= 2000) {
        STRONG
    } else if young {
        YOUNG
    } else {
        ADULT
    };
    let base = f64::from(row[(index.clamp(1, 11) - 1) as usize]);
    let rating_f = f64::from(rating);
    let bonus = match points >= expected {
        true if age <= 20 && rating < 2000 => (2000.0 - rating_f) / 30.0,
        true if age > 20 && rating < 1600 => 4.0,
        _ => 0.0,
    };
    let brake = if points < expected && rating < 1600 { (rating_f + 800.0) / 2400.0 } else { 1.0 };
    (((base * brake + bonus) * 10.0).round() / 10.0).min(80.0)
}

/// §3.5.2: Rn = R0 + K·(W − We), never below 1100.
pub fn dwz_new(rating: u32, factor: f64, points: f64, expected: f64) -> u32 {
    (f64::from(rating) + factor * (points - expected)).round().max(1100.0) as u32
}
