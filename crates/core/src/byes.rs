//! Rounds a player does not play: allocated, requested and arbiter byes,
//! absences, withdrawal and late entry. In a round already paired the entry is
//! the one saved with the round; before that it is what has been set for it.

use std::collections::BTreeMap;

use op_pairing::{ByeKind, Outcome, Round as Played};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Board, Bye, ByeType, Error, GameResult, Player, Scoring, System, Tournament};

/// Who made an entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Pairing,
    #[default]
    Arbiter,
    Withdrawal,
    LateEntry,
}

/// What the pairing-allocated bye is worth.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Score {
    #[default]
    Win,
    Draw,
    Loss,
}

/// Why someone may be absent, and what the round is then worth: a full, half
/// or zero point bye. The round counts as unplayed for the tie-breaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    pub name: String,
    pub kind: ByeType,
}

/// The event's own rules on byes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ByeRules {
    pub pab_points: Score,
    pub half_allowed: bool,
    /// Half-point byes one player may have.
    pub half_max: u32,
    /// The last rounds in which none may be had.
    pub half_closed: u32,
    pub full_allowed: bool,
    /// Rounds a late entry missed count half, up to this many; otherwise zero.
    pub late_half: bool,
    pub late_half_max: u32,
    /// The club's own reasons for an absence, offered when one is entered; an
    /// empty list leaves the choice as Swiss-Manager has it (S02 R63).
    pub reasons: Vec<Reason>,
}

impl Default for ByeRules {
    fn default() -> Self {
        ByeRules {
            pab_points: Score::Win,
            half_allowed: true,
            half_max: 2,
            half_closed: 2,
            full_allowed: false,
            late_half: false,
            late_half_max: 1,
            reasons: Vec::new(),
        }
    }
}

/// A rule the arbiter set aside, kept with the tournament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exception {
    pub player: u32,
    pub round: u32,
    pub rule: Error,
}

/// How a round already paired is put right when someone drops out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repair {
    /// Only the board left empty goes: the opponent takes the allocated bye.
    Board,
    /// Only that board changes: the opponent plays whoever had the bye.
    Lone,
    /// The round is paired again; it must have no result yet.
    Round,
}

/// One player's entry in one round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub kind: ByeType,
    pub source: Source,
    pub note: String,
}

/// Files made before the round was recorded say `withdrawn: true`, which meant
/// every round still to be paired.
pub(crate) fn withdrawal<'de, D: Deserializer<'de>>(from: D) -> Result<Option<u32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Flag(bool),
        Round(Option<u32>),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Flag(left) => left.then_some(1),
        Saved::Round(round) => round,
    })
}

impl Player {
    /// Whether the player has left by this round.
    pub fn out_in(&self, round: u32) -> bool {
        self.withdrawn_from_round.is_some_and(|from| round >= from)
    }
}

impl Tournament {
    pub(crate) fn paired(&self) -> u32 {
        self.rounds.len() as u32
    }

    fn player(&self, number: u32) -> Result<&Player, Error> {
        (number as usize).checked_sub(1).and_then(|i| self.players.get(i)).ok_or(Error::NoSuchEntry)
    }

    /// The entry a player has in a round, if they are not to play in it.
    pub fn entry(&self, number: u32, round: u32) -> Option<Entry> {
        let player = self.player(number).ok()?;
        if let Some(paired) = (round as usize).checked_sub(1).and_then(|i| self.rounds.get(i)) {
            let bye = paired.byes.iter().find(|b| b.player == number)?;
            return Some(Entry { kind: bye.kind, source: bye.source, note: bye.note.clone() });
        }
        let note = player.request_notes.get(&round).cloned().unwrap_or_default();
        if let Some(&kind) = player.requested.get(&round) {
            return Some(Entry { kind, source: Source::Arbiter, note });
        }
        // What was set after leaving stands; everything else is missed.
        player.out_in(round).then_some(Entry { kind: ByeType::Zero, source: Source::Withdrawal, note })
    }

    pub(crate) fn bye_kind(&self, kind: ByeType) -> ByeKind {
        match (kind, self.bye_rules.pab_points) {
            (ByeType::Pairing, Score::Win) => ByeKind::Pairing,
            (ByeType::Pairing, Score::Draw) => ByeKind::PairingDraw,
            (ByeType::Pairing, Score::Loss) => ByeKind::PairingLoss,
            (ByeType::Full, _) => ByeKind::Full,
            (ByeType::Half, _) => ByeKind::Half,
            (ByeType::Zero, _) => ByeKind::Zero,
        }
    }

    /// The bye a player takes in the round about to be paired, if any.
    pub(crate) fn absence(&self, number: u32) -> Option<Bye> {
        let entry = self.entry(number, self.paired() + 1)?;
        Some(Bye { player: number, kind: entry.kind, source: entry.source, note: entry.note })
    }

    /// What the allocated bye is worth cannot change once one has been given.
    pub fn set_bye_rules(&mut self, rules: ByeRules) -> Result<(), Error> {
        if rules.reasons.iter().any(|r| r.kind == ByeType::Pairing || r.name.trim().is_empty()) {
            return Err(Error::BadReason);
        }
        // Under FIDE scoring an absence is worth nothing or a half point.
        if self.scoring == Scoring::default() && rules.reasons.iter().any(|r| r.kind == ByeType::Full) {
            return Err(Error::FideReason);
        }
        let given = self.rounds.iter().flat_map(|r| &r.byes).any(|b| b.kind == ByeType::Pairing);
        if given && rules.pab_points != self.bye_rules.pab_points {
            return Err(Error::ByeScoreLocked);
        }
        self.bye_rules = rules;
        Ok(())
    }

    /// Sets what a player does in several rounds at once: `None` is playing.
    /// A round already paired can only move between the requested kinds.
    /// `overrule` accepts the two half-point limits, and records that it did.
    pub fn set_absences(
        &mut self,
        number: u32,
        changes: &[(u32, Option<ByeType>)],
        note: &str,
        overrule: bool,
    ) -> Result<(), Error> {
        self.player(number)?;
        let paired = self.paired();
        let changes: Vec<(u32, Option<ByeType>)> = changes
            .iter()
            .filter(|&&(round, kind)| self.entry(number, round).map(|e| e.kind) != kind)
            .copied()
            .collect();
        for &(round, kind) in &changes {
            if round == 0 || round > self.rounds_planned {
                return Err(Error::NoSuchEntry);
            }
            if round <= paired {
                let open = self.entry(number, round).is_some_and(|e| e.kind != ByeType::Pairing);
                if !open || matches!(kind, None | Some(ByeType::Pairing)) {
                    return Err(Error::RoundPaired);
                }
            }
        }
        let rules = self.bye_rules.clone();
        let halves: Vec<u32> = changes.iter().filter(|c| c.1 == Some(ByeType::Half)).map(|c| c.0).collect();
        let mut exceptions = Vec::new();
        if let Some(&first) = halves.first() {
            if !rules.half_allowed {
                return Err(Error::HalfNotAllowed);
            }
            let kept = (1..=self.rounds_planned)
                .filter(|r| changes.iter().all(|c| c.0 != *r))
                .filter(|&r| self.entry(number, r).is_some_and(|e| e.kind == ByeType::Half))
                .count();
            if kept + halves.len() > rules.half_max as usize {
                exceptions.push((first, Error::HalfLimit));
            }
            let closed = halves.iter().find(|&&r| r + rules.half_closed > self.rounds_planned);
            if let Some(&round) = closed {
                exceptions.push((round, Error::HalfClosed));
            }
        }
        // A reason of the club's own that is worth a point allows it by itself.
        let by_reason = rules.reasons.iter().any(|r| r.kind == ByeType::Full && r.name == note);
        if !rules.full_allowed && !by_reason && changes.iter().any(|c| c.1 == Some(ByeType::Full)) {
            return Err(exceptions.first().filter(|_| !overrule).map_or(Error::FullNotAllowed, |e| e.1));
        }
        if let Some(&(_, rule)) = exceptions.first().filter(|_| !overrule) {
            return Err(rule);
        }
        self.exceptions.extend(exceptions.into_iter().map(|(round, rule)| Exception { player: number, round, rule }));
        // Someone who had left and is to play a round again is back from it;
        // the rounds before it stay missed.
        let back = changes.iter().filter(|c| c.1.is_none()).map(|c| c.0).min();
        let player = &mut self.players[number as usize - 1];
        if let Some(back) = back.filter(|&round| player.out_in(round)) {
            let from = player.withdrawn_from_round.take().unwrap_or(back);
            for round in from.max(paired + 1)..back {
                player.requested.entry(round).or_insert(ByeType::Zero);
            }
        }
        for (round, kind) in changes {
            if round <= paired {
                let byes = &mut self.rounds[round as usize - 1].byes;
                if let (Some(bye), Some(kind)) = (byes.iter_mut().find(|b| b.player == number), kind) {
                    (bye.kind, bye.source, bye.note) = (kind, Source::Arbiter, note.to_owned());
                }
                continue;
            }
            let player = &mut self.players[number as usize - 1];
            match kind {
                Some(kind) => {
                    player.requested.insert(round, kind);
                    set_note(&mut player.request_notes, round, note);
                }
                None => {
                    player.requested.remove(&round);
                    player.request_notes.remove(&round);
                }
            }
        }
        Ok(())
    }

    /// Someone with a game in the round just paired is not going to play it.
    /// `kind` is what the round counts as; `withdraw` also takes every later
    /// one. Nothing changes if any part is refused.
    pub fn leave_paired_round(
        &mut self,
        number: u32,
        kind: ByeType,
        withdraw: bool,
        repair: Repair,
        overrule: bool,
    ) -> Result<(), Error> {
        self.player(number)?;
        let round = self.paired();
        let seat = |b: &Board| b.white == number || b.black == number;
        let at = self.rounds.last().and_then(|r| r.boards.iter().position(seat));
        let (Some(at), System::Swiss) = (at, self.system) else { return Err(Error::RoundPaired) };
        if kind == ByeType::Pairing || (withdraw && kind != ByeType::Zero) {
            return Err(Error::RoundPaired);
        }
        let games = &self.rounds[round as usize - 1].boards;
        let played = match repair {
            Repair::Board | Repair::Lone => games[at].result.is_some(),
            Repair::Round => games.iter().any(|b| b.result.is_some()),
        };
        if played {
            return Err(Error::HasResult);
        }
        let mut next = self.clone();
        let gone = |player: &mut Player| {
            player.withdrawn_from_round = Some(round);
            player.requested.retain(|&r, _| r < round);
            player.request_notes.retain(|&r, _| r < round);
        };
        match repair {
            Repair::Board | Repair::Lone => {
                let table = next.rounds[round as usize - 1].board_number(at);
                let board = next.rounds[round as usize - 1].boards.remove(at);
                let other = if board.white == number { board.black } else { board.white };
                let byes = &mut next.rounds[round as usize - 1].byes;
                let source = if withdraw { Source::Withdrawal } else { Source::Arbiter };
                byes.push(Bye { player: number, kind: ByeType::Zero, source, note: String::new() });
                if repair == Repair::Lone {
                    let lone = self.lone_for(number).ok_or(Error::NoSuchEntry)?;
                    byes.retain(|b| b.player != lone);
                    // The one left over takes the empty chair; colors stay put.
                    let (white, black) = if board.white == number { (lone, other) } else { (other, lone) };
                    let seated = Board { white, black, result: None, manual: true, verified: None };
                    next.rounds[round as usize - 1].boards.insert(at, seated);
                } else {
                    byes.push(Bye { player: other, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() });
                    next.rounds[round as usize - 1].vacated.push(table);
                }
                if withdraw {
                    gone(&mut next.players[number as usize - 1]);
                } else {
                    next.set_absences(number, &[(round, Some(kind))], "", overrule)?;
                }
            }
            Repair::Round => {
                next.delete_last_round();
                if withdraw {
                    gone(&mut next.players[number as usize - 1]);
                } else {
                    next.set_absences(number, &[(round, Some(kind))], "", overrule)?;
                }
                next.pair_next_round()?;
            }
        }
        *self = next;
        Ok(())
    }

    /// Who has the allocated bye of the last round and has not yet met the
    /// opponent `number` has there.
    pub fn lone_for(&self, number: u32) -> Option<u32> {
        let round = self.rounds.last()?;
        let board = round.boards.iter().find(|b| b.white == number || b.black == number)?;
        let other = if board.white == number { board.black } else { board.white };
        let met = |a: u32| {
            self.rounds.iter().flat_map(|r| &r.boards).any(|g| (g.white, g.black) == (a, other) || (g.white, g.black) == (other, a))
        };
        round.byes.iter().find(|b| b.kind == ByeType::Pairing && !met(b.player)).map(|b| b.player)
    }

    /// Out of the event from a round still to be paired. What had been asked for
    /// from then on is dropped. In a round robin the games not yet recorded are
    /// forfeited, and `counts` says whether the games of the player still count.
    pub fn withdraw(&mut self, number: u32, from: u32, counts: bool) -> Result<(), Error> {
        self.player(number)?;
        if from <= self.paired() || from > self.rounds_planned {
            return Err(Error::RoundPaired);
        }
        let player = &mut self.players[number as usize - 1];
        player.withdrawn_from_round = Some(from);
        player.requested.retain(|&round, _| round < from);
        player.request_notes.retain(|&round, _| round < from);
        if self.system == System::RoundRobin {
            player.rr_withdrawal_counts = counts;
            for board in self.rounds.iter_mut().flat_map(|r| &mut r.boards).filter(|b| b.result.is_none()) {
                if board.white == number {
                    board.result = Some(GameResult::BlackForfeitWin);
                } else if board.black == number {
                    board.result = Some(GameResult::WhiteForfeitWin);
                }
            }
        }
        Ok(())
    }

    /// Round robin: a player who left, and whose games are kept for rating but
    /// count for nobody.
    pub fn struck_out(&self, number: u32) -> bool {
        self.system == System::RoundRobin
            && self.player(number).is_ok_and(|p| p.withdrawn_from_round.is_some() && !p.rr_withdrawal_counts)
    }

    /// Back for every round still to be paired.
    pub fn reinstate(&mut self, number: u32) -> Result<(), Error> {
        self.player(number)?;
        self.players[number as usize - 1].withdrawn_from_round = None;
        Ok(())
    }

    /// The zero- or half-point byes of someone who enters after play has begun.
    pub(crate) fn enter_late(&mut self, number: u32) {
        let rules = self.bye_rules.clone();
        for (index, round) in self.rounds.iter_mut().enumerate() {
            let half = rules.late_half && (index as u32) < rules.late_half_max;
            let kind = if half { ByeType::Half } else { ByeType::Zero };
            round.byes.push(Bye { player: number, kind, source: Source::LateEntry, note: String::new() });
        }
        self.players[number as usize - 1].entered_at_round = self.rounds.len() as u32 + 1;
    }

    /// The category of an unplayed round for the tie-breaks (C.07 article
    /// 16.2), 1 to 5; `None` for a round that was played or is not yet paired.
    pub fn unplayed_category(&self, number: u32, round: u32) -> Option<u8> {
        if self.system == System::RoundRobin {
            return None;
        }
        let history = self.scored_histories();
        category(history.get((number as usize).checked_sub(1)?)?, (round as usize).checked_sub(1)?)
    }
}

fn set_note(notes: &mut BTreeMap<u32, String>, round: u32, note: &str) {
    if note.is_empty() {
        notes.remove(&round);
    } else {
        notes.insert(round, note.chars().take(200).collect());
    }
}

/// A requested bye or a forfeit loss (art. 16.1.2).
pub(crate) fn voluntary(round: &Played) -> bool {
    matches!(
        round,
        Played::Bye(ByeKind::Half | ByeKind::Zero) | Played::Game { forfeit: true, outcome: Outcome::Loss, .. }
    )
}

pub(crate) fn category(history: &[Played], round: usize) -> Option<u8> {
    Some(match *history.get(round)? {
        Played::Bye(ByeKind::Pairing | ByeKind::PairingDraw | ByeKind::PairingLoss | ByeKind::Full) => 1,
        Played::Bye(ByeKind::Half | ByeKind::Zero) => {
            if history[round + 1..].iter().all(voluntary) { 5 } else { 3 }
        }
        Played::Game { forfeit: true, outcome: Outcome::Loss, .. } => 4,
        Played::Game { forfeit: true, .. } => 2,
        Played::Game { .. } => return None,
    })
}
