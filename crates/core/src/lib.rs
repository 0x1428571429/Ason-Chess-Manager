//! The tournament itself: players, rounds, results. No UI and no file access,
//! so all of it is testable.

use std::collections::BTreeMap;

use op_pairing::{Color, Constraints, Float, Outcome, Round as Played, Strength};
use serde::{Deserialize, Serialize};

pub mod adjust;
pub mod engine;
pub mod exchange;
mod byes;
pub mod checks;
pub mod stats;
pub mod numbers;
mod form;
mod history;
mod pinyin;
pub mod prizes;
mod split;
pub mod pgn;
mod publish;
pub mod ratings;
pub mod reports;
pub mod standings;
pub mod trf;
mod view;
pub use byes::{ByeRules, Reason, Entry, Exception, Repair, Score, Source};
pub use publish::{file_name, RESULTS_PAGE};
pub use pinyin::latin_name;
pub use trf::{TrfCheck, TrfError};
pub use history::{History, Item, Listed};
pub use split::{split, SplitBy};
pub use form::{Card, Form, Need, Question, FIELDS};

pub use op_pairing::ByeKind;

/// The Swiss rules a newly started event is paired by, as TRF record 192 names them.
pub const PAIRING_RULES: &str = "FIDE_DUTCH_2026";
pub use standings::{Code, Detail, Lots, Modifier, Ranking, Scoring, Standing, TieBreakSpec, MAX_TIE_BREAKS};
pub use view::{views, View};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum System {
    #[default]
    Swiss,
    RoundRobin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameResult {
    WhiteWins,
    Draw,
    BlackWins,
    /// 1F:0F, black did not play.
    WhiteForfeitWin,
    /// 0F:1F, white did not play.
    BlackForfeitWin,
    DoubleForfeit,
    /// Played but not rated: the game ended before both sides had moved.
    WhiteWinUnrated,
    DrawUnrated,
    BlackWinUnrated,
    /// Played, and the arbiter gave white half a point and black nothing.
    HalfZero,
    ZeroHalf,
    /// Played, and neither side scores. Not the same as two players absent.
    ZeroZero,
    /// To be finished later: a draw for pairing, nothing yet in the standings.
    Adjourned,
}

impl GameResult {
    pub fn forfeit(self) -> bool {
        matches!(self, Self::WhiteForfeitWin | Self::BlackForfeitWin | Self::DoubleForfeit)
    }

    fn outcome(self, white: bool) -> Outcome {
        match self {
            Self::Draw | Self::DrawUnrated | Self::Adjourned => Outcome::Draw,
            Self::DoubleForfeit | Self::ZeroZero => Outcome::Loss,
            Self::HalfZero if white => Outcome::Draw,
            Self::ZeroHalf if !white => Outcome::Draw,
            Self::WhiteWins | Self::WhiteForfeitWin | Self::WhiteWinUnrated if white => Outcome::Win,
            Self::BlackWins | Self::BlackForfeitWin | Self::BlackWinUnrated if !white => Outcome::Win,
            _ => Outcome::Loss,
        }
    }
}

/// A bye a player is given in a round without sitting at a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ByeType {
    Pairing,
    Full,
    Half,
    Zero,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Player {
    pub name: String,
    /// The name in Latin letters ("Surname, Given"), for reports, when `name`
    /// is written otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub latin_name: String,
    pub rating: Option<u32>,
    pub fide_id: Option<u64>,
    pub title: String,
    /// Three-letter federation code.
    pub federation: String,
    pub birth: String,
    pub sex: String,
    pub club: String,
    /// Phone or e-mail from a registration. Never published.
    pub contact: String,
    /// Left the tournament: sits out this round and every one after it.
    #[serde(alias = "withdrawn", deserialize_with = "byes::withdrawal", skip_serializing_if = "Option::is_none")]
    pub withdrawn_from_round: Option<u32>,
    /// The first round a late entry could be paired in; 0 is from the start.
    pub entered_at_round: u32,
    /// Round robin: whether a withdrawn player's games still count.
    pub rr_withdrawal_counts: bool,
    /// Rounds (from 1) the player asked to miss, and the bye they get.
    pub requested: BTreeMap<u32, ByeType>,
    /// Why, for the organizer only, by round.
    pub request_notes: BTreeMap<u32, String>,
    /// Answers to the organizer's own questions on the form. Never published.
    pub answers: BTreeMap<String, String>,
    /// The entry fee has been received. A note for the organizer only.
    pub paid: bool,
    /// Checked in at the venue.
    pub present: bool,
    /// The code the player was asked to put on the payment.
    pub reference: String,
    /// The arbiter's order among players still level; the lowest first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_correction: Option<i32>,
    /// Players sharing a tag can be kept apart (siblings, one coach).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Always plays at this table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fixed_board: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub national_rating: Option<u32>,
    /// The starting number the arbiter gave by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual_order: Option<u32>,
    /// Points from a play-off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playoff_points: Option<f64>,
    /// Takes no prize: an organizer, a guest, a prize already had.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_prize: bool,
    /// The number the national federation gave (S08).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub national_id: String,
    /// The K factor the rating list gave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub k: Option<u32>,
    /// The standard rating, kept in a rapid or blitz event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standard_rating: Option<u32>,
}

impl Player {
    pub fn named(name: &str, rating: Option<u32>) -> Self {
        Player { name: name.to_owned(), rating, ..Player::default() }
    }

    /// Place of the title in FIDE C.04.2 article 2.2.2, the lowest first.
    /// Arena and national titles count as none. The one- and two-letter codes
    /// are those of TRF reports.
    fn title_place(title: &str) -> u8 {
        match title.trim().to_ascii_uppercase().as_str() {
            "GM" | "G" => 0,
            "IM" | "M" => 1,
            "WGM" | "WG" => 2,
            "FM" | "F" => 3,
            "WIM" | "WM" => 4,
            "CM" | "C" => 5,
            "WFM" | "WF" => 6,
            "WCM" | "WC" => 7,
            _ => 8,
        }
    }
}

/// Players are referred to by their starting number, counted from 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub white: u32,
    pub black: u32,
    pub result: Option<GameResult>,
    /// Set or changed by the arbiter rather than the pairing engine.
    #[serde(default)]
    pub manual: bool,
    /// The blind check against the score sheets: matched or settled, or put
    /// aside for later. Not there until the game has been checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bye {
    pub player: u32,
    pub kind: ByeType,
    #[serde(default)]
    pub source: Source,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub boards: Vec<Board>,
    pub byes: Vec<Bye>,
    /// Table numbers left empty after the round was paired, so that the other
    /// games keep theirs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vacated: Vec<u32>,
    /// Imported game scores, by the white player's number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub games: BTreeMap<u32, pgn::StoredGame>,
}

impl Round {
    /// The table the game at `index` is played on.
    pub fn board_number(&self, index: usize) -> u32 {
        let mut empty = self.vacated.clone();
        empty.sort_unstable();
        empty.iter().fold(index as u32 + 1, |n, &v| n + u32::from(v <= n))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Info {
    pub organizer: String,
    pub arbiter: String,
    pub city: String,
    pub federation: String,
    pub start_date: String,
    pub end_date: String,
    pub time_control: String,
    /// What can be won, in the organizer’s own words.
    pub prizes: String,
    pub arbiter_fide_id: String,
    /// One per line, name and FIDE ID.
    pub deputy_arbiters: String,
    /// The day of each round, separated by commas.
    pub round_dates: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tournament {
    pub name: String,
    pub info: Info,
    pub system: System,
    /// Swiss: chosen by the organizer. Round robin: set by the first pairing.
    pub rounds_planned: u32,
    /// Round robin only: how many times everyone meets.
    pub cycles: u32,
    /// Swiss: players of one club are not paired together.
    pub protect_club: bool,
    /// Swiss: Baku accelerated pairings (C.04.7).
    pub accelerated: bool,
    /// Size of the accelerated group, fixed when the first round is paired.
    pub accelerated_group: u32,
    /// Initial colour drawn by lot: Black instead of White.
    pub black_first: bool,
    pub bye_rules: ByeRules,
    /// Rules the arbiter overruled, oldest first.
    pub exceptions: Vec<Exception>,
    /// Empty means the defaults of the system.
    pub tie_breaks: Vec<TieBreakSpec>,
    pub scoring: Scoring,
    pub ranking: Ranking,
    /// Lots drawn for players the tie-breaks left level.
    pub lots: Option<Lots>,
    pub players: Vec<Player>,
    pub rounds: Vec<Round>,
    /// Sent in by players, waiting for the arbiter to accept them.
    pub registrations: Vec<Player>,
    /// What players are asked when they register.
    pub form: Form,
    pub card: Card,
    /// Whether games decided ½-0, 0-½ or 0-0 are reported for rating.
    pub rate_special: bool,
    /// Called off: kept and readable, but nothing new is paired or registered.
    pub cancelled: bool,
    /// The rules the event was started under; empty before round 1.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pairing_rules: String,
    /// What can be won, to be worked out; `info.prizes` is the organizer's text.
    #[serde(skip_serializing_if = "prizes::PrizeTable::is_default")]
    pub prize_table: prizes::PrizeTable,
    /// Manual pairing, forbidden meetings and their record (S04).
    pub desk: adjust::Desk,
    /// How the starting numbers are given, and late entries (S07).
    #[serde(skip_serializing_if = "numbers::Numbering::is_default")]
    pub numbering: numbers::Numbering,
    /// Which rating the event is played on, and the lists it was taken from.
    #[serde(skip_serializing_if = "ratings::RatingRules::is_default")]
    pub rating_rules: ratings::RatingRules,
}

/// One line of the arbiter's pairing checklist.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    /// "white", "black" or empty.
    pub preference: &'static str,
    /// "absolute", "strong", "mild" or empty.
    pub strength: &'static str,
    /// "up", "down" or empty: the last round, then the one before.
    pub floats: [&'static str; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    TooFewPlayers,
    AlreadyStarted,
    MissingResults,
    AllRoundsPaired,
    NoValidPairing,
    Engine,
    NoSuchEntry,
    EmptyName,
    HasResult,
    BadFile,
    /// A hand-made round seats someone twice or leaves an active player out.
    BadRound,
    /// This FIDE ID is already entered.
    Duplicate,
    /// A registration leaves out something the form requires.
    MissingField,
    /// No more places.
    Full,
    /// The tournament was called off.
    Cancelled,
    /// A report takes Latin letters and a name has none.
    NotLatin,
    /// The report does not read back as the event is.
    ReportMismatch,
    /// One group is larger than the engine can pair.
    TooManyPlayers,
    /// The list does not cut into two or more groups of at least two.
    CannotSplit,
    /// Registrations have to be decided before the list is cut up.
    PendingRegistrations,
    /// A game is still adjourned: from the round after next, or in a report.
    Adjourned,
    /// The round is already paired, or has a game in it.
    RoundPaired,
    HalfNotAllowed,
    /// More half-point byes than the event allows. May be overruled.
    HalfLimit,
    /// A half-point bye in one of the last rounds. May be overruled.
    HalfClosed,
    FullNotAllowed,
    /// The allocated bye's worth is fixed once one has been given.
    ByeScoreLocked,
    /// An absence reason without a name, or worth the allocated bye.
    BadReason,
    /// A full point for an absence under FIDE scoring.
    FideReason,
    /// The change breaks a pairing rule (S04).
    Illegal,
    /// Such a change needs a reason.
    NeedReason,
    /// No such table number.
    BadTable,
    /// Only one allocated bye a round.
    TwoByes,
    /// A later round stands on this one.
    LaterRounds,
    SwissOnly,
    /// Starting numbers are fixed once round 4 is paired, unless forced.
    NumbersLocked,
    /// Entries closed some rounds ago.
    TooLate,
    /// Someone the list leaves open has no choice yet (S08).
    Undecided,
}

impl Tournament {
    pub fn new(name: &str, system: System, rounds_planned: u32) -> Self {
        Tournament {
            name: name.trim().to_owned(),
            system,
            rounds_planned,
            cycles: 1,
            ..Tournament::default()
        }
    }

    pub fn rename(&mut self, name: &str) -> Result<(), Error> {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        self.name = name.trim().to_owned();
        Ok(())
    }

    fn started(&self) -> bool {
        !self.rounds.is_empty()
    }

    /// Before the first round the starting list is sorted by rating, title, name.
    /// A late entry (Swiss only) goes to the end, so that numbers stay put, and
    /// gets a zero-point bye for each round missed.
    pub fn add_player(&mut self, player: Player) -> Result<(), Error> {
        self.add_players(vec![player])
    }

    /// Adds a whole list, all or nothing, sorting once.
    /// The settings form. Cycles are fixed once a round has been paired.
    #[allow(clippy::too_many_arguments)]
    pub fn set_options(
        &mut self,
        info: Info,
        rounds: u32,
        cycles: u32,
        protect_club: bool,
        accelerated: bool,
        tie_breaks: Vec<TieBreakSpec>,
        rate_special: bool,
    ) {
        self.rate_special = rate_special;
        self.info = info;
        self.rounds_planned = rounds.max(self.rounds.len() as u32);
        if self.rounds.is_empty() {
            self.cycles = cycles.clamp(1, 4);
        }
        self.protect_club = protect_club;
        self.accelerated = accelerated;
        self.set_tie_breaks(tie_breaks);
    }

    /// Accepts or turns down the registration at this place in the list.
    pub fn decide_registration(&mut self, place: usize, accept: bool) -> Result<(), Error> {
        let player = self.registrations.get(place).ok_or(Error::NoSuchEntry)?.clone();
        if accept {
            self.add_players(vec![player])?;
        }
        self.registrations.remove(place);
        Ok(())
    }

    /// Takes pasted text: a player list is entered as it is, while what the
    /// registration page wrote is checked and queued for the arbiter.
    pub fn add_text(&mut self, text: &str) -> Result<(), Error> {
        self.add_text_late(text, numbers::Late::default(), "")
    }

    /// The same, saying how those who come after the start come in.
    pub fn add_text_late(&mut self, text: &str, late: numbers::Late, at: &str) -> Result<(), Error> {
        let players = exchange::parse_players(text);
        if !exchange::is_registration(text) {
            return self.enter(players, late, at);
        }
        let mut refused = None;
        let mut taken = false;
        for player in players {
            match self.register(player) {
                Ok(()) => taken = true,
                Err(error) => refused = refused.or(Some(error)),
            }
        }
        match refused {
            Some(error) if !taken => Err(error),
            _ => Ok(()),
        }
    }

    pub fn add_players(&mut self, players: Vec<Player>) -> Result<(), Error> {
        self.enter(players, numbers::Late::default(), "")
    }

    fn enter(&mut self, mut players: Vec<Player>, late: numbers::Late, at: &str) -> Result<(), Error> {
        for player in &mut players {
            player.name = player.name.trim().to_owned();
            if player.name.is_empty() {
                return Err(Error::EmptyName);
            }
        }
        if self.started() && self.system == System::RoundRobin {
            return Err(Error::AlreadyStarted);
        }
        if self.started() {
            return self.take_late(players, late, at);
        }
        self.players.append(&mut players);
        self.rank_players();
        Ok(())
    }

    /// Changes a player's details. Before the first round the list is sorted
    /// again; afterwards the starting number stays.
    pub fn update_player(&mut self, number: u32, mut player: Player) -> Result<(), Error> {
        player.name = player.name.trim().to_owned();
        if player.name.is_empty() {
            return Err(Error::EmptyName);
        }
        // Set with the prize table, not with the player's details.
        player.no_prize = self.player_mut(number)?.no_prize;
        *self.player_mut(number)? = player;
        if !self.started() {
            self.rank_players();
        }
        Ok(())
    }

    fn player_mut(&mut self, number: u32) -> Result<&mut Player, Error> {
        (number as usize)
            .checked_sub(1)
            .and_then(|i| self.players.get_mut(i))
            .ok_or(Error::NoSuchEntry)
    }

    pub fn remove_player(&mut self, number: u32) -> Result<(), Error> {
        if self.started() {
            return Err(Error::AlreadyStarted);
        }
        self.player_mut(number)?;
        self.players.remove(number as usize - 1);
        for player in &mut self.players {
            player.manual_order = player.manual_order.map(|n| n - u32::from(n > number));
        }
        let to: Vec<u32> = (1..=self.players.len() as u32 + 1)
            .map(|n| if n == number { 0 } else { n - u32::from(n > number) })
            .collect();
        self.desk.renumber(&to);
        Ok(())
    }

    pub fn round_robin_length(&self) -> u32 {
        let players = self.players.len() as u32;
        (players.saturating_sub(1) + players % 2) * self.cycles.max(1)
    }

    fn unfinished(&self) -> bool {
        self.rounds.iter().flat_map(|r| &r.boards).any(|b| b.result.is_none())
    }

    /// Every game needs a result. An adjourned one counts as a draw for the
    /// very next pairing only.
    fn ready_to_pair(&self) -> Result<(), Error> {
        if self.unfinished() {
            return Err(Error::MissingResults);
        }
        let older = &self.rounds[..self.rounds.len().saturating_sub(1)];
        if older.iter().flat_map(|r| &r.boards).any(|b| b.result == Some(GameResult::Adjourned)) {
            return Err(Error::Adjourned);
        }
        Ok(())
    }

    pub fn adjourned(&self) -> bool {
        self.rounds.iter().flat_map(|r| &r.boards).any(|b| b.result == Some(GameResult::Adjourned))
    }

    pub fn pair_next_round(&mut self) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        if self.players.len() < 2 {
            return Err(Error::TooFewPlayers);
        }
        self.ready_to_pair()?;
        if self.system == System::RoundRobin {
            self.rounds_planned = self.round_robin_length();
        }
        if self.rounds.len() as u32 >= self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        if self.rounds.is_empty() {
            self.accelerated_group = self.players.len().div_ceil(4) as u32 * 2;
            if self.system == System::Swiss {
                self.pairing_rules = PAIRING_RULES.to_owned();
            }
        }
        let asked: Vec<_> = self.players.iter().map(|p| p.requested.clone()).collect();
        self.bench_unseen();
        let round = match self.system {
            System::RoundRobin => self.round_robin_round(),
            System::Swiss => {
                let round = self.pair_around_presets();
                // Not having checked in is asked again if this round is undone.
                self.players.iter_mut().zip(asked).for_each(|(p, asked)| p.requested = asked);
                round?
            }
        };
        self.rounds.push(round);
        self.note_forbidding();
        Ok(())
    }

    /// The arbiter's own round, used when the engine finds no pairing or the
    /// regulations call for something else. Every player still in the event
    /// sits at exactly one board or has exactly one bye.
    pub fn pair_by_hand(&mut self, boards: &[(u32, u32)], byes: &[(u32, ByeType)]) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        self.ready_to_pair()?;
        if self.system == System::RoundRobin || self.rounds.len() as u32 >= self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        let mut seats = vec![0u32; self.players.len()];
        for &number in boards.iter().flat_map(|(w, b)| [w, b]).chain(byes.iter().map(|(n, _)| n)) {
            *(number as usize).checked_sub(1).and_then(|i| seats.get_mut(i)).ok_or(Error::BadRound)? += 1;
        }
        let mut round = Round::default();
        for (number, &seated) in (1..).zip(&seats) {
            match (seated, self.absence(number)) {
                (1, _) => {}
                (0, Some(bye)) => round.byes.push(bye),
                _ => return Err(Error::BadRound),
            }
        }
        round.boards = boards.iter().map(|&(white, black)| Board { white, black, result: None, manual: true, verified: None }).collect();
        round.byes.extend(byes.iter().map(|&(player, kind)| {
            let source = if kind == ByeType::Pairing { Source::Pairing } else { Source::Arbiter };
            Bye { player, kind, source, note: String::new() }
        }));
        self.rounds.push(round);
        Ok(())
    }

    /// Removes the last round so it can be paired again. What was entered for
    /// the players in it, absences and byes, is kept for the next pairing
    /// (S02 R03); games, results and the allocated bye go.
    pub fn delete_last_round(&mut self) {
        let round = self.paired();
        let Some(popped) = self.rounds.pop() else { return };
        self.desk.forget_round(round);
        for bye in popped.byes {
            // A withdrawal and a late entry are derived from the player.
            if bye.source != Source::Arbiter || bye.kind == ByeType::Pairing {
                continue;
            }
            let player = &mut self.players[bye.player as usize - 1];
            player.requested.insert(round, bye.kind);
            if !bye.note.is_empty() {
                player.request_notes.insert(round, bye.note);
            }
        }
    }

    /// Pairs the last round once more, as deleting it and pairing would.
    /// Refused while it holds a result, which would be lost.
    pub fn pair_again(&mut self) -> Result<(), Error> {
        if self.rounds.last().is_none_or(|r| r.boards.iter().any(|b| b.result.is_some())) {
            return Err(Error::HasResult);
        }
        let mut next = self.clone();
        next.delete_last_round();
        next.pair_next_round()?;
        *self = next;
        Ok(())
    }

    fn round_robin_round(&self) -> Round {
        let players = self.players.len() as u32;
        let cycle_length = players - 1 + players % 2;
        let index = self.rounds.len() as u32;
        let (cycle, step) = (index / cycle_length, index % cycle_length);
        let mut round = Round::default();
        for (white, black) in berger_round(players, step) {
            let Some(black) = black else {
                round.byes.push(Bye { player: white, kind: ByeType::Pairing, source: Source::Pairing, note: String::new() });
                continue;
            };
            // Every second cycle swaps the colours.
            let (white, black) = if cycle % 2 == 0 { (white, black) } else { (black, white) };
            let gone = |n: u32| self.absence(n).is_some();
            let result = match (gone(white), gone(black)) {
                (false, false) => None,
                (false, true) => Some(GameResult::WhiteForfeitWin),
                (true, false) => Some(GameResult::BlackForfeitWin),
                (true, true) => Some(GameResult::DoubleForfeit),
            };
            round.boards.push(Board { white, black, result, manual: false, verified: None });
        }
        round
    }

    /// Virtual points in halves for rounds 1 to `through` (C.04.7): the first
    /// half of the rounds is accelerated; the top group gets one point in the
    /// first half of those and half a point in the rest.
    pub(crate) fn acceleration(&self, through: u32) -> Vec<Vec<u32>> {
        if !self.accelerated || self.system != System::Swiss {
            return Vec::new();
        }
        let accelerated = self.rounds_planned.div_ceil(2);
        // A whole virtual point is worth a win, a half one half of that (C.04.7).
        let win = u32::from(self.scoring.win);
        let points: Vec<u32> = (1..=through)
            .map(|r| if r <= accelerated.div_ceil(2) { win } else if r <= accelerated { win / 2 } else { 0 })
            .collect();
        let group = self.accelerated_group as usize;
        (0..self.players.len()).map(|i| if i < group { points.clone() } else { Vec::new() }).collect()
    }

    /// What the engine is told besides the games played.
    fn constraints(&self, absent: Vec<(u32, ByeKind)>, clubs: bool) -> Constraints {
        let round = self.rounds.len() as u32 + 1;
        Constraints {
            absent,
            forbidden: self.forbidden_groups(round, clubs),
            acceleration: self.acceleration(round),
            points: self.scoring.pairing(),
        }
    }

    /// What the engine was given for the next round and what it answered, for
    /// whoever has to find out why. Players are numbers only.
    pub fn diagnostics(&self) -> String {
        let absent = (1..=self.players.len() as u32).filter_map(|n| self.absence(n)).map(|b| (b.player, self.bye_kind(b.kind))).collect();
        let constraints = self.constraints(absent, true);
        let history = self.histories();
        let first = if self.black_first { Color::Black } else { Color::White };
        let answer = match engine::pair_next(&history, &constraints, self.rounds_planned, first) {
            Ok(pairs) => format!("{} boards", pairs.len()),
            Err(error) => format!("{error:?}").replace(['\r', '\n'], " "),
        };
        format!("{}### engine: {answer}\n", op_pairing::report(&history, &constraints, self.rounds_planned, first))
    }

    /// The engine's round with `held` players left out, and whether the clubs
    /// had to be let meet to find one.
    fn swiss_round_without(&self, held: &[u32]) -> Result<(Round, bool), Error> {
        let numbers = 1..=self.players.len() as u32;
        let absent: Vec<Bye> = numbers.clone().filter_map(|n| self.absence(n)).collect();
        if held.is_empty() && self.players.len() - absent.len() < 2 {
            return Err(Error::TooFewPlayers);
        }
        let mut out: Vec<(u32, ByeKind)> = absent.iter().map(|b| (b.player, self.bye_kind(b.kind))).collect();
        out.extend(held.iter().map(|&n| (n, ByeKind::Zero)));
        if out.len() == self.players.len() {
            return Ok((Round { byes: absent, ..Round::default() }, false));
        }
        let mut constraints = self.constraints(out, true);
        let history = self.histories();
        let first = if self.black_first { Color::Black } else { Color::White };
        let mut answer = engine::pair_next(&history, &constraints, self.rounds_planned, first);
        let mut dropped = false;
        if matches!(answer, Err(op_pairing::Error::NoValidPairing(_))) && !self.club_groups_in(self.rounds.len() as u32 + 1).is_empty() {
            constraints = self.constraints(constraints.absent, false);
            answer = engine::pair_next(&history, &constraints, self.rounds_planned, first);
            dropped = answer.is_ok();
        }
        let pairs = answer
            .map_err(|error| match error {
                op_pairing::Error::NoValidPairing(_) => Error::NoValidPairing,
                // The engine refuses a field this large rather than run out of memory.
                op_pairing::Error::Engine(_) if self.players.len() > 4000 => Error::TooManyPlayers,
                op_pairing::Error::Engine(_) => Error::Engine,
            })?;
        let mut round = Round::default();
        for pair in pairs {
            match pair.black {
                Some(black) => round.boards.push(Board { white: pair.white, black, result: None, manual: false, verified: None }),
                None => round.byes.push(Bye { player: pair.white, kind: ByeType::Pairing, source: Source::Pairing, note: String::new() }),
            }
        }
        round.byes.extend(absent);
        Ok((round, dropped))
    }

    /// Colour preferences and floats as the engine saw them when it paired the
    /// round in play, or as it will see them for the next one. In starting order.
    pub fn checklist(&self) -> Vec<Check> {
        let open = |r: &Round| r.boards.iter().any(|b| b.result.is_none());
        let finished = self.rounds.iter().take_while(|r| !open(r)).count();
        let mut before = self.clone();
        before.rounds.truncate(finished);
        op_pairing::player_states(&before.histories(), self.rounds_planned, self.acceleration(self.rounds.len() as u32 + 1), self.scoring.pairing())
            .into_iter()
            .map(|s| Check {
                preference: match s.preference {
                    Some(Color::White) => "white",
                    Some(Color::Black) => "black",
                    None => "",
                },
                strength: match s.strength {
                    Strength::Absolute => "absolute",
                    Strength::Strong => "strong",
                    Strength::Mild => "mild",
                    Strength::None => "",
                },
                floats: s.floats.map(|f| match f {
                    Some(Float::Up) => "up",
                    Some(Float::Down) => "down",
                    None => "",
                }),
            })
            .collect()
    }

    /// A player's finished rounds, as the engine sees them.
    pub fn history(&self, number: u32) -> Vec<Played> {
        self.histories().swap_remove(number as usize - 1)
    }

    /// Every player's finished rounds, in one pass over the games. A board still
    /// without a result ends that player's history.
    pub fn histories(&self) -> Vec<Vec<Played>> {
        self.histories_with(Outcome::Draw)
    }

    /// As the standings count them: an adjourned game has brought nothing yet.
    pub(crate) fn scored_histories(&self) -> Vec<Vec<Played>> {
        self.histories_with(Outcome::Loss)
    }

    fn histories_with(&self, adjourned: Outcome) -> Vec<Vec<Played>> {
        let count = self.players.len();
        let mut histories: Vec<Vec<Played>> = vec![Vec::with_capacity(self.rounds.len()); count];
        let mut open = vec![false; count];
        for (index, round) in self.rounds.iter().enumerate() {
            for bye in &round.byes {
                let i = bye.player as usize - 1;
                // In a round robin the free round is not worth a point.
                let kind = if self.system == System::RoundRobin { ByeKind::Zero } else { self.bye_kind(bye.kind) };
                if !open[i] {
                    histories[i].push(Played::Bye(kind));
                }
            }
            for board in &round.boards {
                for (number, other, white) in [(board.white, board.black, true), (board.black, board.white, false)] {
                    let i = number as usize - 1;
                    let Some(result) = board.result else {
                        open[i] = true;
                        continue;
                    };
                    if !open[i] {
                        histories[i].push(Played::Game {
                            opponent: other,
                            color: if white { Color::White } else { Color::Black },
                            outcome: if result == GameResult::Adjourned { adjourned } else { result.outcome(white) },
                            forfeit: result.forfeit(),
                        });
                    }
                }
            }
            for (history, open) in histories.iter_mut().zip(&open) {
                if !open && history.len() == index {
                    history.push(Played::Bye(ByeKind::Zero));
                }
            }
        }
        histories
    }

    fn board_mut(&mut self, round: usize, board: usize) -> Result<&mut Board, Error> {
        self.rounds
            .get_mut(round)
            .and_then(|r| r.boards.get_mut(board))
            .ok_or(Error::NoSuchEntry)
    }

    pub fn set_result(&mut self, round: usize, board: usize, result: Option<GameResult>) -> Result<(), Error> {
        let board = self.board_mut(round, board)?;
        if board.result != result {
            board.verified = None;
        }
        board.result = result;
        Ok(())
    }

    pub fn swap_colors(&mut self, round: usize, board: usize) -> Result<(), Error> {
        let board = self.board_mut(round, board)?;
        if board.result.is_some() {
            return Err(Error::HasResult);
        }
        std::mem::swap(&mut board.white, &mut board.black);
        board.manual = true;
        Ok(())
    }

    /// Notes how the blind check of one game came out.
    pub fn verify_result(&mut self, round: usize, board: usize, matched: bool) -> Result<(), Error> {
        self.board_mut(round, board)?.verified = Some(matched);
        Ok(())
    }

    /// The score sheet was right: its result replaces the one entered, and the
    /// game is checked. One change, so one step back.
    pub fn correct_result(&mut self, round: usize, board: usize, result: GameResult) -> Result<(), Error> {
        let board = self.board_mut(round, board)?;
        board.result = Some(result);
        board.verified = Some(true);
        Ok(())
    }

    /// The game was played with the other colors (players at the wrong board
    /// or seats): the two trade sides and each keeps the result they got.
    pub fn flip_colors(&mut self, round: usize, board: usize) -> Result<(), Error> {
        use GameResult::*;
        let board = self.board_mut(round, board)?;
        std::mem::swap(&mut board.white, &mut board.black);
        board.result = board.result.map(|result| match result {
            WhiteWins => BlackWins,
            BlackWins => WhiteWins,
            WhiteForfeitWin => BlackForfeitWin,
            BlackForfeitWin => WhiteForfeitWin,
            WhiteWinUnrated => BlackWinUnrated,
            BlackWinUnrated => WhiteWinUnrated,
            HalfZero => ZeroHalf,
            ZeroHalf => HalfZero,
            same @ (Draw | DrawUnrated | DoubleForfeit | ZeroZero | Adjourned) => same,
        });
        board.manual = true;
        board.verified = None;
        Ok(())
    }

    /// Manual pairing: two players of the last round trade places, whether each
    /// sits at a board or has a bye.
    pub fn swap_players(&mut self, a: u32, b: u32) -> Result<(), Error> {
        let round = self.rounds.last_mut().ok_or(Error::NoSuchEntry)?;
        let seated = |n: u32| {
            round.boards.iter().any(|x| x.white == n || x.black == n) || round.byes.iter().any(|x| x.player == n)
        };
        if a == b || !seated(a) || !seated(b) {
            return Err(Error::NoSuchEntry);
        }
        let played = |x: &Board| x.result.is_some() && [x.white, x.black].iter().any(|n| *n == a || *n == b);
        if round.boards.iter().any(played) {
            return Err(Error::HasResult);
        }
        let swap = |n: &mut u32| {
            let changed = *n == a || *n == b;
            if *n == a {
                *n = b;
            } else if *n == b {
                *n = a;
            }
            changed
        };
        for board in &mut round.boards {
            let white = swap(&mut board.white);
            let black = swap(&mut board.black);
            board.manual |= white || black;
        }
        for bye in &mut round.byes {
            swap(&mut bye.player);
        }
        Ok(())
    }

    /// Whether these two already played each other before `round`.
    pub fn met_before(&self, round: usize, a: u32, b: u32) -> bool {
        self.rounds.iter().take(round).flat_map(|r| &r.boards).any(|x| {
            ((x.white == a && x.black == b) || (x.white == b && x.black == a))
                && !x.result.is_some_and(GameResult::forfeit)
        })
    }
}

/// One round of the Berger table as (white, black); `None` is the free round.
fn berger_round(players: u32, round: u32) -> Vec<(u32, Option<u32>)> {
    let size = players + players % 2;
    let cycle = size - 1;
    // The player paired with the fixed last number moves by half a cycle each round.
    let pivot = (round * (size / 2)) % cycle;
    let mut pairs = Vec::with_capacity(size as usize / 2);
    pairs.push(if round % 2 == 0 { (pivot, cycle) } else { (cycle, pivot) });
    for step in 1..size / 2 {
        pairs.push(((pivot + step) % cycle, (pivot + cycle - step) % cycle));
    }
    pairs
        .into_iter()
        .map(|(white, black)| {
            let (white, black) = (white + 1, black + 1);
            if white > players {
                (black, None)
            } else if black > players {
                (white, None)
            } else {
                (white, Some(black))
            }
        })
        .collect()
}
