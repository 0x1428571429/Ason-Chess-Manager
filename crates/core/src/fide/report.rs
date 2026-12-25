//! What the report centre shows after an event: what can be made, what is
//! missing for it, and the figures the FIDE forms ask for.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{Changed, NormRow, RULES};
use crate::{System, Tournament};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arbiter {
    pub name: String,
    pub fide_id: String,
}

/// A line such as "Ana Li 8600999": the name, then the FIDE ID if given.
fn arbiter(line: &str) -> Arbiter {
    let line = line.trim();
    let (name, id) = match line.rsplit_once(|c: char| c.is_whitespace() || c == ',') {
        Some((name, last)) if last.len() >= 5 && last.chars().all(|c| c.is_ascii_digit()) => (name, last),
        _ => (line, ""),
    };
    Arbiter { name: name.trim().trim_end_matches(',').to_owned(), fide_id: id.to_owned() }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostReport {
    /// Boards of paired rounds still without a result.
    pub unrecorded: u32,
    pub finished: bool,
    pub rules_version: u32,
    /// The event ends after the year the shipped thresholds are for.
    pub rules_outdated: bool,
    pub chief: Arbiter,
    pub deputies: Vec<Arbiter>,
    /// Arbiters, chief first, whose FIDE ID is not filled in.
    pub missing_ids: Vec<String>,
    pub swiss: bool,
    pub rounds: u32,
    pub players: u32,
    pub rated: u32,
    pub federations: u32,
    /// How many players hold each title.
    pub titles: BTreeMap<String, u32>,
    pub norms: Vec<NormRow>,
    pub changes: Vec<Changed>,
}

impl Tournament {
    pub fn post_report(&self) -> PostReport {
        let chief = Arbiter { name: self.info.arbiter.trim().to_owned(), fide_id: self.info.arbiter_fide_id.trim().to_owned() };
        let deputies: Vec<Arbiter> = self.info.deputy_arbiters.lines().filter(|l| !l.trim().is_empty()).map(arbiter).collect();
        let unrecorded = self.rounds.iter().flat_map(|r| &r.boards).filter(|b| b.result.is_none()).count() as u32;
        let mut titles = BTreeMap::new();
        for p in self.players.iter().filter(|p| !p.title.trim().is_empty()) {
            *titles.entry(p.title.trim().to_ascii_uppercase()).or_default() += 1;
        }
        let ended: Option<u32> = self.info.end_date.get(..4).and_then(|y| y.parse().ok());
        PostReport {
            unrecorded,
            finished: unrecorded == 0 && self.rounds.len() as u32 >= self.rounds_planned && !self.rounds.is_empty(),
            rules_version: RULES.version,
            rules_outdated: ended.is_some_and(|year| year > RULES.version),
            missing_ids: std::iter::once(&chief).chain(&deputies).filter(|a| a.fide_id.is_empty()).map(|a| a.name.clone()).collect(),
            chief,
            deputies,
            swiss: self.system == System::Swiss,
            rounds: self.rounds_planned,
            players: self.players.len() as u32,
            rated: self.players.iter().filter(|p| p.rating.is_some_and(|r| r > 0)).count() as u32,
            federations: self.players.iter().map(|p| p.federation.as_str()).filter(|f| !f.is_empty()).collect::<BTreeSet<_>>().len() as u32,
            titles,
            norms: self.title_norms(),
            changes: self.rating_changes(self.rounds.len() as u32),
        }
    }
}
