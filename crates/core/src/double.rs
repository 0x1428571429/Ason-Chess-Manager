//! Two games a round (S16, double Swiss): the second game is a round of its
//! own with colours swapped, so results, standings and reports stay game by
//! game. The pair of games is a match for the pairing and the ranking.

use op_pairing::{ByeKind, Outcome, Round as Played};

use crate::{ByeType, Error, GameResult, Round, System, Tournament};

impl Tournament {
    /// Before round 1 only. `rounds_planned` counts games.
    pub fn set_two_games(&mut self, on: bool) -> Result<(), Error> {
        if !self.rounds.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        if self.system != System::Swiss || self.teams.is_some() {
            return Err(Error::SwissOnly);
        }
        if on != self.two_games {
            self.rounds_planned = if on { self.rounds_planned * 2 } else { self.rounds_planned.div_ceil(2) };
            self.two_games = on;
        }
        Ok(())
    }

    /// Adds the second game of the round just paired.
    pub(crate) fn add_second_game(&mut self) {
        if !self.two_games {
            return;
        }
        let Some(first) = self.rounds.last() else { return };
        let mut second = Round { byes: first.byes.clone(), ..Round::default() };
        for board in &first.boards {
            let mut back = board.clone();
            (back.white, back.black) = (board.black, board.white);
            back.result = board.result.map(|result| match result {
                GameResult::WhiteForfeitWin => GameResult::BlackForfeitWin,
                GameResult::BlackForfeitWin => GameResult::WhiteForfeitWin,
                other => other,
            });
            second.boards.push(back);
        }
        // The free round of a match is a point and a half.
        second.byes.iter_mut().filter(|b| b.kind == ByeType::Pairing).for_each(|b| b.kind = ByeType::Half);
        self.rounds.push(second);
    }

    /// Each finished match as one round, for the pairing engine.
    pub(crate) fn match_histories(&self) -> Vec<Vec<Played>> {
        self.histories().iter().map(|games| games.chunks_exact(2).map(|pair| self.as_match(&pair[0], &pair[1])).collect()).collect()
    }

    fn as_match(&self, first: &Played, second: &Played) -> Played {
        let Played::Game { opponent, color, forfeit, .. } = *first else { return first.clone() };
        let points = self.scoring.points(first) + self.scoring.points(second);
        let level = f64::from(self.scoring.draw);
        let outcome = if points > level { Outcome::Win } else if points < level { Outcome::Loss } else { Outcome::Draw };
        let forfeit = forfeit && matches!(second, Played::Game { forfeit: true, .. });
        Played::Game { opponent, color, outcome, forfeit }
    }

    /// What the standings put before points: matches of a double Swiss, or how
    /// far a knockout took each player. Empty otherwise.
    pub(crate) fn ranked_first(&self) -> Vec<u32> {
        if self.two_games { self.match_points() } else { self.knockout_reach() }
    }

    /// Match points (2, 1, 0 a match) in starting order; empty unless each
    /// round is two games.
    pub fn match_points(&self) -> Vec<u32> {
        if !self.two_games {
            return Vec::new();
        }
        self.match_histories().iter().map(|matches| matches.iter().map(|m| match m {
            Played::Game { outcome: Outcome::Win, .. } | Played::Bye(ByeKind::Pairing) => 2,
            Played::Game { outcome: Outcome::Draw, .. } => 1,
            _ => 0,
        }).sum()).collect()
    }
}
