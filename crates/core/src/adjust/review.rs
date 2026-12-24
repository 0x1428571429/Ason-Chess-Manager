//! Judging a change before it is made, making it on the record, and the changes
//! to whole rounds.

use std::collections::{BTreeMap, BTreeSet};

use super::{pairs_of, Action, Change, Consent, Difference, Mark, Op, Severity, Verdict};
use crate::{Board, ByeType, Error, System, Tournament};

impl Tournament {
    /// The boards and byes of a round, or what is preset for the next.
    fn seating(&self, round: u32) -> Vec<(u32, u32)> {
        match self.rounds.get((round as usize).wrapping_sub(1)) {
            Some(this) => pairs_of(this),
            None => {
                let p = self.desk.presets.get(&round).cloned().unwrap_or_default();
                p.boards.into_iter().chain(p.byes.into_iter().map(|n| (n, 0))).collect()
            }
        }
    }

    /// How serious a change from `self` to `next` is: what it breaks, and
    /// whether it leaves the engine's pairing.
    fn judge(&self, next: &Tournament, round: u32) -> Verdict {
        let before: BTreeSet<(u32, u32)> = self.seating(round).into_iter().collect();
        let after = next.seating(round);
        let new: Vec<(u32, u32)> = after.iter().copied().filter(|p| !before.contains(p)).collect();
        let marker = next.marker(round);
        let mut marks = Vec::new();
        for &(white, black) in &new {
            if black == 0 {
                if next.had_bye(round, white) {
                    marks.push(Mark::ByeTwice { player: white });
                }
                continue;
            }
            let board = Board { white, black, result: None, manual: true, verified: None };
            marks.extend(marker.marks(&board).into_iter().filter(Mark::illegal));
        }
        if new.iter().any(|p| p.1 == 0) && after.iter().filter(|p| p.1 == 0).count() > 1 {
            marks.push(Mark::TwoByes);
        }
        let leaves = !next.desk.casual
            && self.system == System::Swiss
            && marker.engine.as_ref().is_some_and(|engine| new.iter().any(|p| !engine.contains(p)));
        let severity = if !marks.is_empty() {
            Severity::Illegal
        } else if leaves {
            Severity::Deviation
        } else {
            Severity::Safe
        };
        let changes_games = before != after.iter().copied().collect();
        Verdict { severity, marks, published: changes_games && self.round_state(round) >= crate::RoundState::Published }
    }

    /// What `op` would mean, without doing it.
    pub fn check_adjust(&self, round: u32, op: &Op) -> Result<Verdict, Error> {
        let mut next = self.clone();
        next.apply(round, op)?;
        Ok(self.judge(&next, round))
    }

    /// Does `op`, if the arbiter has agreed to what it takes, and records it.
    pub fn adjust(&mut self, round: u32, op: &Op, consent: &Consent) -> Result<(), Error> {
        let mut next = self.clone();
        let (action, players, board) = next.apply(round, op)?;
        let verdict = self.judge(&next, round);
        let reason = consent.reason.trim();
        if verdict.severity == Severity::Illegal {
            if !consent.force {
                return Err(Error::Illegal);
            }
            if reason.chars().count() < 5 {
                return Err(Error::NeedReason);
            }
        }
        if verdict.published && reason.is_empty() {
            return Err(Error::NeedReason);
        }
        // A review holds for the games it saw.
        if games_of(self, round) != games_of(&next, round) {
            next.desk.reviewed.remove(&round);
        }
        next.desk.log.push(Change {
            round,
            at: consent.at.clone(),
            action,
            board,
            players,
            before: self.seating(round),
            after: next.seating(round),
            reason: reason.to_owned(),
            severity: verdict.severity,
        });
        *self = next;
        Ok(())
    }

    /// Pairs the last round once more (or presets and all). Results are only
    /// given up on request, and never under a later round.
    pub fn repair_round(&mut self, round: u32, keep_presets: bool, discard_results: bool, at: &str) -> Result<(), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        if round < self.rounds.len() as u32 {
            return Err(Error::LaterRounds);
        }
        if round == 0 || round > self.rounds.len() as u32 {
            return Err(Error::NoSuchEntry);
        }
        if !discard_results && self.rounds[round as usize - 1].boards.iter().any(|b| b.result.is_some()) {
            return Err(Error::HasResult);
        }
        let mut next = self.clone();
        let before = next.seating(round);
        next.delete_last_round();
        if !keep_presets {
            next.desk.presets.remove(&round);
        }
        next.pair_next_round()?;
        let after = next.seating(round);
        next.desk.log.push(Change { round, at: at.to_owned(), action: Action::RepairRound, before, after, ..Change::default() });
        *self = next;
        Ok(())
    }

    /// Two rounds trade everything: pairings, results and absences (R60). A
    /// Swiss round can only move while neither has a result and none follows.
    pub fn swap_rounds(&mut self, a: u32, b: u32, at: &str) -> Result<(), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        let (a, b) = (a.min(b), a.max(b));
        let paired = self.rounds.len() as u32;
        if a == 0 || a == b || b > paired {
            return Err(Error::NoSuchEntry);
        }
        if self.system == System::Swiss {
            if [a, b].iter().any(|&r| self.rounds[r as usize - 1].boards.iter().any(|g| g.result.is_some())) {
                return Err(Error::HasResult);
            }
            if b < paired {
                return Err(Error::LaterRounds);
            }
        }
        self.rounds.swap(a as usize - 1, b as usize - 1);
        fn trade<V>(map: &mut BTreeMap<u32, V>, a: u32, b: u32) {
            let (x, y) = (map.remove(&a), map.remove(&b));
            x.map(|v| map.insert(b, v));
            y.map(|v| map.insert(a, v));
        }
        trade(&mut self.desk.presets, a, b);
        trade(&mut self.desk.engine, a, b);
        trade(&mut self.desk.traces, a, b);
        let severity = if self.system == System::Swiss && !self.desk.casual { Severity::Deviation } else { Severity::Safe };
        self.desk.log.push(Change { round: b, at: at.to_owned(), action: Action::SwapRounds, players: Vec::new(), board: a, severity, ..Change::default() });
        Ok(())
    }

    /// Runs the engine over a paired round again, writing nothing.
    pub fn verify_round(&self, round: u32) -> Result<Vec<Difference>, Error> {
        if round == 0 || round > self.rounds.len() as u32 || self.system != System::Swiss {
            return Err(Error::NoSuchEntry);
        }
        let this = &self.rounds[round as usize - 1];
        let mut before = self.clone();
        before.rounds.truncate(round as usize - 1);
        // What was said about the round itself is in its byes by now.
        for bye in this.byes.iter().filter(|b| b.kind != ByeType::Pairing) {
            before.players[bye.player as usize - 1].requested.insert(round, bye.kind);
        }
        for (number, player) in (1..).zip(&mut before.players) {
            if player.entered_at_round > round && this.boards.iter().all(|b| b.white != number && b.black != number) {
                player.requested.insert(round, ByeType::Zero);
            }
        }
        let engine = pairs_of(&before.swiss_round_without(&[])?.0);
        let actual = pairs_of(this);
        let mut extra: Vec<(u32, u32)> = actual.iter().copied().filter(|p| !engine.contains(p)).collect();
        let mut differences = Vec::new();
        for &(white, black) in engine.iter().filter(|p| !actual.contains(p)) {
            let near = extra.iter().position(|&(w, b)| w == white || b == white).or((!extra.is_empty()).then_some(0));
            let (w, b) = near.map_or((0, 0), |i| extra.remove(i));
            differences.push(Difference { white: w, black: b, engine_white: white, engine_black: black });
        }
        differences.extend(extra.into_iter().map(|(white, black)| Difference { white, black, engine_white: 0, engine_black: 0 }));
        Ok(differences)
    }
}

/// Who plays whom with which colour in one round.
fn games_of(t: &Tournament, round: u32) -> Vec<(u32, u32)> {
    t.rounds.get(round as usize - 1).map_or_else(Vec::new, |r| r.boards.iter().map(|b| (b.white, b.black)).collect())
}
