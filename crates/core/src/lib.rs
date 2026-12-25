//! The tournament itself: players, rounds, results. No UI and no file access,
//! so all of it is testable.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod adjust;
pub mod categories;
pub mod checklist;
pub mod pair_options;
pub mod engine;
pub mod fide;
pub mod federation;
pub mod filing;
pub mod exchange;
mod byes;
pub mod checks;
pub mod checker;
pub mod generator;
pub mod stats;
pub mod numbers;
pub mod office;
pub mod online;
mod pairing;
pub mod phone;
pub mod sample;
pub mod screen;
mod results;
mod round;
mod regional;
pub use regional::{Discipline, PinyinDoubt};
pub use round::Round;
mod robin;
mod roster;
pub mod knockout;
mod double;
mod round_state;
mod pairing_trace;
mod form;
mod history;
mod pinyin;
pub mod prizes;
pub mod organize;
pub mod pgn;
mod publish;
pub mod ratings;
pub mod reports;
pub mod standings;
pub mod team;
pub mod trf;
mod view;
pub use pairing_trace::{set_recording, Candidate, Explanation, Manual, Side, PairingTrace, ScoreGroup, Seen, TraceBoard, TraceBye, WhyNot};
pub use round_state::{Publication, PublishedBy, RoundState};
pub use byes::{ByeRules, Reason, Entry, Exception, Repair, Score, Source};
pub use publish::{file_name, RESULTS_PAGE};
pub use pinyin::latin_name;
pub use trf::{TrfCheck, TrfError};
pub use history::{Change, Delta, History, Item, Listed, Seg, Stamp, Step, Warning};
pub mod shelf;
pub mod signup;
pub use organize::split::{SplitBy, SplitPlan};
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

mod result_kind;
pub use result_kind::GameResult;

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
    /// The name in Latin letters ("Surname, Given"), for reports, when `name` is written otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub latin_name: String,
    /// The name in Chinese (S33), when `name` is written otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub local_name: String,
    /// Where `latin_name` came from: "fide", "auto" or "manual".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub latin_source: String,
    /// Characters of an automatic spelling that are read two ways, to confirm.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub latin_doubt: Vec<PinyinDoubt>,
    /// School year and player grade (级位), free text (S33).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub grade: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub level: String,
    pub rating: Option<u32>,
    pub fide_id: Option<u64>,
    pub title: String,
    /// Three-letter federation code.
    pub federation: String,
    pub birth: String,
    /// Swiss-Manager's Type, e.g. "U14"; empty is worked out from the birth year.
    #[serde(rename = "type", skip_serializing_if = "String::is_empty")]
    pub player_type: String,
    /// Swiss-Manager's Group, free text.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The rating the event was entered with, kept when a later list changes
    /// `rating` after round 1; rating categories go by it. 0 is unrated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_rating: Option<u32>,
    pub sex: String,
    pub club: String,
    /// S34: what stood as a federation (Q45), a namesake's mark (P48), the published id (5.2).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub region: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub public_id: String,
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
    /// Of a player who registered (S21).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signup: Option<Box<signup::Signup>>,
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
    /// chess-results' own number (S11 R73): matches a list read again, never published.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub uid: String,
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
    /// Arena and national titles count as none. The one- and two-letter codes are those of TRF reports.
    pub(crate) fn title_place(title: &str) -> u8 {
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
    /// Tells events apart through renames and between computers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Made up by the random generator (S19): never published.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    /// Finished with and read only until taken out again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// When it was put in the recycle bin, in milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed: Option<u64>,
    /// The format of the file it came from, where newer than this program's.
    #[serde(default, skip_serializing_if = "shelf::current_format")]
    pub format: u32,
    /// The events of one occasion carry one name here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    pub name: String,
    pub info: Info,
    /// The game played (S33); only the wording and notes differ for now.
    #[serde(skip_serializing_if = "Discipline::is_chess")]
    pub discipline: Discipline,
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
    /// It was drawn in the pairing window, which is said above the pairings.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub colour_drawn: bool,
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
    /// Results sent from phones, and who may send them (S28).
    #[serde(skip_serializing_if = "phone::Phone::is_unused")]
    pub phone: phone::Phone,
    /// What players are asked when they register.
    pub form: Form,
    pub card: Card,
    #[serde(skip_serializing_if = "checklist::Checklist::is_unused")]
    pub checklist: checklist::Checklist,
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
    #[serde(skip_serializing_if = "categories::Categories::is_default")]
    pub categories: categories::Categories,
    /// Manual pairing, forbidden meetings and their record (S04).
    pub desk: adjust::Desk,
    /// How the starting numbers are given, and late entries (S07).
    #[serde(skip_serializing_if = "numbers::Numbering::is_default")]
    pub numbering: numbers::Numbering,
    /// Which rating the event is played on, and the lists it was taken from.
    #[serde(skip_serializing_if = "ratings::RatingRules::is_default")]
    pub rating_rules: ratings::RatingRules,
    /// See `robin.rs`; off for events saved before it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swap_last: bool,
    /// A double Swiss: see `double.rs`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub two_games: bool,
    /// Groups and a bracket, or a bracket alone: see `knockout.rs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knockout: Option<Box<knockout::Knockout>>,
    /// Teams, lineups and matches of a team event (S15).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teams: Option<Box<team::TeamEvent>>,
    /// Report details and publication (S17, S18).
    #[serde(skip_serializing_if = "office::Office::is_default")]
    pub office: office::Office,
    #[serde(skip_serializing_if = "signup::Intake::is_default")]
    pub intake: signup::Intake,
    #[serde(skip_serializing_if = "filing::Filing::is_default")]
    pub filing: filing::Filing,
    /// Set only while a round is paired with players not yet checked in.
    #[serde(skip)]
    pub(crate) pair_unseen: bool,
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
    /// An assistant arbiter without a name, a range of tables or a code of their own.
    BadDeputy,
    /// Reports that disagree are taken by keying in the result.
    NeedsCheck,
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
    /// Registration has closed.
    Closed,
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
    /// Acceleration cannot be switched on once round 1 is paired.
    AccelerationLate,
    /// The arbiter cancelled the pairing while it ran.
    PairingStopped,
    /// The accelerated group is odd or larger than the field.
    AccelerationGroup,
    /// More rounds than the players can be paired for.
    TooManyRounds,
    /// Such a change needs a reason.
    NeedReason,
    /// Publishing waits for the review that the event asks for.
    NeedReview,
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
    /// An archived event is read only (S14).
    Archived,
    /// An Excel 97–2003 file (S11).
    OldExcel,
    /// Written by a later version of the program: read only (S14).
    NewerFormat,
    /// The name typed to delete for good does not match.
    NotConfirmed,
    /// A lineup puts a player above one who stands higher in the team.
    LineupOrder,
    /// A lineup names someone who is not in the team, is away or sits twice.
    LineupPlayer,
    /// The board order is fixed once round 1 is paired.
    OrderLocked,
    TooFewTeams,
    /// Drawn numbers that are not one each, from 1 up.
    BadDraw,
    /// Groups and qualifiers that the players cannot fill.
    BadGroups,
    /// Places in a group are level and decide who goes through.
    GroupTie,
    /// Boards of a team event are changed through the lineups.
    TeamEvent,
}

impl Tournament {
    pub fn new(name: &str, system: System, rounds_planned: u32) -> Self {
        Tournament {
            name: name.trim().to_owned(),
            system,
            rounds_planned,
            cycles: 1,
            swap_last: system == System::RoundRobin,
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
}
