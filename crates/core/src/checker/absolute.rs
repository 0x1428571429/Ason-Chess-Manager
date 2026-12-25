//! The absolute conditions of C.04: no game twice, no colour three times
//! running, a colour difference of two at most, one allocated bye a player.
//! Games not played (forfeits) count for none of them. In the last round a
//! player with more than half of the most points (a topscorer) may be given a
//! colour against the two colour rules; those are counted apart.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{GameResult, System, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Repeat {
    pub a: u32,
    pub b: u32,
    pub first: u32,
    pub again: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ColourBreak {
    pub player: u32,
    /// The round in which the limit was passed.
    pub round: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SecondBye {
    pub player: u32,
    pub first: u32,
    pub again: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Absolute {
    /// The colour and bye rules are Swiss ones; a round robin repeats by design.
    pub applies: bool,
    pub repeats: Vec<Repeat>,
    /// One colour three times running.
    pub thrice: Vec<ColourBreak>,
    /// A colour difference over two.
    pub balance: Vec<ColourBreak>,
    pub second_byes: Vec<SecondBye>,
    /// Colour limits passed as the last round allows a topscorer.
    pub allowed: u32,
    /// The largest colour difference anyone reached.
    pub most_difference: u32,
}

fn played(result: Option<GameResult>) -> bool {
    !matches!(result, Some(GameResult::WhiteForfeitWin | GameResult::BlackForfeitWin | GameResult::DoubleForfeit))
}

impl Tournament {
    pub(crate) fn absolute_conditions(&self) -> Absolute {
        let mut found = Absolute { applies: self.system == System::Swiss && self.teams.is_none() && self.knockout.is_none() && !self.two_games, ..Absolute::default() };
        if !found.applies {
            return found;
        }
        let points = self.round_points();
        let last = self.rounds_planned;
        // More than half of the most there is before the last round, in points.
        let topscorer = |n: u32| points.get(n as usize - 1).is_some_and(|p| p.iter().take(last as usize - 1).sum::<f64>() * 2.0 > f64::from(last - 1));
        let mut met: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        let mut had_bye: BTreeMap<u32, u32> = BTreeMap::new();
        // Colours so far: white less black, and the run of the latest one.
        let mut colours: Vec<(i32, i32)> = vec![(0, 0); self.players.len()];
        for (number, round) in (1..).zip(&self.rounds) {
            for board in round.boards.iter().filter(|b| played(b.result)) {
                let (w, b) = (board.white, board.black);
                if let Some(&first) = met.get(&(w.min(b), w.max(b))) {
                    found.repeats.push(Repeat { a: w.min(b), b: w.max(b), first, again: number });
                } else {
                    met.insert((w.min(b), w.max(b)), number);
                }
                let allowed = number == last && (topscorer(w) || topscorer(b));
                for (player, step) in [(w, 1), (b, -1)] {
                    let Some(seat) = (player as usize).checked_sub(1).and_then(|i| colours.get_mut(i)) else { continue };
                    let (difference, run) = seat;
                    *difference += step;
                    *run = if run.signum() == step { *run + step } else { step };
                    found.most_difference = found.most_difference.max(difference.unsigned_abs());
                    for (broken, list) in [(run.abs() > 2, &mut found.thrice), (difference.abs() > 2, &mut found.balance)] {
                        if broken && allowed {
                            found.allowed += 1;
                        } else if broken {
                            list.push(ColourBreak { player, round: number });
                        }
                    }
                }
            }
            for player in self.pairing_byes(number as usize) {
                if let Some(&first) = had_bye.get(&player) {
                    found.second_byes.push(SecondBye { player, first, again: number });
                } else {
                    had_bye.insert(player, number);
                }
            }
        }
        found
    }
}
