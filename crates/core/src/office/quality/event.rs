//! P01 to P18: the event, its schedule and its publication.

use std::collections::BTreeSet;

use serde_json::json;

use super::text::{self, day};
use super::{Context, Found, Level, ENTRY, EXPORT, PAIRING, PUBLISH};
use crate::online::snapshot::Snapshot;
use crate::online::title::{dated, normalise};
use crate::{Scoring, System, Tournament};

/// Longer than this many days is worth a second look (P05).
const LONG: i64 = 30;
/// P01: this share of the list is the same event.
const SAME: usize = 80;

fn identities(s: &Snapshot) -> BTreeSet<String> {
    s.players.iter().map(|p| p.fide_id.filter(|&id| id > 0).map_or_else(|| normalise(&p.name), |id| id.to_string())).collect()
}

/// How far what is online is behind: games of each round, and new players.
fn behind(here: &Snapshot, there: &Snapshot) -> (Vec<(u32, usize)>, usize) {
    let rounds = here
        .rounds
        .iter()
        .filter_map(|r| {
            let old = there.rounds.iter().find(|o| o.round == r.round);
            let n = r.games.iter().filter(|g| old.is_none_or(|o| !o.games.contains(g))).count();
            (n > 0).then_some((r.round, n))
        })
        .collect();
    (rounds, here.players.len().saturating_sub(there.players.len()))
}

impl Tournament {
    fn all_recorded(&self) -> bool {
        !self.rounds.is_empty() && self.rounds.iter().all(|r| !r.partial && r.boards.iter().all(|b| b.result.is_some()))
    }

    pub(super) fn event_findings(&self, context: &Context, found: &mut Found) {
        let info = &self.info;
        let state = &self.office.quality;
        let number = if self.office.online.bound == self.id { self.office.online.number.as_str() } else { "" };
        let new = number.is_empty();

        // P01: a second page for the same event.
        if new && !info.start_date.is_empty() {
            let here = identities(&self.snapshot());
            for (other_number, other) in context.others.iter().filter(|o| o.1.info.start_date == info.start_date) {
                let there = identities(other);
                let most = here.len().max(there.len());
                let percent = here.intersection(&there).count() * 100 / most.max(1);
                if most > 0 && percent >= SAME {
                    let at = text::date((other.sent_at / 86_400_000) as i64);
                    found.add("p01", Level::Must, &[PUBLISH], json!({ "date": at, "percent": percent, "title": other.info.title, "number": other_number }), vec![], vec![]);
                    break;
                }
            }
        }

        // P03: groups of one occasion whose titles do not tell them apart.
        if !self.group.is_empty() {
            let alike: Vec<_> = context.peers.iter().filter(|p| p.occasion == self.group && normalise(&p.name) == normalise(&self.name)).collect();
            let section = state.section.trim();
            let shared = alike.iter().filter(|p| p.section.trim() == section).count() > 1;
            if alike.len() > 1 && shared {
                let groups: Vec<usize> = alike.iter().enumerate().filter(|(_, p)| p.section.trim() == section).map(|(i, _)| i).collect();
                found.add("p03", Level::Must, &[ENTRY, PUBLISH], json!({ "groups": groups }), vec![], vec![]);
            }
        }

        // P04, P05: the dates of the event itself.
        let (start, end) = (day(&info.start_date), day(&info.end_date));
        if let (Some(start), Some(end)) = (start, end) {
            if end < start {
                found.add("p04", Level::Must, &[ENTRY, PUBLISH], json!({}), vec![], vec![]);
            }
        }
        if let Some(start) = start {
            let days = end.map_or(1, |end| end - start + 1);
            // The same day a year from today, or a year ago.
            let year = |by: i32| context.today.split_once('-').and_then(|(y, rest)| day(&format!("{}-{rest}", y.parse::<i32>().ok()? + by)));
            let far = year(-1).is_some_and(|ago| start <= ago) || year(1).is_some_and(|ahead| start >= ahead);
            if days > LONG || far {
                let key = format!("p05:{}:{}", info.start_date, info.end_date);
                found.add("p05", Level::Should, &[ENTRY, PUBLISH], json!({ "days": days }), vec![], vec![key]);
            }
        }

        // P06, P08: the dates of the rounds.
        let schedule = text::schedule(&info.round_dates);
        if let (Some(start), Some(end)) = (start, end.filter(|&e| start.is_some_and(|s| e >= s))) {
            let days: Vec<i64> = schedule.iter().filter_map(|(date, _)| day(date)).collect();
            for (round, (date, _)) in schedule.iter().enumerate() {
                if day(date).is_some_and(|d| d < start || d > end) {
                    let from = days.iter().copied().min().unwrap_or(start).min(start);
                    let to = days.iter().copied().max().unwrap_or(end).max(end);
                    let params = json!({ "round": round + 1, "date": date, "start": info.start_date, "end": info.end_date, "from": text::date(from), "to": text::date(to) });
                    found.add("p06", Level::Must, &[ENTRY, PUBLISH], params, vec![], vec![]);
                }
            }
        }
        if let Some((from, days)) = &state.shifted {
            found.add("p07", Level::Note, &[ENTRY], json!({ "from": from, "days": days }), vec![], vec![]);
        }
        let untimed: Vec<u32> = (1..=self.rounds_planned).filter(|&n| !schedule.get(n as usize - 1).is_some_and(text::timed)).collect();
        if !untimed.is_empty() {
            let keys = untimed.iter().map(|n| format!("p08:{n}")).filter(|k| !state.ignored.contains(k)).collect::<Vec<_>>();
            let rounds: Vec<u32> = untimed.into_iter().filter(|n| !state.ignored.contains(&format!("p08:{n}"))).collect();
            found.add("p08", Level::Should, &[PUBLISH], json!({ "rounds": rounds }), vec![], keys);
        }

        // P09: one round more than planned.
        if self.system == System::Swiss && self.rounds_planned > 0 && self.rounds.len() as u32 == self.rounds_planned && self.all_recorded() {
            found.add("p09", Level::Must, &[PAIRING], json!({ "planned": self.rounds_planned, "next": self.rounds_planned + 1 }), vec![], vec![]);
        }

        // P10, P11: what a title carries along.
        if let Some((_, moved, kinds)) = text::split_contacts(&self.name) {
            found.add("p10", Level::Should, &[ENTRY, PUBLISH], json!({ "kinds": kinds }), vec![], vec![format!("p10:{moved}")]);
        }
        let (_, symbols) = text::strip_title(&self.name);
        if !symbols.is_empty() {
            let key = format!("p11:{}", symbols.join(""));
            found.add("p11", Level::Should, &[ENTRY, PUBLISH], json!({ "symbols": symbols }), vec![], vec![key]);
        }
        if new && !dated(&self.name) {
            found.add("p12", Level::Must, &[PUBLISH], json!({}), vec![], vec![]);
        }

        if info.organizer.trim().is_empty() || info.arbiter.trim().is_empty() {
            found.add("p13", Level::Should, &[PUBLISH], json!({}), vec![], vec!["p13".into()]);
        }
        if self.scoring != Scoring::default() {
            let points = |halves: u8| if halves % 2 == 0 { (halves / 2).to_string() } else if halves == 1 { "½".into() } else { format!("{}½", halves / 2) };
            let s = self.scoring;
            let written = format!("{}-{}-{}", points(s.win), points(s.draw), points(s.loss));
            found.add("p14", Level::Note, &[PUBLISH], json!({ "scoring": written }), vec![], vec![]);
        }
        let office = &self.office;
        if office.rated_fide.is_none() || (office.rated_fide == Some(true) && office.fide_event.trim().is_empty()) {
            found.add("p15", Level::Should, &[PUBLISH, EXPORT], json!({}), vec![], vec!["p15".into()]);
        }

        // P16: everything is played but the event still counts as running.
        let played = self.rounds_planned > 0 && self.rounds.len() as u32 >= self.rounds_planned && self.all_recorded();
        if played && !state.finished && !state.playoff && !self.cancelled {
            found.add("p16", Level::Should, &[ENTRY, PUBLISH], json!({ "rounds": self.rounds.len() }), vec![], vec!["p16".into()]);
        }
        if self.cancelled {
            found.add("p17", Level::Note, &[ENTRY], json!({}), vec![], vec![]);
        }

        // P18: what is online lags behind.
        if let Some(there) = &context.own {
            let here = self.snapshot();
            if here.digest() != there.digest() {
                let (rounds, players) = behind(&here, there);
                let changes = rounds.iter().map(|r| r.1).sum::<usize>() + players;
                if changes > 0 {
                    found.add("p18", Level::Note, &[], json!({ "changes": changes, "rounds": rounds, "newPlayers": players }), vec![], vec![]);
                }
            }
        }
    }
}
