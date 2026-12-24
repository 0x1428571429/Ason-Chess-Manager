//! One version of one list, held as text: a line a player, sorted by name, with
//! a few sorted places beside it. A million and a half players stay in one
//! buffer, and the same buffer is what is stored.

use std::collections::HashMap;

use super::Entry;
use crate::pinyin::latin_name;

/// The fields of a line, in order, separated by tabs.
const KEY: usize = 0;
const COMPACT: usize = 1;
const INITIALS: usize = 2;
const LOCAL: usize = 3;
const NAME: usize = 4;

#[derive(Debug, Default)]
pub struct Table {
    text: String,
    /// Where each line starts; lines are sorted by key.
    starts: Vec<u32>,
    by_compact: Vec<u32>,
    by_initials: Vec<u32>,
    by_local: Vec<u32>,
    by_fide: Vec<(u64, u32)>,
    by_national: HashMap<String, u32>,
}

/// Lower case, one space after the comma, full-width forms made plain.
pub(super) fn key_of(name: &str) -> String {
    let plain: String = name.chars().map(|c| match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '\u{3000}' => ' ',
        c => c,
    }).collect();
    let words = plain.to_lowercase().replace(',', ", ");
    words.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",")
}

/// The key without spaces and punctuation: "zhang, wei ming" is "zhangweiming".
pub(super) fn compact_of(name: &str) -> String {
    key_of(name).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether a name is written in Chinese characters.
pub(super) fn is_chinese(name: &str) -> bool {
    name.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
}

/// First letters: of each character of a Chinese name, else of each word.
fn initials_of(local: &str, key: &str) -> String {
    if local.is_empty() {
        return key.split([' ', ',', '-']).filter_map(|w| w.chars().next()).collect();
    }
    // The surname reads differently at the head of a name.
    let first = key.chars().next();
    let rest = local.chars().skip(1).filter_map(|c| latin_name(&c.to_string())?.chars().next().map(|c| c.to_ascii_lowercase()));
    first.into_iter().chain(rest).collect()
}

fn clean(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], " ")
}

/// The line an entry is kept as.
pub(super) fn line_of(e: &Entry) -> String {
    let local = if is_chinese(&e.name) { compact_of(&e.name) } else { String::new() };
    let latin = if !e.latin_name.is_empty() {
        e.latin_name.clone()
    } else if local.is_empty() {
        e.name.clone()
    } else {
        latin_name(&e.name).unwrap_or_else(|| e.name.clone())
    };
    let key = key_of(&latin);
    let number = |n: Option<u32>| n.map_or(String::new(), |n| n.to_string());
    let mut fields = vec![key.clone(), compact_of(&latin), initials_of(&local, &key), local];
    fields.extend([
        clean(&e.name), e.fide_id.map_or(String::new(), |n| n.to_string()), clean(&e.national_id),
        clean(&e.federation), clean(&e.sex), clean(&e.title),
        number(e.standard), number(e.rapid), number(e.blitz), number(e.k), number(e.rapid_k), number(e.blitz_k),
        clean(&e.birth), clean(&e.club), clean(&e.latin_name),
    ]);
    fields.join("\t")
}

impl Table {
    pub fn from_entries(entries: impl IntoIterator<Item = Entry>) -> Table {
        let mut lines: Vec<String> = entries.into_iter().map(|e| line_of(&e)).collect();
        lines.sort_unstable();
        lines.push(String::new());
        Table::from_text(lines.join("\n"))
    }

    /// From what `text` gave: the lines are already sorted.
    pub fn from_text(text: String) -> Table {
        let mut table = Table { starts: Vec::new(), ..Table::default() };
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            table.starts.push(at);
            at += line.len() as u32;
        }
        table.text = text;
        let count = table.starts.len() as u32;
        for place in 0..count {
            if let Ok(id) = table.field(place, 5).parse() {
                table.by_fide.push((id, place));
            }
            let national = table.field(place, 6);
            if !national.is_empty() {
                table.by_national.insert(national.to_lowercase(), place);
            }
        }
        table.by_fide.sort_unstable();
        let sorted = |field: usize| {
            let mut places: Vec<u32> = (0..count).filter(|p| !table.field(*p, field).is_empty()).collect();
            places.sort_by_cached_key(|p| table.field(*p, field));
            places
        };
        let (compact, initials, local) = (sorted(COMPACT), sorted(INITIALS), sorted(LOCAL));
        (table.by_compact, table.by_initials, table.by_local) = (compact, initials, local);
        table
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    fn line(&self, place: u32) -> &str {
        let from = self.starts[place as usize] as usize;
        let to = self.starts.get(place as usize + 1).map_or(self.text.len(), |s| *s as usize);
        self.text[from..to].trim_end_matches('\n')
    }

    fn field(&self, place: u32, n: usize) -> &str {
        self.line(place).split('\t').nth(n).unwrap_or("")
    }

    pub(super) fn key(&self, place: u32) -> &str {
        self.field(place, KEY)
    }

    pub(super) fn entry(&self, place: u32) -> Entry {
        let mut fields = self.line(place).split('\t').skip(NAME);
        let mut next = || fields.next().unwrap_or("").to_owned();
        let name = next();
        let fide_id = next().parse().ok();
        let (national_id, federation, sex, title) = (next(), next(), next(), next());
        let mut number = || next().parse().ok();
        let (standard, rapid, blitz, k, rapid_k, blitz_k) = (number(), number(), number(), number(), number(), number());
        let (birth, club, latin_name) = (next(), next(), next());
        Entry { fide_id, national_id, name, latin_name, federation, sex, title, standard, rapid, blitz, k, rapid_k, blitz_k, birth, club, source: String::new() }
    }

    pub fn by_fide(&self, id: u64) -> Option<Entry> {
        let at = self.by_fide.binary_search_by_key(&id, |(i, _)| *i).ok()?;
        Some(self.entry(self.by_fide[at].1))
    }

    pub fn by_national(&self, id: &str) -> Option<Entry> {
        self.by_national.get(&id.trim().to_lowercase()).map(|p| self.entry(*p))
    }

    /// The places whose field starts so, out of one sorted order.
    fn starting<'a>(&'a self, order: &'a [u32], field: usize, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        let from = order.partition_point(|p| self.field(*p, field) < prefix);
        order[from..].iter().copied().take_while(move |p| self.field(*p, field).starts_with(prefix))
    }

    pub(super) fn key_starting<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        let from = self.starts.partition_point(|at| self.text[*at as usize..].split('\t').next().unwrap_or("") < prefix) as u32;
        (from..self.len() as u32).take_while(move |p| self.key(*p).starts_with(prefix))
    }

    pub(super) fn compact_starting<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.starting(&self.by_compact, COMPACT, prefix)
    }

    pub(super) fn initials_starting<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.starting(&self.by_initials, INITIALS, prefix)
    }

    pub(super) fn local_starting<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = u32> + 'a {
        self.starting(&self.by_local, LOCAL, prefix)
    }

    /// The places whose name, Latin or Chinese, holds `part`: one pass over
    /// the whole buffer.
    pub(super) fn holding(&self, part: &str) -> Vec<u32> {
        let mut found: Vec<u32> = Vec::new();
        for (at, _) in self.text.match_indices(part) {
            let place = self.starts.partition_point(|s| *s as usize <= at) as u32 - 1;
            if found.last() == Some(&place) {
                continue;
            }
            let before = self.text[self.starts[place as usize] as usize..at].matches('\t').count();
            if before == KEY || before == LOCAL {
                found.push(place);
            }
        }
        found
    }

    pub(super) fn places(&self) -> impl Iterator<Item = u32> {
        0..self.len() as u32
    }
}
