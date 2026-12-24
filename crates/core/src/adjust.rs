//! What the arbiter does to a pairing by hand (S04): manual changes and their
//! record, pairings set before the engine runs, players who may not meet, the
//! order of the tables and two rounds traded.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Board, Bye, ByeType, Error, GameResult, Round, Source, System, Tournament};

/// Same-club avoidance stops after this many rounds unless told otherwise.
pub const CLUB_ROUNDS: u32 = 2;

/// Everything S04 keeps beside the rounds. Keyed by round where it belongs to
/// one, so that deleting and pairing again finds it (T-C-63).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Desk {
    /// Not rated by FIDE: changes by hand are nobody's business.
    pub casual: bool,
    /// Starting numbers that are never paired with each other.
    pub forbidden: Vec<[u32; 2]>,
    /// Players who carry the same tag never meet.
    pub avoid_tags: bool,
    /// Tags forbidden for the whole event (`rounds` 0) or the first rounds.
    pub tag_rules: Vec<TagRule>,
    /// How many rounds one club is kept apart; 0 is every round.
    pub club_rounds: Option<u32>,
    /// The warning about forbidding in a rated event has been answered.
    pub warned: bool,
    /// Boards and byes set before a round is paired.
    pub presets: BTreeMap<u32, Preset>,
    /// What the engine answered, black 0 for a bye.
    pub engine: BTreeMap<u32, Vec<(u32, u32)>>,
    pub published: BTreeSet<u32>,
    /// Oldest first.
    pub log: Vec<Change>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TagRule {
    pub tag: String,
    pub rounds: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub boards: Vec<(u32, u32)>,
    pub byes: Vec<u32>,
}

impl Preset {
    fn has(&self, number: u32) -> bool {
        self.byes.contains(&number) || self.boards.iter().any(|&(w, b)| w == number || b == number)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    #[default]
    Safe,
    Deviation,
    Illegal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    #[default]
    Swap,
    Flip,
    Unpair,
    Pair,
    Bye,
    MoveBoard,
    SetBoard,
    Resort,
    RepairRound,
    SwapRounds,
    /// A round was paired with players forbidden to meet (R21).
    Forbidding,
    /// No pairing kept the clubs apart, so they were not.
    ClubDropped,
    /// The arbiter went on past a warning (S06).
    Ignored,
    /// Starting numbers changed after play began: `after` has old and new (S07).
    Renumber,
    /// Late entries took the numbers their ratings give them.
    LateEntry,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub round: u32,
    /// When, as the interface's clock had it.
    pub at: String,
    pub action: Action,
    /// The table it happened at, 0 when it is about the whole round.
    pub board: u32,
    pub players: Vec<u32>,
    pub before: Vec<(u32, u32)>,
    pub after: Vec<(u32, u32)>,
    pub reason: String,
    pub severity: Severity,
}

/// One thing done to a round. `board` counts from 0 down the list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    /// Two players trade places; one of them may be waiting for a game.
    Swap { a: u32, b: u32 },
    Flip { board: usize },
    Unpair { board: usize },
    Pair { a: u32, b: u32 },
    Bye { player: u32 },
    /// The table number goes to the neighbour above or below.
    Move { board: usize, down: bool },
    Number { board: usize, number: u32 },
    Resort,
    /// Everyone waiting is paired among themselves.
    PairWaiting,
}

/// What the arbiter has agreed to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Consent {
    pub force: bool,
    pub reason: String,
    pub at: String,
}

/// Why a board is marked, for the interface to put into words.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    Met { a: u32, b: u32, round: u32 },
    /// Third game in a row with one colour, or three more of one than the other.
    Colour { player: u32, white: bool, run: bool },
    Forbidden { a: u32, b: u32 },
    ByeTwice { player: u32 },
    TwoByes,
    /// Differs from what the engine answered, which was this.
    Engine { white: u32, black: u32 },
    Club { club: String },
    Manual,
}

impl Mark {
    pub fn illegal(&self) -> bool {
        matches!(self, Mark::Met { .. } | Mark::Colour { .. } | Mark::Forbidden { .. } | Mark::ByeTwice { .. } | Mark::TwoByes)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub severity: Severity,
    pub marks: Vec<Mark>,
    pub published: bool,
}

/// What the pairing screen shows of the rounds that can still be changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arrangement {
    /// Per board of the last paired round.
    pub marks: Vec<Vec<Mark>>,
    /// Without a game in the last paired round.
    pub waiting: Vec<u32>,
    /// The same for the round still to be paired.
    pub next_waiting: Vec<u32>,
    /// Same-club avoidance is on but its rounds are over.
    pub clubs_over: bool,
}

/// One engine answer that the round does not have, and what it has instead.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    pub white: u32,
    pub black: u32,
    pub engine_white: u32,
    pub engine_black: u32,
}

impl Desk {
    /// Starting numbers changed: `to[old - 1]` is the new one, 0 for gone.
    pub(crate) fn renumber(&mut self, to: &[u32]) {
        let new = |n: u32| (n as usize).checked_sub(1).and_then(|i| to.get(i)).copied().unwrap_or(0);
        self.forbidden = self.forbidden.iter().map(|&[a, b]| [new(a), new(b)]).filter(|p| !p.contains(&0)).collect();
        for preset in self.presets.values_mut() {
            preset.boards = preset.boards.iter().map(|&(w, b)| (new(w), new(b))).filter(|&(w, b)| w != 0 && b != 0).collect();
            preset.byes = preset.byes.iter().map(|&n| new(n)).filter(|&n| n != 0).collect();
        }
    }

    pub(crate) fn forget_round(&mut self, round: u32) {
        self.engine.remove(&round);
        self.published.remove(&round);
    }

    pub fn club_rounds(&self) -> u32 {
        self.club_rounds.unwrap_or(CLUB_ROUNDS)
    }
}

fn table_count(round: &Round) -> u32 {
    round.boards.len().checked_sub(1).map_or(0, |last| round.board_number(last))
}

/// Puts the boards at these table numbers, leaving the others empty.
fn seat_at(round: &mut Round, mut tables: Vec<(u32, Board)>) {
    tables.sort_by_key(|t| t.0);
    let used: BTreeSet<u32> = tables.iter().map(|t| t.0).collect();
    let last = used.last().copied().unwrap_or(0);
    round.vacated = (1..=last).filter(|n| !used.contains(n)).collect();
    round.boards = tables.into_iter().map(|t| t.1).collect();
}

fn pairs_of(round: &Round) -> Vec<(u32, u32)> {
    let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
    round.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect()
}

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
        let mut groups: Vec<Vec<u32>> = self.desk.forbidden.iter().map(|p| p.to_vec()).collect();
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
                if !player.club.is_empty() {
                    clubs.entry(&player.club).or_default().push(number);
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
    fn order_tables(&self, round: &mut Round) {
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

    /// The colours each had in the games played before `round`.
    fn colours_before(&self, round: u32) -> Vec<Vec<bool>> {
        let mut colours = vec![Vec::new(); self.players.len()];
        for board in self.rounds.iter().take(round as usize - 1).flat_map(|r| &r.boards) {
            if board.result.is_some_and(GameResult::forfeit) {
                continue;
            }
            colours[board.white as usize - 1].push(true);
            colours[board.black as usize - 1].push(false);
        }
        colours
    }

    fn had_bye(&self, round: u32, number: u32) -> bool {
        self.rounds.iter().take(round as usize - 1).any(|r| {
            r.byes.iter().any(|b| b.player == number && b.kind == ByeType::Pairing)
                || r.boards.iter().any(|g| {
                    (g.white == number && g.result == Some(GameResult::WhiteForfeitWin))
                        || (g.black == number && g.result == Some(GameResult::BlackForfeitWin))
                })
        })
    }

    pub fn arrangement(&self) -> Arrangement {
        let paired = self.rounds.len() as u32;
        let next = paired + 1;
        let more = next <= self.rounds_planned;
        Arrangement {
            marks: self.board_marks(paired),
            waiting: self.waiting(paired),
            next_waiting: if more { self.waiting(next) } else { Vec::new() },
            clubs_over: self.protect_club && self.system == System::Swiss && more && !self.clubs_apart(next),
        }
    }

    /// The marks of every board of a paired round, in the order of the list.
    pub fn board_marks(&self, round: u32) -> Vec<Vec<Mark>> {
        let Some(this) = (round as usize).checked_sub(1).and_then(|i| self.rounds.get(i)) else { return Vec::new() };
        let marker = self.marker(round);
        this.boards.iter().map(|b| marker.marks(b)).collect()
    }

    fn marker(&self, round: u32) -> Marker<'_> {
        let mut met = BTreeMap::new();
        for (r, earlier) in (1..round).zip(&self.rounds) {
            for g in earlier.boards.iter().filter(|g| !g.result.is_some_and(GameResult::forfeit)) {
                met.insert((g.white.min(g.black), g.white.max(g.black)), r);
            }
        }
        let mut forbidden = BTreeSet::new();
        for group in self.kept_apart(round) {
            for (i, &a) in group.iter().enumerate() {
                for &b in &group[i + 1..] {
                    forbidden.insert((a.min(b), a.max(b)));
                }
            }
        }
        let engine = self.desk.engine.get(&round).map(|e| e.iter().copied().collect());
        Marker { t: self, round, met, forbidden, colours: self.colours_before(round), engine }
    }

    /// Who is to play `round` and has neither a game nor a bye. In the round
    /// being played a late entry still waits for one.
    pub fn waiting(&self, round: u32) -> Vec<u32> {
        if self.system != System::Swiss || round == 0 {
            return Vec::new();
        }
        let numbers = 1..=self.players.len() as u32;
        match self.rounds.get(round as usize - 1) {
            Some(this) => {
                let seated: BTreeSet<u32> = this.boards.iter().flat_map(|b| [b.white, b.black])
                    .chain(this.byes.iter().filter(|b| b.source != Source::LateEntry || round < self.paired()).map(|b| b.player))
                    .collect();
                numbers.filter(|n| !seated.contains(n)).collect()
            }
            None => {
                let preset = self.desk.presets.get(&round);
                numbers.filter(|&n| !preset.is_some_and(|p| p.has(n)) && self.absence(n).is_none()).collect()
            }
        }
    }

    /// White for whoever had it less often, else the other colour than last.
    fn colours_for(&self, round: u32, a: u32, b: u32) -> (u32, u32) {
        let colours = self.colours_before(round);
        let balance = |n: u32| colours[n as usize - 1].iter().map(|&w| if w { 1 } else { -1 }).sum::<i32>();
        let last = |n: u32| colours[n as usize - 1].last().copied();
        let (x, y) = (balance(a), balance(b));
        // The colour limits (C.04.1) come before the suggestion of article 8.
        let barred = |n: u32, white: bool| {
            let had = &colours[n as usize - 1];
            (balance(n) + if white { 1 } else { -1 }).abs() > 2
                || had.len() >= 2 && had[had.len() - 2..].iter().all(|&w| w == white)
        };
        let a_first = u8::from(barred(a, true)) + u8::from(barred(b, false));
        let b_first = u8::from(barred(b, true)) + u8::from(barred(a, false));
        let b_white = if a_first != b_first {
            b_first < a_first
        } else if x != y {
            y < x
        } else {
            match (last(a), last(b)) {
                (Some(true), other) => other != Some(true),
                (None, Some(false)) => true,
                _ => false,
            }
        };
        if b_white { (b, a) } else { (a, b) }
    }

    /// Carries out `op` on a copy of round `round`, without asking anything.
    fn apply(&mut self, round: u32, op: &Op) -> Result<(Action, Vec<u32>, u32), Error> {
        if self.system != System::Swiss && !matches!(op, Op::Flip { .. } | Op::Move { .. } | Op::Number { .. }) {
            return Err(Error::SwissOnly);
        }
        if round == self.rounds.len() as u32 + 1 {
            return self.apply_preset(round, op);
        }
        if round == 0 || round != self.rounds.len() as u32 {
            return Err(Error::LaterRounds);
        }
        let waiting = self.waiting(round);
        let index = round as usize - 1;
        let mut this = self.rounds[index].clone();
        let played = |this: &Round, numbers: &[u32]| {
            this.boards.iter().any(|b| b.result.is_some() && numbers.iter().any(|&n| n == b.white || n == b.black))
        };
        let table = |this: &Round, n: u32| this.boards.iter().position(|b| b.white == n || b.black == n).map_or(0, |i| this.board_number(i));
        let tables = |this: &Round| (0..this.boards.len()).map(|i| (this.board_number(i), this.boards[i].clone())).collect::<Vec<_>>();
        // A late entry's place-holder bye goes once they have a game.
        let unwait = |this: &mut Round, n: u32| this.byes.retain(|b| b.player != n || !matches!(b.source, Source::LateEntry | Source::Pairing) && b.kind != ByeType::Pairing);
        let done = match *op {
            Op::Swap { a, b } => {
                let seated = |n: u32| this.boards.iter().any(|x| x.white == n || x.black == n) || this.byes.iter().any(|x| x.player == n && x.kind == ByeType::Pairing);
                let known = |n: u32| seated(n) || waiting.contains(&n);
                if a == b || !known(a) || !known(b) || (!seated(a) && !seated(b)) {
                    return Err(Error::NoSuchEntry);
                }
                if played(&this, &[a, b]) {
                    return Err(Error::HasResult);
                }
                let at = Some(table(&this, a)).filter(|&n| n > 0).unwrap_or_else(|| table(&this, b));
                for n in [a, b] {
                    if waiting.contains(&n) {
                        this.byes.retain(|x| x.player != n);
                    }
                }
                let swap = |n: &mut u32| {
                    let hit = *n == a || *n == b;
                    if hit {
                        *n = a + b - *n;
                    }
                    hit
                };
                for board in &mut this.boards {
                    let white = swap(&mut board.white);
                    let black = swap(&mut board.black);
                    board.manual |= white || black;
                }
                for bye in &mut this.byes {
                    swap(&mut bye.player);
                }
                (Action::Swap, vec![a, b], at)
            }
            Op::Flip { board } => {
                let at = this.board_number(board);
                let b = this.boards.get_mut(board).ok_or(Error::NoSuchEntry)?;
                if b.result.is_some() {
                    return Err(Error::HasResult);
                }
                std::mem::swap(&mut b.white, &mut b.black);
                b.manual = true;
                let players = vec![b.white, b.black];
                (Action::Flip, players, at)
            }
            Op::Unpair { board } => {
                let at = this.board_number(board);
                let b = this.boards.get(board).ok_or(Error::NoSuchEntry)?.clone();
                if b.result.is_some() {
                    return Err(Error::HasResult);
                }
                this.boards.remove(board);
                this.vacated.push(at);
                if let Some(p) = self.desk.presets.get_mut(&round) {
                    p.boards.retain(|&(w, k)| (w, k) != (b.white, b.black));
                }
                (Action::Unpair, vec![b.white, b.black], at)
            }
            Op::Pair { a, b } => {
                let lone = |n: u32| waiting.contains(&n) || this.byes.iter().any(|x| x.player == n && x.kind == ByeType::Pairing);
                if a == b || !lone(a) || !lone(b) {
                    return Err(Error::NoSuchEntry);
                }
                let (white, black) = self.colours_for(round, a, b);
                for n in [a, b] {
                    unwait(&mut this, n);
                }
                let at = table_count(&this) + 1;
                this.vacated.retain(|&v| v < at);
                this.boards.push(Board { white, black, result: None, manual: true, verified: None });
                (Action::Pair, vec![a, b], at)
            }
            Op::Bye { player } => {
                if !waiting.contains(&player) {
                    return Err(Error::NoSuchEntry);
                }
                this.byes.retain(|b| b.player != player);
                this.byes.push(Bye { player, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() });
                (Action::Bye, vec![player], 0)
            }
            Op::PairWaiting => {
                if waiting.len() < 2 {
                    return Err(Error::TooFewPlayers);
                }
                let mut players = Vec::new();
                for two in waiting.chunks_exact(2) {
                    let (white, black) = self.colours_for(round, two[0], two[1]);
                    for &n in two {
                        unwait(&mut this, n);
                    }
                    let at = table_count(&this) + 1;
                    this.vacated.retain(|&v| v < at);
                    this.boards.push(Board { white, black, result: None, manual: true, verified: None });
                    players.extend(two);
                }
                (Action::Pair, players, 0)
            }
            Op::Move { board, down } => {
                let other = if down { board + 1 } else { board.checked_sub(1).ok_or(Error::NoSuchEntry)? };
                if board >= this.boards.len() || other >= this.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                let at = this.board_number(board);
                this.boards.swap(board, other);
                let b = this.boards[other].clone();
                (Action::MoveBoard, vec![b.white, b.black], at)
            }
            Op::Number { board, number } => {
                if board >= this.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                if number == 0 || number > table_count(&this) {
                    return Err(Error::BadTable);
                }
                let at = this.board_number(board);
                let mut all = tables(&this);
                if let Some(other) = all.iter().position(|t| t.0 == number) {
                    all[other].0 = at;
                }
                all[board].0 = number;
                let b = all[board].1.clone();
                seat_at(&mut this, all);
                (Action::SetBoard, vec![b.white, b.black], at)
            }
            Op::Resort => {
                self.order_tables(&mut this);
                (Action::Resort, Vec::new(), 0)
            }
        };
        // A late entry who now has a game came in with this round.
        for board in &this.boards {
            for n in [board.white, board.black] {
                let player = &mut self.players[n as usize - 1];
                player.entered_at_round = player.entered_at_round.min(round);
            }
        }
        self.rounds[index] = this;
        Ok(done)
    }

    /// The same, on the round still to be paired.
    fn apply_preset(&mut self, round: u32, op: &Op) -> Result<(Action, Vec<u32>, u32), Error> {
        if round > self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        self.ready_to_pair()?;
        let waiting = self.waiting(round);
        let mut preset = self.desk.presets.get(&round).cloned().unwrap_or_default();
        let done = match *op {
            Op::Pair { a, b } => {
                if a == b || !waiting.contains(&a) || !waiting.contains(&b) {
                    return Err(Error::NoSuchEntry);
                }
                preset.boards.push(self.colours_for(round, a, b));
                (Action::Pair, vec![a, b], preset.boards.len() as u32)
            }
            Op::Bye { player } => {
                if !waiting.contains(&player) {
                    return Err(Error::NoSuchEntry);
                }
                preset.byes.push(player);
                (Action::Bye, vec![player], 0)
            }
            Op::Flip { board } => {
                let b = preset.boards.get_mut(board).ok_or(Error::NoSuchEntry)?;
                *b = (b.1, b.0);
                (Action::Flip, vec![b.0, b.1], board as u32 + 1)
            }
            Op::Unpair { board } => {
                if board >= preset.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                let (w, b) = preset.boards.remove(board);
                (Action::Unpair, vec![w, b], board as u32 + 1)
            }
            Op::Swap { a, b } => {
                let known = |n: u32| waiting.contains(&n) || preset.has(n);
                if a == b || !known(a) || !known(b) {
                    return Err(Error::NoSuchEntry);
                }
                let swap = |n: &mut u32| {
                    if *n == a || *n == b {
                        *n = a + b - *n;
                    }
                };
                for board in &mut preset.boards {
                    swap(&mut board.0);
                    swap(&mut board.1);
                }
                preset.byes.iter_mut().for_each(swap);
                (Action::Swap, vec![a, b], 0)
            }
            _ => return Err(Error::NoSuchEntry),
        };
        if preset == Preset::default() {
            self.desk.presets.remove(&round);
        } else {
            self.desk.presets.insert(round, preset);
        }
        Ok(done)
    }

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
        Verdict { severity, marks, published: changes_games && self.desk.published.contains(&round) }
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

/// What the marks of one round are read from, gathered once.
struct Marker<'a> {
    t: &'a Tournament,
    round: u32,
    met: BTreeMap<(u32, u32), u32>,
    forbidden: BTreeSet<(u32, u32)>,
    colours: Vec<Vec<bool>>,
    engine: Option<BTreeSet<(u32, u32)>>,
}

impl Marker<'_> {
    fn marks(&self, board: &Board) -> Vec<Mark> {
        let (white, black) = (board.white, board.black);
        let key = (white.min(black), white.max(black));
        let off = self.engine.as_ref().filter(|e| !e.contains(&(white, black)));
        let mut marks = Vec::new();
        if let Some(&round) = self.met.get(&key) {
            marks.push(Mark::Met { a: white, b: black, round });
        }
        // The engine may break the colour limits for the leaders at the end
        // (C.04.3); what it paired is not marked.
        if off.is_some() || self.engine.is_none() && board.manual {
            for (player, as_white) in [(white, true), (black, false)] {
                let had = &self.colours[player as usize - 1];
                let balance: i32 = had.iter().map(|&w| if w { 1 } else { -1 }).sum::<i32>() + if as_white { 1 } else { -1 };
                let run = had.len() >= 2 && had[had.len() - 2..].iter().all(|&w| w == as_white);
                if run || balance.abs() > 2 {
                    marks.push(Mark::Colour { player, white: as_white, run });
                }
            }
        }
        if self.forbidden.contains(&key) {
            marks.push(Mark::Forbidden { a: white, b: black });
        }
        if let Some(engine) = off {
            let of = |n: u32| engine.iter().find(|p| p.0 == n || p.1 == n).copied();
            if let Some((white, black)) = of(white).or_else(|| of(black)) {
                marks.push(Mark::Engine { white, black });
            }
        }
        let club = &self.t.players[white as usize - 1].club;
        if self.t.clubs_apart(self.round) && !club.is_empty() && *club == self.t.players[black as usize - 1].club {
            marks.push(Mark::Club { club: club.clone() });
        }
        if board.manual {
            marks.push(Mark::Manual);
        }
        marks
    }
}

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
