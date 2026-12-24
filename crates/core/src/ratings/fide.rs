//! The FIDE combined rating list: fixed-width text, one player per line, the
//! columns named by the heading line. It has well over a million lines, so it
//! is read line by line.

use std::io::{self, BufRead};

use super::Entry;
use crate::Player;

/// Where each column starts, taken from the heading line of the file.
struct Layout {
    /// (heading in capitals, first character), in file order.
    columns: Vec<(String, usize)>,
}

impl Layout {
    fn from_heading(line: &str) -> Option<Layout> {
        let mut columns = Vec::new();
        let mut previous = ' ';
        for (at, c) in line.trim_start_matches('\u{feff}').trim_end().chars().enumerate() {
            if previous == ' ' && c != ' ' {
                columns.push((String::new(), at));
            }
            if c != ' ' {
                columns.last_mut()?.0.push(c.to_ascii_uppercase());
            }
            previous = c;
        }
        // "ID Number" is one column.
        columns.retain(|(name, _)| name != "NUMBER");
        let layout = Layout { columns };
        ["ID", "NAME", "SRTNG"].iter().all(|n| layout.range(n).is_some()).then_some(layout)
    }

    fn range(&self, name: &str) -> Option<(usize, usize)> {
        let at = self.columns.iter().position(|(n, _)| n == name)?;
        Some((self.columns[at].1, self.columns.get(at + 1).map_or(usize::MAX, |c| c.1)))
    }

    /// `None` for a line that is not a player: no ID, no name, or a rating
    /// that is not a number.
    fn entry(&self, line: &str) -> Option<Entry> {
        let chars: Vec<char> = line.chars().collect();
        let field = |name: &str| {
            let Some((from, to)) = self.range(name) else { return String::new() };
            let to = to.min(chars.len());
            chars[from.min(to)..to].iter().collect::<String>().trim().to_owned()
        };
        let number = |name: &str| -> Option<Option<u32>> {
            let text = field(name);
            if text.is_empty() {
                return Some(None);
            }
            text.parse().ok().map(|n: u32| Some(n).filter(|n| *n > 0))
        };
        // A woman may hold both; the one ranking higher in C.04.2 counts.
        let (open, women) = (field("TIT"), field("WTIT"));
        let title = if Player::title_place(&women) < Player::title_place(&open) || open.is_empty() { women } else { open };
        Some(Entry {
            fide_id: Some(field("ID").parse().ok().filter(|n| *n > 0)?),
            name: Some(field("NAME")).filter(|n| !n.is_empty())?,
            federation: field("FED"),
            sex: field("SEX"),
            title,
            standard: number("SRTNG")?,
            rapid: number("RRTNG")?,
            blitz: number("BRTNG")?,
            k: number("SK")?,
            rapid_k: number("RK")?,
            blitz_k: number("BK")?,
            birth: field("B-DAY").trim_start_matches('0').to_owned(),
            ..Entry::default()
        })
    }
}

/// Every player of the list, and how many lines were skipped as broken. A file
/// without the heading is refused.
pub(super) fn read(mut reader: impl BufRead, mut visit: impl FnMut(Entry)) -> io::Result<usize> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "not a FIDE combined rating list");
    let mut bytes = Vec::new();
    reader.read_until(b'\n', &mut bytes)?;
    let layout = Layout::from_heading(&String::from_utf8_lossy(&bytes)).ok_or_else(bad)?;
    let mut skipped = 0;
    loop {
        bytes.clear();
        if reader.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(skipped);
        }
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_end();
        match layout.entry(line) {
            Some(entry) => visit(entry),
            None if line.is_empty() => {}
            None => skipped += 1,
        }
    }
}
