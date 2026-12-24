//! A second entry of someone already in, noticed when neither carries an ID
//! (S08 R04).

use serde::{Deserialize, Serialize};

use super::table::{compact_of, is_chinese};
use crate::pinyin::latin_name;
use crate::reports::birth_year;
use crate::Tournament;

/// Someone about to be entered.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Candidate {
    pub name: String,
    pub birth: String,
}

/// Who already in the list looks like the candidate at this place.
#[derive(Debug, PartialEq, Serialize)]
pub struct Similar {
    pub place: usize,
    pub number: u32,
    pub name: String,
    pub birth: String,
}

fn key(name: &str) -> Vec<char> {
    let latin = if is_chinese(name) { latin_name(&name.replace(' ', "")) } else { None };
    compact_of(latin.as_deref().unwrap_or(name)).chars().collect()
}

/// Edits to turn one into the other; two neighbours changing places is one.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut table = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    table[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let replace = table[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = replace.min(table[i - 1][j] + 1).min(table[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = best;
        }
    }
    table[a.len()][b.len()]
}

fn alike(a: &[char], b: &[char]) -> bool {
    // Numbers in a name tell people apart: "Board 1" is not "Board 2".
    let digits = |n: &[char]| n.iter().filter(|c| c.is_ascii_digit()).collect::<String>();
    // Two letters apart is a different person when the whole name is short.
    let allowed = if a.len().min(b.len()) <= 4 { 0 } else { 2 };
    !a.is_empty() && a.len().abs_diff(b.len()) <= allowed && digits(a) == digits(b) && distance(a, b) <= allowed
}

impl Tournament {
    pub fn similar(&self, candidates: &[Candidate]) -> Vec<Similar> {
        let entered: Vec<(Vec<char>, Option<i32>)> = self.players.iter().map(|p| (key(&p.name), birth_year(&p.birth))).collect();
        candidates.iter().enumerate().filter_map(|(place, c)| {
            let (name, year) = (key(&c.name), birth_year(&c.birth));
            let at = entered.iter().zip(&self.players).position(|((other, born), p)| {
                p.fide_id.is_none() && p.national_id.is_empty()
                    && (year.is_none() || born.is_none() || year == *born) && alike(&name, other)
            })?;
            let p = &self.players[at];
            // Shown in the script the candidate was typed in.
            let shown = match (is_chinese(&p.name), is_chinese(&c.name)) {
                (true, false) if !p.latin_name.is_empty() => p.latin_name.clone(),
                (true, false) => latin_name(&p.name).map_or_else(|| p.name.clone(), |n| n.replace(", ", " ")),
                _ => p.name.clone(),
            };
            Some(Similar { place, number: at as u32 + 1, name: shown, birth: p.birth.clone() })
        }).collect()
    }
}
