//! The core has no clock: whoever calls passes the local time as text.

/// `YYYY-MM-DD`, optionally followed by `Thh:mm` or `Thh:mm:ss`, as seconds.
pub fn seconds(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| text.get(from..to).and_then(|s| s.parse::<i64>().ok());
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from the civil date (H. Hinnant).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let clock = number(11, 13).unwrap_or(0) * 3600 + number(14, 16).unwrap_or(0) * 60 + number(17, 19).unwrap_or(0);
    Some(days * 86400 + clock)
}

/// A date alone is open to the end of that day; with a time it closes at that moment.
pub(super) fn closed(deadline: &str, now: &str) -> bool {
    if deadline.is_empty() || now.len() < 10 {
        return false;
    }
    if deadline.len() <= 10 {
        return now[..10] > *deadline;
    }
    matches!((seconds(deadline), seconds(now)), (Some(end), Some(now)) if now >= end)
}

/// Under 18 on `day`. A year alone counts as the youngest it could mean.
pub(crate) fn minor(birth: &str, day: &str) -> bool {
    let year = |s: &str| s.get(..4).and_then(|y| y.parse::<i32>().ok());
    let (Some(born), Some(now)) = (year(birth), year(day)) else { return false };
    let age = now - born;
    match (birth.get(5..10), day.get(5..10)) {
        (Some(birthday), Some(today)) => age - i32::from(today < birthday) < 18,
        _ => age <= 18,
    }
}

/// The inverse of `seconds`: `YYYY-MM-DDTHH:MM:SS`.
pub fn stamp(seconds: i64) -> String {
    let (days, clock) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", clock / 3600, clock / 60 % 60, clock % 60)
}
