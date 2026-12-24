//! The search of S08 3.1, in Swiss-Manager's syntax with Chinese added.

use std::collections::{BTreeSet, HashMap};

use super::table::{compact_of, is_chinese, key_of};
use super::{Entry, Library, RatingKind, Table};
use crate::pinyin::latin_name;

enum Query {
    Fide(u64),
    National(String),
    /// `*zog`: anywhere in the name.
    Part(String),
    /// `Sur,G`: the start of the surname and of the given name.
    Halves(String, String),
    Words(String),
}

fn parse(text: &str) -> Query {
    let text = text.trim().replace('，', ",");
    if let Some(part) = text.strip_prefix('*') {
        return Query::Part(key_of(part));
    }
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    let rest = text.get(1..).unwrap_or("");
    match text.chars().next() {
        Some('f' | 'F') if digits(rest) => return rest.parse().map_or(Query::Words(String::new()), Query::Fide),
        Some('i' | 'I') if digits(rest) => return Query::National(rest.to_owned()),
        _ if digits(&text) => return text.parse().map_or(Query::Words(String::new()), Query::Fide),
        _ => {}
    }
    match text.split_once(',') {
        Some((surname, given)) if !given.trim().is_empty() => Query::Halves(key_of(surname), key_of(given)),
        _ => Query::Words(key_of(text.trim_end_matches(','))),
    }
}

/// The places of one table the words point at.
fn words(table: &Table, words: &str, limit: usize) -> BTreeSet<u32> {
    let compact = compact_of(words);
    let mut found = BTreeSet::new();
    if compact.is_empty() {
        return found;
    }
    if is_chinese(words) {
        found.extend(table.local_starting(&compact));
        // The same name in a list written in Latin letters.
        if let Some(latin) = latin_name(words) {
            found.extend(table.compact_starting(&compact_of(&latin)));
        }
        return found;
    }
    found.extend(table.key_starting(words));
    found.extend(table.compact_starting(&compact));
    if !words.contains([' ', ',']) && compact.len() <= 6 {
        found.extend(table.initials_starting(&compact));
    }
    // Words in another order, or out of the middle of a name.
    let parts: Vec<&str> = words.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    if found.len() < limit && parts.len() > 1 {
        let longest = parts.iter().max_by_key(|p| p.len()).copied().unwrap_or_default();
        found.extend(table.holding(longest).into_iter().filter(|p| parts.iter().all(|w| table.key(*p).contains(w))));
    }
    found
}

fn matches(table: &Table, query: &Query, limit: usize) -> Vec<Entry> {
    let places: Vec<u32> = match query {
        Query::Fide(id) => return table.by_fide(*id).into_iter().collect(),
        Query::National(id) => return table.by_national(id).into_iter().collect(),
        Query::Part(part) if part.is_empty() => Vec::new(),
        Query::Part(part) => table.holding(part),
        Query::Halves(surname, given) => table
            .key_starting(surname)
            .filter(|p| table.key(*p).split_once(", ").is_some_and(|(_, g)| g.starts_with(given.as_str())))
            .collect(),
        Query::Words(text) => words(table, text, limit).into_iter().collect(),
    };
    places.into_iter().map(|p| table.entry(p)).collect()
}

impl Library {
    /// At most `limit` people, the highest rated first. Someone on two lists
    /// is shown once, from the list that comes first in the order of priority.
    pub fn search(&self, text: &str, kind: RatingKind, limit: usize) -> Vec<Entry> {
        let mut only = None;
        let mut query = parse(text);
        // "Surname,FIDE": only that list.
        if let Query::Halves(before, after) = &query {
            if let Some(source) = self.sources().into_iter().find(|s| s.to_lowercase() == *after) {
                only = Some(source);
                query = Query::Words(before.clone());
            }
        }
        let mut found: Vec<Entry> = Vec::new();
        let mut seen: HashMap<u64, usize> = HashMap::new();
        for (source, table) in self.current_tables() {
            if only.as_ref().is_some_and(|o| *o != source) {
                continue;
            }
            for mut entry in matches(table, &query, limit) {
                entry.source = source.clone();
                match entry.fide_id.and_then(|id| seen.get(&id).copied()) {
                    Some(at) => {
                        let first = &mut found[at];
                        for (value, other) in [(&mut first.national_id, entry.national_id), (&mut first.club, entry.club)] {
                            if value.is_empty() {
                                *value = other;
                            }
                        }
                    }
                    None => {
                        if let Some(id) = entry.fide_id {
                            seen.insert(id, found.len());
                        }
                        found.push(entry);
                    }
                }
            }
        }
        found.sort_by_cached_key(|e| (std::cmp::Reverse(e.rating(kind).unwrap_or(0)), key_of(&e.name)));
        found.truncate(limit);
        found
    }
}
