//! Rating changes, game by game (FIDE B.02). An estimate: FIDE's own figures
//! are the ones that count.

use serde::Serialize;

use super::RULES;
use crate::standings::rating_tables::{probability, rating_difference};
use crate::{GameResult, Tournament};

/// One game of one player.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameChange {
    /// From 1.
    pub round: u32,
    pub opponent: Option<u32>,
    pub opponent_rating: Option<u32>,
    /// 1, 0.5 or 0; nothing for a game without a result.
    pub score: Option<f64>,
    /// Counted for rating. A bye, a forfeit or an unrated game is not.
    pub counted: bool,
    pub change: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub number: u32,
    pub name: String,
    pub rating: Option<u32>,
    pub k: Option<u32>,
    /// The list gave no K factor, so one was taken from the rating.
    pub k_assumed: bool,
    pub games: u32,
    pub score: f64,
    pub expected: Option<f64>,
    pub change: Option<f64>,
    pub performance: Option<u32>,
    pub rounds: Vec<GameChange>,
}

/// White's and black's points where the game counts for rating.
fn rated_points(result: GameResult) -> Option<(f64, f64)> {
    use GameResult::*;
    Some(match result {
        WhiteWins => (1.0, 0.0),
        Draw => (0.5, 0.5),
        BlackWins => (0.0, 1.0),
        HalfZero => (0.5, 0.0),
        ZeroHalf => (0.0, 0.5),
        ZeroZero => (0.0, 0.0),
        WhiteForfeitWin | BlackForfeitWin | DoubleForfeit | WhiteWinUnrated | DrawUnrated | BlackWinUnrated | Adjourned => return None,
    })
}

/// The rating points a game at `own` against `other` brings and the expected
/// score. Below `cap_below` the difference is counted as at most `cap`. A
/// national system of the same kind (S22) passes its own two values.
pub(crate) fn elo_change(own: u32, other: u32, score: f64, k: u32, cap: i64, cap_below: u32) -> (f64, f64) {
    let mut difference = i64::from(own) - i64::from(other);
    if own < cap_below {
        difference = difference.clamp(-cap, cap);
    }
    let expected = probability(difference);
    let hundredths = i64::from(k) * ((score * 100.0).round() as i64 - expected);
    (hundredths as f64 / 100.0, expected as f64 / 100.0)
}

impl Tournament {
    fn one_change(own: u32, other: u32, score: f64, k: u32) -> (f64, f64) {
        elo_change(own, other, score, k, RULES.cap, RULES.cap_below)
    }

    /// The games of one player, a line a round played or sat out.
    fn games_of(&self, number: u32, own: Option<u32>, k: Option<u32>, rounds: u32) -> Vec<GameChange> {
        let mut lines = Vec::new();
        for (i, round) in self.rounds.iter().take(rounds as usize).enumerate() {
            let n = i as u32 + 1;
            let mut played = false;
            for board in round.boards.iter().filter(|b| b.white == number || b.black == number) {
                played = true;
                let white = board.white == number;
                let opponent = if white { board.black } else { board.white };
                let theirs = self.players.get(opponent as usize - 1).and_then(|p| p.rating);
                let points = board.result.and_then(rated_points).map(|(w, b)| if white { w } else { b });
                let change = match (own, theirs, points, k) {
                    (Some(own), Some(theirs), Some(score), Some(k)) => Some(Self::one_change(own, theirs, score, k).0),
                    _ => None,
                };
                lines.push(GameChange {
                    round: n,
                    opponent: Some(opponent),
                    opponent_rating: theirs,
                    score: board.result.map(|r| match r.outcome(white) {
                        op_pairing::Outcome::Win => 1.0,
                        op_pairing::Outcome::Draw => 0.5,
                        op_pairing::Outcome::Loss => 0.0,
                    }),
                    counted: points.is_some() && theirs.is_some(),
                    change,
                });
            }
            if !played && round.byes.iter().any(|b| b.player == number) {
                lines.push(GameChange { round: n, opponent: None, opponent_rating: None, score: None, counted: false, change: None });
            }
        }
        lines
    }

    /// Every player's estimate after `rounds` rounds.
    pub fn rating_changes(&self, rounds: u32) -> Vec<Changed> {
        self.players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let number = i as u32 + 1;
                let rating = p.rating.filter(|&r| r > 0);
                let assumed = rating.is_some() && p.k.is_none();
                let k = rating.map(|r| p.k.unwrap_or(if r >= 2400 { 10 } else { 20 }));
                let lines = self.games_of(number, rating, k, rounds);
                let counted: Vec<&GameChange> = lines.iter().filter(|g| g.counted).collect();
                let score: f64 = counted.iter().filter_map(|g| g.score).sum();
                let games = counted.len() as u32;
                let expected = rating.map(|own| {
                    counted.iter().filter_map(|g| g.opponent_rating).map(|o| Self::one_change(own, o, 0.0, 1).1).sum::<f64>()
                });
                let performance = (games > 0).then(|| {
                    let sum: i64 = counted
                        .iter()
                        .filter_map(|g| g.opponent_rating)
                        .map(|o| match rating {
                            Some(own) => i64::from(o).clamp(i64::from(own) - RULES.cap, i64::from(own) + RULES.cap),
                            None => i64::from(o),
                        })
                        .sum();
                    let average = (sum as f64 / f64::from(games)).round();
                    (average + rating_difference(score / f64::from(games))).max(0.0) as u32
                });
                Changed {
                    number,
                    name: p.name.clone(),
                    rating,
                    k,
                    k_assumed: assumed,
                    games,
                    score,
                    expected,
                    change: rating.map(|_| counted.iter().filter_map(|g| g.change).sum()),
                    performance,
                    rounds: lines,
                }
            })
            .collect()
    }
}
