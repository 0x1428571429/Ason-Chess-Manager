//! Bringing the players of an event up to date from the lists (S08 4 and R78).
//! A player is changed on their own only when the ID matches, or when name and
//! year of birth point at one person; everything else is left to the arbiter.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::table::{compact_of, is_chinese};
use super::{Entry, Library};
use crate::pinyin::latin_name;
use crate::reports::birth_year;
use crate::{Error, Player, Tournament};

/// One detail the list would change.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldChange {
    pub field: &'static str,
    pub before: String,
    pub after: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub number: u32,
    pub name: String,
    pub changes: Vec<FieldChange>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Reason {
    /// Several people with this name and year.
    Namesakes { count: usize, year: i32 },
    /// Several people with this name, and no year to tell them apart.
    Ambiguous { count: usize },
    /// One person of this name, but nothing else says it is them.
    NameOnly,
    /// The namesake born the same year has another ID.
    IdConflict { own: String, other: String },
    /// The player's ID is on no list.
    IdGone,
    /// Nobody of this name is on a list.
    NotFound,
}

/// Someone who is not changed on their own.
#[derive(Debug, Serialize)]
pub struct Doubt {
    pub number: u32,
    pub name: String,
    #[serde(flatten)]
    pub reason: Reason,
    /// Who the arbiter may choose.
    pub candidates: Vec<Entry>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refresh {
    pub updates: Vec<Row>,
    /// Waiting for the arbiter to choose.
    pub confirm: Vec<Doubt>,
    /// Left as they are.
    pub missing: Vec<Doubt>,
    pub unchanged: usize,
    pub version: String,
}

/// Who the arbiter chose for one of the players in doubt; neither ID is "leave
/// this player as they are".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choice {
    pub fide_id: Option<u64>,
    pub national_id: String,
}

/// A line of the event's record of updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Update {
    pub at: String,
    pub version: String,
    pub players: usize,
}

/// A name as compared: without spaces or case, Chinese read as pinyin.
fn same_as(name: &str) -> String {
    let latin = if is_chinese(name) { latin_name(name) } else { None };
    compact_of(latin.as_deref().unwrap_or(name))
}

/// The people of the current lists under each of these names.
fn namesakes(library: &Library, t: &Tournament) -> HashMap<String, Vec<Entry>> {
    let mut wanted: HashMap<String, Vec<Entry>> = t.players.iter().map(|p| (same_as(&p.name), Vec::new())).collect();
    for (source, table) in library.current_tables() {
        for (name, found) in &mut wanted {
            for place in table.compact_starting(name) {
                let entry = table.entry(place);
                let exact = same_as(&entry.name) == *name || compact_of(&entry.latin_name) == *name;
                // Two lists may both have one person.
                if exact && !found.iter().any(|f| f.fide_id.is_some() && f.fide_id == entry.fide_id) {
                    found.push(Entry { source: source.clone(), ..entry });
                }
            }
        }
    }
    wanted
}

enum Matched {
    One(Box<Entry>),
    Doubt(Reason, Vec<Entry>),
}

fn matched(library: &Library, p: &Player, named: &[Entry]) -> Matched {
    let by_id = p.fide_id.and_then(|id| library.find_fide(id)).or_else(|| {
        if p.national_id.is_empty() {
            return None;
        }
        library.current_tables().find_map(|(source, table)| table.by_national(&p.national_id).map(|e| Entry { source: source.clone(), ..e }))
    });
    let year = birth_year(&p.birth);
    let born: Vec<Entry> = named.iter().filter(|e| year.is_some() && birth_year(&e.birth) == year).cloned().collect();
    if let Some(entry) = by_id {
        return match (p.fide_id, entry.fide_id) {
            (Some(own), Some(other)) if own != other => Matched::Doubt(Reason::IdConflict { own: own.to_string(), other: other.to_string() }, vec![entry]),
            _ => Matched::One(Box::new(entry)),
        };
    }
    if p.fide_id.is_some() || !p.national_id.is_empty() {
        // Never moved to another ID by name alone.
        let own = p.fide_id.map_or_else(|| p.national_id.clone(), |id| id.to_string());
        let other = born.iter().find_map(|e| e.fide_id.map(|id| id.to_string()).filter(|_| p.fide_id.is_some()));
        return match other {
            Some(other) => Matched::Doubt(Reason::IdConflict { own, other }, born),
            None => Matched::Doubt(Reason::IdGone, Vec::new()),
        };
    }
    match (born.len(), named.len()) {
        (1, _) => Matched::One(Box::new(born[0].clone())),
        (count @ 2.., _) => Matched::Doubt(Reason::Namesakes { count, year: year.unwrap_or_default() }, born),
        (0, 0) => Matched::Doubt(Reason::NotFound, Vec::new()),
        (0, 1) => Matched::Doubt(Reason::NameOnly, named.to_vec()),
        (0, count) => Matched::Doubt(Reason::Ambiguous { count }, named.to_vec()),
    }
}

impl Tournament {
    /// The player as the entry makes them, and what differs, in the fields
    /// asked for. A value the list lacks leaves the old one; sex and year of
    /// birth are only filled in; a Chinese name stays.
    fn renewed(&self, old: &Player, entry: &Entry, fields: Option<&[String]>) -> (Player, Vec<FieldChange>) {
        let kind = self.rating_rules.kind;
        let mut new = old.clone();
        let mut changes = Vec::new();
        let asked = |field: &str| fields.is_none_or(|f| f.iter().any(|x| x == field));
        let mut note = |field: &'static str, before: String, after: String| changes.push(FieldChange { field, before, after });
        let shown = |r: Option<u32>| r.map_or(String::new(), |r| r.to_string());
        for (field, value, from) in [("rating", &mut new.rating, entry.rating(kind)), ("k", &mut new.k, entry.k_of(kind))] {
            if asked(field) && from.is_some() && *value != from {
                note(field, shown(*value), shown(from));
                *value = from;
            }
        }
        if kind != super::RatingKind::Standard && asked("rating") && entry.standard.is_some() {
            new.standard_rating = entry.standard;
        }
        if asked("fideId") && new.fide_id.is_none() && entry.fide_id.is_some() {
            note("fideId", String::new(), entry.fide_id.map_or(String::new(), |id| id.to_string()));
            new.fide_id = entry.fide_id;
        }
        let renamed = !is_chinese(&old.name) && !is_chinese(&entry.name) && same_text(&old.name) != same_text(&entry.name);
        for (field, value, from, keep) in [
            ("name", &mut new.name, &entry.name, !renamed),
            ("title", &mut new.title, &entry.title, false),
            ("federation", &mut new.federation, &entry.federation, false),
            ("sex", &mut new.sex, &entry.sex, !old.sex.is_empty()),
            ("birth", &mut new.birth, &entry.birth, !old.birth.is_empty()),
            ("nationalId", &mut new.national_id, &entry.national_id, !old.national_id.is_empty()),
        ] {
            if asked(field) && !from.is_empty() && value != from && !keep {
                note(field, value.clone(), from.clone());
                value.clone_from(from);
            }
        }
        (new, changes)
    }

    /// What updating would do, without doing it.
    pub fn preview_refresh(&self, library: &Library) -> Refresh {
        let named = namesakes(library, self);
        let mut refresh = Refresh { version: library.label(), ..Refresh::default() };
        for (number, p) in (1u32..).zip(&self.players) {
            match matched(library, p, &named[&same_as(&p.name)]) {
                Matched::One(entry) => match self.renewed(p, &entry, None).1 {
                    changes if changes.is_empty() => refresh.unchanged += 1,
                    changes => refresh.updates.push(Row { number, name: p.name.clone(), changes }),
                },
                Matched::Doubt(reason, candidates) => {
                    let choose = !candidates.is_empty() && !matches!(reason, Reason::IdConflict { .. });
                    let doubt = Doubt { number, name: p.name.clone(), reason, candidates };
                    if choose { refresh.confirm.push(doubt) } else { refresh.missing.push(doubt) }
                }
            }
        }
        refresh
    }

    /// Updates everyone the preview listed and everyone chosen; each player in
    /// doubt must have a choice. `resort` gives the starting numbers again.
    pub fn refresh(
        &mut self,
        library: &Library,
        choices: &BTreeMap<u32, Choice>,
        fields: &[String],
        resort: bool,
        at: &str,
    ) -> Result<(), Error> {
        let named = namesakes(library, self);
        let preview = self.preview_refresh(library);
        if preview.confirm.iter().any(|d| !choices.contains_key(&d.number)) {
            return Err(Error::Undecided);
        }
        let mut renewed = Vec::new();
        for (number, p) in (1u32..).zip(&self.players) {
            let entry = match matched(library, p, &named[&same_as(&p.name)]) {
                Matched::One(entry) => Some(*entry),
                Matched::Doubt(reason, candidates) => choices.get(&number).filter(|_| !matches!(reason, Reason::IdConflict { .. })).and_then(|c| {
                    candidates.into_iter().find(|e| {
                        (c.fide_id.is_some() && e.fide_id == c.fide_id) || (!c.national_id.is_empty() && e.national_id == c.national_id)
                    })
                }),
            };
            if let Some(entry) = entry {
                let mut new = self.renewed(p, &entry, Some(fields)).0;
                if !self.rounds.is_empty() && new.rating != p.rating && new.entry_rating.is_none() {
                    new.entry_rating = Some(p.rating.unwrap_or(0));
                }
                if new != *p {
                    renewed.push((number, new));
                }
            }
        }
        let count = renewed.len();
        for (number, player) in renewed {
            self.players[number as usize - 1] = player;
        }
        if resort {
            self.sort_numbers(self.numbering.clone(), true, "", at)?;
        }
        if count > 0 {
            self.rating_rules.version = preview.version.clone();
            self.rating_rules.updates.push(Update { at: at.to_owned(), version: preview.version, players: count });
        }
        Ok(())
    }
}

/// Spacing and case are not a change of name.
fn same_text(name: &str) -> String {
    super::table::key_of(name)
}
