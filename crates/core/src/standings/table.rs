//! What the tie-breaks are worked out from: each player's rounds, points and
//! opponents (articles 14 to 16).

use op_pairing::{ByeKind, Outcome, Round as Played};

use super::Modifier;
use crate::byes::{category, voluntary};
use crate::{System, Tournament};

pub(super) struct Table<'a> {
    pub(super) tournament: &'a Tournament,
    pub(super) histories: Vec<Vec<Played>>,
    pub(super) points: Vec<f64>,
    /// Art. 16.3: a player's score as it counts in an opponent's tie-break.
    pub(super) adjusted: Vec<f64>,
}

/// One round's part in a sum that a modifier can cut.
#[derive(Clone)]
pub(super) struct Part {
    pub(super) round: u32,
    pub(super) opponent: Option<u32>,
    /// Orders the parts from least to most significant.
    pub(super) base: f64,
    pub(super) value: f64,
    pub(super) voluntary: bool,
    pub(super) cut: bool,
    pub(super) rule: Option<&'static str>,
}

/// Article 14 with the exception of article 16.5.
pub(super) fn cut(parts: &mut [Part], modifier: Modifier) {
    let (low, high) = modifier.cuts();
    let least = |a: &Part, b: &Part| a.base.total_cmp(&b.base).then(a.value.total_cmp(&b.value));
    for _ in 0..low {
        let lowest = parts.iter().enumerate().filter(|p| !p.1.cut).min_by(|a, b| least(a.1, b.1)).map(|p| p.0);
        let missed = parts
            .iter()
            .enumerate()
            .filter(|p| !p.1.cut && p.1.voluntary)
            .min_by(|a, b| a.1.value.total_cmp(&b.1.value))
            .map(|p| p.0);
        let target = match (missed, lowest) {
            // 16.5: the higher of the voluntary round's contribution and the
            // least significant one.
            (Some(v), Some(l)) => Some(if parts[v].value >= parts[l].value { v } else { l }),
            (_, lowest) => lowest,
        };
        if let Some(k) = target {
            parts[k].cut = true;
        }
    }
    for _ in 0..high {
        let highest = parts.iter().enumerate().filter(|p| !p.1.cut).max_by(|a, b| least(a.1, b.1)).map(|p| p.0);
        if let Some(k) = highest {
            parts[k].cut = true;
        }
    }
}

pub(super) fn total(parts: &[Part]) -> f64 {
    parts.iter().filter(|p| !p.cut).map(|p| p.value).sum()
}

pub(super) fn round_half_up(x: f64) -> f64 {
    (x + 0.5 + 1e-9).floor()
}

impl<'a> Table<'a> {
    pub(super) fn new(tournament: &'a Tournament) -> Self {
        let scoring = &tournament.scoring;
        let mut histories = tournament.scored_histories();
        let struck: Vec<bool> = (1..=histories.len() as u32).map(|n| tournament.struck_out(n)).collect();
        for (i, history) in histories.iter_mut().enumerate() {
            for round in history {
                if let Played::Game { opponent, .. } = *round {
                    if struck[i] || struck[opponent as usize - 1] {
                        *round = Played::Bye(ByeKind::Zero);
                    }
                }
            }
        }
        let points: Vec<f64> = histories.iter().map(|h| h.iter().map(|r| scoring.points(r)).sum()).collect();
        let draw = f64::from(scoring.draw) / 2.0;
        let adjusted = histories
            .iter()
            .zip(&points)
            .map(|(history, &points)| {
                if tournament.system == System::RoundRobin {
                    return points;
                }
                history.iter().enumerate().fold(points, |total, (i, round)| {
                    // Art. 16.2.5: a requested bye with nothing but voluntary
                    // unplayed rounds after it counts as a draw.
                    if matches!(round, Played::Bye(_)) && category(history, i) == Some(5) {
                        total - scoring.points(round) + draw
                    } else {
                        total
                    }
                })
            })
            .collect();
        Table { tournament, histories, points, adjusted }
    }

    pub(super) fn round_robin(&self) -> bool {
        self.tournament.system == System::RoundRobin
    }

    pub(super) fn score(&self, round: &Played) -> f64 {
        self.tournament.scoring.points(round)
    }

    fn draw(&self) -> f64 {
        f64::from(self.tournament.scoring.draw) / 2.0
    }

    /// Every round that goes into Buchholz (`value` is the opponent's score) and
    /// Sonneborn-Berger (that score times the points taken from it).
    pub(super) fn opponents(&self, i: usize, adjusted: &[f64], sonneborn: bool) -> Vec<Part> {
        let round_robin = self.round_robin();
        let cap = self.draw() * f64::from(self.tournament.rounds_planned);
        self.histories[i]
            .iter()
            .enumerate()
            .filter_map(|(index, round)| {
                let (opponent, base, rule) = match *round {
                    // Art. 15.2: in predetermined pairings a forfeit is a game.
                    Played::Game { opponent, forfeit, .. } if !forfeit || round_robin => {
                        let them = opponent as usize - 1;
                        let changed = adjusted[them] != self.points[them];
                        (Some(opponent), adjusted[them], changed.then_some("16.3"))
                    }
                    // Art. 16.4: a dummy with the player's own score, capped.
                    Played::Game { opponent, .. } => {
                        (Some(opponent), self.points[i].min(adjusted[opponent as usize - 1]), Some("16.4.1"))
                    }
                    Played::Bye(_) if round_robin => return None,
                    Played::Bye(_) => (None, self.points[i].min(cap), Some("16.4.2")),
                };
                Some(Part {
                    round: index as u32 + 1,
                    opponent,
                    base,
                    value: if sonneborn { base * self.score(round) } else { base },
                    voluntary: !round_robin && voluntary(round),
                    cut: false,
                    rule,
                })
            })
            .collect()
    }

    pub(super) fn buchholz(&self, i: usize, modifier: Modifier) -> f64 {
        let mut parts = self.opponents(i, &self.adjusted, false);
        cut(&mut parts, modifier);
        total(&parts)
    }

    /// Games that count as played over the board: (round, opponent, white,
    /// outcome). In a round robin a forfeit won counts as one too (art. 15.2).
    pub(super) fn games(&self, i: usize, forfeit_wins: bool) -> impl Iterator<Item = (u32, usize, bool, Outcome)> + '_ {
        let forfeit_wins = forfeit_wins && self.round_robin();
        self.histories[i].iter().enumerate().filter_map(move |(index, round)| match *round {
            Played::Game { opponent, color, outcome, forfeit }
                if !forfeit || (forfeit_wins && outcome == Outcome::Win) =>
            {
                Some((index as u32 + 1, opponent as usize - 1, color == op_pairing::Color::White, outcome))
            }
            _ => None,
        })
    }

}
