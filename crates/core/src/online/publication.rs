//! S34 5.2: the publication as data, `osm-publish/1`. The field names never
//! follow the interface's language. Made from the same snapshot as the public
//! page, so that the two cannot differ.

use serde_json::{json, Value};

use super::snapshot::{Entrant, Snapshot};
use crate::office::quality::text;

pub const FORMAT: &str = "osm-publish/1";

/// The result codes, the only ones there are.
fn result(written: &Value) -> Value {
    let code = match written.as_str() {
        Some("whiteWins" | "whiteWinUnrated") => "1-0",
        Some("blackWins" | "blackWinUnrated") => "0-1",
        Some("draw" | "drawUnrated") => "½-½",
        Some("whiteForfeitWin") => "+-",
        Some("blackForfeitWin") => "-+",
        Some("doubleForfeit") => "--",
        Some("zeroZero") => "0-0",
        Some("halfZero") => "½-0",
        Some("zeroHalf") => "0-½",
        // Not yet played to an end.
        _ => return Value::Null,
    };
    json!(code)
}

fn bye(kind: &Value) -> &'static str {
    match kind.as_str() {
        Some("pairing") => "PAB",
        Some("half") => "H",
        Some("full") => "F",
        _ => "Z",
    }
}

/// `yyyy-mm-ddThh:mm:ss+00:00` of milliseconds since 1970.
fn moment(at: u64) -> String {
    let seconds = at / 1000;
    let (day, rest) = (seconds / 86_400, seconds % 86_400);
    format!("{}T{:02}:{:02}:{:02}+00:00", text::date(day as i64), rest / 3600, rest / 60 % 60, rest % 60)
}

fn or_null(value: &str) -> Value {
    if value.trim().is_empty() || value.trim() == "-" {
        Value::Null
    } else {
        json!(value)
    }
}

/// Who a starting number is, whatever the numbering.
fn uid(players: &[Entrant], number: u32) -> Value {
    players.iter().find(|p| p.number == number).map_or(Value::Null, |p| or_null(&p.public_id))
}

impl Snapshot {
    pub fn document(&self, publish_id: &str) -> Value {
        let info = &self.info;
        let scoring = info.scoring.unwrap_or([1.0, 0.5, 0.0]);
        // Boards of a published round still without a result.
        let open = |round: &super::snapshot::Paired| round.games.iter().any(|g| result(&g.result).is_null());
        let current = self.rounds.last();
        let stage = match info.stage.as_str() {
            "cancelled" => "cancelled",
            "finished" => "finished",
            "notStarted" => "not_started",
            _ if current.is_some_and(open) => "round_in_progress",
            _ => "in_progress",
        };
        let system = match info.system.as_str() {
            "swiss" => "swiss-dutch",
            "roundRobin" => "round-robin",
            other => other,
        };
        let players: Vec<Value> = self.players.iter().map(|p| json!({
            "id": or_null(&p.public_id), "startNo": p.number, "name": p.name, "nameLocal": or_null(&p.name_local),
            "fideId": p.fide_id.filter(|&id| id > 0).map(|id| id.to_string()), "nationalId": or_null(&p.national_id),
            "fed": or_null(&p.federation), "title": or_null(&p.title), "nationalCategory": or_null(&p.national_category),
            "ratingFide": p.rating.filter(|&r| r > 0), "ratingNational": null, "club": or_null(&p.club),
            "birthYear": p.birth_year, "sex": or_null(&p.sex), "status": if p.withdrawn { "withdrawn" } else { "active" },
        })).collect();
        let rounds: Vec<Value> = self.rounds.iter().map(|r| json!({
            "round": r.round,
            "status": if open(r) { "in_progress" } else { "complete" },
            "boards": r.games.iter().map(|g| json!({ "board": g.board, "white": uid(&self.players, g.white), "black": uid(&self.players, g.black), "result": result(&g.result) })).collect::<Vec<_>>(),
            "unpaired": r.byes.iter().map(|b| json!({ "player": uid(&self.players, b.player), "kind": bye(&b.kind) })).collect::<Vec<_>>(),
        })).collect();
        let standings: Vec<Value> = self.standings.iter().map(|table| {
            let tied = |rank: u32| table.places.iter().filter(|p| p.rank == rank).count() > 1;
            json!({
                "afterRound": table.round,
                "tiebreaks": info.tie_breaks,
                "rows": table.places.iter().map(|p| json!({ "rank": p.rank, "tied": tied(p.rank), "player": uid(&self.players, p.number), "points": p.points, "tb": p.values })).collect::<Vec<_>>(),
            })
        }).collect();
        let corrections: Vec<Value> = self.corrections.iter().map(|c| json!({
            "round": c.round, "board": c.board, "old": result(&c.old), "new": result(&c.new),
            "reason": or_null(&c.reason), "at": (c.at > 0).then(|| moment(c.at)),
        })).collect();
        let schedule: Vec<Value> = text::schedule(&info.round_dates).into_iter().enumerate()
            .map(|(i, (date, time))| json!({ "round": i + 1, "date": or_null(&date), "time": or_null(&time) }))
            .collect();
        let mut tournament = json!({
            "id": self.internal_id, "publishId": publish_id, "supersededBy": null,
            "title": info.title, "group": or_null(&info.group), "announcement": or_null(&info.notice),
            "start": or_null(&info.start_date), "end": or_null(&info.end_date), "rounds": info.rounds,
            "system": system, "scoring": { "win": scoring[0], "draw": scoring[1], "loss": scoring[2] },
            "carriedPoints": false, "stage": stage, "currentRound": current.map_or(0, |r| r.round),
            "fideEventId": or_null(&info.fide_event), "ratedFide": info.rated_fide, "ratedNational": info.rated_national,
            "organizer": or_null(&info.organizer),
            "chiefArbiter": (!info.arbiter.trim().is_empty()).then(|| json!({ "name": info.arbiter, "fideId": null })),
            "schedule": schedule,
            "entrantType": if info.entrant_type.is_empty() { "person" } else { &info.entrant_type },
        });
        if !info.group_notes.is_empty() {
            tournament["groupNotes"] = json!(info.group_notes);
        }
        json!({
            "format": FORMAT, "publishedAt": moment(self.sent_at), "tournament": tournament,
            "players": players, "rounds": rounds, "standings": standings, "corrections": corrections,
        })
    }
}
