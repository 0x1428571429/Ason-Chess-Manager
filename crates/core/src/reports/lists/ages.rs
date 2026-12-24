//! Ages and age groups, and the categories of an event.

use crate::reports::Request;
use crate::{Player, Tournament};

/// The year of birth, however the date was typed or imported: the first four
/// digits in a row, or the head of a `yyyymmdd`.
pub(crate) fn birth_year(birth: &str) -> Option<i32> {
    birth.split(|c: char| !c.is_ascii_digit()).find(|run| matches!(run.len(), 4 | 8))?.get(..4)?.parse().ok()
}

/// The age FIDE counts in `year`: by the year of birth alone, so that U12 in
/// 2027 is everyone born in 2015 or later. Every age rule goes through this.
pub(crate) fn age_in(birth: &str, year: i32) -> Option<i32> {
    birth_year(birth).map(|born| year - born)
}

/// The age group by the year of the tournament, as youth and senior events count.
pub fn age_group(birth: &str, year: i32) -> String {
    let Some(age) = age_in(birth, year) else { return String::new() };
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
        of("age", &|p| age_group(&p.birth, year)),
        of("federation", &|p| p.federation.clone()),
        of("club", &|p| p.club.clone()),
    ]
    .concat()
}
