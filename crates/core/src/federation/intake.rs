//! What comes in: the report read, its players matched to members, games seen
//! twice, and the officer's decision.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::{Book, Member};
use crate::{GameResult, Tournament};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    Pending,
    Accepted,
    Rejected,
    Rated,
}

/// A player as the report names one, and the member it was found to be.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reported {
    pub number: u32,
    pub name: String,
    pub fide_id: Option<u64>,
    pub birth: String,
    pub national_id: Option<String>,
}

/// A game played and counted: starting numbers, white first, and white's and
/// black's points.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Game {
    pub round: u32,
    pub white: u32,
    pub black: u32,
    pub points: (f64, f64),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Submission {
    pub id: u32,
    pub period: String,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub submitted_by: String,
    pub submitted_at: String,
    pub status: Status,
    pub review_note: String,
    pub players: Vec<Reported>,
    pub games: Vec<Game>,
}

/// A game found in two reports.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Twice {
    pub submission: u32,
    pub other: u32,
    pub round: u32,
    pub white: String,
    pub black: String,
}

fn rated(result: GameResult) -> Option<(f64, f64)> {
    use GameResult::*;
    Some(match result {
        WhiteWins => (1.0, 0.0),
        Draw => (0.5, 0.5),
        BlackWins => (0.0, 1.0),
        HalfZero => (0.5, 0.0),
        ZeroHalf => (0.0, 0.5),
        ZeroZero => (0.0, 0.0),
        WhiteForfeitWin | BlackForfeitWin | DoubleForfeit | WhiteWinUnrated | DrawUnrated | BlackWinUnrated | Adjourned => return None,
    })
}

fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn year(birth: &str) -> &str {
    birth.get(..4).unwrap_or("")
}

impl Book {
    /// The member a player is: by the national ID the sender gave, then the
    /// FIDE ID, then a name and birth year only one member has.
    fn matched(&self, player: &Reported, given: Option<&String>) -> Option<String> {
        if let Some(id) = given.filter(|id| self.members.iter().any(|m| m.national_id == **id)) {
            return Some(id.clone());
        }
        if let Some(m) = player.fide_id.and_then(|f| self.members.iter().find(|m| m.fide_id == Some(f))) {
            return Some(m.national_id.clone());
        }
        let name = plain(&player.name);
        let mut same = self.members.iter().filter(|m| plain(&m.name) == name && !year(&m.birth).is_empty() && year(&m.birth) == year(&player.birth));
        match (same.next(), same.next()) {
            (Some(m), None) => Some(m.national_id.clone()),
            _ => None,
        }
    }

    pub(super) fn upload(&mut self, period: &str, trf: &str, ids: &BTreeMap<String, String>, by: &str, at: &str) -> Result<u32, &'static str> {
        self.open(period)?;
        let event = Tournament::from_trf(trf).map_err(|_| "badFile")?;
        let players = event
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let number = i as u32 + 1;
                let mut reported = Reported { number, name: p.name.clone(), fide_id: p.fide_id, birth: p.birth.replace('/', "-"), national_id: None };
                reported.national_id = self.matched(&reported, ids.get(&number.to_string()));
                reported
            })
            .collect();
        let games = event
            .rounds
            .iter()
            .enumerate()
            .flat_map(|(r, round)| {
                round.boards.iter().filter_map(move |b| {
                    let points = rated(b.result?)?;
                    Some(Game { round: r as u32 + 1, white: b.white, black: b.black, points })
                })
            })
            .collect();
        self.next_id += 1;
        let date = |d: &str| d.replace('/', "-");
        self.submissions.push(Submission {
            id: self.next_id,
            period: period.to_owned(),
            name: event.name.clone(),
            start_date: date(&event.info.start_date),
            end_date: date(&event.info.end_date),
            submitted_by: by.to_owned(),
            submitted_at: at.to_owned(),
            status: Status::Pending,
            review_note: String::new(),
            players,
            games,
        });
        Ok(self.next_id)
    }

    fn submission(&mut self, id: u32) -> Result<&mut Submission, &'static str> {
        let found = self.submissions.iter_mut().find(|s| s.id == id).ok_or("fedNoSubmission")?;
        if found.status == Status::Rated {
            return Err("fedPeriodLocked");
        }
        Ok(found)
    }

    pub(super) fn assign(&mut self, submission: u32, number: u32, national_id: &str) -> Result<(), &'static str> {
        if !self.members.iter().any(|m| m.national_id == national_id) {
            return Err("fedNoMember");
        }
        let player = self.submission(submission)?.players.iter_mut().find(|p| p.number == number).ok_or("fedNoMember")?;
        player.national_id = Some(national_id.to_owned());
        Ok(())
    }

    pub(super) fn new_member(&mut self, submission: u32, number: u32, national_id: &str) -> Result<(), &'static str> {
        let national_id = national_id.trim().to_owned();
        if national_id.is_empty() || self.members.iter().any(|m| m.national_id == national_id) {
            return Err("fedIdTaken");
        }
        let player = self.submission(submission)?.players.iter_mut().find(|p| p.number == number).ok_or("fedNoMember")?;
        player.national_id = Some(national_id.clone());
        let member = Member { national_id, fide_id: player.fide_id, name: player.name.clone(), birth: player.birth.clone(), ..Member::default() };
        self.members.push(member);
        Ok(())
    }

    pub(super) fn review(&mut self, id: u32, status: Status, note: &str) -> Result<(), &'static str> {
        let found = self.submission(id)?;
        found.status = status;
        found.review_note = note.to_owned();
        Ok(())
    }

    /// Games of a period's reports that another report of it has too: the same
    /// two people, colours and result, in events whose days overlap.
    pub(super) fn twice(&self, period: &str) -> Vec<Twice> {
        let mut seen: HashMap<(String, String, u64), Vec<&Submission>> = HashMap::new();
        let mut found = Vec::new();
        for s in self.submissions.iter().filter(|s| s.period == period && s.status != Status::Rejected) {
            let who = |n: u32| {
                s.players.get((n as usize).wrapping_sub(1)).map_or_else(String::new, |p| {
                    p.national_id.clone().unwrap_or_else(|| format!("?{} {}", plain(&p.name), year(&p.birth)))
                })
            };
            for game in &s.games {
                let key = (who(game.white), who(game.black), (game.points.0 * 2.0) as u64 * 3 + (game.points.1 * 2.0) as u64);
                let before = seen.entry(key.clone()).or_default();
                let overlaps = |o: &&&Submission| o.id != s.id && o.start_date <= s.end_date && s.start_date <= o.end_date;
                if let Some(other) = before.iter().find(overlaps) {
                    let name = |n: u32| s.players.get((n as usize).wrapping_sub(1)).map_or_else(String::new, |p| p.name.clone());
                    found.push(Twice { submission: s.id, other: other.id, round: game.round, white: name(game.white), black: name(game.black) });
                }
                before.push(s);
            }
        }
        found
    }
}
