//! Entering people from the lists: one, by filter, or by a column of IDs.

use serde::Deserialize;

use super::{Entry, Library, RatingKind};
use crate::reports::birth_year;
use crate::{Error, Player, Tournament};

/// The choices of "add many from the list"; what is empty does not filter.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filter {
    pub federation: String,
    pub club: String,
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub sex: String,
    pub born_from: Option<i32>,
    pub born_to: Option<i32>,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        self.federation.trim().is_empty() && self.club.trim().is_empty() && self.sex.is_empty()
            && [self.min, self.max].iter().all(Option::is_none) && [self.born_from, self.born_to].iter().all(Option::is_none)
    }

    fn takes(&self, e: &Entry, kind: RatingKind) -> bool {
        let rating = e.rating(kind).unwrap_or(0);
        let year = birth_year(&e.birth);
        (self.federation.trim().is_empty() || e.federation.eq_ignore_ascii_case(self.federation.trim()))
            && (self.club.trim().is_empty() || e.club.to_lowercase().contains(&self.club.trim().to_lowercase()))
            && self.min.is_none_or(|m| rating >= m)
            && self.max.is_none_or(|m| rating > 0 && rating <= m)
            && (self.sex.is_empty() || e.sex.eq_ignore_ascii_case(&self.sex))
            && self.born_from.is_none_or(|y| year.is_some_and(|b| b >= y))
            && self.born_to.is_none_or(|y| year.is_some_and(|b| b <= y))
    }
}

impl Library {
    /// The people the filter takes, the highest rated first, at most `limit`,
    /// and how many there are in all. An empty filter takes nobody.
    pub fn filtered(&self, filter: &Filter, kind: RatingKind, limit: usize) -> (Vec<Entry>, usize) {
        let mut found = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if !filter.is_empty() {
            for (source, table) in self.current_tables() {
                for place in table.places() {
                    let mut entry = table.entry(place);
                    if filter.takes(&entry, kind) && entry.fide_id.is_none_or(|id| seen.insert(id)) {
                        entry.source = source.clone();
                        found.push(entry);
                    }
                }
            }
        }
        let total = found.len();
        found.sort_by_cached_key(|e| (std::cmp::Reverse(e.rating(kind).unwrap_or(0)), e.name.clone()));
        found.truncate(limit);
        (found, total)
    }

    pub fn find_fide(&self, id: u64) -> Option<Entry> {
        self.current_tables().find_map(|(source, table)| table.by_fide(id).map(|e| Entry { source: source.clone(), ..e }))
    }

    /// One FIDE ID a line; the ones no list has are given back.
    pub fn by_fide_ids(&self, text: &str) -> (Vec<Entry>, Vec<String>) {
        let (mut found, mut unknown) = (Vec::new(), Vec::new());
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match line.parse().ok().and_then(|id| self.find_fide(id)) {
                Some(entry) => found.push(entry),
                None => unknown.push(line.to_owned()),
            }
        }
        (found, unknown)
    }
}

impl Tournament {
    /// The row, from 1, of the person the list's entry is, if already entered.
    pub fn row_of(&self, entry: &Entry) -> Option<u32> {
        let same = |p: &Player| {
            (entry.fide_id.is_some() && p.fide_id == entry.fide_id)
                || (!entry.national_id.is_empty() && p.national_id.eq_ignore_ascii_case(&entry.national_id)
                    && (p.federation.is_empty() || entry.federation.is_empty() || p.federation == entry.federation))
        };
        self.players.iter().position(same).map(|i| i as u32 + 1)
    }

    /// The player the entry becomes in this event.
    fn taken(&self, entry: &Entry) -> Player {
        entry.player(self.rating_rules.kind)
    }

    pub fn add_rated(&mut self, entry: &Entry, version: &str) -> Result<(), Error> {
        if self.row_of(entry).is_some() {
            return Err(Error::Duplicate);
        }
        self.add_player(self.taken(entry))?;
        self.note_version(version);
        Ok(())
    }

    /// Adds everyone not yet in, in one step.
    pub fn add_many_rated(&mut self, entries: &[Entry], version: &str) -> Result<(), Error> {
        let mut players: Vec<Player> = Vec::new();
        let mut ids = std::collections::HashSet::new();
        for entry in entries {
            if self.row_of(entry).is_none() && entry.fide_id.is_none_or(|id| ids.insert(id)) {
                players.push(self.taken(entry));
            }
        }
        if !players.is_empty() {
            self.add_players(players)?;
            self.note_version(version);
        }
        Ok(())
    }

    /// The rating the event is played on. Before round 1 the starting numbers
    /// follow at once.
    pub fn set_rating(&mut self, kind: RatingKind, standard_fallback: bool) {
        self.rating_rules.kind = kind;
        self.rating_rules.standard_fallback = standard_fallback;
        if self.rounds.is_empty() {
            self.rank_players();
        }
    }

    fn note_version(&mut self, version: &str) {
        if !version.is_empty() {
            self.rating_rules.version = version.to_owned();
        }
    }
}
