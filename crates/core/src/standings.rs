//! Standings and tie-breaks after FIDE Handbook C.07 (applied from 1 March
//! 2026). Article numbers refer to that text.

use std::cmp::Ordering;

use op_pairing::{half_points, ByeKind, Outcome, Round as Played};

use crate::byes::{category, voluntary};
use serde::{Deserialize, Serialize};

use crate::{System, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TieBreak {
    Buchholz,
    BuchholzCut1,
    SonnebornBerger,
    DirectEncounter,
    /// Rounds that brought a full point, played or not (art. 7.1).
    Wins,
    /// Games won over the board (art. 7.2).
    GamesWon,
    GamesWithBlack,
    WinsWithBlack,
    Progressive,
    Koya,
    AverageOpponentRating,
    Performance,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Standing {
    pub rank: u32,
    pub number: u32,
    pub points: f64,
    /// One value per tie-break, in the tournament's order.
    pub values: Vec<f64>,
}

impl Tournament {
    /// What each player took from each finished round, in starting order.
    pub fn round_points(&self) -> Vec<Vec<f64>> {
        self.scored_histories().iter().map(|h| h.iter().map(score).collect()).collect()
    }

    pub fn tie_break_list(&self) -> Vec<TieBreak> {
        use TieBreak::*;
        match (&self.tie_breaks[..], self.system) {
            ([], System::Swiss) => vec![BuchholzCut1, Buchholz, SonnebornBerger, Wins],
            ([], System::RoundRobin) => vec![DirectEncounter, SonnebornBerger, Wins],
            (chosen, _) => chosen.to_vec(),
        }
    }

    pub fn standings(&self) -> Vec<Standing> {
        let table = Table::new(self);
        let order = self.tie_break_list();
        let mut rows: Vec<Standing> = (0..self.players.len())
            .filter(|&i| !self.struck_out(i as u32 + 1))
            .map(|i| Standing {
                rank: 0,
                number: i as u32 + 1,
                points: table.points[i],
                values: order.iter().map(|&kind| table.value(i, kind)).collect(),
            })
            .collect();
        rows.sort_by(|a, b| b.points.total_cmp(&a.points).then(a.number.cmp(&b.number)));
        // Direct encounter only compares players still level at its place in the
        // list, so the ties are broken one criterion at a time.
        let mut groups = vec![(0, rows.len())];
        let split = |rows: &mut Vec<Standing>, groups: &mut Vec<(usize, usize)>, key: Option<usize>| {
            let mut next = Vec::new();
            for &(from, to) in groups.iter() {
                if let Some(k) = key {
                    if order[k] == TieBreak::DirectEncounter {
                        table.direct_encounter(&mut rows[from..to], k);
                    }
                    rows[from..to].sort_by(|a, b| b.values[k].total_cmp(&a.values[k]).then(a.number.cmp(&b.number)));
                }
                let mut start = from;
                for i in from + 1..=to {
                    let same = i < to
                        && rows[i].points == rows[start].points
                        && key.map_or(true, |k| rows[i].values[k] == rows[start].values[k]);
                    if !same {
                        next.push((start, i));
                        start = i;
                    }
                }
            }
            *groups = next;
        };
        split(&mut rows, &mut groups, None);
        for k in 0..order.len() {
            split(&mut rows, &mut groups, Some(k));
        }
        for (i, row) in rows.iter_mut().enumerate() {
            row.rank = i as u32 + 1;
        }
        rows
    }
}

struct Table<'a> {
    tournament: &'a Tournament,
    histories: Vec<Vec<Played>>,
    points: Vec<f64>,
    /// Art. 16.3: a player's score as it counts in an opponent's tie-break.
    adjusted: Vec<f64>,
    rounds: f64,
}

fn score(round: &Played) -> f64 {
    f64::from(half_points(round)) / 2.0
}

impl<'a> Table<'a> {
    fn new(tournament: &'a Tournament) -> Self {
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
        let points: Vec<f64> = histories.iter().map(|h| h.iter().map(score).sum()).collect();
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
                        total - score(round) + 0.5
                    } else {
                        total
                    }
                })
            })
            .collect();
        let rounds = f64::from(tournament.rounds_planned);
        Table { tournament, histories, points, adjusted, rounds }
    }

    /// (opponent's score for the tie-break, points taken from them, voluntary
    /// unplayed round) for every round that contributes to Buchholz and S-B.
    fn contributions(&self, i: usize) -> Vec<(f64, f64, bool)> {
        let round_robin = self.tournament.system == System::RoundRobin;
        self.histories[i]
            .iter()
            .filter_map(|round| {
                let value = match *round {
                    // Art. 15.2: in predetermined pairings a forfeit is a game.
                    Played::Game { opponent, forfeit, .. } if !forfeit || round_robin => {
                        self.adjusted[opponent as usize - 1]
                    }
                    // Art. 16.4: a dummy with the player's own score, capped.
                    Played::Game { opponent, .. } => self.points[i].min(self.adjusted[opponent as usize - 1]),
                    Played::Bye(_) if round_robin => return None,
                    Played::Bye(_) => self.points[i].min(0.5 * self.rounds),
                };
                Some((value, score(round), !round_robin && voluntary(round)))
            })
            .collect()
    }

    /// Games played over the board: (opponent, white, outcome).
    fn games(&self, i: usize) -> impl Iterator<Item = (usize, bool, Outcome)> + '_ {
        self.histories[i].iter().filter_map(|round| match *round {
            Played::Game { opponent, color, outcome, forfeit: false } => {
                Some((opponent as usize - 1, color == op_pairing::Color::White, outcome))
            }
            _ => None,
        })
    }

    fn ratings(&self, i: usize) -> (f64, f64, f64) {
        self.games(i)
            .filter_map(|(o, _, outcome)| {
                let rating = f64::from(self.tournament.players[o].rating?);
                let points = match outcome {
                    Outcome::Win => 1.0,
                    Outcome::Draw => 0.5,
                    Outcome::Loss => 0.0,
                };
                Some((rating, points))
            })
            .fold((0.0, 0.0, 0.0), |(sum, won, games), (r, p)| (sum + r, won + p, games + 1.0))
    }

    fn value(&self, i: usize, kind: TieBreak) -> f64 {
        use TieBreak::*;
        match kind {
            Buchholz => self.contributions(i).iter().map(|c| c.0).sum(),
            BuchholzCut1 => {
                let all = self.contributions(i);
                let total: f64 = all.iter().map(|c| c.0).sum();
                // Art. 16.5.1: a voluntary unplayed round is cut first.
                let lowest = |only: bool| {
                    all.iter().filter(|c| !only || c.2).map(|c| c.0).min_by(f64::total_cmp)
                };
                total - lowest(true).or_else(|| lowest(false)).unwrap_or(0.0)
            }
            SonnebornBerger => self.contributions(i).iter().map(|c| c.0 * c.1).sum(),
            // Filled in for each tied group.
            DirectEncounter => 0.0,
            Wins => self.histories[i].iter().filter(|r| half_points(r) == 2).count() as f64,
            GamesWon => self.games(i).filter(|g| g.2 == Outcome::Win).count() as f64,
            GamesWithBlack => self.games(i).filter(|g| !g.1).count() as f64,
            WinsWithBlack => self.games(i).filter(|g| !g.1 && g.2 == Outcome::Win).count() as f64,
            Progressive => {
                self.histories[i]
                    .iter()
                    .fold((0.0, 0.0), |(running, total), r| (running + score(r), total + running + score(r)))
                    .1
            }
            Koya => self.histories[i]
                .iter()
                .filter_map(|r| match *r {
                    Played::Game { opponent, .. } if self.points[opponent as usize - 1] * 2.0 >= self.rounds => {
                        Some(score(r))
                    }
                    _ => None,
                })
                .sum(),
            AverageOpponentRating => {
                let (sum, _, games) = self.ratings(i);
                if games == 0.0 { 0.0 } else { (sum / games + 0.5).floor() }
            }
            Performance => {
                let (sum, won, games) = self.ratings(i);
                if games == 0.0 {
                    0.0
                } else {
                    (sum / games + 0.5).floor() + rating_difference(won / games)
                }
            }
        }
    }

    /// Art. 6: points scored among the tied players, used only when all of
    /// them have met each other. (Art. 6.3, a certain leader among players who
    /// have not all met, is not applied.)
    fn direct_encounter(&self, group: &mut [Standing], k: usize) {
        if group.len() < 2 {
            return;
        }
        let members: Vec<usize> = group.iter().map(|s| s.number as usize - 1).collect();
        let round_robin = self.tournament.system == System::RoundRobin;
        let mut scores = Vec::with_capacity(members.len());
        for &i in &members {
            let mut total = 0.0;
            for &other in members.iter().filter(|&&m| m != i) {
                let games: Vec<f64> = self.histories[i]
                    .iter()
                    .filter_map(|r| match *r {
                        Played::Game { opponent, forfeit, .. }
                            if opponent as usize - 1 == other && (!forfeit || round_robin) =>
                        {
                            Some(score(r))
                        }
                        _ => None,
                    })
                    .collect();
                if games.is_empty() {
                    return;
                }
                // Art. 6.1.2: repeated meetings count as their average.
                total += games.iter().sum::<f64>() / games.len() as f64;
            }
            scores.push(total);
        }
        for (row, total) in group.iter_mut().zip(scores) {
            row.values[k] = total;
        }
    }
}

/// FIDE Rating Regulations, table 8.1a: fractional score to rating difference.
fn rating_difference(fraction: f64) -> f64 {
    const UPPER: [u16; 51] = [
        0, 7, 14, 21, 29, 36, 43, 50, 57, 65, 72, 80, 87, 95, 102, 110, 117, 125, 133, 141, 149, 158, 166, 175, 184,
        193, 202, 211, 220, 230, 240, 251, 262, 273, 284, 296, 309, 322, 336, 351, 366, 383, 401, 422, 444, 470,
        501, 538, 589, 677, 800,
    ];
    let percent = (fraction * 100.0).round() as i32;
    let difference = f64::from(UPPER[(percent - 50).unsigned_abs().min(50) as usize]);
    match percent.cmp(&50) {
        Ordering::Less => -difference,
        _ => difference,
    }
}
