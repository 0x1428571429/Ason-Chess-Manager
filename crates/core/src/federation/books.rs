//! The periods: computing, publishing and locking, the published list and a
//! member's history, the member list and the rules in force.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::rating::{Scored, SystemKind};
use super::{dwz_expected, dwz_factor, dwz_new, Book, Change, Member, RatedPeriod, RatingSystem, Status};
use crate::exchange;

/// "2027-01", or "2027-Q1" for a quarter.
fn valid(period: &str, quarterly: bool) -> bool {
    let Some((year, rest)) = period.split_once('-') else { return false };
    let year_ok = year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit());
    let part = if quarterly { rest.strip_prefix('Q').filter(|q| q.len() == 1) } else { Some(rest).filter(|m| m.len() == 2) };
    year_ok && part.and_then(|p| p.parse::<u32>().ok()).is_some_and(|p| p >= 1 && p <= if quarterly { 4 } else { 12 })
}

fn cell(text: &str) -> String {
    match text.contains([';', '"', '\n']) {
        true => format!("\"{}\"", text.replace('"', "\"\"").replace('\n', " ")),
        false => text.to_owned(),
    }
}

impl Book {
    /// Refused for a period that is published or lies before one that is.
    pub(super) fn open(&self, period: &str) -> Result<(), &'static str> {
        if !valid(period, self.quarterly) {
            return Err("fedBadPeriod");
        }
        match self.periods.iter().any(|p| p.period.as_str() >= period) {
            true => Err("fedPeriodLocked"),
            false => Ok(()),
        }
    }

    /// The rules of a period: the latest version from it or before.
    pub(super) fn system_of(&self, period: &str) -> RatingSystem {
        self.systems.iter().filter(|s| s.version.as_str() <= period).max_by(|a, b| a.version.cmp(&b.version)).cloned().unwrap_or_default()
    }

    pub(super) fn add_system(&mut self, system: RatingSystem) -> Result<(), &'static str> {
        if !valid(&system.version, self.quarterly) {
            return Err("fedBadPeriod");
        }
        // A published period keeps the rules it was computed with.
        if self.periods.iter().any(|p| p.period >= system.version) {
            return Err("fedPeriodLocked");
        }
        self.systems.retain(|s| s.version != system.version);
        self.systems.push(system);
        Ok(())
    }

    pub(super) fn set_member(&mut self, member: Member) -> Result<(), &'static str> {
        if member.national_id.trim().is_empty() || member.name.trim().is_empty() {
            return Err("missingField");
        }
        match self.members.iter_mut().find(|m| m.national_id == member.national_id) {
            Some(held) => *held = member,
            None => self.members.push(member),
        }
        Ok(())
    }

    /// Members from a list with headings; those already here are brought up to date.
    pub(super) fn import_members(&mut self, csv: &str) -> Result<usize, &'static str> {
        let mut lines = exchange::numbered_rows(csv).into_iter().map(|(_, row)| row);
        let headings: Vec<String> = lines.next().ok_or("badFile")?.iter().map(|h| h.to_lowercase()).collect();
        let column = |name: &str| headings.iter().position(|h| h == name);
        let (id, name) = (column("id").ok_or("badFile")?, column("name").ok_or("badFile")?);
        let mut at: HashMap<String, usize> = self.members.iter().enumerate().map(|(i, m)| (m.national_id.clone(), i)).collect();
        let mut taken = 0;
        for row in lines {
            let get = |c: Option<usize>| c.and_then(|c| row.get(c)).map_or("", |v| v).to_owned();
            let member = Member {
                national_id: get(Some(id)),
                name: get(Some(name)),
                fide_id: get(column("fideid")).parse().ok(),
                birth: get(column("birth")),
                sex: get(column("sex")),
                rating: get(column("rating")).parse().ok().filter(|r| *r > 0),
                games: get(column("games")).parse().unwrap_or(0),
                index: get(column("index")).parse().unwrap_or(0),
                expires: get(column("expires")),
            };
            if member.national_id.is_empty() || member.name.is_empty() {
                continue;
            }
            taken += 1;
            match at.get(&member.national_id) {
                Some(&i) => self.members[i] = member,
                None => {
                    at.insert(member.national_id.clone(), self.members.len());
                    self.members.push(member);
                }
            }
        }
        Ok(taken)
    }

    /// Every member's rating, games and index as published before `period`.
    fn standing(&self, period: &str) -> HashMap<&str, (Option<u32>, u32, u32)> {
        let mut now: HashMap<&str, _> = self.members.iter().map(|m| (m.national_id.as_str(), (m.rating, m.games, m.index))).collect();
        for p in self.periods.iter().filter(|p| p.period.as_str() < period) {
            for c in &p.changes {
                if let Some(held) = now.get_mut(c.national_id.as_str()) {
                    *held = (c.after, held.1 + c.games, held.2 + 1);
                }
            }
        }
        now
    }

    /// What the accepted reports of a period do to each member who played.
    pub(super) fn compute(&self, period: &str) -> Result<Vec<Change>, &'static str> {
        // Asking again about a published period is refused, not recomputed.
        if self.periods.iter().any(|p| p.period == period) {
            return Err("fedPeriodLocked");
        }
        self.figures(period)
    }

    pub(super) fn figures(&self, period: &str) -> Result<Vec<Change>, &'static str> {
        if !valid(period, self.quarterly) {
            return Err("fedBadPeriod");
        }
        let system = self.system_of(period);
        let mut standing = self.standing(period);
        let mut reports: Vec<_> = self.submissions.iter().filter(|s| s.period == period && matches!(s.status, Status::Accepted | Status::Rated)).collect();
        reports.sort_by(|a, b| (&a.end_date, a.id).cmp(&(&b.end_date, b.id)));
        let born: HashMap<&str, u32> = self.members.iter().filter_map(|m| Some((m.national_id.as_str(), m.birth.get(..4)?.parse().ok()?))).collect();
        let mut changes: HashMap<String, Change> = HashMap::new();
        // Elo takes a whole period at once from the ratings it began with; DWZ
        // evaluates event by event.
        let groups: Vec<Vec<_>> = match system.kind {
            SystemKind::Elo => vec![reports],
            SystemKind::Dwz => reports.into_iter().map(|r| vec![r]).collect(),
            SystemKind::Glicko2 | SystemKind::Custom => return Err("fedNoFormula"),
        };
        for group in groups {
            let mut played: HashMap<&str, Vec<Scored>> = HashMap::new();
            for s in &group {
                let id = |n: u32| s.players.get((n as usize).wrapping_sub(1)).and_then(|p| p.national_id.as_deref());
                for game in &s.games {
                    let (Some(white), Some(black)) = (id(game.white), id(game.black)) else { continue };
                    let rating = |who: &str| standing.get(who).and_then(|h| h.0);
                    // A game against an unrated player does not count for either.
                    for (who, other, score) in [(white, black, game.points.0), (black, white, game.points.1)] {
                        if let Some(theirs) = rating(other) {
                            played.entry(who).or_default().push((theirs, score));
                        }
                    }
                }
            }
            let year = group.first().and_then(|s| s.end_date.get(..4)?.parse::<u32>().ok()).unwrap_or(0);
            let mut ids: Vec<&str> = played.keys().copied().collect();
            ids.sort_unstable();
            for who in ids {
                let games = &played[who];
                let Some(held) = standing.get(who).copied() else { continue };
                let score: f64 = games.iter().map(|g| g.1).sum();
                let (after, k) = match (held.0, system.kind) {
                    (Some(own), SystemKind::Dwz) => {
                        let expected: f64 = games.iter().map(|g| dwz_expected(i64::from(own) - i64::from(g.0))).sum();
                        let age = born.get(who).map_or(26, |b| year.saturating_sub(*b));
                        let factor = dwz_factor(own, held.2, age, score, expected);
                        (Some(dwz_new(own, factor, score, expected)), factor)
                    }
                    (Some(own), _) => {
                        let (after, k) = system.params.elo(own, held.1, games);
                        (Some(after), f64::from(k))
                    }
                    (None, SystemKind::Elo) => (system.params.initial(games), 0.0),
                    (None, _) => (None, 0.0),
                };
                let member = self.members.iter().find(|m| m.national_id == who);
                let change = changes.entry(who.to_owned()).or_insert_with(|| Change {
                    national_id: who.to_owned(),
                    name: member.map_or_else(String::new, |m| m.name.clone()),
                    before: held.0,
                    ..Change::default()
                });
                (change.after, change.k) = (after, k);
                change.games += games.len() as u32;
                change.score += score;
                if let Some(h) = standing.get_mut(who) {
                    *h = (after, h.1 + games.len() as u32, h.2 + 1);
                }
            }
        }
        let mut changes: Vec<Change> = changes.into_values().collect();
        changes.sort_by(|a, b| a.national_id.cmp(&b.national_id));
        Ok(changes)
    }

    /// Reports of a period nobody has decided about.
    fn waiting(&self, period: &str) -> usize {
        self.submissions.iter().filter(|s| s.period == period && s.status == Status::Pending).count()
    }

    pub(super) fn publish(&mut self, period: &str, at: &str) -> Result<(), &'static str> {
        self.open(period)?;
        if self.waiting(period) > 0 {
            return Err("fedPending");
        }
        if !self.submissions.iter().any(|s| s.period == period) {
            return Err("fedNoReports");
        }
        let changes = self.figures(period)?;
        let version = self.system_of(period).version;
        self.periods.push(RatedPeriod { period: period.to_owned(), locked_at: at.to_owned(), version, changes });
        for s in self.submissions.iter_mut().filter(|s| s.period == period && s.status == Status::Accepted) {
            s.status = Status::Rated;
        }
        Ok(())
    }

    /// An administrator takes back the latest published period; it is logged.
    pub(super) fn unlock(&mut self, period: &str, by: &str, at: &str) -> Result<(), &'static str> {
        if self.periods.last().is_none_or(|p| p.period != period) {
            return Err("fedOnlyLatest");
        }
        if by.trim().is_empty() {
            return Err("fedReasonNeeded");
        }
        self.periods.pop();
        for s in self.submissions.iter_mut().filter(|s| s.period == period && s.status == Status::Rated) {
            s.status = Status::Accepted;
        }
        self.log.push(format!("{at}\tunlock\t{period}\t{}", by.trim()));
        Ok(())
    }

    pub(super) fn overview(&self, period: &str) -> Value {
        let reports: Vec<Value> = self
            .submissions
            .iter()
            .filter(|s| s.period == period)
            .map(|s| {
                let unmatched: Vec<_> = s.players.iter().filter(|p| p.national_id.is_none()).collect();
                json!({ "id": s.id, "name": s.name, "startDate": s.start_date, "endDate": s.end_date, "players": s.players.len(),
                    "unmatched": unmatched, "status": s.status, "note": s.review_note })
            })
            .collect();
        let count = |status: &[Status]| self.submissions.iter().filter(|s| s.period == period && status.contains(&s.status)).count();
        let locked = self.periods.iter().find(|p| p.period == period);
        json!({
            "reports": reports,
            "twice": self.twice(period),
            "pending": count(&[Status::Pending]),
            "accepted": count(&[Status::Accepted, Status::Rated]),
            "rejected": count(&[Status::Rejected]),
            "locked": locked.map(|p| &p.locked_at),
            "changes": locked.map(|p| &p.changes),
        })
    }

    /// The list after a published period, in the form the desktop app's
    /// national lists are read from (S08).
    pub(super) fn list(&self, period: &str) -> Result<String, &'static str> {
        if !self.periods.iter().any(|p| p.period == period) {
            return Err("fedNotPublished");
        }
        let after = format!("{period}~");
        let standing = self.standing(&after);
        let system = self.system_of(period);
        let mut out = String::from("ID;FideID;Name;FED;Sex;Rating;K;Birth;Games;Index;Expires\r\n");
        for m in &self.members {
            let held = standing.get(m.national_id.as_str()).copied().unwrap_or_default();
            let k = match (held.0, system.kind) {
                (Some(r), SystemKind::Elo) => system.params.k(held.1, r).to_string(),
                _ => String::new(),
            };
            let number = |n: Option<u64>| n.map_or_else(String::new, |n| n.to_string());
            let cells = [
                cell(&m.national_id),
                number(m.fide_id),
                cell(&m.name),
                self.code.clone(),
                m.sex.clone(),
                number(held.0.map(u64::from)),
                k,
                m.birth.clone(),
                held.1.to_string(),
                held.2.to_string(),
                m.expires.clone(),
            ];
            out.push_str(&cells.join(";"));
            out.push_str("\r\n");
        }
        Ok(out)
    }

    /// A member's published ratings, oldest first.
    pub(super) fn history(&self, national_id: &str) -> Vec<Value> {
        self.periods
            .iter()
            .filter_map(|p| p.changes.iter().find(|c| c.national_id == national_id).map(|c| json!({ "period": p.period, "rating": c.after, "games": c.games })))
            .collect()
    }
}
