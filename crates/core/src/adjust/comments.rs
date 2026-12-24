//! The record of the desk as comment lines in a report, and what is needed to
//! read it back.

use super::{pairs_of, Action, Desk, Severity};
use crate::Tournament;

impl Tournament {
    /// The departures from the engine as comment lines a person can read
    /// (S04 §7), and what is needed to read them back.
    pub(crate) fn write_desk(&self, out: &mut String) {
        use std::fmt::Write;
        if self.desk.casual {
            out.push_str("### pairing not under FIDE rules\n");
        }
        for change in self.desk.log.iter().filter(|c| c.severity != Severity::Safe || !c.reason.is_empty()) {
            let _ = write!(out, "### deviation R{}", change.round);
            if change.board > 0 && change.action != Action::SwapRounds {
                let _ = write!(out, " B{}", change.board);
            }
            let word = serde_json::to_value(change.action).ok().and_then(|v| v.as_str().map(str::to_lowercase)).unwrap_or_default();
            let _ = write!(out, " {word}");
            let numbers: Vec<String> = change.players.iter().map(u32::to_string).collect();
            if change.action == Action::SwapRounds {
                let _ = write!(out, " R{}<->R{}", change.board, change.round);
            } else if !numbers.is_empty() {
                let _ = write!(out, " {}", numbers.join("<->"));
            }
            if !change.reason.is_empty() {
                let reason = change.reason.replace(['\r', '\n'], " ");
                let _ = write!(out, " reason={reason}");
            }
            out.push('\n');
        }
        let mut kept = self.desk.clone();
        kept.engine.retain(|&round, engine| {
            self.rounds.get(round as usize - 1).is_some_and(|r| {
                let actual = pairs_of(r);
                actual.len() != engine.len() || actual.iter().any(|p| !engine.contains(p))
            })
        });
        if kept != Desk::default() {
            if let Ok(text) = serde_json::to_string(&kept) {
                let _ = writeln!(out, "### OP desk {text}");
            }
        }
    }
}
