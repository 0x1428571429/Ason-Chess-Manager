//! Where the games differ from what the engine answered because someone
//! changed them by hand (S31, T-R2-08 and T-R2-09). Kept to be shown and to go
//! out as an attachment to the FIDE report.

use serde::Serialize;

use super::Action;
use crate::Tournament;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deviation {
    pub round: u32,
    /// The table it is at now, 0 when the game is gone.
    pub board: u32,
    /// Starting numbers, white first; 0 for nobody.
    pub engine: (u32, u32),
    pub actual: (u32, u32),
    pub operator: String,
    pub reason: String,
}

impl Tournament {
    pub fn deviations(&self) -> Vec<Deviation> {
        let by_hand = |a: Action| matches!(a, Action::Swap | Action::Flip | Action::Unpair | Action::Pair | Action::Bye | Action::SwapRounds);
        let mut rounds: Vec<u32> = self.desk.log.iter().filter(|c| by_hand(c.action)).map(|c| c.round).collect();
        rounds.sort_unstable();
        rounds.dedup();
        let operator = if self.info.arbiter.trim().is_empty() { "local" } else { self.info.arbiter.trim() };
        let mut found = Vec::new();
        for round in rounds {
            let Ok(differences) = self.verify_round(round) else { continue };
            for d in differences {
                let players = [d.white, d.black, d.engine_white, d.engine_black];
                let reason = self
                    .desk
                    .log
                    .iter()
                    .rev()
                    .filter(|c| c.round == round && !c.reason.is_empty())
                    .find(|c| c.players.iter().any(|p| players.contains(p)) || c.after.iter().any(|&(w, b)| players.contains(&w) || players.contains(&b)))
                    .map_or_else(String::new, |c| c.reason.clone());
                let board = self.rounds[round as usize - 1].boards.iter().position(|g| (g.white, g.black) == (d.white, d.black)).map_or(0, |i| i as u32 + 1);
                found.push(Deviation { round, board, engine: (d.engine_white, d.engine_black), actual: (d.white, d.black), operator: operator.to_owned(), reason });
            }
        }
        found
    }

    /// The attachment that goes with the report: one line each.
    pub fn deviations_text(&self) -> String {
        let name = |n: u32| n.checked_sub(1).and_then(|i| self.players.get(i as usize)).map_or("-", |p| p.name.as_str());
        let mut out = String::from("round\tboard\tengine white\tengine black\tfinal white\tfinal black\toperator\treason\n");
        for d in self.deviations() {
            let reason = d.reason.replace(['\t', '\n', '\r'], " ");
            out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{reason}\n", d.round, d.board, name(d.engine.0), name(d.engine.1), name(d.actual.0), name(d.actual.1), d.operator));
        }
        out
    }
}
