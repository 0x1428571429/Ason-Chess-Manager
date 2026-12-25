//! Starting numbers, late entries and when the numbers are fixed (spec S07;
//! FIDE C.04.2 article 2).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::adjust::{Action, Change};
use crate::byes::Source;
use crate::pinyin::latin_name;
use crate::{Bye, ByeType, Error, Player, System, Tournament};

/// Which rating the list goes by; without one a player counts as 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RatingSource {
    Fide,
    National,
    #[default]
    FideThenNational,
    NationalThenFide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    Rating,
    Title,
    Name,
    National,
    Fide,
    Birth,
    /// By lot, from the seed on record.
    Random,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Numbering {
    pub source: RatingSource,
    pub keys: Vec<SortKey>,
    pub seed: u32,
    /// The numbers are fixed once this round is paired (2.3).
    pub locked_after: u32,
    /// A late entry takes the place its rating gives it, not the last one.
    pub insert_late: bool,
    /// The last round a late entry may start in; 0 for no limit.
    pub last_entry: u32,
    /// Only players who have checked in are paired.
    pub check_in: bool,
}

impl Default for Numbering {
    fn default() -> Self {
        Numbering {
            source: RatingSource::default(),
            keys: vec![SortKey::Rating, SortKey::Title, SortKey::Name],
            seed: 0,
            locked_after: 4,
            insert_late: false,
            last_entry: 0,
            check_in: false,
        }
    }
}

impl Numbering {
    pub(crate) fn is_default(&self) -> bool {
        *self == Numbering::default()
    }
}

/// How a late entry comes in: from which round, and whether the rounds missed
/// count half a point. What is left out follows the event's rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Late {
    pub from: Option<u32>,
    pub half: Option<bool>,
}

/// The same number for the same seed and player, wherever the player stands.
pub(crate) fn lot(seed: u32, player: &Player) -> u64 {
    let text = format!("{seed}|{}|{}|{}", player.name, player.birth, player.fide_id.unwrap_or(0));
    let mut hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^ (hash >> 31)
}

/// Latin letters, Chinese names by pinyin.
fn name_key(player: &Player) -> String {
    let latin = if player.latin_name.is_empty() { latin_name(&player.name) } else { Some(player.latin_name.clone()) };
    latin.unwrap_or_else(|| player.name.clone()).to_lowercase()
}

fn compare(rules: &Numbering, standard: bool, a: &Player, b: &Player) -> Ordering {
    // A rapid or blitz event may sort by the standard rating (S08 R37).
    let fide = |p: &Player| p.rating.or(p.standard_rating.filter(|_| standard));
    let rating = |p: &Player| match rules.source {
        RatingSource::Fide => fide(p),
        RatingSource::National => p.national_rating,
        RatingSource::FideThenNational => fide(p).or(p.national_rating),
        RatingSource::NationalThenFide => p.national_rating.or(fide(p)),
    }.unwrap_or(0);
    let year = |p: &Player| p.birth.get(..4).and_then(|y| y.parse::<u32>().ok()).unwrap_or(u32::MAX);
    rules.keys.iter().fold(Ordering::Equal, |so_far, key| so_far.then_with(|| match key {
        SortKey::Rating => rating(b).cmp(&rating(a)),
        SortKey::National => b.national_rating.unwrap_or(0).cmp(&a.national_rating.unwrap_or(0)),
        SortKey::Fide => fide(b).unwrap_or(0).cmp(&fide(a).unwrap_or(0)),
        SortKey::Title => Player::title_place(&a.title).cmp(&Player::title_place(&b.title)),
        SortKey::Name => name_key(a).cmp(&name_key(b)).then_with(|| a.name.cmp(&b.name)),
        SortKey::Birth => year(a).cmp(&year(b)),
        SortKey::Random => lot(rules.seed, a).cmp(&lot(rules.seed, b)),
    }))
}

/// Whom the pasted text would enter; no one if it holds registrations.
pub fn entered_names(text: &str) -> Vec<String> {
    if crate::exchange::is_registration(text) {
        return vec![];
    }
    crate::exchange::parse_players(text).into_iter().map(|p| p.name).collect()
}

impl Tournament {
    pub(crate) fn numbers_locked(&self) -> bool {
        self.rounds.len() as u32 >= self.numbering.locked_after.max(1)
    }

    /// The present numbers in the order the rules give. Someone the arbiter put
    /// at a number stays there when `keep` says so.
    fn sorted(&self, rules: &Numbering, keep: bool) -> Vec<u32> {
        let mut order: Vec<u32> = (1..=self.players.len() as u32).collect();
        order.sort_by(|&a, &b| compare(rules, self.rating_rules.standard_fallback, &self.players[a as usize - 1], &self.players[b as usize - 1]));
        if keep {
            let place = |n: u32| self.players[n as usize - 1].manual_order;
            let mut fixed: Vec<(u32, u32)> = order.iter().filter_map(|&n| place(n).map(|at| (at, n))).collect();
            fixed.sort();
            order.retain(|&n| place(n).is_none());
            for (at, number) in fixed {
                order.insert((at.max(1) as usize - 1).min(order.len()), number);
            }
        }
        order
    }

    /// Puts the players in this order of their present numbers. Everything that
    /// names a number follows its player.
    pub(crate) fn reorder(&mut self, order: &[u32]) -> Vec<(u32, u32)> {
        let mut to = vec![0; order.len()];
        for (new, &old) in (1..).zip(order) {
            to[old as usize - 1] = new;
        }
        let new = |n: &mut u32| if *n > 0 { *n = to[*n as usize - 1] };
        let mut old: Vec<Option<Player>> = std::mem::take(&mut self.players).into_iter().map(Some).collect();
        self.players = order.iter().filter_map(|&n| old[n as usize - 1].take()).collect();
        for round in &mut self.rounds {
            round.boards.iter_mut().for_each(|b| { new(&mut b.white); new(&mut b.black); });
            round.byes.iter_mut().for_each(|b| new(&mut b.player));
            round.games = std::mem::take(&mut round.games).into_iter().map(|(mut n, game)| { new(&mut n); (n, game) }).collect();
        }
        self.exceptions.iter_mut().for_each(|e| new(&mut e.player));
        self.lots.iter_mut().flat_map(|l| l.groups.iter_mut().flatten()).for_each(new);
        self.desk.engine.values_mut().flatten().for_each(|p| { new(&mut p.0); new(&mut p.1); });
        for trace in self.desk.traces.values_mut() {
            trace.renumber(&new);
        }
        for change in &mut self.desk.log {
            change.players.iter_mut().for_each(new);
            // What a renumbering says is the numbers themselves.
            if change.action != Action::Renumber {
                change.before.iter_mut().chain(&mut change.after).for_each(|p| { new(&mut p.0); new(&mut p.1); });
            }
        }
        self.desk.renumber(&to);
        self.renumber_teams(&to);
        (1..).zip(&to).filter(|(old, new)| old != *new).map(|(old, &new)| (old, new)).collect()
    }

    /// Before the first pairing the list is always in order.
    pub(crate) fn rank_players(&mut self) {
        let order = self.sorted(&self.numbering, true);
        self.reorder(&order);
    }

    /// Who would get another number: the present one and the new one.
    pub fn number_changes(&self, rules: &Numbering, keep: bool) -> Vec<(u32, u32)> {
        (1..).zip(self.sorted(rules, keep)).filter(|(new, old)| new != old).map(|(new, old)| (old, new)).collect::<std::collections::BTreeMap<_, _>>().into_iter().collect()
    }

    /// Checks players in, or out again.
    pub fn check_in(&mut self, numbers: &[u32], present: bool) -> Result<(), Error> {
        if numbers.iter().any(|&n| n == 0 || n as usize > self.players.len()) {
            return Err(Error::NoSuchEntry);
        }
        numbers.iter().for_each(|&n| self.players[n as usize - 1].present = present);
        Ok(())
    }

    fn may_renumber(&self, reason: &str) -> Result<(), Error> {
        match () {
            // The numbers of a round robin are its timetable.
            _ if self.system != System::Swiss && !self.rounds.is_empty() => Err(Error::SwissOnly),
            _ if !reason.trim().is_empty() || self.rounds.is_empty() => Ok(()),
            _ if self.numbers_locked() => Err(Error::NumbersLocked),
            _ => Err(Error::NeedReason),
        }
    }

    fn note_numbers(&mut self, action: Action, players: Vec<u32>, after: Vec<(u32, u32)>, reason: &str, at: &str) {
        if self.rounds.is_empty() || players.is_empty() {
            return;
        }
        let round = self.rounds.len() as u32 + 1;
        self.desk.log.push(Change { round, at: at.into(), action, players, after, reason: reason.trim().into(), ..Change::default() });
    }

    /// Sorts the list by these rules and keeps them. Rounds already paired stay
    /// as they are, under the new numbers.
    pub fn sort_numbers(&mut self, rules: Numbering, keep: bool, reason: &str, at: &str) -> Result<(), Error> {
        self.may_renumber(reason)?;
        if !keep {
            self.players.iter_mut().for_each(|p| p.manual_order = None);
        }
        let order = self.sorted(&rules, keep);
        self.numbering = rules;
        let moved = self.reorder(&order);
        self.note_numbers(Action::Renumber, moved.iter().map(|m| m.1).collect(), moved, reason, at);
        Ok(())
    }

    /// Gives a player this number; those in between move along by one.
    pub fn move_number(&mut self, number: u32, to: u32, reason: &str, at: &str) -> Result<(), Error> {
        let last = self.players.len() as u32;
        if number == 0 || number > last || to == 0 || to > last {
            return Err(Error::NoSuchEntry);
        }
        if number == to {
            return Ok(());
        }
        self.may_renumber(reason)?;
        let mut order: Vec<u32> = (1..=last).filter(|&n| n != number).collect();
        order.insert(to as usize - 1, number);
        let moved = self.reorder(&order);
        self.players[to as usize - 1].manual_order = Some(to);
        for (player, at) in self.players.iter_mut().zip(1..) {
            player.manual_order = player.manual_order.map(|_| at);
        }
        self.note_numbers(Action::Renumber, moved.iter().map(|m| m.1).collect(), moved, reason, at);
        Ok(())
    }

    /// The rules for the numbers. Before the first pairing the list follows.
    pub fn set_numbering(&mut self, rules: Numbering) -> Result<(), Error> {
        if rules.locked_after == 0 {
            return Err(Error::BadRound);
        }
        let same = rules.keys == self.numbering.keys && rules.source == self.numbering.source && rules.seed == self.numbering.seed;
        if !same && !self.rounds.is_empty() {
            return Err(if self.numbers_locked() { Error::NumbersLocked } else { Error::NeedReason });
        }
        self.numbering = rules;
        if !same {
            self.rank_players();
        }
        Ok(())
    }

    /// Players who come once play has begun: last in the list, or where their
    /// rating puts them if the event wants that and the numbers are still open.
    pub(crate) fn take_late(&mut self, players: Vec<Player>, late: Late, at: &str) -> Result<(), Error> {
        let next = self.rounds.len() as u32 + 1;
        if self.numbering.last_entry > 0 && late.from.unwrap_or(next).max(next) > self.numbering.last_entry {
            return Err(Error::TooLate);
        }
        let mut entered = Vec::new();
        for player in players {
            self.players.push(player);
            let mut number = self.players.len() as u32;
            self.enter_late(number, late);
            if self.numbering.insert_late && !self.numbers_locked() {
                let newcomer = &self.players[number as usize - 1];
                let place = self.players[..number as usize - 1].iter().position(|p| compare(&self.numbering, self.rating_rules.standard_fallback, newcomer, p) == Ordering::Less);
                if let Some(place) = place {
                    let mut order: Vec<u32> = (1..number).collect();
                    order.insert(place, number);
                    self.reorder(&order);
                    entered.iter_mut().for_each(|n: &mut u32| *n += u32::from(*n > place as u32));
                    if self.accelerated_group > place as u32 {
                        self.accelerated_group += 1;
                    }
                    number = place as u32 + 1;
                    let to = |n: u32| n + u32::from(n > place as u32);
                    self.players.iter_mut().enumerate().filter(|(i, _)| *i != place).for_each(|(_, p)| p.manual_order = p.manual_order.map(to));
                }
            }
            entered.push(number);
        }
        if self.numbering.insert_late && !self.numbers_locked() {
            self.note_numbers(Action::LateEntry, entered, vec![], "", at);
        }
        Ok(())
    }

    /// The zero- or half-point byes of someone who enters after play has begun,
    /// for the rounds paired and those before the one they start in.
    fn enter_late(&mut self, number: u32, late: Late) {
        let next = self.rounds.len() as u32 + 1;
        let from = late.from.unwrap_or(next).max(next);
        let rules = &self.bye_rules;
        let kind = |round: u32| match late.half {
            Some(half) => half,
            None => rules.late_half && round <= rules.late_half_max,
        }.then_some(ByeType::Half).unwrap_or(ByeType::Zero);
        let player = &mut self.players[number as usize - 1];
        player.entered_at_round = from;
        player.requested.extend((next..from).map(|round| (round, kind(round))));
        for (round, index) in self.rounds.iter_mut().zip(1..) {
            round.byes.push(Bye { player: number, kind: kind(index), source: Source::LateEntry, note: String::new() });
        }
    }

    /// Leaves out of the next round whoever has not checked in.
    pub(crate) fn bench_unseen(&mut self) {
        if !self.numbering.check_in || self.system != System::Swiss || self.pair_unseen {
            return;
        }
        let round = self.rounds.len() as u32 + 1;
        let here: Vec<bool> = self.players.iter().map(|p| self.here(p)).collect();
        for (player, _) in self.players.iter_mut().zip(here).filter(|(_, here)| !here) {
            if let std::collections::btree_map::Entry::Vacant(entry) = player.requested.entry(round) {
                entry.insert(ByeType::Zero);
                player.request_notes.insert(round, crate::signup::NO_SHOW.to_owned());
            }
        }
    }
}
