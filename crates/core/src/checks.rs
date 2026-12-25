//! What an arbiter should know before the next round is paired (S06 section 2).
//! Only facts: the interface puts them into words.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::adjust::{Action, Change};
use crate::byes::Source;
use crate::{ByeType, Error, GameResult, System, Tournament};

/// How many of the lowest players are looked at for the allocated bye.
const LOWEST: usize = 5;
/// A backup older than this many minutes is mentioned.
const BACKUP_MINUTES: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Pairing has to wait.
    Error,
    Warn,
    Info,
}

/// What only the interface knows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Known {
    /// The pairings of the last round were printed or saved.
    pub printed: bool,
    /// Minutes since the last backup; none when backups are not kept.
    pub backup_minutes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: &'static str,
    pub level: Level,
    /// The round it is about, from 1.
    pub round: u32,
    /// Games, players or minutes.
    pub count: u32,
    pub players: Vec<u32>,
}

impl Tournament {
    /// Everything worth saying before round `rounds + 1`, in a fixed order.
    pub fn checks(&self, known: &Known) -> Vec<Finding> {
        let last = self.rounds.len() as u32;
        // The individual checks have nothing to say about a team draw.
        let swiss = self.system == System::Swiss && self.teams.is_none();
        let mut found = Vec::new();
        let mut say = |id, level, round, count: usize, players| found.push(Finding { id, level, round, count: count as u32, players });

        let missing = self.rounds.iter().map(|r| r.boards.iter().filter(|b| b.result.is_none()).count()).enumerate().find(|m| m.1 > 0);
        if let Some((round, count)) = missing {
            say("missing_result", Level::Error, round as u32 + 1, count, vec![]);
        }
        let boards = self.rounds.last().map_or(&[][..], |r| &r.boards);
        let adjourned = boards.iter().filter(|b| b.result == Some(GameResult::Adjourned)).count();
        if adjourned > 0 {
            say("adjourned", Level::Warn, last, adjourned, vec![]);
        }

        let all = 1..=self.players.len() as u32;
        let absent: BTreeMap<u32, Source> = all.clone().filter_map(|n| self.absence(n)).map(|b| (b.player, b.source)).collect();
        let mut stayed_away: Vec<u32> = boards.iter().flat_map(|b| match b.result {
            Some(GameResult::WhiteForfeitWin) => vec![b.black],
            Some(GameResult::BlackForfeitWin) => vec![b.white],
            Some(GameResult::DoubleForfeit) => vec![b.white, b.black],
            _ => vec![],
        }).filter(|&n| !absent.contains_key(&n) && !self.players[n as usize - 1].out_in(last + 1)).collect();
        stayed_away.sort_unstable();
        if !stayed_away.is_empty() {
            say("unknown_absence", Level::Warn, last, stayed_away.len(), stayed_away);
        }
        // Who has left the event is no news.
        let away: Vec<u32> = absent.iter().filter(|(_, s)| **s != Source::Withdrawal).map(|(&n, _)| n).collect();
        if !away.is_empty() {
            say("known_absence", Level::Info, last + 1, away.len(), away);
        }

        let unseen = |n: &u32| self.numbering.check_in && swiss && !self.players[*n as usize - 1].present;
        let playing: Vec<u32> = all.clone().filter(|n| !absent.contains_key(n) && !unseen(n)).collect();
        if swiss && playing.len() % 2 == 1 {
            say("odd_players", Level::Info, last + 1, playing.len(), vec![]);
            let points: Vec<f64> = self.round_points().iter().map(|r| r.iter().sum()).collect();
            let mut lowest = playing.clone();
            lowest.sort_by(|&a, &b| points[a as usize - 1].total_cmp(&points[b as usize - 1]).then(b.cmp(&a)));
            lowest.truncate(LOWEST);
            let had: BTreeSet<u32> = self.rounds.iter().flat_map(|r| &r.byes).filter(|b| b.kind == ByeType::Pairing).map(|b| b.player).collect();
            if lowest.iter().all(|n| had.contains(n)) {
                say("pab_candidates", Level::Warn, last + 1, lowest.len(), lowest);
            }
        }

        let mut ids: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
        for (number, player) in (1..).zip(&self.players) {
            if let Some(id) = player.fide_id.filter(|&id| id > 0) {
                ids.entry(id).or_default().push(number);
            }
        }
        for same in ids.into_values().filter(|same| same.len() > 1) {
            say("duplicate_fide", Level::Error, last + 1, same.len(), same);
        }
        let unrated: Vec<u32> = playing.iter().copied().filter(|&n| self.players[n as usize - 1].rating.unwrap_or(0) == 0).collect();
        if swiss && !unrated.is_empty() {
            say("missing_rating_source", Level::Warn, last + 1, unrated.len(), unrated);
        }
        if swiss && self.numbers_locked() {
            say("tpn_locked", Level::Info, last, 0, vec![]);
        }
        // Since the last round was paired: what was already paired keeps its numbers.
        if self.desk.log.iter().any(|c| c.round == last + 1 && c.action == Action::Renumber) {
            say("renumbered", Level::Warn, last, 0, vec![]);
        }
        let late: Vec<u32> = self.desk.log.iter().filter(|c| c.round == last + 1 && c.action == Action::LateEntry).flat_map(|c| c.players.clone()).collect();
        if !late.is_empty() {
            say("late_numbered", Level::Warn, last + 1, late.len(), late);
        }
        let alone = if swiss { self.without_opponent(&playing) } else { vec![] };
        if !alone.is_empty() {
            say("forbidden_conflict", Level::Warn, last + 1, alone.len(), alone);
        }
        // Entering results publishes a round (S26) without saying its list was ever
        // put out, which is what this line is about.
        let put_out = self.desk.published.contains(&last) && self.desk.publication.get(&last).is_none_or(|p| p.how != crate::PublishedBy::Results);
        if last > 0 && !known.printed && !put_out {
            say("unprinted_prev", Level::Info, last, 0, vec![]);
        }
        let held = self.phone_held();
        if held > 0 {
            say("held_reports", Level::Warn, last, held, vec![]);
        }
        if let Some(minutes) = known.backup_minutes.filter(|&m| m > BACKUP_MINUTES) {
            say("unsaved_backup", Level::Info, last, minutes as usize, vec![]);
        }
        found
    }

    /// Who the forbidden pairings leave with nobody to play.
    fn without_opponent(&self, playing: &[u32]) -> Vec<u32> {
        let mut barred: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for group in self.kept_apart(self.rounds.len() as u32 + 1) {
            for &a in &group {
                barred.entry(a).or_default().extend(group.iter().filter(|&&b| b != a));
            }
        }
        playing.iter().copied().filter(|&n| {
            let Some(mut out) = barred.get(&n).cloned() else { return false };
            for b in self.rounds.iter().flat_map(|r| &r.boards).filter(|b| b.white == n || b.black == n) {
                // Two who did not play may be paired again (C.04.2, 3.5).
                if !matches!(b.result, Some(GameResult::WhiteForfeitWin | GameResult::BlackForfeitWin | GameResult::DoubleForfeit)) {
                    out.insert(if b.white == n { b.black } else { b.white });
                }
            }
            playing.iter().all(|&o| o == n || out.contains(&o))
        }).collect()
    }

    /// Pairs the next round, and notes in its log what the arbiter was warned
    /// of and passed over.
    pub fn pair_past(&mut self, ignored: &[String], at: &str) -> Result<(), Error> {
        self.pair_next_round()?;
        let round = self.rounds.len() as u32;
        self.desk.log.extend(ignored.iter().map(|text| Change {
            round, at: at.to_owned(), action: Action::Ignored, reason: text.clone(), ..Change::default()
        }));
        Ok(())
    }
}
