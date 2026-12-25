//! What is sent: fields are listed one by one, so that a new field of a player
//! is never published by accident. Contacts, notes, tags, full dates of birth
//! are not among them.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::office::quality::{consented, minor};
use crate::office::Version;
use crate::Scoring;
use crate::reports::birth_year;
use crate::{Player, RoundState, Tournament};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub title: String,
    pub group: String,
    pub city: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub organizer: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arbiter: String,
    pub start_date: String,
    pub end_date: String,
    pub time_control: String,
    pub system: String,
    pub rounds: u32,
    pub tie_breaks: Vec<String>,
    /// "notStarted", "inProgress", "finished" or "cancelled" (S34).
    #[serde(default)]
    pub stage: String,
    /// Points for a win, draw and loss where they are not 1, ½, 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scoring: Option<[f64; 3]>,
    /// Contacts and prize money, which have no place in a title.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notice: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fide_event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_fide: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_national: Option<bool>,
    /// `yyyy-mm-dd hh:mm` a round, separated by commas.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub round_dates: String,
    /// "pair" where two people play each game.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entrant_type: String,
    /// What the codes of the group column stand for.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub group_notes: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entrant {
    pub number: u32,
    pub name: String,
    pub title: String,
    pub fide_id: Option<u64>,
    pub federation: String,
    pub rating: Option<u32>,
    pub club: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub birth_year: Option<i32>,
    /// For the publication data (S34 5.2), which other programs read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub public_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_local: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub national_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub national_category: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sex: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withdrawn: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub board: u32,
    pub white: u32,
    pub black: u32,
    /// The result as `GameResult` is written; nothing while it is being played.
    pub result: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sat {
    pub player: u32,
    pub kind: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paired {
    pub round: u32,
    pub games: Vec<Game>,
    pub byes: Vec<Sat>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub rank: u32,
    pub number: u32,
    pub points: f64,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub round: u32,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// The last published round, 0 before the first.
    pub round: u32,
    /// Games of that round with a result.
    pub recorded: u32,
    pub finished: bool,
}

/// Which rounds were paired with which versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub from: u32,
    pub to: u32,
    pub program: String,
    pub engine: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub internal_id: String,
    pub info: Info,
    pub players: Vec<Entrant>,
    pub rounds: Vec<Paired>,
    /// After every round with all its results, however late first published.
    pub standings: Vec<Table>,
    pub status: Status,
    pub source: Vec<Used>,
    pub corrections: Vec<Correction>,
    pub chess_results: String,
    /// Set by `seal`: the order of sending, the time and the checksum.
    #[serde(default)]
    pub seq: u64,
    #[serde(default)]
    pub sent_at: u64,
    #[serde(default)]
    pub checksum: String,
}

fn zero(n: &u64) -> bool { *n == 0 }  #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Correction {
    pub round: u32,
    pub reason: String,
    /// Of a published result that was changed (S34 T-Q-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<u32>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub old: Value,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub new: Value,
    #[serde(default, skip_serializing_if = "zero")]
    pub at: u64,
}

/// FNV-1a, enough to notice damage; it is no signature.
fn fnv(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

impl Snapshot {
    /// The sum of what it says, not of when it was sent.
    pub fn digest(&self) -> String {
        let mut content = self.clone();
        (content.seq, content.sent_at, content.checksum) = (0, 0, String::new());
        fnv(&serde_json::to_string(&content).unwrap_or_default())
    }

    pub fn seal(&mut self, seq: u64, at: u64) {
        (self.seq, self.sent_at, self.checksum) = (seq, at, self.digest());
    }
}

fn initials(name: &str) -> String {
    let (surname, given) = match name.split_once(',') {
        Some((s, g)) => (s.trim(), g.trim()),
        None => match name.split_once(' ') {
            Some((s, g)) => (s.trim(), g.trim()),
            // A name in Chinese characters: the first is the surname.
            None => {
                let surname = crate::pinyin::surname(name);
                return if surname.is_empty() { String::new() } else { format!("{surname}*") };
            }
        },
    };
    match given.chars().next() {
        Some(first) => format!("{surname}, {first}."),
        None => surname.to_owned(),
    }
}

impl Tournament {
    fn entrant(&self, number: u32, p: &Player) -> Entrant {
        let online = &self.office.online;
        let born = birth_year(&p.birth);
        let minor = minor(&p.birth, &self.info.start_date);
        let hidden = online.minor_initials && minor && !consented(p);
        let name = match () {
            () if hidden => initials(&p.name),
            () if online.both_names => p.shown_name("both"),
            () => p.name.clone(),
        };
        Entrant {
            number,
            name: match p.mark.as_str() {
                "" => name,
                "*" => format!("{name}*"),
                mark => format!("{name} ({mark})"),
            },
            title: p.title.clone(),
            fide_id: p.fide_id,
            federation: p.federation.clone(),
            rating: p.rating,
            club: p.club.clone(),
            birth_year: born.filter(|_| online.birth_year),
            public_id: p.public_id.clone(),
            name_local: if hidden { String::new() } else { p.local_name.clone() },
            national_id: if hidden { String::new() } else { p.national_id.clone() },
            national_category: p.level.clone(),
            // Of a minor nothing more is said without consent.
            sex: if minor && !consented(p) { String::new() } else { p.sex.to_lowercase() },
            withdrawn: p.withdrawn_from_round.is_some(),
        }
    }

    pub(crate) fn versions_used(&self) -> Vec<Used> {
        let mut used: Vec<Used> = Vec::new();
        for (&round, Version { program, engine }) in &self.office.round_versions {
            match used.last_mut() {
                Some(last) if &last.program == program && &last.engine == engine && last.to + 1 == round => last.to = round,
                _ => used.push(Used { from: round, to: round, program: program.clone(), engine: engine.clone() }),
            }
        }
        used
    }

    /// Keeps, with the event, each published result that is about to change.
    pub(crate) fn note_corrections(&mut self, before: &Snapshot, reason: &str, at: u64) {
        let mut noted = Vec::new();
        for round in &self.snapshot().rounds {
            let Some(then) = before.rounds.iter().find(|r| r.round == round.round) else { continue };
            for game in &round.games {
                let same = |g: &&Game| (g.white, g.black) == (game.white, game.black);
                let Some(old) = then.games.iter().find(same).filter(|old| !old.result.is_null() && old.result != game.result) else { continue };
                // A publication tried again records it once.
                let last = self.office.quality.corrections.iter().rev().find(|c| (c.round, c.board) == (round.round, Some(game.board)));
                if last.is_some_and(|c| c.old == old.result && c.new == game.result) {
                    continue;
                }
                noted.push(Correction { round: round.round, reason: reason.trim().to_owned(), board: Some(game.board), old: old.result.clone(), new: game.result.clone(), at });
            }
        }
        self.office.quality.corrections.extend(noted);
    }

    /// Gives every player the number that stays theirs, once published. Merged
    /// events can bring one number twice; the later player gets a new one.
    pub(crate) fn number_players(&mut self) {
        let taken = |p: &Player| p.public_id.strip_prefix('p').and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
        let mut last = self.players.iter().map(taken).max().unwrap_or(0);
        let mut seen = std::collections::BTreeSet::new();
        for p in &mut self.players {
            if p.public_id.is_empty() || !seen.insert(p.public_id.clone()) {
                last += 1;
                p.public_id = format!("p{last}");
                seen.insert(p.public_id.clone());
            }
        }
    }

    /// The event as it may be shown: drafts are left out.
    pub fn snapshot(&self) -> Snapshot {
        let published = |n: u32| self.round_state(n) >= RoundState::Published;
        let complete = |n: u32| self.round_state(n) == RoundState::Complete;
        let rounds: Vec<Paired> = self
            .rounds
            .iter()
            .enumerate()
            .filter(|(i, _)| published(*i as u32 + 1))
            .map(|(i, r)| Paired {
                round: i as u32 + 1,
                games: r.boards.iter().enumerate().map(|(b, g)| Game { board: b as u32 + 1, white: g.white, black: g.black, result: json!(g.result) }).collect(),
                byes: r.byes.iter().map(|b| Sat { player: b.player, kind: json!(b.kind) }).collect(),
            })
            .collect();
        let standings = (1..=self.rounds.len() as u32)
            .filter(|&n| complete(n))
            .map(|n| Table {
                round: n,
                places: self.standings_after(n).into_iter().map(|s| Place { rank: s.rank, number: s.number, points: s.points, values: s.values }).collect(),
            })
            .collect();
        let status = Status {
            round: rounds.last().map_or(0, |r| r.round),
            recorded: rounds.last().map_or(0, |r| r.games.iter().filter(|g| !g.result.is_null()).count() as u32),
            finished: self.rounds_planned > 0 && self.rounds.len() as u32 >= self.rounds_planned && (1..=self.rounds.len() as u32).all(complete),
        };
        let corrections = self
            .desk
            .log
            .iter()
            .filter(|c| !c.reason.is_empty() && published(c.round))
            .map(|c| Correction { round: c.round, reason: c.reason.clone(), board: None, old: Value::Null, new: Value::Null, at: 0 })
            .chain(self.office.quality.corrections.iter().cloned())
            .collect();
        Snapshot {
            internal_id: self.id.clone(),
            info: Info {
                title: self.public_title(),
                group: self.group.clone(),
                city: self.info.city.clone(),
                organizer: self.info.organizer.clone(),
                arbiter: self.info.arbiter.clone(),
                start_date: self.info.start_date.clone(),
                end_date: self.info.end_date.clone(),
                time_control: self.info.time_control.clone(),
                system: json!(self.system).as_str().unwrap_or_default().to_owned(),
                rounds: self.rounds_planned,
                tie_breaks: self.tie_break_list().iter().map(|s| s.label()).collect(),
                stage: match () {
                    _ if self.cancelled => "cancelled",
                    _ if self.office.quality.finished => "finished",
                    _ if self.rounds.is_empty() => "notStarted",
                    _ => "inProgress",
                }
                .to_owned(),
                scoring: (self.scoring != Scoring::default()).then(|| [self.scoring.win, self.scoring.draw, self.scoring.loss].map(|h| f64::from(h) / 2.0)),
                notice: self.office.quality.notice.clone(),
                fide_event: self.office.fide_event.clone(),
                rated_fide: self.office.rated_fide,
                rated_national: self.office.rated_national,
                round_dates: self.info.round_dates.clone(),
                entrant_type: if self.office.quality.pairs { "pair".into() } else { String::new() },
                group_notes: self.office.quality.group_notes.clone(),
            },
            players: self.players.iter().enumerate().map(|(i, p)| self.entrant(i as u32 + 1, p)).collect(),
            rounds,
            standings,
            status,
            source: self.versions_used(),
            corrections,
            chess_results: if self.office.chess_results_for == self.id { self.office.chess_results.clone() } else { String::new() },
            seq: 0,
            sent_at: 0,
            checksum: String::new(),
        }
    }
}
