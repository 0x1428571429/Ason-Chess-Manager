//! The FIDE combined rating list: fixed-width text, one player per line. It has
//! well over a million lines, so it is read line by line and never held whole.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead};

use serde::{Deserialize, Serialize};

use crate::{Error, Player, Tournament};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub fide_id: u64,
    pub name: String,
    pub federation: String,
    pub sex: String,
    pub title: String,
    pub standard: Option<u32>,
    pub rapid: Option<u32>,
    pub blitz: Option<u32>,
    pub birth: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RatingKind {
    #[default]
    Standard,
    Rapid,
    Blitz,
}

impl Entry {
    /// A player without a rapid or blitz rating enters on the standard one.
    pub fn rating(&self, kind: RatingKind) -> Option<u32> {
        match kind {
            RatingKind::Standard => self.standard,
            RatingKind::Rapid => self.rapid.or(self.standard),
            RatingKind::Blitz => self.blitz.or(self.standard),
        }
    }

    pub fn player(&self, kind: RatingKind) -> Player {
        Player {
            name: self.name.clone(),
            rating: self.rating(kind),
            fide_id: Some(self.fide_id),
            title: self.title.clone(),
            federation: self.federation.clone(),
            birth: self.birth.clone(),
            sex: self.sex.clone(),
            ..Player::default()
        }
    }
}

/// Where each column starts, taken from the heading line of the file.
pub struct Layout {
    /// (heading, first character), in file order.
    columns: Vec<(String, usize)>,
}

impl Layout {
    pub fn from_heading(line: &str) -> Option<Layout> {
        let mut columns = Vec::new();
        let mut previous = ' ';
        for (at, c) in line.trim_end().chars().enumerate() {
            if previous == ' ' && c != ' ' {
                columns.push((String::new(), at));
            }
            if c != ' ' {
                columns.last_mut()?.0.push(c);
            }
            previous = c;
        }
        // "ID Number" is one column.
        columns.retain(|(name, _)| name != "Number");
        let layout = Layout { columns };
        ["ID", "Name", "SRtng"].iter().all(|n| layout.range(n).is_some()).then_some(layout)
    }

    fn range(&self, name: &str) -> Option<(usize, usize)> {
        let at = self.columns.iter().position(|(n, _)| n == name)?;
        Some((self.columns[at].1, self.columns.get(at + 1).map_or(usize::MAX, |c| c.1)))
    }

    fn entry(&self, line: &str) -> Option<Entry> {
        let chars: Vec<char> = line.chars().collect();
        let field = |name: &str| {
            let Some((from, to)) = self.range(name) else { return String::new() };
            let to = to.min(chars.len());
            chars[from.min(to)..to].iter().collect::<String>().trim().to_owned()
        };
        let number = |name: &str| field(name).parse().ok().filter(|n| *n > 0);
        // A woman may hold both; the one ranking higher in C.04.2 counts.
        let (open, women) = (field("Tit"), field("WTit"));
        let title = if Player::title_place(&women) < Player::title_place(&open) || open.is_empty() { women } else { open };
        Some(Entry {
            fide_id: field("ID").parse().ok().filter(|n| *n > 0)?,
            name: Some(field("Name")).filter(|n| !n.is_empty())?,
            federation: field("Fed"),
            sex: field("Sex"),
            title,
            standard: number("SRtng"),
            rapid: number("RRtng"),
            blitz: number("BRtng"),
            birth: field("B-day").trim_start_matches('0').to_owned(),
        })
    }
}

/// Whether the file starts like the list: the heading and one player.
pub fn check(mut reader: impl BufRead) -> io::Result<bool> {
    let mut read = || -> io::Result<String> {
        let mut bytes = Vec::new();
        reader.read_until(b'\n', &mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).trim_end().to_owned())
    };
    let layout = Layout::from_heading(&read()?);
    let first = read()?;
    Ok(layout.is_some_and(|l| l.entry(&first).is_some()))
}

/// Calls `visit` for each line that passes `wanted`, until it answers false.
fn scan(mut reader: impl BufRead, wanted: impl Fn(&str) -> bool, mut visit: impl FnMut(Entry) -> bool) -> io::Result<()> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "not a FIDE combined rating list");
    let mut bytes = Vec::new();
    reader.read_until(b'\n', &mut bytes)?;
    let layout = Layout::from_heading(&String::from_utf8_lossy(&bytes)).ok_or_else(bad)?;
    loop {
        bytes.clear();
        if reader.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(());
        }
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_end();
        if wanted(line) && layout.entry(line).is_some_and(|entry| !visit(entry)) {
            return Ok(());
        }
    }
}

/// A number is a FIDE ID; anything else is words that must all be in the name.
pub fn search(reader: impl BufRead, query: &str, limit: usize) -> io::Result<Vec<Entry>> {
    let words: Vec<String> = query.to_lowercase().split([' ', ',']).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    let id: Option<u64> = query.trim().parse().ok();
    let mut found = Vec::new();
    if words.is_empty() {
        return Ok(found);
    }
    let wanted = |line: &str| {
        let line = line.to_lowercase();
        words.iter().all(|w| line.contains(w.as_str()))
    };
    scan(reader, wanted, |entry| {
        let name = entry.name.to_lowercase();
        if id.map_or_else(|| words.iter().all(|w| name.contains(w.as_str())), |id| entry.fide_id == id) {
            found.push(entry);
        }
        found.len() < limit
    })?;
    Ok(found)
}

pub fn by_ids(reader: impl BufRead, ids: &HashSet<u64>) -> io::Result<HashMap<u64, Entry>> {
    let mut found = HashMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    let wanted = |line: &str| line.split_whitespace().next().and_then(|id| id.parse().ok()).is_some_and(|id| ids.contains(&id));
    scan(reader, wanted, |entry| {
        found.insert(entry.fide_id, entry);
        found.len() < ids.len()
    })?;
    Ok(found)
}

/// One detail the list would change.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub player: String,
    pub field: &'static str,
    pub before: String,
    pub after: String,
}

impl Tournament {
    pub fn fide_ids(&self) -> HashSet<u64> {
        self.players.iter().filter_map(|p| p.fide_id).collect()
    }

    pub fn add_rated(&mut self, entry: &Entry, kind: RatingKind) -> Result<(), Error> {
        if self.fide_ids().contains(&entry.fide_id) {
            return Err(Error::Duplicate);
        }
        self.add_player(entry.player(kind))
    }

    /// Brings rating, title and federation up to date from the list, and fills
    /// an empty sex or birth year. Names stay as entered. A value the list
    /// lacks leaves the old one.
    pub fn apply_ratings(&mut self, list: &HashMap<u64, Entry>, kind: RatingKind) -> Result<Vec<Change>, Error> {
        let mut changes = Vec::new();
        let mut updates = Vec::new();
        for (number, old) in (1u32..).zip(&self.players) {
            let Some(entry) = old.fide_id.and_then(|id| list.get(&id)) else { continue };
            let mut new = old.clone();
            let mut note = |field, before: &str, after: &str| {
                changes.push(Change { player: old.name.clone(), field, before: before.to_owned(), after: after.to_owned() });
            };
            let shown = |r: Option<u32>| r.map_or(String::new(), |r| r.to_string());
            if let Some(rating) = entry.rating(kind).filter(|r| Some(*r) != old.rating) {
                note("rating", &shown(old.rating), &rating.to_string());
                new.rating = Some(rating);
            }
            for (field, value, from, keep) in [
                ("title", &mut new.title, &entry.title, false),
                ("federation", &mut new.federation, &entry.federation, false),
                ("sex", &mut new.sex, &entry.sex, true),
                ("birth", &mut new.birth, &entry.birth, true),
            ] {
                if !from.is_empty() && value != from && !(keep && !value.is_empty()) {
                    note(field, value, from);
                    value.clone_from(from);
                }
            }
            if new != *old {
                updates.push((number, new));
            }
        }
        // Store all first: sorting before the first round moves the numbers.
        for (number, player) in updates {
            self.players[number as usize - 1] = player;
        }
        if self.rounds.is_empty() {
            self.rank_players();
        }
        Ok(changes)
    }
}
