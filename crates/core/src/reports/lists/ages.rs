//! Ages and age groups, and the categories of an event.

use crate::reports::Request;
use std::fmt;
use crate::{Player, Tournament};

/// The year of birth, however the date was typed or imported: the first four
/// digits in a row, or the head of a `yyyymmdd`.
pub(crate) fn birth_year(birth: &str) -> Option<i32> {
    birth.split(|c: char| !c.is_ascii_digit()).find(|run| matches!(run.len(), 4 | 8))?.get(..4)?.parse().ok()
}

/// The day ages are counted on. FIDE's is 1 January of the year the event is
/// played in, and counts by the year of birth alone; so does 31 December.
/// Any other cut-off, a school year's say, looks at the birthday too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl From<i32> for Reference {
    fn from(year: i32) -> Self {
        Reference { year, month: 1, day: 1 }
    }
}

impl Reference {
    /// From `yyyy-mm-dd`.
    pub fn parse(date: &str) -> Option<Self> {
        let mut parts = date.split('-').map(|p| p.parse::<u32>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        (parts.next().is_none() && (1900..=2999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day))
            .then_some(Reference { year: year as i32, month, day })
    }

    fn by_birth_year(self) -> bool {
        matches!((self.month, self.day), (1, 1) | (12, 31))
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Month and day of a full date of birth, year first or last.
fn month_day(birth: &str) -> Option<(u32, u32)> {
    let runs: Vec<&str> = birth.split(|c: char| !c.is_ascii_digit()).filter(|r| !r.is_empty()).collect();
    let (month, day) = match runs.as_slice() {
        [whole, ..] if whole.len() == 8 => (whole.get(4..6)?, whole.get(6..)?),
        [year, month, day, ..] if year.len() == 4 => (*month, *day),
        [day, month, year, ..] if year.len() == 4 => (*month, *day),
        _ => return None,
    };
    let (month, day) = (month.parse().ok()?, day.parse().ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some((month, day))
}

/// The age counted on that day. Every age rule goes through this. With the
/// year of birth alone, or FIDE's cut-off, U12 in 2027 is everyone born in
/// 2015 or later.
pub(crate) fn age_in(birth: &str, on: impl Into<Reference>) -> Option<i32> {
    let on = on.into();
    let born = birth_year(birth)?;
    let later = !on.by_birth_year() && month_day(birth).is_some_and(|md| md > (on.month, on.day));
    Some(on.year - born - i32::from(later))
}

/// The age group on that day, as youth and senior events count.
pub fn age_group(birth: &str, on: impl Into<Reference>) -> String {
    let Some(age) = age_in(birth, on) else { return String::new() };
    match age {
        age @ 0..=20 => format!("U{}", (age.max(7) + 1) / 2 * 2),
        65.. => "S65".into(),
        50.. => "S50".into(),
        _ => String::new(),
    }
}

/// The year ages are counted in: the tournament's, else the day of printing.
pub(crate) fn year_of(t: &Tournament, r: &Request) -> i32 {
    t.info.start_date.get(..4).or_else(|| r.date.get(..4)).and_then(|y| y.parse().ok()).unwrap_or(0)
}

/// Every category the event's players fall into, as `Item::group` names them.
pub fn groups(t: &Tournament, r: &Request) -> Vec<String> {
    let year = year_of(t, r);
    let of = |kind: &str, value: &dyn Fn(&Player) -> String| {
        let mut all: Vec<String> = t.players.iter().map(value).filter(|v| !v.is_empty()).map(|v| format!("{kind}:{v}")).collect();
        all.sort();
        all.dedup();
        all
    };
    [
        of("sex", &|p| p.sex.to_lowercase()),
        of("age", &|p| age_group(&p.birth, t.reference(year))),
        of("federation", &|p| p.federation.clone()),
        of("club", &|p| p.club.clone()),
        t.categories.list.iter().map(|c| format!("category:{}", c.id)).collect(),
    ]
    .concat()
}
