//! By when a report must be in.

use serde::{Deserialize, Serialize};

use crate::signup::{seconds, stamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Deadline {
    /// So many days after the event ends.
    DaysAfter(u32),
    /// This day of the month after the one the event ends in.
    DayOfMonth(u32),
}

/// The last day, YYYY-MM-DD, for an event ending on `end`.
pub(super) fn due(rule: Deadline, end: &str) -> Option<String> {
    let end = end.replace('/', "-");
    let at = seconds(&end)?;
    let day = match rule {
        Deadline::DaysAfter(days) => stamp(at + i64::from(days) * 86400),
        Deadline::DayOfMonth(day) => {
            let (year, month): (u32, u32) = (end.get(..4)?.parse().ok()?, end.get(5..7)?.parse().ok()?);
            let (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
            format!("{year:04}-{month:02}-{:02}", day.clamp(1, 28))
        }
    };
    Some(day[..10].to_owned())
}

/// Whole days from `today` to `due`; negative once it is past.
pub fn days_left(due: &str, today: &str) -> Option<i64> {
    Some((seconds(due)? - seconds(today.get(..10)?)?) / 86400)
}
