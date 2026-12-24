//! What the arbiter is told about the lists, unasked (S08 2.3 and R77).

use serde::Serialize;

use super::{Library, FIDE, KEPT};

/// What the server has, compared with the list in use.
#[derive(Debug, PartialEq, Serialize)]
pub struct Server {
    /// The same file as the one in use: nothing to download.
    pub same: bool,
    /// The month the server's file is of, "2027-01"; empty if it does not say.
    pub month: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Excess {
    pub source: String,
    pub count: usize,
    /// The month of the oldest version that is not in use.
    pub oldest: String,
}

/// "Fri, 01 Jan 2027 00:00:00 GMT" is "2027-01".
fn month_of(http_date: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let words: Vec<&str> = http_date.split_whitespace().collect();
    let month = words.get(2).and_then(|m| MONTHS.iter().position(|x| x == m));
    match (words.get(3), month) {
        (Some(year), Some(month)) => format!("{year}-{:02}", month + 1),
        _ => String::new(),
    }
}

/// The same day two months on, for dates written "2026-10-24".
fn two_months_after(date: &str) -> Option<String> {
    let year: u32 = date.get(..4)?.parse().ok()?;
    let month: u32 = date.get(5..7)?.parse().ok()?;
    let (year, month) = if month > 10 { (year + 1, month - 10) } else { (year, month + 2) };
    Some(format!("{year}-{month:02}{}", date.get(7..10)?))
}

impl Library {
    pub fn server(&self, etag: &str, last_modified: &str) -> Server {
        let same = self.current(FIDE).is_some_and(|v| {
            if !etag.is_empty() && !v.etag.is_empty() {
                v.etag == etag
            } else {
                !last_modified.is_empty() && v.last_modified == last_modified
            }
        });
        Server { same, month: month_of(last_modified) }
    }

    /// The month of the list in use when it is more than two months old.
    pub fn stale(&self, today: &str) -> Option<String> {
        let version = self.sources().first().and_then(|s| self.current(s))?;
        two_months_after(&version.date).filter(|limit| today > limit.as_str()).map(|_| version.month.clone())
    }

    /// Lists with more versions than are kept; none is deleted on its own.
    pub fn excess(&self) -> Vec<Excess> {
        self.sources().into_iter().filter_map(|source| {
            let versions = self.meta.versions.iter().filter(|v| v.source == source);
            let count = versions.clone().count();
            let used = self.meta.current.get(&source);
            let oldest = versions.filter(|v| Some(&v.id) != used).map(|v| v.month.clone()).min()?;
            (count > KEPT).then_some(Excess { source, count, oldest })
        }).collect()
    }
}
