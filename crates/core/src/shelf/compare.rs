//! What differs between two copies of an event: a snapshot and now, or the
//! files two arbiters have each worked in (S14 R82).

use serde::Serialize;

use crate::{Error, Player, Tournament};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    /// Names the line when it is picked for merging.
    pub key: String,
    /// "players", "results", "pairing" or "settings".
    pub group: &'static str,
    pub round: u32,
    pub board: usize,
    pub number: u32,
    pub name: String,
    pub field: &'static str,
    pub ours: String,
    pub theirs: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Whether the two are the same event at all.
    pub same_event: bool,
    /// The first round the two are paired differently in; no merge then.
    pub pairing: Option<u32>,
    pub differences: Vec<Difference>,
}

fn word<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(serde_json::Value::Null) | Err(_) => String::new(),
        Ok(other) => other.to_string(),
    }
}

fn particulars<T: Serialize>(info: &T) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(info) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => Default::default(),
    }
}

fn listed<T: Serialize>(all: &[T]) -> String {
    all.iter().map(word).collect::<Vec<_>>().join(", ")
}

fn line(group: &'static str, key: String) -> Difference {
    Difference { key, group, round: 0, board: 0, number: 0, name: String::new(), field: "", ours: String::new(), theirs: String::new() }
}

/// The same person: by FIDE ID, else by name and year of birth.
fn same(a: &Player, b: &Player) -> bool {
    match (a.fide_id, b.fide_id) {
        (Some(a), Some(b)) => a == b,
        _ => a.name == b.name && a.birth.get(..4) == b.birth.get(..4),
    }
}

/// For each of their players, the place of the same one among ours.
fn matched(ours: &Tournament, theirs: &Tournament) -> Vec<Option<usize>> {
    theirs
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            // The number inside the event first: the two started from one file.
            if ours.id == theirs.id && ours.players.get(i).is_some_and(|o| o.name == p.name || o.fide_id.is_some() && o.fide_id == p.fide_id) {
                Some(i)
            } else {
                ours.players.iter().position(|o| same(o, p))
            }
        })
        .collect()
}

type Field = (&'static str, fn(&Player) -> String);
const FIELDS: [Field; 7] = [
    ("name", |p| p.name.clone()),
    ("rating", |p| p.rating.map(|r| r.to_string()).unwrap_or_default()),
    ("title", |p| p.title.clone()),
    ("federation", |p| p.federation.clone()),
    ("club", |p| p.club.clone()),
    ("birth", |p| p.birth.clone()),
    ("fideId", |p| p.fide_id.map(|r| r.to_string()).unwrap_or_default()),
];

pub fn compare(ours: &Tournament, theirs: &Tournament) -> Report {
    let mut out = Vec::new();
    let places = matched(ours, theirs);
    for (p, place) in theirs.players.iter().zip(&places) {
        match place {
            Some(i) => {
                for (field, of) in FIELDS {
                    let (a, b) = (of(&ours.players[*i]), of(p));
                    if a != b {
                        let number = *i as u32 + 1;
                        out.push(Difference { number, name: ours.players[*i].name.clone(), field, ours: a, theirs: b, ..line("players", format!("player:{number}:{field}")) });
                    }
                }
            }
            None => out.push(Difference { name: p.name.clone(), theirs: p.name.clone(), field: "added", ..line("players", format!("new:{}", p.name)) }),
        }
    }
    for (i, p) in ours.players.iter().enumerate() {
        if !places.contains(&Some(i)) {
            out.push(Difference { number: i as u32 + 1, name: p.name.clone(), ours: p.name.clone(), field: "removed", ..line("players", format!("gone:{}", i + 1)) });
        }
    }
    let mut pairing = None;
    for i in 0..ours.rounds.len().max(theirs.rounds.len()) {
        let round = i as u32 + 1;
        let seats = |t: &Tournament| t.rounds.get(i).map(|r| r.boards.iter().map(|b| (b.white, b.black)).collect::<Vec<_>>());
        let (mine, other) = (seats(ours), seats(theirs));
        if mine != other {
            pairing.get_or_insert(round);
            // A round only one side has is told by the results in it.
            let only = match (ours.rounds.get(i), theirs.rounds.get(i)) {
                (Some(r), None) => Some((r, true)),
                (None, Some(r)) => Some((r, false)),
                _ => None,
            };
            let before = out.len();
            if let Some((r, ours)) = only {
                for (board, b) in r.boards.iter().enumerate().filter(|(_, b)| b.result.is_some()) {
                    let mut found = Difference { round, board: r.board_number(board) as usize, ..line("results", format!("result:{round}:{board}")) };
                    *(if ours { &mut found.ours } else { &mut found.theirs }) = word(&b.result);
                    out.push(found);
                }
            }
            if out.len() == before {
                out.push(Difference { round, ..line("pairing", format!("round:{round}")) });
            }
            continue;
        }
        for (board, (a, b)) in ours.rounds[i].boards.iter().zip(&theirs.rounds[i].boards).enumerate() {
            if a.result != b.result {
                let number = ours.rounds[i].board_number(board) as usize;
                out.push(Difference { round, board: number, ours: word(&a.result), theirs: word(&b.result), ..line("results", format!("result:{round}:{board}")) });
            }
        }
    }
    for (field, a, b) in [
        ("name", ours.name.clone(), theirs.name.clone()),
        ("rounds", ours.rounds_planned.to_string(), theirs.rounds_planned.to_string()),
        ("tieBreaks", listed(&ours.tie_breaks), listed(&theirs.tie_breaks)),
    ] {
        if a != b {
            out.push(Difference { field, ours: a, theirs: b, ..line("settings", format!("setting:{field}")) });
        }
    }
    // The event's particulars, each a line of its own.
    let theirs_info = particulars(&theirs.info);
    for (field, a) in particulars(&ours.info) {
        let (a, b) = (word(&a), theirs_info.get(&field).map(word).unwrap_or_default());
        if a != b {
            let key = format!("setting:info.{field}");
            out.push(Difference { name: field, field: "info", ours: a, theirs: b, ..line("settings", key) });
        }
    }
    Report { same_event: ours.id == theirs.id, pairing, differences: out }
}

/// Ours with the picked lines of theirs. The same files and picks always give
/// the same event.
pub fn merge(ours: &Tournament, theirs: &Tournament, picks: &[String]) -> Result<Tournament, Error> {
    let report = compare(ours, theirs);
    if report.pairing.is_some() {
        return Err(Error::Illegal);
    }
    let mut merged = ours.clone();
    let places = matched(ours, theirs);
    let picked = |key: &str| picks.iter().any(|p| p == key);
    for (p, place) in theirs.players.iter().zip(&places) {
        match place {
            Some(i) => {
                let (number, to) = (i + 1, &mut merged.players[*i]);
                for (field, _) in FIELDS {
                    if !picked(&format!("player:{number}:{field}")) {
                        continue;
                    }
                    match field {
                        "name" => to.name = p.name.clone(),
                        "rating" => to.rating = p.rating,
                        "title" => to.title = p.title.clone(),
                        "federation" => to.federation = p.federation.clone(),
                        "club" => to.club = p.club.clone(),
                        "birth" => to.birth = p.birth.clone(),
                        _ => to.fide_id = p.fide_id,
                    }
                }
            }
            // A newcomer takes the next free number.
            None if picked(&format!("new:{}", p.name)) => merged.players.push(p.clone()),
            None => {}
        }
    }
    for (i, round) in merged.rounds.iter_mut().enumerate() {
        for (board, mine) in round.boards.iter_mut().enumerate() {
            if picked(&format!("result:{}:{board}", i + 1)) {
                mine.result = theirs.rounds[i].boards[board].result;
                mine.verified = None;
            }
        }
    }
    if picked("setting:name") {
        merged.name = theirs.name.clone();
    }
    if picked("setting:rounds") {
        merged.rounds_planned = theirs.rounds_planned;
    }
    if picked("setting:tieBreaks") {
        merged.tie_breaks = theirs.tie_breaks.clone();
    }
    let (mut info, theirs_info) = (particulars(&merged.info), particulars(&theirs.info));
    for (field, value) in theirs_info {
        if picked(&format!("setting:info.{field}")) {
            info.insert(field, value);
        }
    }
    merged.info = serde_json::from_value(serde_json::Value::Object(info)).map_err(|_| Error::BadFile)?;
    Ok(merged)
}
