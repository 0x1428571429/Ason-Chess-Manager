//! What a phone or an electronic board sends, and whether it is taken.

use serde::{Deserialize, Serialize};

use super::{Report, Side, Source, Status, PER_SIDE};
use crate::{Board, GameResult, RoundState, Tournament};

/// The three buttons and "more" (S28 3): nothing about rating or adjourning.
pub const PLAYER_RESULTS: [GameResult; 6] = [
    GameResult::WhiteWins,
    GameResult::Draw,
    GameResult::BlackWins,
    GameResult::WhiteForfeitWin,
    GameResult::BlackForfeitWin,
    GameResult::DoubleForfeit,
];
const BASIC: usize = 3;
/// Reports of one game, and of one event, beyond which none is kept.
const PER_GAME: usize = 50;
const ALL: usize = 20_000;
const KEY: usize = 64;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incoming {
    pub source: Source,
    pub round: u32,
    pub board: u32,
    /// Who the sender was shown; when they have changed the round has moved on.
    pub white: u32,
    pub black: u32,
    pub result: GameResult,
    #[serde(default)]
    pub side: Option<Side>,
    /// A deputy's code.
    #[serde(default)]
    pub code: String,
    /// When the sender says it was entered; never later than it arrives.
    #[serde(default)]
    pub at: Option<u64>,
    #[serde(default)]
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Submitted {
    /// It is the board's result now.
    Applied,
    Queued,
    /// Queued against another result already recorded.
    Conflict,
    /// The board already says so, or this upload has been taken before.
    Same,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeputyBoard {
    pub board: u32,
    pub number: u32,
    pub white: u32,
    pub black: u32,
    pub white_name: String,
    pub black_name: String,
    pub result: Option<GameResult>,
    pub waiting: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeputyView {
    pub name: String,
    pub event: String,
    pub round: u32,
    pub from: u32,
    pub to: u32,
    pub boards: Vec<DeputyBoard>,
}

/// Looks at every code, whatever matches, so that timing tells nothing.
fn same_code(a: &str, b: &str) -> bool {
    a.len() >= 10 && a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

impl Tournament {
    /// The round phones may speak of: the last one, once it is public.
    pub fn phone_round(&self) -> Option<u32> {
        let round = self.rounds.len() as u32;
        (self.round_state(round) >= RoundState::Published).then_some(round)
    }

    pub(super) fn game_at(&self, round: u32, board: u32) -> Option<&Board> {
        self.rounds.get((round as usize).checked_sub(1)?)?.boards.get(board as usize)
    }

    /// Whether an arbiter or the rules have already taken a report for a game,
    /// which is what ends its table code.
    pub fn phone_confirmed(&self, round: u32, board: u32) -> bool {
        self.game_at(round, board).is_some_and(|game| {
            game.result.is_some()
                && self.phone.reports.iter().any(|r| r.status == Status::Accepted && r.of(round, board, game))
        })
    }

    pub fn deputy_view(&self, code: &str) -> Option<DeputyView> {
        let deputy = self.phone.deputies.iter().filter(|d| same_code(&d.code, code)).last()?;
        let round = self.phone_round();
        let games = round.map_or(&[][..], |r| &self.rounds[r as usize - 1].boards);
        let name = |n: u32| self.players[n as usize - 1].name.clone();
        let boards = games
            .iter()
            .enumerate()
            .filter_map(|(i, game)| {
                let number = self.rounds[round? as usize - 1].board_number(i);
                (deputy.from..=deputy.to).contains(&number).then(|| DeputyBoard {
                    board: i as u32,
                    number,
                    white: game.white,
                    black: game.black,
                    white_name: name(game.white),
                    black_name: name(game.black),
                    result: game.result,
                    waiting: self.phone.reports.iter().any(|r| r.status == Status::Pending && r.of(round.unwrap_or(0), i as u32, game)),
                })
            })
            .collect();
        Some(DeputyView {
            name: deputy.name.clone(),
            event: self.name.clone(),
            round: round.unwrap_or(0),
            from: deputy.from,
            to: deputy.to,
            boards,
        })
    }

    /// Takes one report, or says why not. A refusal changes nothing.
    pub fn phone_submit(&mut self, incoming: Incoming, now: u64) -> Result<Submitted, &'static str> {
        let Incoming { source, round, board, white, black, result, side, code, at, key } = incoming;
        if key.len() > KEY {
            return Err("badReport");
        }
        let current = self.rounds.len() as u32;
        if round != current || round == 0 {
            return Err("roundOver");
        }
        let game = self.game_at(round, board).ok_or("badBoard")?;
        if (game.white, game.black) != (white, black) {
            return Err("roundOver");
        }
        let recorded = game.result;
        let number = self.rounds[round as usize - 1].board_number(board as usize);
        let published = self.phone_round().is_some();
        let by = match source {
            Source::Player => {
                if !self.phone.self_report {
                    return Err("notAllowed");
                }
                if !published {
                    return Err("notPublished");
                }
                let side = side.ok_or("badReport")?;
                if !PLAYER_RESULTS.contains(&result) {
                    return Err("badReport");
                }
                let n = if side == Side::White { white } else { black };
                self.players[n as usize - 1].name.clone()
            }
            Source::Deputy => {
                let deputy = self.phone.deputies.iter().filter(|d| same_code(&d.code, &code)).last().ok_or("notAllowed")?;
                if !(deputy.from..=deputy.to).contains(&number) {
                    return Err("notAllowed");
                }
                if !published {
                    return Err("notPublished");
                }
                if result == GameResult::Adjourned {
                    return Err("badReport");
                }
                deputy.name.clone()
            }
            Source::Board => String::new(),
        };
        let of = |r: &Report| r.round == round && r.board == board && r.white == white && r.black == black;
        if !key.is_empty() && self.phone.reports.iter().any(|r| of(r) && r.source == source && r.by == by && r.key == key) {
            return Ok(Submitted::Same);
        }
        if source == Source::Player {
            if self.phone_confirmed(round, board) {
                return Err("confirmed");
            }
            let sent = self.phone.reports.iter().filter(|r| of(r) && r.source == source && r.side == side).count();
            if sent >= PER_SIDE {
                return Err("tooMany");
            }
        }
        if self.phone.reports.len() >= ALL || self.phone.reports.iter().filter(|r| of(r)).count() >= PER_GAME {
            return Err("tooMany");
        }
        // The same sender's newer word replaces the older one.
        for r in &mut self.phone.reports {
            if of(r) && r.status == Status::Pending && r.source == source && r.side == side && r.by == by {
                r.status = Status::Superseded;
            }
        }
        let disputed = self.phone.reports.iter().any(|r| of(r) && r.status == Status::Pending && r.result != result);
        let direct = recorded.is_none()
            && match source {
                Source::Deputy => !self.phone.deputy_review,
                Source::Player => self.phone.card_direct && !disputed && PLAYER_RESULTS[..BASIC].contains(&result),
                Source::Board => false,
            };
        let outcome = if recorded == Some(result) {
            Submitted::Same
        } else if direct {
            Submitted::Applied
        } else if recorded.is_some() {
            Submitted::Conflict
        } else {
            Submitted::Queued
        };
        let status = if matches!(outcome, Submitted::Same | Submitted::Applied) { Status::Accepted } else { Status::Pending };
        let id = self.phone.reports.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let at = at.map_or(now, |at| at.min(now));
        self.phone.reports.push(Report { id, round, board, white, black, source, side, by, result, at, key, status, held: false });
        if outcome == Submitted::Applied {
            for r in &mut self.phone.reports {
                if r.round == round && r.board == board && r.white == white && r.status == Status::Pending && r.result == result {
                    r.status = Status::Accepted;
                }
            }
            let r = round as usize - 1;
            // Not the computer's own entry: no local time for it.
            self.rounds[r].boards[board as usize].result = Some(result);
            self.rounds[r].boards[board as usize].verified = None;
            self.note_entry(round);
        }
        Ok(outcome)
    }
}

impl Report {
    pub(super) fn of(&self, round: u32, board: u32, game: &Board) -> bool {
        self.round == round && self.board == board && self.white == game.white && self.black == game.black
    }
}
