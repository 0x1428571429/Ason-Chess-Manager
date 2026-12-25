//! One round paired again from what stood before it.

use serde::Serialize;

use crate::adjust::{Action, Severity};
use crate::pairing_trace::why_differs;
use crate::{ByeType, Error, Tournament, WhyNot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Same,
    Differs,
    /// Changed by hand: a difference is to be expected.
    Manual,
    /// The engine finds no pairing here, so there is nothing to compare with.
    Unpairable,
    /// Only the top tables are paired so far.
    Partial,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundCheck {
    pub round: u32,
    pub status: Status,
    /// Tables whose game the engine would not have made; 0 stands for the bye.
    pub tables: Vec<u32>,
    /// Changes by hand on record.
    pub changes: u32,
    pub reason: Option<WhyNot>,
}

impl Tournament {
    /// The event as it stood when `round` (paired already) was about to be.
    pub(crate) fn before_round(&self, round: u32) -> Tournament {
        let paired = self.rounds.get(round as usize - 1);
        let mut before = self.clone();
        before.rounds.truncate(round as usize - 1);
        // Who entered later, at the end of the list, was not there.
        while before.players.last().is_some_and(|p| p.entered_at_round > round) {
            before.players.pop();
        }
        // Nor were the byes they were given for the rounds they missed.
        let there = before.players.len() as u32;
        before.rounds.iter_mut().for_each(|r| r.byes.retain(|b| b.player <= there));
        let Some(paired) = paired else { return before };
        for (number, player) in (1..).zip(&mut before.players) {
            player.requested.remove(&round);
            player.present = true;
            let seated = paired.boards.iter().any(|b| b.white == number || b.black == number);
            // Who left after being paired was there when the round was made.
            if seated && player.out_in(round) {
                player.withdrawn_from_round = None;
            }
            if let Some(bye) = paired.byes.iter().find(|b| b.player == number && b.kind != ByeType::Pairing) {
                if !player.out_in(round) && player.entered_at_round <= round {
                    player.requested.insert(round, bye.kind);
                }
            }
        }
        before
    }

    /// Changes by hand to who plays whom in `round`, as far as is known.
    fn changed_by_hand(&self, round: u32) -> u32 {
        let by_hand = |c: &&crate::adjust::Change| {
            c.round == round && matches!(c.action, Action::Swap | Action::Flip | Action::Unpair | Action::Pair | Action::Bye | Action::SwapRounds)
        };
        let logged = self.desk.log.iter().filter(by_hand).filter(|c| c.severity != Severity::Safe || matches!(c.action, Action::Swap | Action::Flip)).count() as u32;
        let marked = self.rounds[round as usize - 1].boards.iter().any(|b| b.manual);
        let preset = self.desk.presets.get(&round).is_some_and(|p| !p.boards.is_empty() || !p.byes.is_empty());
        logged.max(u32::from(marked || preset))
    }

    pub(crate) fn check_round(&self, round: u32) -> RoundCheck {
        let changes = self.changed_by_hand(round);
        let mut checked = RoundCheck { round, status: Status::Same, tables: Vec::new(), changes, reason: None };
        let paired = &self.rounds[round as usize - 1];
        if paired.partial {
            checked.status = Status::Partial;
            return checked;
        }
        let before = self.before_round(round);
        let engine = match before.swiss_round_without(&[]) {
            Ok((round, _)) => round,
            Err(Error::NoValidPairing | Error::TooFewPlayers) => {
                checked.status = if changes > 0 { Status::Manual } else { Status::Unpairable };
                return checked;
            }
            Err(_) => {
                checked.status = Status::Unpairable;
                return checked;
            }
        };
        let byes = engine.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
        let theirs: Vec<(u32, u32)> = engine.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect();
        let ours = self.current_pairs(round);
        for (index, board) in paired.boards.iter().enumerate() {
            if !theirs.contains(&(board.white, board.black)) {
                checked.tables.push(paired.board_number(index));
            }
        }
        if self.pairing_byes(round as usize).any(|n| !theirs.contains(&(n, 0))) {
            checked.tables.push(0);
        }
        let same = checked.tables.is_empty() && theirs.len() == ours.len();
        checked.status = match (changes, same) {
            (0, true) => Status::Same,
            (0, false) => Status::Differs,
            _ => Status::Manual,
        };
        if !same {
            checked.reason = Some(why_differs(&before, round, &theirs, &ours));
        }
        checked
    }
}
