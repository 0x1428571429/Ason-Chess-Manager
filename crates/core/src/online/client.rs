//! What this program does about publication: the number, the queue while the
//! network is away, and the check that the app shows what is here.

use std::collections::{BTreeMap, VecDeque};

use serde::Deserialize;
use serde_json::{json, Value};

use super::client_notify::Ask;
use super::notify::Notifier;
use super::service::{Listed, Meta, Refusal, Service, State};
use super::snapshot::Snapshot;
use super::title::{dated, normalise};
use crate::reports::birth_year;
use crate::Tournament;

/// The one link given out for an event (S17 12-24, part 4).
pub const LINK: &str = "https://asonchess.com/t/";

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Call {
    /// Turns the stand-in service on. Without it there is no service at all.
    Connect,
    /// Testing: the network away, or the next uploads timing out.
    Network { online: bool, #[serde(default)] timeouts: u32 },
    /// Testing: what is done on the service's side or by someone else.
    Site { change: Site },
    Reset,
    Status {},
    Publish { account: String, at: u64, #[serde(default)] reason: String },
    /// The publication data of a number, as other programs read it (S34 5.2).
    Data { number: String },
    /// Take over a number already given: "update this event".
    Adopt { account: String, number: String, at: u64 },
    /// After "removed from the site": a new number.
    Renew { account: String, at: u64 },
    Restore { account: String, at: u64 },
    Withdraw { account: String, at: u64 },
    Set { auto: bool, birth_year: bool, minor_initials: bool, #[serde(default)] both_names: bool },
    Owned { account: String },
    Merge { account: String, keep: String, drop: String },
    Offer { account: String, to: String },
    Accept { account: String, number: String },
    Grant { account: String, to: String },
    /// Subscriptions, announcements and the send log (S30).
    Notify { ask: Ask },
    /// What the app is given for a number.
    View { number: String },
    /// The group's list of events.
    Overview { number: String },
    Follow { number: String, players: Vec<u32> },
    /// What chess-results and the federation reports ask about the event.
    Event { fide_event: String, rated_fide: Option<bool>, rated_national: Option<bool> },
    /// The chess-results file, after the same checks as before publishing.
    Export { account: String, at: u64 },
    /// The number chess-results gave, or a link to the event there.
    ChessResults { account: String, number: String, at: u64 },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Site {
    Trash { account: String, number: String, at: u64 },
    Delete { account: String, number: String, at: u64 },
    /// An event published by somebody else.
    Publish { account: String, internal_id: String, meta: Meta, at: u64 },
}

/// An upload to chess-results this account made before.
#[derive(Debug, Clone)]
struct Uploaded {
    account: String,
    title: String,
    number: String,
    at: u64,
}

#[derive(Debug, Default)]
pub struct Client {
    pub service: Option<Service>,
    pub(crate) offline: bool,
    timeouts: u32,
    /// What waits for the network, oldest first, by internal id.
    queue: BTreeMap<String, VecDeque<Snapshot>>,
    uploads: Vec<Uploaded>,
    pub notifier: Notifier,
}

/// The first year of the event, or of now.
fn year_and_month(t: &Tournament, at: u64) -> (i32, u32) {
    let date = &t.info.start_date;
    match (birth_year(date), date.get(5..7).and_then(|m| m.parse().ok())) {
        (Some(year), Some(month)) => (year, month),
        _ => {
            // Days since 1970 to a calendar date (Howard Hinnant's civil_from_days).
            let z = (at / 86_400_000) as i64 + 719_468;
            let era = z / 146_097;
            let doe = z - era * 146_097;
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            ((yoe + era * 400 + i64::from(month <= 2)) as i32, month as u32)
        }
    }
}

fn meta(t: &Tournament) -> Meta {
    let who = if t.info.organizer.trim().is_empty() { &t.info.arbiter } else { &t.info.organizer };
    Meta {
        title: t.public_title(),
        group: t.group.clone(),
        date: t.info.start_date.clone(),
        place: t.info.city.clone(),
        publisher: who.clone(),
    }
}

/// The number of this event: a copy carries the old one, which is not its own.
fn number(t: &Tournament) -> &str {
    if t.office.online.bound == t.id { &t.office.online.number } else { "" }
}

fn keep(t: &mut Tournament, number: &str) {
    number.clone_into(&mut t.office.online.number);
    t.office.online.bound = t.id.clone();
}

fn refused(refusal: &Refusal) -> Value {
    serde_json::to_value(refusal).unwrap_or_default()
}

/// How many games, byes and players differ.
fn changes(here: &Snapshot, there: &Snapshot) -> usize {
    let games = |s: &Snapshot| s.rounds.iter().flat_map(|r| r.games.iter().map(move |g| format!("{} {g:?}", r.round)).chain(r.byes.iter().map(move |b| format!("{} {b:?}", r.round)))).collect::<Vec<_>>();
    let (a, b) = (games(here), games(there));
    // A changed result is one game here and one there: count the larger side.
    let new = a.iter().filter(|g| !b.contains(g)).count().max(b.iter().filter(|g| !a.contains(g)).count());
    let players = here.players.iter().filter(|p| !there.players.contains(p)).count();
    (new + players).max(1)
}

impl Client {
    pub fn run(&mut self, t: &mut Tournament, call: Call) -> Value {
        match call {
            Call::Connect => {
                self.service.get_or_insert_with(Service::default);
                Value::Null
            }
            Call::Reset => {
                *self = Client::default();
                Value::Null
            }
            Call::Network { online, timeouts } => {
                (self.offline, self.timeouts) = (!online, timeouts);
                Value::Null
            }
            Call::Set { auto, birth_year, minor_initials, both_names } => {
                let online = &mut t.office.online;
                (online.auto, online.birth_year, online.minor_initials) = (auto, birth_year, minor_initials);
                online.both_names = both_names;
                Value::Null
            }
            Call::Event { fide_event, rated_fide, rated_national } => {
                let office = &mut t.office;
                (office.fide_event, office.rated_fide, office.rated_national) = (fide_event.trim().to_owned(), rated_fide, rated_national);
                Value::Null
            }
            // By hand, so no publish service is needed (S17, 12-24).
            Call::Export { account, at } => self.export(t, &account, at),
            Call::ChessResults { account, number, at } => {
                let found = super::chess_results::number_in(&number);
                t.office.chess_results_for = t.id.clone();
                t.office.chess_results = found.clone();
                if !found.is_empty() {
                    self.uploads.push(Uploaded { account, title: normalise(&t.name), number: found, at });
                }
                Value::Null
            }
            // The switches are the event's own; they show with no service too.
            Call::Notify { ask } => self.notify(t, ask),
            other => {
                if self.service.is_none() {
                    return json!({ "refused": "noService" });
                }
                self.with_service(t, other)
            }
        }
    }

    pub(crate) fn service(&mut self) -> &mut Service {
        self.service.get_or_insert_with(Service::default)
    }

    fn with_service(&mut self, t: &mut Tournament, call: Call) -> Value {
        match call {
            Call::Status {} => self.status(t),
            Call::Publish { account, at, reason } => self.publish_noting(t, &account, at, &reason),
            Call::Data { number } => match self.service().get(&number) {
                Ok((n, e)) => match e.snapshot.as_ref().filter(|_| e.state == State::Live) {
                    Some(s) => s.document(&n),
                    None => json!({ "refused": "notFound" }),
                },
                Err(r) => refused(&r),
            },
            Call::Adopt { account, number, at } => {
                let id = t.id.clone();
                match self.service().adopt(&account, &id, &number) {
                    Ok(()) => {
                        keep(t, &number);
                        self.publish(t, &account, at)
                    }
                    Err(r) => refused(&r),
                }
            }
            Call::Renew { account, at } => {
                t.office.online.number.clear();
                self.publish(t, &account, at)
            }
            Call::Restore { account, at } => {
                let n = number(t).to_owned();
                match self.service().set_state(&account, &n, State::Live, at) {
                    Ok(()) => self.publish(t, &account, at),
                    Err(r) => refused(&r),
                }
            }
            Call::Withdraw { account, at } => {
                self.queue.remove(&t.id);
                let n = number(t).to_owned();
                match self.service().set_state(&account, &n, State::Withdrawn, at) {
                    Ok(()) => json!({ "ok": true }),
                    Err(r) => refused(&r),
                }
            }
            Call::Owned { account } => {
                let (events, near) = self.service().owned(&account);
                json!({ "events": events, "near": near })
            }
            Call::Merge { account, keep, drop } => self.service().merge(&account, &keep, &drop).map_or_else(|r| refused(&r), |()| json!({ "ok": true })),
            Call::Offer { account, to } => {
                let n = number(t).to_owned();
                self.service().offer(&account, &n, &to).map_or_else(|r| refused(&r), |()| json!({ "ok": true }))
            }
            Call::Accept { account, number } => self.service().accept(&account, &number).map_or_else(|r| refused(&r), |()| json!({ "ok": true })),
            Call::Grant { account, to } => {
                let n = number(t).to_owned();
                self.service().grant(&account, &n, &to).map_or_else(|r| refused(&r), |()| json!({ "ok": true }))
            }
            Call::View { number } => match self.service().get(&number) {
                Ok((n, e)) => json!({ "number": n, "state": e.state, "snapshot": e.snapshot.as_ref().filter(|_| e.state == State::Live), "pushed": e.pushed }),
                Err(r) => refused(&r),
            },
            Call::Overview { number } => self.overview(&number),
            Call::Follow { number, players } => {
                if let Some(event) = self.service().events.get_mut(&number) {
                    event.follows = players;
                }
                Value::Null
            }
            Call::Site { change } => {
                let s = self.service();
                let done = match change {
                    Site::Trash { account, number, at } => s.set_state(&account, &number, State::Trashed, at).map(|()| number),
                    Site::Delete { account, number, at } => s.set_state(&account, &number, State::Deleted, at).map(|()| number),
                    Site::Publish { account, internal_id, meta, at } => s.reserve(&account, &internal_id, &meta, at),
                };
                done.map_or_else(|r| refused(&r), |number| json!({ "number": number }))
            }
            Call::Connect | Call::Reset | Call::Network { .. } | Call::Set { .. } | Call::Event { .. } | Call::Export { .. } | Call::ChessResults { .. } | Call::Notify { .. } => Value::Null,
        }
    }

    /// The checks a first publication has to pass, then its number.
    fn reserve(&mut self, t: &mut Tournament, account: &str, at: u64) -> Result<String, Value> {
        let (year, month) = year_and_month(t, at);
        let about = meta(t);
        let id = t.id.clone();
        let service = self.service();
        let known = service.number_of(&id).is_some();
        // A title already taken is said first: that offers the update.
        if !known && !dated(&t.name) && service.same_title(account, &about, "", at).is_empty() {
            return Err(json!({ "refused": "needsYear", "year": year, "month": month }));
        }
        match service.reserve(account, &id, &about, at) {
            Ok(n) => {
                keep(t, &n);
                Ok(n)
            }
            Err(r) => {
                let mut value = refused(&r);
                (value["year"], value["month"]) = (json!(year), json!(month));
                Err(value)
            }
        }
    }

    pub fn publish(&mut self, t: &mut Tournament, account: &str, at: u64) -> Value {
        self.publish_noting(t, account, at, "")
    }

    /// `reason`: why published results are being changed.
    pub fn publish_noting(&mut self, t: &mut Tournament, account: &str, at: u64, reason: &str) -> Value {
        if account.trim().is_empty() {
            return json!({ "refused": "needLogin" });
        }
        // A generated event is for trying the program out (S19); a round with
        // someone left out or seated twice is put right first.
        if t.office.sample {
            return json!({ "refused": "sampleEvent" });
        }
        if t.test {
            return json!({ "refused": "testEvent" });
        }
        // What "must be put right" (S34), which names who is seated twice. The
        // title has its own refusals below.
        let musts = self.musts(t, account);
        if !t.seats_in_order() && !musts.iter().any(|f| f.id == "p38") {
            return json!({ "refused": "seatsBroken" });
        }
        if !musts.is_empty() {
            return json!({ "refused": "quality", "findings": musts });
        }
        t.number_players();
        if self.offline {
            // The title cannot be checked, so no number is taken until later.
            let mut snapshot = t.snapshot();
            snapshot.sent_at = at;
            let queue = self.queue.entry(t.id.clone()).or_default();
            if queue.back().is_none_or(|last| last.digest() != snapshot.digest()) {
                queue.push_back(snapshot);
            }
            return json!({ "queued": queue.len() });
        }
        let n = if number(t).is_empty() {
            match self.reserve(t, account, at) {
                Ok(n) => n,
                Err(refusal) => return refusal,
            }
        } else {
            number(t).to_owned()
        };
        let mut waiting = self.queue.remove(&t.id).unwrap_or_default();
        let before = self.service().events.get(&n).and_then(|e| e.snapshot.clone());
        if let Some(before) = &before {
            t.note_corrections(before, reason, at);
        }
        let now = t.snapshot();
        // What was queued offline is the same event: only the record of what
        // changed is new, and goes out with it.
        match waiting.back_mut() {
            Some(last) if Snapshot { corrections: now.corrections.clone(), ..last.clone() }.digest() == now.digest() => last.corrections = now.corrections,
            _ => waiting.push_back(now),
        }
        let mut sent = 0;
        while let Some(mut snapshot) = waiting.pop_front() {
            if self.timeouts > 0 {
                self.timeouts -= 1;
                waiting.push_front(snapshot);
                let count = waiting.len();
                self.queue.insert(t.id.clone(), waiting);
                return json!({ "refused": "timeout", "queued": count });
            }
            let service = self.service();
            let seq = service.events.get(&n).and_then(|e| e.snapshot.as_ref()).map_or(1, |s| s.seq + 1);
            snapshot.seal(seq, at);
            if let Err(r) = service.put(account, &n, &snapshot, at) {
                return refused(&r);
            }
            sent += 1;
        }
        self.published(t, &n, before.as_ref(), at);
        json!({ "ok": true, "number": n, "sent": sent })
    }

    pub(super) fn number_here(t: &Tournament) -> &str {
        number(t)
    }

    fn status(&mut self, t: &Tournament) -> Value {
        let n = number(t).to_owned();
        let queued = self.queue.get(&t.id).map_or(0, VecDeque::len);
        let offline = self.offline;
        let here = t.snapshot();
        let event = self.service().events.get(&n);
        let there = event.and_then(|e| e.snapshot.as_ref());
        let same = there.is_some_and(|s| s.digest() == here.digest());
        let recorded = |s: &Snapshot| s.rounds.iter().flat_map(|r| &r.games).filter(|g| !g.result.is_null()).count();
        json!({
            "number": n,
            "link": if n.is_empty() { String::new() } else { format!("{LINK}{}", n.trim_start_matches("acm-")) },
            "state": event.map(|e| e.state),
            "removed": event.map_or(0, |e| e.removed),
            "offline": offline,
            "queued": queued,
            "upToDate": same,
            "changes": there.filter(|_| !same).map_or(0, |s| changes(&here, s)),
            "remote": there.map(|s| json!({ "round": s.status.round, "seq": s.seq, "sentAt": s.sent_at, "checksum": s.checksum, "recorded": recorded(s) })),
            "digest": here.digest(),
            "finished": here.status.finished,
            "team": t.teams.is_some(),
        })
    }

    /// Every event of one group under one owner, each with its own number.
    fn overview(&mut self, number: &str) -> Value {
        let service = self.service();
        let Some(of) = service.events.get(number) else { return json!({ "refused": "notFound" }) };
        let (owner, group) = (of.owner.clone(), of.meta.group.clone());
        let (events, _) = service.owned(&owner);
        let listed: Vec<Listed> = events.into_iter().filter(|e| !group.is_empty() && e.meta.group == group && e.state == State::Live).collect();
        json!({ "group": group, "events": listed })
    }

    fn export(&mut self, t: &mut Tournament, account: &str, at: u64) -> Value {
        if t.office.sample {
            return json!({ "refused": "sampleEvent" });
        }
        let has = t.office.chess_results_for == t.id && !t.office.chess_results.is_empty();
        if !has {
            let title = normalise(&t.name);
            if let Some(before) = self.uploads.iter().rev().find(|u| u.account == account && u.title == title) {
                return json!({ "refused": "crSameTitle", "number": before.number, "at": before.at });
            }
        }
        let (year, month) = year_and_month(t, at);
        if !has && !dated(&t.name) {
            return json!({ "refused": "needsYear", "year": year, "month": month });
        }
        match t.chess_results_xml() {
            Ok(xml) => json!({ "xml": xml, "missing": t.chess_results_missing() }),
            Err(e) => json!({ "refused": e.code() }),
        }
    }
}
