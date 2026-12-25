//! After every pairing: each player who is there sits in the round exactly once,
//! and nobody who is away sits in it at all (S19, T-C-32).

use serde::Serialize;

use crate::{ByeType, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SeatTrouble {
    /// Neither a game nor a bye.
    Missing,
    /// More than one game or bye.
    Twice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SeatProblem {
    pub round: u32,
    pub player: u32,
    pub trouble: SeatTrouble,
}

impl Tournament {
    /// In team and knockout events not everyone plays every round.
    pub fn seat_problems(&self) -> Vec<SeatProblem> {
        if self.teams.is_some() || self.knockout.is_some() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (number, round) in (1..).zip(&self.rounds) {
            let mut seats = vec![0u32; self.players.len()];
            let boards = round.boards.iter().flat_map(|b| [b.white, b.black]);
            for player in boards.chain(round.byes.iter().map(|b| b.player)) {
                if let Some(seat) = (player as usize).checked_sub(1).and_then(|i| seats.get_mut(i)) {
                    *seat += 1;
                }
            }
            for (player, (p, seated)) in (1..).zip(self.players.iter().zip(seats)) {
                let there = p.entered_at_round <= number && !p.out_in(number);
                let trouble = match seated {
                    // Only the top tables of a partial round are paired yet.
                    0 if there && !round.partial => SeatTrouble::Missing,
                    0 | 1 => continue,
                    _ => SeatTrouble::Twice,
                };
                found.push(SeatProblem { round: number, player, trouble });
            }
        }
        found
    }

    /// Rounds paired so far have everyone in their place.
    pub fn seats_in_order(&self) -> bool {
        self.seat_problems().is_empty()
    }

    /// Who got the allocated bye in `round` (from 1).
    pub(crate) fn pairing_byes(&self, round: usize) -> impl Iterator<Item = u32> + '_ {
        self.rounds[round - 1].byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| b.player)
    }
}
