//! The value of one tie-break for one player, and how each round went into it.

use std::cmp::Ordering;

use op_pairing::{Outcome, Round as Played};

use super::rating_tables::{probability, rating_difference};
use super::table::{cut, round_half_up, total, Part, Table};
use super::{Code, Detail, Modifier, TieBreakSpec};
use crate::byes::voluntary;

impl Table<'_> {

    pub(super) fn rating(&self, i: usize) -> Option<f64> {
        self.tournament.players[i].rating.or(self.tournament.ranking.unrated).map(f64::from)
    }

    /// The ratings faced over the board and the points made against them.
    fn faced(&self, i: usize) -> (Vec<f64>, f64) {
        let mut ratings = Vec::new();
        let mut won = 0.0;
        for (_, o, _, outcome) in self.games(i, false) {
            let Some(rating) = self.rating(o) else { continue };
            ratings.push(rating);
            won += match outcome {
                Outcome::Win => 1.0,
                Outcome::Draw => 0.5,
                Outcome::Loss => 0.0,
            };
        }
        (ratings, won)
    }

    fn average(values: &[f64]) -> f64 {
        if values.is_empty() {
            0.0
        } else {
            round_half_up(values.iter().sum::<f64>() / values.len() as f64)
        }
    }

    /// Article 10.2.
    fn performance(&self, i: usize) -> f64 {
        let (ratings, won) = self.faced(i);
        if ratings.is_empty() {
            return 0.0;
        }
        Self::average(&ratings) + rating_difference(won / ratings.len() as f64)
    }

    /// Article 10.3: the lowest rating expected to make this score.
    fn perfect(&self, i: usize) -> f64 {
        let (ratings, won) = self.faced(i);
        let Some(lowest) = ratings.iter().copied().reduce(f64::min) else { return 0.0 };
        if won == 0.0 {
            return lowest - 800.0;
        }
        let highest = ratings.iter().copied().fold(lowest, f64::max);
        // Expected scores in hundredths, to add them exactly.
        let needed = (won * 100.0).round() as i64;
        let (mut low, mut high) = (lowest as i64 - 800, highest as i64 + 800);
        while low < high {
            let mid = (low + high).div_euclid(2);
            let expected: i64 = ratings.iter().map(|&r| probability(mid - r as i64)).sum();
            if expected >= needed {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        low as f64
    }

    /// The parts of the tie-breaks that are sums a modifier can cut.
    fn parts(&self, i: usize, spec: TieBreakSpec) -> Vec<Part> {
        let part = |round: u32, opponent: Option<u32>, base: f64, value: f64| Part {
            round,
            opponent,
            base,
            value,
            voluntary: false,
            cut: false,
            rule: None,
        };
        let mut parts: Vec<Part> = match spec.code {
            // FB comes here only before the last round is paired, when it is BH.
            Code::BH | Code::FB => self.opponents(i, &self.adjusted, false),
            Code::SB => self.opponents(i, &self.adjusted, true),
            Code::ARO => self
                .games(i, false)
                .filter_map(|(round, o, ..)| {
                    let rating = self.rating(o)?;
                    Some(part(round, Some(o as u32 + 1), rating, rating))
                })
                .collect(),
            Code::PS => {
                let mut running = 0.0;
                let mut parts: Vec<Part> = self.histories[i]
                    .iter()
                    .enumerate()
                    .map(|(index, r)| {
                        running += self.score(r);
                        part(index as u32 + 1, None, self.score(r), running)
                    })
                    .collect();
                // Art. 14.1.1: the score after the first round is the one cut.
                if spec.modifier == Modifier::C1 {
                    if let Some(first) = parts.first_mut() {
                        first.cut = true;
                    }
                }
                return parts;
            }
            _ => return Vec::new(),
        };
        cut(&mut parts, spec.modifier);
        parts
    }

    pub(super) fn details(&self, i: usize, spec: TieBreakSpec) -> Vec<Detail> {
        let detail = |p: Part| Detail {
            round: p.round,
            opponent: p.opponent,
            base: p.base,
            value: p.value,
            cut: p.cut,
            rule: p.rule,
        };
        if matches!(spec.code, Code::BH | Code::FB | Code::SB | Code::ARO | Code::PS) {
            return self.parts(i, spec).into_iter().map(detail).collect();
        }
        let buchholz: Vec<f64> = if spec.code == Code::AOB {
            (0..self.histories.len()).map(|o| self.buchholz(o, Modifier::None)).collect()
        } else {
            Vec::new()
        };
        self.histories[i]
            .iter()
            .enumerate()
            .filter_map(|(index, round)| {
                let opponent = match *round {
                    Played::Game { opponent, .. } => Some(opponent),
                    Played::Bye(_) => None,
                };
                let them = opponent.map(|o| o as usize - 1);
                let board = !matches!(round, Played::Bye(_) | Played::Game { forfeit: true, .. });
                let points = self.score(round);
                let (base, value) = match spec.code {
                    Code::WIN => (points, self.win_of(round)),
                    Code::WON | Code::BPG | Code::BWG => {
                        (points, self.games(i, true).filter(|g| g.0 == index as u32 + 1).map(|g| counted(spec.code, g.2, g.3)).sum())
                    }
                    Code::REP => (points, elected(round)),
                    Code::STD => (points, self.standard(round)),
                    Code::KS => {
                        let them = them?;
                        (self.points[them], if self.in_koya(them, spec.limit) { points } else { 0.0 })
                    }
                    Code::AOB => {
                        let them = them.filter(|_| board)?;
                        (buchholz[them], buchholz[them])
                    }
                    Code::APRO | Code::APPO => {
                        let them = them.filter(|_| board)?;
                        let v = if spec.code == Code::APRO { self.performance(them) } else { self.perfect(them) };
                        (v, v)
                    }
                    Code::TPR | Code::PTP => {
                        let rating = self.rating(them.filter(|_| board)?)?;
                        (rating, points)
                    }
                    _ => return None,
                };
                Some(Detail { round: index as u32 + 1, opponent, base, value, cut: false, rule: None })
            })
            .collect()
    }

    fn win_of(&self, round: &Played) -> f64 {
        f64::from(u8::from(self.tournament.scoring.halves(round) == self.tournament.scoring.win))
    }

    /// Article 7.7.
    fn standard(&self, round: &Played) -> f64 {
        let scoring = &self.tournament.scoring;
        let (mine, other) = match *round {
            Played::Game { outcome, forfeit: false, .. } => {
                let theirs = match outcome {
                    Outcome::Win => scoring.loss,
                    Outcome::Draw => scoring.draw,
                    Outcome::Loss => scoring.win,
                };
                (scoring.halves(round), theirs)
            }
            _ => (scoring.halves(round), scoring.draw),
        };
        match mine.cmp(&other) {
            Ordering::Greater => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Less => 0.0,
        }
    }

    /// Article 9.2: the opponent made half of what could be made.
    fn in_koya(&self, them: usize, limit: i8) -> bool {
        let most = f64::from(self.tournament.scoring.win) / 2.0 * f64::from(self.tournament.rounds_planned);
        self.points[them] >= most / 2.0 + f64::from(limit) / 2.0
    }

    pub(super) fn value(&self, i: usize, spec: TieBreakSpec) -> f64 {
        use Code::*;
        match spec.code {
            BH | FB | SB | PS => total(&self.parts(i, spec)),
            ARO => {
                let kept: Vec<f64> = self.parts(i, spec).iter().filter(|p| !p.cut).map(|p| p.value).collect();
                Self::average(&kept)
            }
            // Filled in for each tied group.
            DE => 0.0,
            WIN | REP | STD | WON | BPG | BWG | KS => self.details(i, spec).iter().map(|d| d.value).sum(),
            AOB => {
                let theirs: Vec<f64> =
                    self.games(i, false).map(|g| self.buchholz(g.1, Modifier::None)).collect();
                if theirs.is_empty() {
                    0.0
                } else {
                    // Rounded so that equal averages compare equal.
                    (theirs.iter().sum::<f64>() / theirs.len() as f64 * 1e6).round() / 1e6
                }
            }
            TPR => self.performance(i),
            PTP => self.perfect(i),
            APRO | APPO => {
                let theirs: Vec<f64> = self
                    .games(i, false)
                    .map(|g| if spec.code == APRO { self.performance(g.1) } else { self.perfect(g.1) })
                    .collect();
                Self::average(&theirs)
            }
            TPN => i as f64 + 1.0,
            RTNG => self.rating(i).unwrap_or(0.0),
            MANUAL => f64::from(self.tournament.players[i].rank_correction.unwrap_or(0)),
            PLAYOFF => self.tournament.players[i].playoff_points.unwrap_or(0.0),
            MPvGP | ESB | EDE | SSSC | BC | TBR | BBE => 0.0,
        }
    }

}

/// Points made with black, games with black or games won, for one game.
fn counted(code: Code, white: bool, outcome: Outcome) -> f64 {
    let yes = match code {
        Code::WON => outcome == Outcome::Win,
        Code::BPG => !white,
        _ => !white && outcome == Outcome::Win,
    };
    f64::from(u8::from(yes))
}

/// Article 7.6: the round counts unless the player chose to miss it.
fn elected(round: &Played) -> f64 {
    f64::from(u8::from(!voluntary(round)))
}
