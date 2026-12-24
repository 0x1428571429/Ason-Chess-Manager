//! Before and during pairing: who may not meet, what is set by hand before the
//! engine runs, and the order of the tables.

use std::collections::{BTreeMap, BTreeSet};

use super::{pairs_of, seat_at, Action, Change, Severity, TagRule};
use crate::{Board, Bye, ByeType, Error, Round, Source, System, Tournament};

impl Tournament {
    /// The groups whose members may not meet in `round`; clubs on request.
    pub(crate) fn forbidden_groups(&self, round: u32, clubs: bool) -> Vec<Vec<u32>> {
        let mut groups = self.kept_apart(round);
        if clubs {
            groups.extend(self.club_groups_in(round));
        }
        groups
    }

    /// Forbidden pairs and tags, without the clubs.
    pub(crate) fn kept_apart(&self, round: u32) -> Vec<Vec<u32>> {
        let pairs = self.desk.forbidden.iter().filter(|_| !self.desk.forbidden_off);
        let mut groups: Vec<Vec<u32>> = pairs.map(|p| p.to_vec()).collect();
        groups.extend(self.tag_groups(round));
        groups
    }

    pub(crate) fn tag_groups(&self, round: u32) -> Vec<Vec<u32>> {
        let mut tags: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for (number, player) in (1..).zip(&self.players) {
            for tag in &player.tags {
                let ruled = self.desk.tag_rules.iter().any(|r| r.tag == *tag && (r.rounds == 0 || round <= r.rounds));
                if self.desk.avoid_tags || ruled {
                    tags.entry(tag).or_default().push(number);
                }
            }
        }
        tags.into_values().filter(|g| g.len() > 1).collect()
    }

    pub(crate) fn club_groups_in(&self, round: u32) -> Vec<Vec<u32>> {
        let mut clubs: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        if self.clubs_apart(round) {
            for (number, player) in (1..).zip(&self.players) {
                let shared = match self.desk.avoid_by() {
                    "federation" => &player.federation,
                    "group" => &player.group,
                    _ => &player.club,
                };
                if !shared.is_empty() {
                    clubs.entry(shared).or_default().push(number);
                }
            }
        }
        clubs.into_values().filter(|g| g.len() > 1).collect()
    }

    pub fn clubs_apart(&self, round: u32) -> bool {
        let last = self.desk.club_rounds();
        self.protect_club && self.system == System::Swiss && (last == 0 || round <= last)
    }

    fn forbidding(&self) -> bool {
        self.system == System::Swiss
            && (self.protect_club || self.desk.avoid_tags || !self.desk.tag_rules.is_empty() || !self.desk.forbidden.is_empty())
    }

    /// Who may not meet and whether FIDE rates the event. Turning forbidding on
    /// answers the warning, so it is asked once (R21).
    pub fn set_pairing_desk(
        &mut self,
        casual: bool,
        forbidden: Vec<[u32; 2]>,
        avoid_tags: bool,
        tag_rules: Vec<TagRule>,
        club_rounds: u32,
    ) -> Result<(), Error> {
        let count = self.players.len() as u32;
        let mut pairs: Vec<[u32; 2]> = Vec::with_capacity(forbidden.len());
        let mut seen = BTreeSet::new();
        for [a, b] in forbidden {
            if a == b || a == 0 || b == 0 || a > count || b > count {
                return Err(Error::NoSuchEntry);
            }
            if seen.insert((a.min(b), a.max(b))) {
                pairs.push([a.min(b), a.max(b)]);
            }
        }
        self.desk.casual = casual;
        self.desk.forbidden = pairs;
        self.desk.avoid_tags = avoid_tags;
        self.desk.tag_rules = tag_rules.into_iter().filter(|r| !r.tag.trim().is_empty()).collect();
        self.desk.club_rounds = Some(club_rounds);
        self.desk.warned |= !casual && self.forbidding();
        Ok(())
    }

    pub fn publish_round(&mut self, round: u32) -> Result<(), Error> {
        if round == 0 || round > self.rounds.len() as u32 {
            return Err(Error::NoSuchEntry);
        }
        self.desk.published.insert(round);
        Ok(())
    }

    /// Pairs the next round around what was set by hand: the engine gets the
    /// others, and the tables are put in order.
    pub(crate) fn pair_around_presets(&mut self) -> Result<Round, Error> {
        let number = self.rounds.len() as u32 + 1;
        let mut preset = self.desk.presets.get(&number).cloned().unwrap_or_default();
        // Who has since said they will not come is not held to a table.
        preset.boards.retain(|&(w, b)| self.absence(w).is_none() && self.absence(b).is_none());
        preset.byes.retain(|&n| self.absence(n).is_none());
        let held: Vec<u32> = preset.boards.iter().flat_map(|&(w, b)| [w, b]).chain(preset.byes.iter().copied()).collect();
        let (mut round, dropped) = self.swiss_round_without(&held)?;
        let engine = if held.is_empty() { pairs_of(&round) } else { self.swiss_round_without(&[]).map(|(r, _)| pairs_of(&r)).unwrap_or_default() };
        if !preset.byes.is_empty() && preset.byes.len() + round.byes.iter().filter(|b| b.kind == ByeType::Pairing).count() > 1 {
            return Err(Error::TwoByes);
        }
        if !held.is_empty() {
            round.boards.extend(preset.boards.iter().map(|&(white, black)| Board { white, black, result: None, manual: true, verified: None }));
            round.byes.extend(preset.byes.iter().map(|&player| Bye { player, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() }));
        }
        if !held.is_empty() || self.players.iter().any(|p| p.fixed_board.is_some()) {
            self.order_tables(&mut round);
        }
        // What was set by hand and the engine would not have done is on record.
        if !self.desk.casual {
            for change in self.desk.log.iter_mut().filter(|c| c.round == number && matches!(c.action, Action::Pair | Action::Bye)) {
                let off = preset.boards.iter().any(|&(w, b)| {
                    !engine.contains(&(w, b)) && change.players.contains(&w) && change.players.contains(&b)
                }) || preset.byes.iter().any(|&n| !engine.contains(&(n, 0)) && change.players == [n]);
                if off {
                    change.severity = change.severity.max(Severity::Deviation);
                }
            }
        }
        self.desk.engine.insert(number, engine);
        if dropped {
            self.desk.log.push(Change { round: number, action: Action::ClubDropped, ..Change::default() });
        }
        Ok(round)
    }

    /// R21: a rated event paired with players kept apart says so, every round.
    pub(crate) fn note_forbidding(&mut self) {
        let number = self.rounds.len() as u32;
        if !self.desk.casual && self.system == System::Swiss && !self.forbidden_groups(number, true).is_empty() {
            self.desk.log.push(Change { round: number, action: Action::Forbidding, severity: Severity::Deviation, ..Change::default() });
        }
    }

    /// C.04.2 article 3.6: by the score of the higher-ranked of the two, then
    /// the sum, then that player's number. A fixed player keeps their table.
    pub(super) fn order_tables(&self, round: &mut Round) {
        let points: Vec<f64> = self.round_points().iter().map(|r| r.iter().sum()).collect();
        let of = |n: u32| points.get(n as usize - 1).copied().unwrap_or(0.0);
        let key = |b: &Board| {
            let (w, k) = (of(b.white), of(b.black));
            let higher = if w > k || (w == k && b.white < b.black) { b.white } else { b.black };
            (-of(higher), -(w + k), higher)
        };
        let fixed = |b: &Board| {
            [b.white, b.black].iter().filter_map(|&n| self.players[n as usize - 1].fixed_board).min()
        };
        let mut tables: Vec<(u32, Board)> = Vec::new();
        let mut taken = BTreeSet::new();
        let mut rest = Vec::new();
        for board in std::mem::take(&mut round.boards) {
            match fixed(&board).filter(|&n| n > 0 && taken.insert(n)) {
                Some(number) => tables.push((number, board)),
                None => rest.push(board),
            }
        }
        rest.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal));
        let mut free = (1..).filter(|n| !taken.contains(n));
        tables.extend(rest.into_iter().map(|b| (free.next().unwrap_or(u32::MAX), b)));
        seat_at(round, tables);
    }
}
