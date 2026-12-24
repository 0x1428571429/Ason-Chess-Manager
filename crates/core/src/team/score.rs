//! A match's score, always worked out from its boards.

use crate::{GameResult, Tournament};

use super::{Absent, Match};

/// Game points in halves and match points, the `white` team first.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct Score {
    pub gp: [u32; 2],
    pub mp: [u32; 2],
    /// Every board is decided.
    pub complete: bool,
}

/// What white and black of one board get, in halves.
fn board_halves(result: GameResult) -> [u32; 2] {
    use GameResult::*;
    match result {
        WhiteWins | WhiteForfeitWin | WhiteWinUnrated => [2, 0],
        BlackWins | BlackForfeitWin | BlackWinUnrated => [0, 2],
        Draw | DrawUnrated => [1, 1],
        HalfZero => [1, 0],
        ZeroHalf => [0, 1],
        DoubleForfeit | ZeroZero | Adjourned => [0, 0],
    }
}

pub(super) fn halves_for(result: GameResult, white: bool) -> u32 {
    board_halves(result)[usize::from(!white)]
}

impl Tournament {
    pub(crate) fn match_score(&self, round: u32, entry: &Match) -> Score {
        let Some(event) = &self.teams else { return Score::default() };
        let rules = &event.rules;
        let points = rules.match_points;
        if entry.black.is_none() {
            return Score { gp: [rules.bye_game_halves(), 0], mp: [rules.bye_match_points(), 0], complete: true };
        }
        if let Some(absent) = entry.forfeit {
            let full = rules.forfeit_game_halves();
            return match absent {
                Absent::White => Score { gp: [0, full], mp: [points.loss, points.win], complete: true },
                Absent::Black => Score { gp: [full, 0], mp: [points.win, points.loss], complete: true },
                Absent::Both => Score { gp: [0, 0], mp: [0, 0], complete: true },
            };
        }
        let boards = &self.rounds[round as usize - 1].boards;
        let mut score = Score { complete: true, ..Score::default() };
        for (i, seat) in self.seats(round, entry).into_iter().enumerate() {
            match seat {
                [Some(a), Some(b)] => {
                    let white = if i % 2 == 0 { a } else { b };
                    let result = boards.iter().find(|x| x.white == white).and_then(|x| x.result);
                    let Some(result) = result.filter(|&r| r != GameResult::Adjourned) else {
                        score.complete = false;
                        continue;
                    };
                    let halves = board_halves(result);
                    let team_white = i % 2;
                    score.gp[0] += halves[team_white];
                    score.gp[1] += halves[1 - team_white];
                }
                [Some(_), None] => score.gp[0] += 2,
                [None, Some(_)] => score.gp[1] += 2,
                [None, None] => {}
            }
        }
        if score.complete {
            score.mp = match score.gp[0].cmp(&score.gp[1]) {
                std::cmp::Ordering::Greater => [points.win, points.loss],
                std::cmp::Ordering::Less => [points.loss, points.win],
                std::cmp::Ordering::Equal => [points.draw, points.draw],
            };
        }
        score
    }
}
