//! S22: what an event sends to its federation, checked first, and the record
//! of what was sent. Generating a file is not submitting it.

mod check;
mod deadline;
mod pack;
mod profile;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{Error, Tournament};

pub use check::{deaccent, Problem, ProblemKind};
pub use deadline::{days_left, Deadline};
pub use pack::{Ask, Pack, Refused};
pub use profile::{Config, Profile};

/// One file generated for a federation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sent {
    pub federation: String,
    /// The rating period, "2026-12".
    pub period: String,
    /// The first and last round in the file.
    pub from: u32,
    pub to: u32,
    pub generated_at: String,
    pub hash: String,
    /// When the arbiter marked it submitted; empty while it is not.
    pub submitted_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filing {
    /// The federation reported to, by code.
    pub federation: String,
    pub log: Vec<Sent>,
    /// The deadline rule the arbiter typed where none is verified.
    pub deadline: Option<Deadline>,
    /// Membership end by national ID, YYYY-MM-DD, from the association's list.
    pub expires: BTreeMap<String, String>,
    /// US Chess: the event ID and the state.
    pub event_id: String,
    pub state: String,
    /// Exports made despite what was missing: time, federation, how many.
    pub overrides: Vec<String>,
}

impl Filing {
    pub fn is_default(&self) -> bool {
        *self == Filing::default()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Change {
    /// Which federation, and what that federation asks of the event.
    Choose { federation: String, event_id: String, state: String },
    Deadline { rule: Option<Deadline> },
    /// The association's member list: its ID and Expires columns.
    Expiry { csv: String },
    /// Writes accented names in plain letters into the Latin name.
    Deaccent,
    Placeholders { #[serde(default)] config: String },
    Record { sent: Sent },
    Submitted { index: usize, at: String },
    /// A warning overridden: kept with the event.
    Override { federation: String, problems: u32, at: String },
}

impl Tournament {
    pub fn filing_change(&mut self, change: Change) -> Result<(), Error> {
        use Change::*;
        match change {
            Choose { federation, event_id, state } => {
                (self.filing.federation, self.filing.event_id, self.filing.state) = (federation, event_id.trim().to_owned(), state.trim().to_uppercase());
            }
            Deadline { rule } => self.filing.deadline = rule,
            Expiry { csv } => self.load_expiry(&csv)?,
            Deaccent => self.apply_deaccent(),
            Placeholders { config } => self.placeholders(&Config::load(&config))?,
            Record { sent } => self.filing.log.push(sent),
            Submitted { index, at } => self.filing.log.get_mut(index).ok_or(Error::NoSuchEntry)?.submitted_at = at,
            Override { federation, problems, at } => self.filing.overrides.push(format!("{at}\t{federation}\t{problems}")),
        }
        Ok(())
    }

    /// Players whose membership is over, or ends before the event does.
    pub fn lapsed(&self, today: &str) -> Vec<(u32, String)> {
        let end = self.info.end_date.replace('/', "-");
        let day = if end.len() >= 10 { &end[..10] } else { today };
        let of = |p: &crate::Player| self.filing.expires.get(&p.national_id).filter(|d| !p.national_id.is_empty() && d.as_str() < day.max(today));
        (1..).zip(&self.players).filter_map(|(n, p)| Some((n, of(p)?.clone()))).collect()
    }

    fn load_expiry(&mut self, csv: &str) -> Result<(), Error> {
        let mut rows = crate::exchange::numbered_rows(csv).into_iter().map(|r| r.1);
        let headings: Vec<String> = rows.next().ok_or(Error::BadFile)?.iter().map(|h| h.to_lowercase()).collect();
        let column = |name: &str| headings.iter().position(|h| h == name).ok_or(Error::BadFile);
        let (id, expires) = (column("id")?, column("expires")?);
        self.filing.expires = rows
            .filter_map(|r| Some((r.get(id)?.clone(), r.get(expires)?.replace('/', "-"))))
            .filter(|(id, date)| !id.is_empty() && crate::signup::seconds(date).is_some())
            .collect();
        Ok(())
    }

    /// Everything the report page and the status bar show.
    pub fn filing_view(&self, today: &str, config: &str) -> Value {
        let config = Config::load(config);
        let profile = config.profile(&self.filing.federation);
        let complete = self.complete_rounds();
        let sent = self.sent_through(&self.filing.federation);
        let rule = profile.and_then(|p| p.deadline).or(self.filing.deadline);
        let due = rule.and_then(|r| deadline::due(r, &self.info.end_date));
        // Nothing to remind about once every complete round is submitted.
        let done = complete > 0 && sent >= complete && complete >= self.rounds_planned;
        let left = due.as_ref().filter(|_| !done && !self.filing.federation.is_empty()).and_then(|d| days_left(d, today));
        json!({
            "profiles": config.profiles,
            "problems": profile.map(|p| self.problems(p, self.complete_rounds())).unwrap_or_default(),
            "complete": complete,
            "paired": self.rounds.len(),
            "from": (sent + 1).min(complete),
            "sent": sent,
            "due": due,
            "daysLeft": left,
            "expired": self.lapsed(today),
            "plain": self.plain_names(),
            "submission": self.submission_file(),
        })
    }

    /// What the arbiter sends a federation running this program: the report
    /// and the member numbers it cannot carry, by starting number.
    fn submission_file(&self) -> Option<Value> {
        let trf = self.trf_report(crate::trf::Version::Trf26, Some(self.complete_rounds())).ok()?;
        let ids: BTreeMap<u32, &str> = (1..).zip(&self.players).filter(|(_, p)| !p.national_id.is_empty()).map(|(n, p)| (n, p.national_id.as_str())).collect();
        Some(json!({ "trf": trf, "ids": ids }))
    }

    /// Leading rounds with every result in.
    pub fn complete_rounds(&self) -> u32 {
        self.rounds.iter().take_while(|r| r.boards.iter().all(|b| b.result.is_some())).count() as u32
    }

    /// The last round marked submitted to a federation.
    fn sent_through(&self, federation: &str) -> u32 {
        self.filing.log.iter().filter(|s| s.federation == federation && !s.submitted_at.is_empty()).map(|s| s.to).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests;
