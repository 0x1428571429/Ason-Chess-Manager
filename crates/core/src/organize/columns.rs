//! Which column of a player list holds what.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Name,
    LatinName,
    LocalName,
    Grade,
    Level,
    Rating,
    NationalRating,
    FideId,
    NationalId,
    Birth,
    Sex,
    Club,
    Federation,
    Title,
    Contact,
    Type,
    Group,
    Uid,
}

/// A field, or nothing for a column left out, for each column.
pub type Mapping = Vec<Option<Field>>;

fn field(heading: &str) -> Option<Field> {
    Some(match crate::exchange::column(heading)? {
        "name" => Field::Name,
        "latin" => Field::LatinName,
        "local" => Field::LocalName,
        "grade" => Field::Grade,
        "level" => Field::Level,
        "rating" => Field::Rating,
        "national" => Field::NationalRating,
        "fide" => Field::FideId,
        "nationalid" => Field::NationalId,
        "birth" => Field::Birth,
        "sex" => Field::Sex,
        "club" => Field::Club,
        "federation" => Field::Federation,
        "title" => Field::Title,
        "contact" => Field::Contact,
        "type" => Field::Type,
        "group" => Field::Group,
        "uid" => Field::Uid,
        _ => return None,
    })
}

/// The mapping the first row suggests, and whether it is a row of headings.
/// Without headings a line is "name, rating".
pub fn guess(first: &[String], width: usize) -> (Mapping, bool) {
    let mut mapping: Mapping = (0..width).map(|i| first.get(i).and_then(|h| field(h))).collect();
    if mapping.contains(&Some(Field::Name)) || mapping.contains(&Some(Field::LocalName)) {
        return (mapping, true);
    }
    // Headings in words we do not know still are not a player with a rating.
    let number = |v: &String| v.parse::<u32>().is_ok();
    let headed = mapping.iter().any(Option::is_some) && !first.iter().any(number);
    if !headed {
        mapping = vec![None; width];
        if width > 0 {
            mapping[0] = Some(Field::Name);
        }
        if width > 1 {
            mapping[width - 1] = Some(Field::Rating);
        }
    }
    (mapping, headed)
}

/// A year of birth or a date, between 1900 and `this_year`.
/// A spreadsheet's day number becomes a date.
pub fn birth(value: &str, this_year: i32, day_first: Option<bool>) -> Result<String, Unread> {
    if let Ok(serial @ 10_000..=80_000) = value.parse::<u32>() {
        return Ok(date_of(serial));
    }
    let known = |year: i32| (1900..=this_year).contains(&year);
    // S34 T-Q-15: a full date is stored as yyyy-mm-dd, or not at all.
    let parts: Vec<&str> = value.split(['/', '-', '.']).map(str::trim).collect();
    if let [a, b, c] = parts[..] {
        if let (Ok(x), Ok(y), Ok(z)) = (a.parse::<u32>(), b.parse::<u32>(), c.parse::<u32>()) {
            let (year, month, day) = if a.len() == 4 {
                (x, y, z)
            } else if c.len() == 4 {
                // Dots are written day first; otherwise only a number over 12 tells.
                let first = if x > 12 || x == y || value.contains('.') { true } else if y > 12 { false } else { day_first.ok_or(Unread::Ambiguous)? };
                if first { (z, y, x) } else { (z, x, y) }
            } else {
                return Err(Unread::Bad);
            };
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let length = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
            let real = (1..=12).contains(&month) && day >= 1 && day <= length[month as usize - 1];
            return if real && known(year as i32) { Ok(format!("{year:04}-{month:02}-{day:02}")) } else { Err(Unread::Bad) };
        }
    }
    let year = crate::reports::birth_year(value).ok_or(Unread::Bad)?;
    if known(year) { Ok(value.to_owned()) } else { Err(Unread::Bad) }
}

/// Why a date of birth was left empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    Bad,
    /// "01/02/2014": day or month first cannot be told.
    Ambiguous,
}

/// Day 25569 of a spreadsheet is 1 January 1970.
fn date_of(serial: u32) -> String {
    // Howard Hinnant's days-to-civil, on days since 1 March 0000.
    let days = i64::from(serial) - 25_569 + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    format!("{:04}-{month:02}-{day:02}", year + era * 400 + i64::from(month <= 2))
}
