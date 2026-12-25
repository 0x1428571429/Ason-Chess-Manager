//! S34 4.3 and P52: seats, forfeits, results still missing, and what kind of
//! event this is.

use std::collections::BTreeSet;

use serde_json::json;

use super::{token, Found, Level, EXPORT, PAIRING, PUBLISH};
use crate::{GameResult, Player, RoundState, Tournament};

/// Lost without playing, two rounds running, is asked about (P41).
const MISSED: usize = 2;

impl Tournament {
    fn name_of(&self, number: u32) -> &str {
        (number as usize).checked_sub(1).and_then(|i| self.players.get(i)).map_or("", |p: &Player| p.name.as_str())
    }

    /// (round, k): games without a result in the first round that has any.
    fn first_unrecorded(&self) -> Option<(u32, usize)> {
        let missing = self.rounds.iter().map(|r| r.boards.iter().filter(|b| b.result.is_none()).count());
        missing.enumerate().find(|m| m.1 > 0).map(|(i, k)| (i as u32 + 1, k))
    }

    fn lost_by_default(&self, round: usize, number: u32) -> bool {
        use GameResult::{BlackForfeitWin, DoubleForfeit, WhiteForfeitWin};
        self.rounds[round].boards.iter().any(|b| {
            (b.white == number && matches!(b.result, Some(BlackForfeitWin | DoubleForfeit))) || (b.black == number && matches!(b.result, Some(WhiteForfeitWin | DoubleForfeit)))
        })
    }

    pub(super) fn game_findings(&self, found: &mut Found) {
        // P38: one player in two places of a round.
        for seat in self.seat_problems().iter().filter(|s| s.trouble == crate::checker::SeatTrouble::Twice) {
            let round = &self.rounds[seat.round as usize - 1];
            let at: Vec<u32> = round.boards.iter().enumerate()
                .flat_map(|(i, b)| [b.white, b.black].into_iter().filter(|&p| p == seat.player).map(move |_| round.board_number(i)))
                .collect();
            let params = json!({ "round": seat.round, "name": self.name_of(seat.player), "a": at.first(), "b": at.get(1) });
            found.add("p38", Level::Must, &[PUBLISH, EXPORT], params, vec![seat.player], vec![format!("p38:{}:{}", seat.round, seat.player)]);
        }
        // P39: two tables of one number. Numbers follow the order of the list
        // here, so only a fault in the numbering itself would show it.
        for (round, r) in (1u32..).zip(&self.rounds) {
            let mut seen = BTreeSet::new();
            for twice in (0..r.boards.len()).map(|i| r.board_number(i)).filter(|&n| !seen.insert(n)) {
                found.add("p39", Level::Must, &[PUBLISH], json!({ "round": round, "board": twice }), vec![], vec![]);
            }
        }
        // P41: two rounds lost without playing, and still to be paired.
        let played = self.rounds.len();
        if played >= MISSED && (self.rounds_planned == 0 || (played as u32) < self.rounds_planned) {
            for (number, p) in (1u32..).zip(&self.players) {
                if p.withdrawn_from_round.is_none() && (played - MISSED..played).all(|r| self.lost_by_default(r, number)) {
                    let params = json!({ "name": p.name, "n": MISSED, "next": played + 1 });
                    found.add("p41", Level::Should, &[PAIRING], params, vec![number], vec![format!("p41:{}", token(p))]);
                }
            }
        }
        // P43: whether the public page shows the last round as still running.
        let last = played as u32;
        if last > 0 && self.round_state(last) >= RoundState::Published {
            let k = self.rounds[played - 1].boards.iter().filter(|b| b.result.is_none()).count();
            found.add("p43", Level::Note, &[PUBLISH], json!({ "round": last, "missing": k }), vec![], vec![]);
        }
        // P46: what a report made now would stop at.
        if let Some((round, k)) = self.first_unrecorded() {
            found.add("p46", Level::Should, &[EXPORT], json!({ "missing": k, "upto": round - 1, "round": round }), vec![], vec![format!("p46:{round}:{k}")]);
        }
        // P52: practice, lessons and tests are not put online.
        let kind = self.office.quality.kind.as_str();
        if !kind.is_empty() {
            found.add("p52", Level::Must, &[PUBLISH], json!({ "kind": kind }), vec![], vec![]);
        }
    }
}

