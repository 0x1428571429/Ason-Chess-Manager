//! What phones on the local network may ask (S28). Everything received is
//! size-limited and checked; what is answered holds names and results only.

use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use super::members::{Asked, Join};
use op_core::{
    phone::{Incoming, Side, Source, Submitted},
    GameResult, Tournament,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

pub const PHONE_PAGE: &str = include_str!("../phone.html");
pub const MEMBER_PAGE: &str = include_str!("../member.html");
pub const SCREEN_PAGE: &str = include_str!("../screen.html");

const BODY: usize = 8192;
const BATCH_BODY: usize = 32 * 1024;
const BATCH: usize = 200;
/// Wrong deputy codes answered in one minute before all are turned away.
const GUESSES: u32 = 20;
const DEVICES: usize = 1000;

pub fn limit(path: &str) -> usize {
    if path == "/phone/deputy/report" { BATCH_BODY } else { BODY }
}

pub type Reply = (&'static str, &'static str, String);

/// The event phones write to.
pub trait Book: Send + Sync {
    fn read(&self) -> Result<Tournament, String>;
    /// Runs `change` on the event and saves it; `change` says whether the
    /// result of a game changed, which is then a step to undo.
    fn take(&self, change: &mut dyn FnMut(&mut Tournament) -> bool) -> Result<(), String>;
}

/// The game a table code stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Table {
    pub round: u32,
    pub board: u32,
    pub white: u32,
    pub black: u32,
}

pub struct Desk {
    book: Box<dyn Book>,
    /// Codes live only in memory: turning the mode off ends them all.
    tables: Mutex<HashMap<String, Table>>,
    devices: Mutex<HashSet<IpAddr>>,
    failures: Mutex<HashMap<IpAddr, (u64, u32)>>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// 128 bits from the system.
pub(super) fn token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub(super) fn ok(value: Value) -> Reply {
    ("200 OK", "application/json", value.to_string())
}

pub(super) fn no(status: &'static str, why: &str) -> Reply {
    (status, "application/json", json!({ "error": why }).to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scan {
    t: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    t: String,
    side: Side,
    result: GameResult,
    #[serde(default)]
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    code: String,
    reports: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    key: String,
    round: u32,
    board: u32,
    white: u32,
    black: u32,
    result: GameResult,
    #[serde(default)]
    at: Option<u64>,
}

impl Desk {
    pub(super) fn book(&self) -> &dyn Book {
        self.book.as_ref()
    }

    pub fn new(book: Box<dyn Book>) -> Self {
        Desk { book, tables: Mutex::default(), devices: Mutex::default(), failures: Mutex::default() }
    }

    pub fn devices(&self) -> usize {
        self.devices.lock().map_or(0, |d| d.len())
    }

    /// The code of each game of the round, made once and then kept.
    pub fn table_codes(&self) -> Result<Vec<(Table, String)>, String> {
        let t = self.book.read()?;
        let Some(round) = t.phone_round() else { return Ok(Vec::new()) };
        let mut tables = self.tables.lock().map_err(|e| e.to_string())?;
        let games = &t.rounds[round as usize - 1].boards;
        (0..)
            .zip(games)
            .map(|(board, game)| {
                let table = Table { round, board, white: game.white, black: game.black };
                let code = match tables.iter().find(|(_, known)| **known == table) {
                    Some((code, _)) => code.clone(),
                    None => {
                        let code = token()?;
                        tables.insert(code.clone(), table);
                        code
                    }
                };
                Ok((table, code))
            })
            .collect()
    }

    fn table(&self, code: &str) -> Option<Table> {
        self.tables.lock().ok()?.get(code).copied()
    }

    pub fn page(&self) -> Reply {
        ("200 OK", "text/html", PHONE_PAGE.to_owned())
    }

    /// Where a helper's invitation link leads (S31).
    pub fn member_page(&self) -> Reply {
        ("200 OK", "text/html", MEMBER_PAGE.to_owned())
    }

    pub fn answer(&self, path: &str, body: &[u8], peer: IpAddr) -> Reply {
        match path {
            "/phone/board" => with(body, |asked: Scan| self.board(&asked.t)),
            "/phone/report" => with(body, |said: Said| self.report(said)),
            "/phone/deputy" => with(body, |who: SignIn| self.deputy(&who.code, peer)),
            "/phone/deputy/report" => with(body, |batch: Batch| self.batch(batch, peer)),
            "/team/join" => with(body, |join: Join| self.join(&join.invite, peer)),
            "/team/apply" => with(body, |asked: Asked| self.apply(&asked.key, asked.request, peer)),
            "/phone/test" => {
                if let Ok(mut devices) = self.devices.lock() {
                    if devices.len() < DEVICES {
                        devices.insert(peer);
                    }
                }
                ok(json!({ "ok": true }))
            }
            _ => ("404 Not Found", "text/plain", "not found".to_owned()),
        }
    }

    fn board(&self, code: &str) -> Reply {
        let Some(table) = self.table(code) else { return no("404 Not Found", "unknown") };
        let Ok(t) = self.book.read() else { return no("503 Service Unavailable", "busy") };
        let current = t.rounds.len() as u32 == table.round;
        let game = t.rounds.get(table.round as usize - 1).and_then(|r| Some((r, r.boards.get(table.board as usize)?)));
        let Some((round, game)) = game.filter(|(_, g)| current && (g.white, g.black) == (table.white, table.black)) else {
            return ok(json!({ "state": "roundOver" }));
        };
        let name = |n: u32| t.players.get(n as usize - 1).map_or("", |p| p.name.as_str());
        ok(json!({
            "state": if t.phone_confirmed(table.round, table.board) { "confirmed" } else { "open" },
            "round": table.round,
            "number": round.board_number(table.board as usize),
            "white": name(game.white),
            "black": name(game.black),
        }))
    }

    /// Hands one report to the event and says how it was taken.
    fn submit(&self, incoming: Incoming) -> Result<Submitted, &'static str> {
        let mut taken = Err("busy");
        let at = now();
        self.book
            .take(&mut |t| {
                taken = t.phone_submit(incoming.clone(), at);
                taken == Ok(Submitted::Applied)
            })
            .map_err(|_| "busy")?;
        taken
    }

    fn report(&self, said: Said) -> Reply {
        let Some(table) = self.table(&said.t) else { return no("404 Not Found", "unknown") };
        let Table { round, board, white, black } = table;
        let incoming = Incoming {
            source: Source::Player,
            round,
            board,
            white,
            black,
            result: said.result,
            side: Some(said.side),
            code: String::new(),
            at: None,
            key: said.key,
        };
        match self.submit(incoming) {
            Ok(taken) => ok(json!({ "taken": taken })),
            Err(why) => no("409 Conflict", why),
        }
    }

    /// Whether this address has guessed wrongly too often this minute.
    pub(super) fn guessing(&self, peer: IpAddr, wrong: bool) -> bool {
        let minute = now() / 60_000;
        let Ok(mut failures) = self.failures.lock() else { return true };
        failures.retain(|_, (when, _)| *when == minute);
        if wrong && failures.len() < DEVICES {
            failures.entry(peer).or_insert((minute, 0)).1 += 1;
        }
        failures.get(&peer).is_some_and(|(_, count)| *count >= GUESSES)
    }

    /// Who the code belongs to; wrong guesses are counted for each phone and
    /// then not heard, so that one phone cannot lock the others out.
    fn known(&self, code: &str, peer: IpAddr) -> Result<Tournament, Reply> {
        let minute = now() / 60_000;
        let mut failures = self.failures.lock().map_err(|_| no("503 Service Unavailable", "busy"))?;
        failures.retain(|_, (when, _)| *when == minute);
        if failures.get(&peer).is_some_and(|(_, count)| *count >= GUESSES) {
            return Err(no("429 Too Many Requests", "busy"));
        }
        let t = self.book.read().map_err(|_| no("503 Service Unavailable", "busy"))?;
        if t.deputy_view(code).is_none() {
            if failures.len() < DEVICES {
                failures.entry(peer).or_insert((minute, 0)).1 += 1;
            }
            return Err(no("403 Forbidden", "notAllowed"));
        }
        Ok(t)
    }

    fn deputy(&self, code: &str, peer: IpAddr) -> Reply {
        match self.known(code, peer) {
            Ok(t) => ok(json!(t.deputy_view(code))),
            Err(reply) => reply,
        }
    }

    fn batch(&self, mut batch: Batch, peer: IpAddr) -> Reply {
        if batch.reports.len() > BATCH {
            return no("400 Bad Request", "badReport");
        }
        if let Err(reply) = self.known(&batch.code, peer) {
            return reply;
        }
        batch.reports.sort_by_key(|r| r.at.unwrap_or(u64::MAX));
        let results: Vec<Value> = batch
            .reports
            .into_iter()
            .map(|Entry { key, round, board, white, black, result, at }| {
                let code = batch.code.clone();
                let incoming = Incoming { source: Source::Deputy, round, board, white, black, result, side: None, code, at, key: key.clone() };
                match self.submit(incoming) {
                    Ok(taken) => json!({ "key": key, "taken": taken }),
                    Err(why) => json!({ "key": key, "error": why }),
                }
            })
            .collect();
        ok(json!({ "results": results }))
    }
}

fn with<T: DeserializeOwned>(body: &[u8], answer: impl FnOnce(T) -> Reply) -> Reply {
    serde_json::from_slice(body).map_or_else(|_| no("400 Bad Request", "badReport"), answer)
}
