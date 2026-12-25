//! What is wrong with an event for a federation, found before any file is made.

use serde::Serialize;

use super::{Config, Profile};
use crate::{Player, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProblemKind {
    /// Something left empty.
    Missing,
    /// Letters the federation does not take.
    Letters,
    /// A value of the wrong shape.
    Shape,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// The starting number; 0 is the event itself.
    pub number: u32,
    pub name: String,
    /// nationalId, birth, sex, club, fideId, name, eventId, state, rounds.
    pub field: &'static str,
    pub kind: ProblemKind,
    /// No file while this stands; the others can be overridden.
    pub blocking: bool,
    /// The line of the report this player is on.
    pub line: Option<u32>,
}

/// The US postal codes.
const STATES: &str = "AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY DC PR GU VI";

/// An accented Latin letter written plainly.
fn plain_letter(c: char) -> Option<&'static str> {
    const TABLE: [(&str, &str); 30] = [
        ("àáâãäåāăą", "a"), ("ÀÁÂÃÄÅĀĂĄ", "A"), ("çćĉċč", "c"), ("ÇĆĈĊČ", "C"), ("ďđ", "d"), ("ĎĐ", "D"),
        ("èéêëēĕėęě", "e"), ("ÈÉÊËĒĔĖĘĚ", "E"), ("ĝğġģ", "g"), ("ĜĞĠĢ", "G"), ("ìíîïĩīĭįı", "i"), ("ÌÍÎÏĨĪĬĮİ", "I"),
        ("ĺļľŀł", "l"), ("ĹĻĽĿŁ", "L"), ("ñńņň", "n"), ("ÑŃŅŇ", "N"), ("òóôõöøōŏő", "o"), ("ÒÓÔÕÖØŌŎŐ", "O"),
        ("ŕŗř", "r"), ("ŔŖŘ", "R"), ("śŝşšș", "s"), ("ŚŜŞŠȘ", "S"), ("ţťŧț", "t"), ("ŢŤŦȚ", "T"),
        ("ùúûüũūŭůűų", "u"), ("ÙÚÛÜŨŪŬŮŰŲ", "U"), ("ýÿŷ", "y"), ("ß", "ss"), ("æ", "ae"), ("œ", "oe"),
    ];
    TABLE.iter().find(|(from, _)| from.contains(c)).map(|&(_, to)| to)
}

/// The name in plain letters, or nothing when it has letters we cannot turn.
pub fn deaccent(name: &str) -> Option<String> {
    name.chars().map(|c| if c.is_ascii() { Some(c.to_string()) } else { plain_letter(c).map(str::to_owned) }).collect()
}

fn reported_name(p: &Player) -> &str {
    if p.latin_name.is_empty() { &p.name } else { &p.latin_name }
}

fn empty(p: &Player, field: &str) -> Option<&'static str> {
    let (name, missing) = match field {
        "nationalId" => ("nationalId", p.national_id.trim().is_empty()),
        "birth" => ("birth", p.birth.trim().is_empty()),
        "sex" => ("sex", p.sex.trim().is_empty()),
        "club" => ("club", p.club.trim().is_empty()),
        "fideId" => ("fideId", p.fide_id.is_none()),
        _ => return None,
    };
    missing.then_some(name)
}

impl Tournament {
    /// Problems for a report of the rounds up to `to`.
    pub fn problems(&self, profile: &Profile, to: u32) -> Vec<Problem> {
        let mut out = Vec::new();
        let lines: std::collections::HashMap<u32, u32> = self
            .trf_report(crate::trf::Version::Trf26, Some(to))
            .map(|text| (1..).zip(text.lines()).filter(|(_, l)| l.starts_with("001 ")).filter_map(|(i, l)| Some((l.get(4..8)?.trim().parse().ok()?, i))).collect())
            .unwrap_or_default();
        let mut add = |number: u32, name: &str, field, kind, blocking| out.push(Problem { number, name: name.to_owned(), field, kind, blocking, line: lines.get(&number).copied() });
        for (number, p) in (1..).zip(&self.players) {
            for field in &profile.required {
                if let Some(field) = empty(p, field) {
                    add(number, &p.name, field, ProblemKind::Missing, profile.blocking.iter().any(|b| b == field));
                }
            }
            let name = reported_name(p);
            // Latin with accents is up to U+024F; a report cannot carry more.
            let taken = |c: char| c.is_ascii() || (profile.charset != "ascii" && c <= '\u{24f}');
            if !name.chars().all(taken) {
                add(number, &p.name, "name", ProblemKind::Letters, true);
            }
            let id = p.national_id.trim();
            if profile.uscf && !id.is_empty() && !(id.len() == 8 && id.bytes().all(|b| b.is_ascii_digit())) {
                add(number, &p.name, "nationalId", ProblemKind::Shape, true);
            }
        }
        if profile.uscf {
            let event = &self.filing.event_id;
            if !(event.len() == 12 && event.bytes().all(|b| b.is_ascii_digit())) {
                add(0, "", "eventId", ProblemKind::Shape, true);
            }
            if !STATES.split(' ').any(|s| s == self.filing.state) {
                add(0, "", "state", ProblemKind::Shape, true);
            }
            if self.rounds.len() > 32 {
                add(0, "", "rounds", ProblemKind::Shape, true);
            }
        }
        out
    }

    /// What the one-click conversion would write, to look at first.
    pub(super) fn plain_names(&self) -> Vec<(u32, String, String)> {
        let changed = |(n, p): (u32, &Player)| {
            let name = reported_name(p);
            deaccent(name).filter(|plain| plain != name).map(|plain| (n, name.to_owned(), plain))
        };
        (1..).zip(&self.players).filter_map(changed).collect()
    }

    pub(super) fn apply_deaccent(&mut self) {
        for p in &mut self.players {
            let name = reported_name(p);
            if let Some(plain) = deaccent(name).filter(|plain| plain != name) {
                p.latin_name = plain;
                p.latin_source = "manual".into();
            }
        }
    }

    /// Numbers for players without one, where the federation's rule is verified.
    pub(super) fn placeholders(&mut self, config: &Config) -> Result<(), crate::Error> {
        let prefix = config.profile(&self.filing.federation).and_then(|p| p.placeholder.clone()).ok_or(crate::Error::NoSuchEntry)?;
        let mut next = 0;
        let taken: std::collections::HashSet<String> = self.players.iter().map(|p| p.national_id.clone()).collect();
        for p in self.players.iter_mut().filter(|p| p.national_id.trim().is_empty()) {
            p.national_id = loop {
                next += 1;
                let id = format!("{prefix}{next:04}");
                if !taken.contains(&id) {
                    break id;
                }
            };
        }
        Ok(())
    }
}
