//! The file itself: the rounds not yet submitted, zipped with the arbiter's
//! figures and the log of changes by hand.

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{Config, Problem, Sent};
use crate::{trf::Version, Tournament};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub name: String,
    pub bytes: Vec<u8>,
    pub files: Vec<String>,
    /// The record to keep once the file is saved.
    pub sent: Sent,
    /// Rounds paired but left out because results are missing.
    pub left_out: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "why", rename_all = "camelCase")]
pub enum Refused {
    NoFederation,
    /// Every complete round is already in.
    Nothing,
    /// Rounds already submitted were asked for.
    Already { from: u32, to: u32, at: String, period: String },
    /// Blocking problems, or ones not overridden.
    Problems { problems: Vec<Problem> },
    Report { message: String },
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ask {
    pub config: String,
    /// The first and last round; 0 takes what is not yet submitted.
    pub from: u32,
    pub to: u32,
    pub period: String,
    pub now: String,
    /// Export despite missing values the federation may return it for.
    pub anyway: bool,
}

/// A file name part: no separators or signs a file system refuses.
fn safe(text: &str) -> String {
    let kept: String = text.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    kept.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

impl Tournament {
    /// The same event with rounds `from`..=`to` only.
    fn rounds_only(&self, from: u32, to: u32) -> Tournament {
        let mut event = self.clone();
        event.rounds.truncate(to as usize);
        let before = from.saturating_sub(1);
        event.rounds.drain(..(before as usize).min(event.rounds.len()));
        event.rounds_planned = event.rounds_planned.saturating_sub(before).max(event.rounds.len() as u32);
        for p in &mut event.players {
            p.requested = p.requested.iter().filter(|(r, _)| **r > before).map(|(r, k)| (r - before, *k)).collect();
            p.withdrawn_from_round = p.withdrawn_from_round.map(|r| r.saturating_sub(before).max(1));
            p.entered_at_round = p.entered_at_round.saturating_sub(before);
        }
        let dates: Vec<&str> = self.info.round_dates.split(',').collect();
        if !self.info.round_dates.is_empty() {
            event.info.round_dates = dates.into_iter().skip(before as usize).collect::<Vec<_>>().join(",");
        }
        event
    }

    fn arbiter_report(&self) -> String {
        let report = self.post_report();
        let mut out = format!("{}\n", self.name);
        out += &format!("Chief Arbiter: {} {}\n", report.chief.name, report.chief.fide_id);
        for deputy in &report.deputies {
            out += &format!("Deputy Arbiter: {} {}\n", deputy.name, deputy.fide_id);
        }
        out += &format!("Players: {}\nRated players: {}\nFederations: {}\nRounds: {}\n", report.players, report.rated, report.federations, report.rounds);
        for (title, count) in &report.titles {
            out += &format!("{title}: {count}\n");
        }
        out
    }

    /// The pack of this event, or of several sections of one tournament (US
    /// Chess), each with its own rounds.
    pub fn filing_pack(&self, sections: &[Tournament], ask: &Ask) -> Result<Pack, Refused> {
        let config = Config::load(&ask.config);
        let profile = config.profile(&self.filing.federation).ok_or(Refused::NoFederation)?;
        let complete = self.complete_rounds();
        let through = self.sent_through(&profile.code);
        let from = if ask.from == 0 { through + 1 } else { ask.from };
        let to = if ask.to == 0 { complete } else { ask.to.min(complete) };
        // Sending a round twice would have it counted twice.
        if let Some(before) = self.filing.log.iter().find(|s| s.federation == profile.code && !s.submitted_at.is_empty() && s.to >= from && s.from <= to.max(from)) {
            return Err(Refused::Already { from: before.from, to: before.to, at: before.submitted_at.clone(), period: before.period.clone() });
        }
        if from > to {
            return Err(Refused::Nothing);
        }
        let mut all: Vec<&Tournament> = vec![self];
        all.extend(sections);
        let mut problems = Vec::new();
        for (i, event) in all.iter().enumerate() {
            let mut checked = (*event).clone();
            // The event's own ID and state hold for every section of it.
            (checked.filing.event_id, checked.filing.state) = (self.filing.event_id.clone(), self.filing.state.clone());
            let found = checked.problems(profile, if i == 0 { to } else { event.complete_rounds() });
            problems.extend(found.into_iter().filter(|p| i == 0 || p.number > 0 || p.field == "rounds"));
        }
        if problems.iter().any(|p| p.blocking) || (!ask.anyway && !problems.is_empty()) {
            return Err(Refused::Problems { problems });
        }
        let day = ask.now.get(..10).unwrap_or("");
        let date = if self.info.end_date.is_empty() { day.to_owned() } else { self.info.end_date.replace('/', "-") };
        let stem = format!("{}_{date}", safe(&self.name));
        let mut files = Vec::new();
        for (i, event) in all.iter().enumerate() {
            // A section has its own rounds; the event itself the ones asked for.
            let (first, last) = if i == 0 { (from, to) } else { (1, event.complete_rounds()) };
            let slice = event.rounds_only(first, last);
            let trf = slice.trf_report(Version::Trf26, None).map_err(|e| Refused::Report { message: format!("{e:?}") })?;
            let name = if all.len() == 1 { stem.clone() } else { format!("{stem}_section{}", i + 1) };
            files.push((format!("{name}.trf"), trf));
        }
        files.push((format!("{stem}_arbiter-report.txt"), self.arbiter_report()));
        files.push((format!("{stem}_deviations.tsv"), self.deviations_text()));
        let bytes = crate::reports::zip(&files);
        let hash = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        let sent = Sent { federation: profile.code.clone(), period: ask.period.clone(), from, to, generated_at: ask.now.clone(), hash, submitted_at: String::new() };
        Ok(Pack {
            name: format!("{stem}_{}_R{from}-{to}.zip", profile.code),
            files: files.iter().map(|f| f.0.clone()).collect(),
            bytes,
            sent,
            left_out: (self.rounds.len() as u32).saturating_sub(complete),
        })
    }
}
