//! Live boards: the PGN file an electronic board's software keeps writing. A
//! finished game is only ever sent to the review queue (S28).

use serde::Serialize;

use crate::phone::{Incoming, Source, Submitted};
use crate::pgn::parse::{read, split, Game};
use crate::{GameResult, Tournament};

/// The largest file read; an event's games take a small part of it.
pub const LARGEST: usize = 2 << 20;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveBoard {
    /// The same for a board of a round, however often the file comes and goes.
    pub id: String,
    pub board: u32,
    pub white: String,
    pub black: String,
    pub last_move: Option<String>,
    pub white_clock: Option<String>,
    pub black_clock: Option<String>,
    pub result: Option<GameResult>,
    /// The file has this game.
    pub found: bool,
}

fn clock(comment: &str) -> Option<String> {
    let time = comment.split_once("[%clk")?.1.split_once(']')?.0.trim();
    (time.len() <= 12 && !time.is_empty() && time.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.')).then(|| time.to_owned())
}

impl Tournament {
    /// The chosen tables of the public round, as the file has them.
    pub fn live_boards(&self, pgn: &str, chosen: &[u32]) -> Vec<LiveBoard> {
        let Some(number) = self.phone_round() else { return Vec::new() };
        let round = &self.rounds[number as usize - 1];
        let games: Vec<Game> = if pgn.len() <= LARGEST { split(pgn).into_iter().map(read).collect() } else { Vec::new() };
        (0..)
            .zip(&round.boards)
            .filter(|(i, _)| chosen.contains(&round.board_number(*i)))
            .map(|(i, b)| {
                let board = round.board_number(i);
                let name = |n: u32| &self.players[n as usize - 1].name;
                let latin = |n: u32| &self.players[n as usize - 1].latin_name;
                let is = |tag: &str, n: u32| tag == name(n) || (!latin(n).is_empty() && tag == latin(n));
                // Both names where the file has them, else its table number.
                let game = games.iter().rev().find(|g| is(g.tag("White"), b.white) && is(g.tag("Black"), b.black)).or_else(|| {
                    games.iter().rev().find(|g| g.tag("Board").parse() == Ok(board) && g.tag("Round").split('.').next().and_then(|r| r.parse().ok()).is_none_or(|r: u32| r == number))
                });
                let last = game.and_then(|g| g.line.last().map(|ply| (g.line.len() - 1, ply)));
                let clock_of = |white: bool| game.and_then(|g| g.line.iter().enumerate().rev().filter(|(n, _)| (n % 2 == 0) == white).find_map(|(_, ply)| clock(&ply.comment)));
                LiveBoard {
                    id: format!("{}-{number}-{board}", self.id),
                    board,
                    white: name(b.white).clone(),
                    black: name(b.black).clone(),
                    last_move: last.map(|(n, ply)| format!("{}{} {}", n / 2 + 1, if n % 2 == 0 { "." } else { "…" }, ply.san.chars().take(12).collect::<String>())),
                    white_clock: clock_of(true),
                    black_clock: clock_of(false),
                    result: game.and_then(|g| match g.tag("Result") {
                        "1-0" => Some(GameResult::WhiteWins),
                        "0-1" => Some(GameResult::BlackWins),
                        "1/2-1/2" => Some(GameResult::Draw),
                        _ => None,
                    }),
                    found: game.is_some(),
                }
            })
            .collect()
    }

    /// Queues the finished games among them; says how many are new there.
    pub fn live_report(&mut self, boards: &[LiveBoard], now: u64) -> usize {
        let Some(number) = self.phone_round() else { return 0 };
        let mut queued = 0;
        for live in boards {
            let Some(result) = live.result else { continue };
            let round = &self.rounds[number as usize - 1];
            let Some((index, game)) = (0..).zip(&round.boards).find(|(i, _)| round.board_number(*i as usize) == live.board) else { continue };
            let incoming = Incoming { source: Source::Board, round: number, board: index, white: game.white, black: game.black, result, side: None, code: String::new(), at: None, key: format!("eboard-{result:?}") };
            if matches!(self.phone_submit(incoming, now), Ok(Submitted::Queued | Submitted::Conflict)) {
                queued += 1;
            }
        }
        queued
    }
}
