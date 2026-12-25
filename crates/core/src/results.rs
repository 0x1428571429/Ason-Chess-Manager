//! Results of the games, changes to the boards of a round, and each player's
//! rounds as the engine and the standings read them.

use op_pairing::{ByeKind, Color, Outcome, Round as Played};

use crate::{Board, Error, GameResult, System, Tournament};

impl Tournament {
    /// A player's finished rounds, as the engine sees them.
    pub fn history(&self, number: u32) -> Vec<Played> {
        self.histories().swap_remove(number as usize - 1)
    }

    /// Every player's finished rounds, in one pass over the games. A board still
    /// without a result ends that player's history.
    pub fn histories(&self) -> Vec<Vec<Played>> {
        self.histories_with(Outcome::Draw)
    }

    /// As the standings count them: an adjourned game has brought nothing yet.
    pub(crate) fn scored_histories(&self) -> Vec<Vec<Played>> {
        self.histories_with(Outcome::Loss)
    }

    fn histories_with(&self, adjourned: Outcome) -> Vec<Vec<Played>> {
        let count = self.players.len();
        let mut histories: Vec<Vec<Played>> = vec![Vec::with_capacity(self.rounds.len()); count];
        let mut open = vec![false; count];
        for (index, round) in self.rounds.iter().enumerate() {
            for bye in &round.byes {
                let i = bye.player as usize - 1;
                // In a round robin the free round is not worth a point.
                let kind = if self.system == System::RoundRobin { ByeKind::Zero } else { self.bye_kind(bye.kind) };
                if !open[i] {
                    histories[i].push(Played::Bye(kind));
                }
            }
            for board in &round.boards {
                for (number, other, white) in [(board.white, board.black, true), (board.black, board.white, false)] {
                    let i = number as usize - 1;
                    let Some(result) = board.result else {
                        open[i] = true;
                        continue;
                    };
                    if !open[i] {
                        histories[i].push(Played::Game {
                            opponent: other,
                            color: if white { Color::White } else { Color::Black },
                            outcome: if result == GameResult::Adjourned { adjourned } else { result.outcome(white) },
                            forfeit: result.forfeit(),
                        });
                    }
                }
            }
            for (history, open) in histories.iter_mut().zip(&open) {
                if !open && history.len() == index {
                    history.push(Played::Bye(ByeKind::Zero));
                }
            }
        }
        histories
    }

    fn board_mut(&mut self, round: usize, board: usize) -> Result<&mut Board, Error> {
        self.rounds
            .get_mut(round)
            .and_then(|r| r.boards.get_mut(board))
            .ok_or(Error::NoSuchEntry)
    }

    pub fn set_result(&mut self, round: usize, board: usize, result: Option<GameResult>) -> Result<(), Error> {
        let board_index = board;
        let board = self.board_mut(round, board)?;
        if board.result != result {
            board.verified = None;
        }
        board.result = result;
        if result.is_some() {
            self.note_entry(round as u32 + 1);
        }
        self.note_local(round, board_index);
        Ok(())
    }

    pub fn swap_colors(&mut self, round: usize, board: usize) -> Result<(), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        let board = self.board_mut(round, board)?;
        if board.result.is_some() {
            return Err(Error::HasResult);
        }
        std::mem::swap(&mut board.white, &mut board.black);
        board.manual = true;
        Ok(())
    }

    /// Notes how the blind check of one game came out.
    pub fn verify_result(&mut self, round: usize, board: usize, matched: bool) -> Result<(), Error> {
        self.board_mut(round, board)?.verified = Some(matched);
        Ok(())
    }

    /// The score sheet was right: its result replaces the one entered, and the
    /// game is checked. One change, so one step back.
    pub fn correct_result(&mut self, round: usize, board: usize, result: GameResult) -> Result<(), Error> {
        let board = self.board_mut(round, board)?;
        board.result = Some(result);
        board.verified = Some(true);
        self.note_entry(round as u32 + 1);
        Ok(())
    }

    /// The game was played with the other colors (players at the wrong board
    /// or seats): the two trade sides and each keeps the result they got.
    pub fn flip_colors(&mut self, round: usize, board: usize) -> Result<(), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        use GameResult::*;
        let board = self.board_mut(round, board)?;
        std::mem::swap(&mut board.white, &mut board.black);
        board.result = board.result.map(|result| match result {
            WhiteWins => BlackWins,
            BlackWins => WhiteWins,
            WhiteForfeitWin => BlackForfeitWin,
            BlackForfeitWin => WhiteForfeitWin,
            WhiteWinUnrated => BlackWinUnrated,
            BlackWinUnrated => WhiteWinUnrated,
            HalfZero => ZeroHalf,
            ZeroHalf => HalfZero,
            same @ (Draw | DrawUnrated | DoubleForfeit | ZeroZero | Adjourned) => same,
        });
        board.manual = true;
        board.verified = None;
        Ok(())
    }

    /// Manual pairing: two players of the last round trade places, whether each
    /// sits at a board or has a bye.
    pub fn swap_players(&mut self, a: u32, b: u32) -> Result<(), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        let round = self.rounds.last_mut().ok_or(Error::NoSuchEntry)?;
        let seated = |n: u32| {
            round.boards.iter().any(|x| x.white == n || x.black == n) || round.byes.iter().any(|x| x.player == n)
        };
        if a == b || !seated(a) || !seated(b) {
            return Err(Error::NoSuchEntry);
        }
        let played = |x: &Board| x.result.is_some() && [x.white, x.black].iter().any(|n| *n == a || *n == b);
        if round.boards.iter().any(played) {
            return Err(Error::HasResult);
        }
        let swap = |n: &mut u32| {
            let changed = *n == a || *n == b;
            if *n == a {
                *n = b;
            } else if *n == b {
                *n = a;
            }
            changed
        };
        for board in &mut round.boards {
            let white = swap(&mut board.white);
            let black = swap(&mut board.black);
            board.manual |= white || black;
        }
        for bye in &mut round.byes {
            swap(&mut bye.player);
        }
        Ok(())
    }

    /// Whether these two already played each other before `round`.
    pub fn met_before(&self, round: usize, a: u32, b: u32) -> bool {
        self.rounds.iter().take(round).flat_map(|r| &r.boards).any(|x| {
            ((x.white == a && x.black == b) || (x.white == b && x.black == a))
                && !x.result.is_some_and(GameResult::forfeit)
        })
    }
}
