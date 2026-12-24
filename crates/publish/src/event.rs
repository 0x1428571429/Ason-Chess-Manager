//! `open-pairing.share`, version 3.

use std::collections::BTreeSet;

use op_core::{ByeType, GameResult, System, Tournament};
use serde::Serialize;

pub const FORMAT: &str = "open-pairing.share";
pub const VERSION: u32 = 3;

/// What the event itself does not know: who it is on the web, and what the
/// organizer decided about publishing it.
pub struct Publication {
    pub id: String,
    /// Higher each time something new is published under this id.
    pub revision: u64,
    /// UTC, as `2026-12-24T07:17:32Z`.
    pub updated_at: String,
    /// One per player, in starting order. Never changed and never given to
    /// someone else, while starting numbers move when players are added.
    pub player_ids: Vec<u32>,
    /// Ids of players who are published without anything that identifies them.
    pub hidden: BTreeSet<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not one different id for every player.
    PlayerIds,
    BadId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Scheduled,
    Ongoing,
    /// Every planned round has every result. A result can still be corrected.
    Finished,
    Cancelled,
    /// Taken down: the file holds nothing else about the event.
    Withdrawn,
}

/// Every field is written out here, so that a new field in the tournament is
/// never published by accident. A field without a value is left out: there is
/// no `null` and no empty text.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub format: &'static str,
    pub version: u32,
    pub id: String,
    pub revision: u64,
    pub updated_at: String,
    pub status: Status,
    #[serde(flatten)]
    pub details: Option<Details>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organizer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_control: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prizes: Option<String>,
    pub system: System,
    pub rounds_planned: u32,
    pub players: Vec<Player>,
    pub rounds: Vec<Round>,
    pub tie_breaks: Vec<String>,
    pub standings: Vec<Standing>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: u32,
    /// The starting number.
    pub number: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latin_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fide_id: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    pub number: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    pub boards: Vec<Board>,
    pub byes: Vec<Bye>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    /// The number on the table, which is not always the place in the list.
    pub table: u32,
    pub white: u32,
    pub black: u32,
    /// Points before this round.
    pub white_points: f64,
    pub black_points: f64,
    /// Left out while the game is not over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<GameResult>,
}

#[derive(Debug, Serialize)]
pub struct Bye {
    pub player: u32,
    pub kind: ByeType,
}

#[derive(Debug, Serialize)]
pub struct Standing {
    pub rank: u32,
    pub player: u32,
    pub points: f64,
    /// In the order of `tieBreaks`.
    pub values: Vec<f64>,
}

fn text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// `2026-10-01`, also from `2026/10/01`. Anything else is not published: the
/// app should never have to guess what a date means.
fn date(value: &str) -> Option<String> {
    let parts: Vec<&str> = value.trim().split(['-', '/']).collect();
    let [y, m, d] = parts[..] else { return None };
    let digits = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(y, 4) && digits(m, 2) && digits(d, 2)) {
        return None;
    }
    let (year, month, day): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return None,
    };
    (1..=days).contains(&day).then(|| format!("{y}-{m}-{d}"))
}

/// A letter, then 15 to 63 letters or digits. The letter keeps it apart from
/// the all-digit ids of other sources; the length keeps it from being guessed.
pub fn valid_id(id: &str) -> bool {
    (16..=64).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// 26 characters, about 125 random bits.
pub fn new_id() -> Result<String, getrandom::Error> {
    // 32 characters, so that every one is as likely; no i, l, o or u.
    const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstvwxyz0123456789";
    let mut bytes = [0u8; 26];
    getrandom::fill(&mut bytes)?;
    Ok(bytes
        .iter()
        .enumerate()
        // The first 16 are letters.
        .map(|(i, b)| LETTERS[usize::from(b % if i == 0 { 16 } else { 32 })] as char)
        .collect())
}

fn status(t: &Tournament) -> Status {
    if t.cancelled {
        return Status::Cancelled;
    }
    if t.rounds.is_empty() {
        return Status::Scheduled;
    }
    let over = |r: &op_core::Round| r.boards.iter().all(|b| b.result.is_some_and(|x| x != GameResult::Adjourned));
    if t.rounds.len() as u32 >= t.rounds_planned && t.rounds.iter().all(over) {
        Status::Finished
    } else {
        Status::Ongoing
    }
}

impl Event {
    pub fn new(t: &Tournament, p: &Publication) -> Result<Self, Error> {
        if !valid_id(&p.id) {
            return Err(Error::BadId);
        }
        let ids = &p.player_ids;
        if ids.len() != t.players.len() || ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(Error::PlayerIds);
        }
        let id = |number: u32| ids[number as usize - 1];
        let taken = t.round_points();
        let before = |number: u32, round: usize| taken[number as usize - 1].iter().take(round).sum::<f64>();
        // A date that cannot be read leaves its own round without one.
        let dates: Vec<Option<String>> = t.info.round_dates.split(',').map(date).collect();
        let tie_breaks: Vec<String> = t.tie_break_list().iter().map(|s| s.label()).collect();

        let players = t
            .players
            .iter()
            .enumerate()
            .map(|(i, player)| {
                let hidden = p.hidden.contains(&ids[i]);
                let shown = |value: &str| if hidden { None } else { text(value) };
                Player {
                    id: ids[i],
                    number: i as u32 + 1,
                    hidden,
                    name: shown(&player.name),
                    latin_name: shown(&player.latin_name),
                    title: shown(&player.title),
                    // A rating or a FIDE ID leads back to the name.
                    rating: player.rating.filter(|_| !hidden),
                    federation: shown(&player.federation),
                    fide_id: player.fide_id.filter(|_| !hidden),
                }
            })
            .collect();
        let rounds = t
            .rounds
            .iter()
            .enumerate()
            .map(|(r, round)| Round {
                number: r as u32 + 1,
                date: dates.get(r).cloned().flatten(),
                boards: round
                    .boards
                    .iter()
                    .enumerate()
                    .map(|(b, board)| Board {
                        table: round.board_number(b),
                        white: id(board.white),
                        black: id(board.black),
                        white_points: before(board.white, r),
                        black_points: before(board.black, r),
                        result: board.result,
                    })
                    .collect(),
                // Not the arbiter's note: it can say why someone was away.
                byes: round.byes.iter().map(|b| Bye { player: id(b.player), kind: b.kind }).collect(),
            })
            .collect();
        let standings = t
            .standings()
            .into_iter()
            .map(|s| Standing {
                rank: s.rank,
                player: id(s.number),
                points: s.points,
                values: s.values.into_iter().take(tie_breaks.len()).collect(),
            })
            .collect();
        Ok(Event {
            format: FORMAT,
            version: VERSION,
            id: p.id.clone(),
            revision: p.revision,
            updated_at: p.updated_at.clone(),
            status: status(t),
            details: Some(Details {
                name: t.name.trim().to_owned(),
                organizer: text(&t.info.organizer),
                city: text(&t.info.city),
                federation: text(&t.info.federation),
                start_date: date(&t.info.start_date),
                end_date: date(&t.info.end_date),
                time_control: text(&t.info.time_control),
                prizes: text(&t.info.prizes),
                system: t.system,
                rounds_planned: t.rounds_planned,
                players,
                rounds,
                tie_breaks,
                standings,
            }),
        })
    }

    /// What replaces an event that was taken down.
    pub fn withdrawn(id: &str, revision: u64, updated_at: &str) -> Result<Self, Error> {
        if !valid_id(id) {
            return Err(Error::BadId);
        }
        Ok(Event {
            format: FORMAT,
            version: VERSION,
            id: id.to_owned(),
            revision,
            updated_at: updated_at.to_owned(),
            status: Status::Withdrawn,
            details: None,
        })
    }

    pub fn json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("only plain values")
    }
}
