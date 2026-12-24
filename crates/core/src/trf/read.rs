//! Reading a report, line by line.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::rebuild::{apply_notes, read_rounds, settle_points};
use super::ROUNDS_AT;
use crate::{ByeType, Player, Score, System, Tournament};

/// The records this program reads or knowingly passes over.
const KNOWN: [&str; 33] = [
    "001", "012", "013", "022", "032", "042", "052", "062", "072", "082", "092", "102", "112", "122", "132", "142", "152",
    "162", "172", "192", "222", "240", "250", "260", "310", "362", "XXR", "XXC", "XXA", "XXS", "XXP", "XXZ", "###",
];

fn read_halves(text: &str) -> Option<u8> {
    let value: f64 = text.trim().parse().ok()?;
    (value >= 0.0 && value <= 100.0 && (value * 2.0).fract() == 0.0).then_some((value * 2.0) as u8)
}

/// Why a report was turned down: the line, the round, and the numbers involved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TrfError {
    pub line: usize,
    pub round: usize,
    /// "file", "opponent", "number" (no such player), "colour" or "result".
    pub kind: &'static str,
    pub player: usize,
    pub opponent: usize,
    /// Whom the opponent says they played; 0 for nobody.
    pub other: usize,
}

/// The points for a win, a draw and a loss (in halves) and for the allocated
/// bye, as told by the arbiter.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Points {
    pub win: u8,
    pub draw: u8,
    pub loss: u8,
    pub pab: Score,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Warning {
    UnknownRecords { codes: String },
    Teams,
    Forbidden,
    /// The points column says something else than the results add up to.
    Points { number: usize, name: String, file: f64, computed: f64 },
}

#[derive(Debug, Clone)]
pub struct Report {
    pub tournament: Tournament,
    pub version: &'static str,
    pub warnings: Vec<Warning>,
    /// Neither 1/½/0 nor 3/1/0 explains the points column.
    pub scoring_unknown: bool,
}

pub(super) fn bad(line: usize) -> TrfError {
    TrfError { line, kind: "file", ..TrfError::default() }
}

/// The trimmed text of a fixed-width column.
pub(super) fn field(line: &[char], from: usize, to: usize) -> String {
    let to = to.min(line.len());
    line[from.min(to)..to].iter().collect::<String>().trim().to_owned()
}

pub(super) struct Line {
    pub(super) at: usize,
    pub(super) chars: Vec<char>,
    pub(super) number: usize,
}

/// (opponent, colour, result code).
pub(super) type Cell = (usize, char, char);

pub fn read(text: &str, told: Option<Points>) -> Result<Report, TrfError> {
    let mut t = Tournament::new("", System::Swiss, 0);
    let mut records: Vec<Line> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    let mut unknown = BTreeSet::new();
    let mut teams: Vec<String> = Vec::new();
    let mut version = "TRF16";
    // What the report says outright about the scoring.
    let (mut explicit, mut pab) = (false, None::<u8>);
    let (mut deputies, mut future) = (Vec::new(), Vec::new());
    // Whether there is a heading: with one, a report may list nobody.
    let mut headed = false;
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    for (at, line) in (1..).zip(text.split('\n')) {
        let Some(code) = line.get(..3) else { continue };
        let value = line.get(3..).unwrap_or("").trim().to_owned();
        if matches!(code, "142" | "152" | "162" | "172" | "192" | "222" | "240" | "250" | "260") {
            version = "TRF26";
        }
        headed |= matches!(code, "012" | "142" | "XXR");
        match code {
            "012" => t.name = value,
            "022" => t.info.city = value,
            "032" => t.info.federation = value,
            "042" => t.info.start_date = value,
            "052" => t.info.end_date = value,
            "092" if value.to_lowercase().contains("robin") => t.system = System::RoundRobin,
            "102" => match value.strip_suffix(')').and_then(|v| v.rsplit_once('(')) {
                Some((name, id)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
                    t.info.arbiter = name.trim().to_owned();
                    t.info.arbiter_fide_id = id.to_owned();
                }
                _ => t.info.arbiter = value,
            },
            "112" => deputies.push(value),
            "122" => t.info.time_control = value,
            "222" if t.info.time_control.is_empty() => t.info.time_control = value,
            "132" => {
                let chars: Vec<char> = line.chars().collect();
                let days: Vec<String> = (ROUNDS_AT + 2..chars.len())
                    .step_by(10)
                    .map(|from| field(&chars, from, from + 8))
                    .map(|day| if day.len() == 8 && day.as_bytes()[2] == b'/' { format!("20{day}") } else { day })
                    .collect();
                t.info.round_dates = days.join(",");
            }
            "142" | "XXR" => t.rounds_planned = value.parse().map_err(|_| bad(at))?,
            "152" => t.black_first = value.eq_ignore_ascii_case("b"),
            "XXC" => t.black_first = value.to_lowercase().contains("black"),
            "162" => {
                explicit = true;
                let chars: Vec<char> = line.chars().collect();
                for from in (5..chars.len()).step_by(9) {
                    let points = read_halves(&field(&chars, from + 1, from + 5)).ok_or_else(|| bad(at))?;
                    match chars[from] {
                        'W' => t.scoring.win = points,
                        'D' => t.scoring.draw = points,
                        'L' => t.scoring.loss = points,
                        'P' => pab = Some(points),
                        'Z' | 'A' if points != 0 => t.scoring.forfeit_loss = Some(points),
                        _ => {}
                    }
                }
            }
            "BBW" | "BBD" | "BBL" | "BBF" | "BBU" => {
                explicit = true;
                let points = read_halves(&value).ok_or_else(|| bad(at))?;
                match code {
                    "BBW" => t.scoring.win = points,
                    "BBD" => t.scoring.draw = points,
                    "BBL" => t.scoring.loss = points,
                    "BBF" if points != t.scoring.loss => t.scoring.forfeit_loss = Some(points),
                    "BBU" => pab = Some(points),
                    _ => {}
                }
            }
            "192" => {
                t.accelerated = value.ends_with("_BAKU");
                if value.starts_with("FIDE_DUTCH") {
                    t.pairing_rules = value.trim_end_matches("_BAKU").to_owned();
                }
            }
            "XXA" => {
                t.accelerated = true;
                t.accelerated_group += 1;
            }
            "250" => {
                t.accelerated = true;
                let chars: Vec<char> = line.chars().collect();
                let last = field(&chars, 27, 31).parse().map_err(|_| bad(at))?;
                t.accelerated_group = t.accelerated_group.max(last);
            }
            "240" => future.push((at, value)),
            "260" | "XXP" => {
                if !warnings.contains(&Warning::Forbidden) {
                    warnings.push(Warning::Forbidden);
                }
            }
            "013" | "310" | "362" => {
                if code == "013" {
                    teams.push(line.to_owned());
                }
                if !warnings.contains(&Warning::Teams) {
                    warnings.push(Warning::Teams);
                }
            }
            "###" => notes.push(value),
            "001" => {
                let chars: Vec<char> = line.chars().collect();
                let number = field(&chars, 4, 8).parse().map_err(|_| bad(at))?;
                records.push(Line { at, chars, number });
            }
            _ if !KNOWN.contains(&code) && !code.starts_with("BB") => {
                if !code.trim().is_empty() {
                    unknown.insert(code.to_owned());
                }
            }
            _ => {}
        }
    }
    if !unknown.is_empty() {
        warnings.push(Warning::UnknownRecords { codes: unknown.into_iter().collect::<Vec<_>>().join(", ") });
    }
    records.sort_by_key(|r| r.number);
    if records.is_empty() && !headed {
        return Err(bad(0));
    }
    if let Some((_, r)) = records.iter().enumerate().find(|(i, r)| r.number != i + 1) {
        return Err(bad(r.at));
    }
    t.info.deputy_arbiters = deputies.join("\n");
    t.rounds = read_rounds(&mut t, &records)?;
    for r in &records {
        let chars = &r.chars;
        t.players.push(Player {
            sex: field(chars, 9, 10),
            title: field(chars, 10, 13),
            name: field(chars, 14, 47),
            rating: field(chars, 48, 52).parse().ok().filter(|r| *r > 0),
            federation: field(chars, 53, 56),
            fide_id: field(chars, 57, 68).parse().ok().filter(|r| *r > 0),
            birth: field(chars, 69, 79),
            ..Player::default()
        });
        if t.players.last().is_some_and(|p| p.name.is_empty()) {
            return Err(bad(r.at));
        }
    }
    // Rounds that come from elsewhere were paired in the table's own order.
    t.swap_last = false;
    t.read_trf_teams(&teams);
    t.rounds_planned = t.rounds_planned.max(t.rounds.len() as u32);
    if records.is_empty() && t.rounds_planned == 0 && !t.info.round_dates.is_empty() {
        t.rounds_planned = t.info.round_dates.split(',').count() as u32;
    }
    if t.name.is_empty() {
        t.name = "TRF".to_owned();
    }
    for (at, value) in future {
        let mut words = value.split_whitespace();
        let kind = match words.next() {
            Some("F") => ByeType::Full,
            Some("H") => ByeType::Half,
            Some("Z") => ByeType::Zero,
            _ => return Err(bad(at)),
        };
        let round: u32 = words.next().and_then(|w| w.parse().ok()).ok_or_else(|| bad(at))?;
        for number in words.filter_map(|w| w.parse::<usize>().ok()) {
            let player = number.checked_sub(1).and_then(|i| t.players.get_mut(i)).ok_or_else(|| bad(at))?;
            player.requested.insert(round, kind);
        }
    }
    apply_notes(&mut t, &notes);
    let file_points: Vec<Option<f64>> = records.iter().map(|r| field(&r.chars, 80, 84).parse().ok()).collect();
    let scoring_unknown = settle_points(&mut t, &file_points, explicit, pab, told, &mut warnings);
    if !t.consistent() {
        return Err(bad(0));
    }
    t.publish_imported();
    Ok(Report { tournament: t, version, warnings, scoring_unknown })
}
