//! Title norms (FIDE B.01): which conditions a result meets, and while the
//! event goes on, how many points are still needed.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Threshold, RULES};
use crate::standings::rating_tables::rating_difference;
use crate::Tournament;

/// A condition not met: what there is and what is asked.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Missed {
    /// games, score, performance, average, foreign, ownFederation,
    /// oneFederation, titled, level or unrated.
    pub item: &'static str,
    pub actual: u32,
    pub required: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Needed {
    /// Points still to be made, from the games still to be played.
    pub points: f64,
    pub games: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Norm {
    pub title: String,
    pub met: bool,
    pub missed: Vec<Missed>,
    /// Only while rounds are still to come and the norm can still be made,
    /// against opponents of the same average as so far.
    pub needed: Option<Needed>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormRow {
    pub number: u32,
    pub name: String,
    pub games: u32,
    pub score: f64,
    pub average: u32,
    pub performance: u32,
    pub norms: Vec<Norm>,
}

struct Faced {
    rating: Option<u32>,
    title: String,
    federation: String,
}

fn women(sex: &str) -> bool {
    matches!(sex.trim().to_ascii_lowercase().as_str(), "f" | "w")
}

/// Average with the lowest rating raised to the floor, where it is below.
fn average(faced: &[Faced], floor: u32) -> f64 {
    let mut ratings: Vec<u32> = faced.iter().map(|f| f.rating.unwrap_or(RULES.unrated_counts)).collect();
    ratings.sort_unstable();
    if let Some(lowest) = ratings.first_mut() {
        *lowest = (*lowest).max(floor);
    }
    if ratings.is_empty() {
        return 0.0;
    }
    (ratings.iter().map(|&r| f64::from(r)).sum::<f64>() / ratings.len() as f64).round()
}

fn performance(average: f64, score: f64, games: usize) -> u32 {
    if games == 0 {
        return 0;
    }
    (average + rating_difference(score / games as f64)).max(0.0) as u32
}

fn check(threshold: &Threshold, own: &str, faced: &[Faced], score: f64, left: u32) -> Norm {
    let games = faced.len();
    let mean = average(faced, threshold.floor);
    let rp = performance(mean, score, games);
    let mut feds: BTreeMap<&str, usize> = BTreeMap::new();
    for f in faced.iter().filter(|f| !f.federation.is_empty()) {
        *feds.entry(f.federation.as_str()).or_default() += 1;
    }
    let foreign = feds.keys().filter(|&&f| f != own).count();
    let ours = feds.get(own).copied().unwrap_or(0);
    let largest = feds.values().copied().max().unwrap_or(0);
    let titled = faced.iter().filter(|f| matches!(f.title.as_str(), "GM" | "IM" | "FM" | "WGM" | "WIM" | "WFM")).count();
    let level = faced.iter().filter(|f| threshold.level.contains(&f.title)).count();
    let unrated = faced.iter().filter(|f| f.rating.is_none()).count();
    let share = |[top, bottom]: [usize; 2]| (games * top).div_ceil(bottom);
    let under = |[top, bottom]: [usize; 2]| games * top / bottom;

    let mut missed = Vec::new();
    let mut at_least = |item, actual: usize, required: usize| {
        if actual < required {
            missed.push(Missed { item, actual: actual as u32, required: required as u32 });
        }
    };
    at_least("games", games, RULES.min_games);
    at_least("performance", rp as usize, threshold.performance as usize);
    at_least("average", mean as usize, threshold.average as usize);
    at_least("foreign", foreign, RULES.foreign_federations);
    at_least("titled", titled, share(RULES.titled_min));
    at_least("level", level, share(RULES.level_min).max(RULES.level_count));
    let needed_score = (games * RULES.min_score_percent).div_ceil(100);
    if score * 100.0 < (games * RULES.min_score_percent) as f64 {
        missed.push(Missed { item: "score", actual: score as u32, required: needed_score as u32 });
    }
    for (item, actual, most) in [
        ("ownFederation", ours, under(RULES.own_federation_max)),
        ("oneFederation", largest, under(RULES.one_federation_max)),
        ("unrated", unrated, RULES.unrated_max),
    ] {
        if actual > most {
            missed.push(Missed { item, actual: actual as u32, required: most as u32 });
        }
    }

    let needed = (left > 0).then(|| {
        let all = games + left as usize;
        (0..=left * 2).map(|half| f64::from(half) / 2.0).find(|&more| {
            performance(mean, score + more, all) >= threshold.performance
                && (score + more) * 100.0 >= (all * RULES.min_score_percent) as f64
                && all >= RULES.min_games
                && mean as u32 >= threshold.average
        })
    });
    Norm {
        title: threshold.title.clone(),
        met: missed.is_empty(),
        missed,
        needed: needed.flatten().map(|points| Needed { points, games: left }),
    }
}

impl Tournament {
    /// Every player with a game, against every norm open to them.
    pub fn title_norms(&self) -> Vec<NormRow> {
        let changes = self.rating_changes(self.rounds.len() as u32);
        changes
            .iter()
            .filter_map(|c| {
                let player = &self.players[c.number as usize - 1];
                // Games actually played; byes and forfeits do not count.
                let games: Vec<_> = c.rounds.iter().filter(|g| g.counted || (g.opponent.is_some() && g.score.is_some() && g.opponent_rating.is_none())).collect();
                if games.is_empty() {
                    return None;
                }
                let faced: Vec<Faced> = games
                    .iter()
                    .filter_map(|g| self.players.get(g.opponent? as usize - 1))
                    .map(|p| Faced { rating: p.rating.filter(|&r| r > 0), title: p.title.trim().to_ascii_uppercase(), federation: p.federation.clone() })
                    .collect();
                let score: f64 = games.iter().filter_map(|g| g.score).sum();
                let finished = c.rounds.iter().filter(|g| g.opponent.is_none() || g.score.is_some()).count() as u32;
                let left = self.rounds_planned.saturating_sub(finished);
                let mean = average(&faced, 0);
                Some(NormRow {
                    number: c.number,
                    name: c.name.clone(),
                    games: faced.len() as u32,
                    score,
                    average: mean as u32,
                    performance: performance(mean, score, faced.len()),
                    norms: RULES
                        .norms
                        .iter()
                        .filter(|t| !t.women || women(&player.sex))
                        .map(|t| check(t, &player.federation, &faced, score, left))
                        .collect(),
                })
            })
            .collect()
    }
}
