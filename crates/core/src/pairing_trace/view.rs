//! What the explanation window is told about one game.

use op_pairing::{ByeKind, Round as Played};
use serde::Serialize;

use super::{PairingTrace, TraceBoard, TraceBye};
use crate::{Error, System, Tournament};

/// One of the two players of the game explained.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub tpn: u32,
    /// In points.
    pub score: f64,
    /// How many share that score in this round.
    pub group: u32,
    pub white: u32,
    pub black: u32,
    pub preference: String,
    pub strength: u8,
    /// The rounds missed by one who was absent from every round so far, and so
    /// has no colour behind them.
    pub absent: Vec<u32>,
}

/// A game that is not what the engine said.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Manual {
    /// The engine's game for the white player, (white, black).
    pub engine: [u32; 2],
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Explanation {
    pub round: u32,
    pub board: u32,
    pub white: u32,
    pub black: u32,
    /// Nothing was recorded: the round was not paired here.
    pub recorded: bool,
    pub round_robin: bool,
    /// Another system than FIDE Dutch: only groups and colours are told.
    pub dutch: bool,
    pub sides: Vec<Side>,
    pub color_reason: String,
    pub float_info: u32,
    pub standard: bool,
    pub manual: Option<Manual>,
    pub bye: Option<TraceBye>,
    pub relaxed: Vec<String>,
}

impl Tournament {
    /// The game on `board` (from 0) of `round`. With `recompute`, a round that
    /// has no record is told as the engine would see it now; nothing is kept.
    pub fn explain_pairing(&self, round: u32, board: usize, recompute: bool) -> Result<Explanation, Error> {
        let paired = self.rounds.get((round as usize).wrapping_sub(1)).ok_or(Error::NoSuchEntry)?;
        let game = paired.boards.get(board).ok_or(Error::NoSuchEntry)?;
        let dutch = self.system == System::Swiss && (self.pairing_rules.is_empty() || self.pairing_rules == crate::PAIRING_RULES);
        let mut told = Explanation {
            round,
            board: paired.board_number(board),
            white: game.white,
            black: game.black,
            recorded: false,
            round_robin: self.system == System::RoundRobin,
            dutch,
            sides: Vec::new(),
            color_reason: String::new(),
            float_info: 0,
            standard: false,
            manual: None,
            bye: None,
            relaxed: Vec::new(),
        };
        let computed: PairingTrace;
        let trace = match self.desk.traces.get(&round) {
            Some(trace) => trace,
            None if recompute => {
                computed = self.trace_of(round, &self.current_pairs(round));
                &computed
            }
            None => return Ok(told),
        };
        let exact: Option<&TraceBoard> = trace.boards.iter().find(|b| b.white.tpn == game.white && b.black.tpn == game.black);
        let turned = trace.boards.iter().find(|b| b.white.tpn == game.black && b.black.tpn == game.white);
        told.recorded = true;
        told.bye = trace.bye.clone();
        told.relaxed = trace.criteria_relaxed.clone();
        if exact.is_none() {
            let engine = turned
                .or_else(|| trace.boards.iter().find(|b| b.white.tpn == game.white || b.black.tpn == game.white))
                .map_or([game.white, 0], |b| [b.white.tpn, b.black.tpn]);
            let reason = self.desk.log.iter().rev().filter(|c| c.round == round && c.players.contains(&game.white)).find_map(|c| (!c.reason.is_empty()).then(|| c.reason.clone())).unwrap_or_default();
            told.manual = Some(Manual { engine, reason });
        }
        let seen = self.seen_before(round);
        let histories = self.histories();
        let side = |n: u32| {
            let before: &[Played] = histories.get(n as usize - 1).map_or(&[], |h| &h[..(round as usize - 1).min(h.len())]);
            let never = before.iter().all(|r| matches!(r, Played::Bye(ByeKind::Zero)));
            let absent = if never { (1..=before.len() as u32).collect() } else { Vec::new() };
            let s = &seen[n as usize - 1];
            let group = trace.score_groups.iter().find(|g| g.players.contains(&n)).map_or(0, |g| g.players.len() as u32);
            // What was recorded is what counts; the history may have changed.
            let kept = trace.boards.iter().flat_map(|b| [&b.white, &b.black]).find(|p| p.tpn == n).unwrap_or(s);
            Side { tpn: n, score: f64::from(kept.score) / 2.0, group, white: kept.white, black: kept.black, preference: kept.preference.clone(), strength: kept.strength, absent }
        };
        told.sides = vec![side(game.white), side(game.black)];
        if let Some(board) = exact {
            told.color_reason = board.color_reason.clone();
            told.float_info = board.float_info;
            told.standard = board.standard;
        }
        Ok(told)
    }

    /// What players may be shown (S27): for each board still as the engine had
    /// it, both scores and the colours due. `None` if nothing was recorded.
    pub(crate) fn public_why(&self, round: u32) -> Option<serde_json::Value> {
        let trace = self.desk.traces.get(&round)?;
        let paired = self.rounds.get((round as usize).wrapping_sub(1))?;
        let side = |s: &crate::pairing_trace::Seen| serde_json::json!({ "score": f64::from(s.score) / 2.0, "due": s.preference });
        let boards = paired.boards.iter().map(|game| {
            trace.boards.iter().find(|b| b.white.tpn == game.white && b.black.tpn == game.black).map(|b| serde_json::json!({ "white": side(&b.white), "black": side(&b.black) }))
        });
        Some(boards.collect::<Vec<_>>().into())
    }
}
