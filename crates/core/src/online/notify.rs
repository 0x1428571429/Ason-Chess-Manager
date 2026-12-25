//! What subscribers of an event are told (S30): pairings once published,
//! confirmed results, round start, announcements and registration answers.
//! Nothing leaves the computer: `Fake` stands in for every channel. A message
//! is structured; the interface puts it into the reader's words.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::snapshot::{Game, Snapshot};
use crate::Tournament;

/// One person gets one message about one thing in this long, in milliseconds.
pub const QUIET: u64 = 60_000;
/// The reminder goes this long before a round.
pub const REMIND: u64 = 15 * 60_000;
/// Subscriptions end this long after the last day of the event.
pub const KEEP: u64 = 7 * DAY;
const DAY: u64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Channel {
    WebPush,
    Email,
    Wechat,
    Sms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Pairing,
    Result,
    Reminder,
    Announcement,
    Registration,
}

pub const KINDS: [Kind; 5] = [Kind::Pairing, Kind::Result, Kind::Reminder, Kind::Announcement, Kind::Registration];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Message {
    Pairing { round: u32, board: u32, white: bool, opponent: String, rating: Option<u32> },
    /// A pairing already sent is different now. `board_only`: the same game
    /// at another table.
    Repaired { round: u32, board: u32, white: bool, opponent: String, old_board: u32, board_only: bool },
    Result { round: u32, outcome: Outcome, points: f64, rank: u32, corrected: bool },
    Reminder { round: u32, board: u32, minutes: u64 },
    Announcement { text: String },
    /// `place` is the place held on the waiting list, 0 when not on it.
    Registration { promoted: bool, place: u32 },
}

impl Message {
    fn kind(&self) -> Kind {
        match self {
            Message::Pairing { .. } | Message::Repaired { .. } => Kind::Pairing,
            Message::Result { .. } => Kind::Result,
            Message::Reminder { .. } => Kind::Reminder,
            Message::Announcement { .. } => Kind::Announcement,
            Message::Registration { .. } => Kind::Registration,
        }
    }

    fn round(&self) -> u32 {
        match self {
            Message::Pairing { round, .. } | Message::Repaired { round, .. } | Message::Result { round, .. } | Message::Reminder { round, .. } => *round,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Sub {
    pub id: u32,
    /// The player followed, or 0 for someone who only registered.
    pub player: u32,
    pub signup: u32,
    pub channel: Channel,
    pub address: String,
    /// The secret of the unsubscribe link every message carries.
    pub token: String,
    #[serde(skip)]
    seen: Option<(bool, bool, u32)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: u32,
    pub sub: u32,
    pub channel: Channel,
    pub message: Message,
    pub unsubscribe: String,
    pub at: u64,
    pub ok: bool,
    #[serde(skip)]
    address: String,
}

/// Stands in for web push, mail, WeChat and SMS.
#[derive(Debug, Default)]
pub struct Fake {
    pub delivered: Vec<(Channel, String, Message)>,
    pub failing: BTreeSet<Channel>,
}

impl Fake {
    fn send(&mut self, channel: Channel, address: &str, message: &Message) -> bool {
        if self.failing.contains(&channel) {
            return false;
        }
        self.delivered.push((channel, address.to_owned(), message.clone()));
        true
    }
}

type Key = (u32, Kind, u32);

#[derive(Debug, Default)]
pub struct Watched {
    pub subs: Vec<Sub>,
    pub log: Vec<Entry>,
    /// When each round starts, in milliseconds since 1970.
    pub starts: BTreeMap<u32, u64>,
    reminded: BTreeSet<(u32, u32)>,
    last: BTreeMap<Key, (u64, Message)>,
    waiting: BTreeMap<Key, Message>,
    next: u32,
}

#[derive(Debug, Default)]
pub struct Notifier {
    pub events: BTreeMap<String, Watched>,
    pub sender: Fake,
    /// Channels set up by the organiser. Web push and mail come with the site.
    pub ready: BTreeSet<Channel>,
}

/// Midnight of `YYYY-MM-DD` in milliseconds (Howard Hinnant's days_from_civil).
pub fn day_start(date: &str) -> Option<u64> {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    u64::try_from(era * 146_097 + doe - 719_468).ok().map(|days| days * DAY)
}

fn game(s: &Snapshot, round: u32, player: u32) -> Option<&Game> {
    s.rounds.iter().find(|r| r.round == round)?.games.iter().find(|g| g.white == player || g.black == player)
}

fn outcome(result: &serde_json::Value, white: bool) -> Option<Outcome> {
    let (of_white, of_black) = match result.as_str()? {
        "whiteWins" | "whiteWinUnrated" | "whiteForfeitWin" => (Outcome::Win, Outcome::Loss),
        "blackWins" | "blackWinUnrated" | "blackForfeitWin" => (Outcome::Loss, Outcome::Win),
        "draw" | "drawUnrated" => (Outcome::Draw, Outcome::Draw),
        _ => return None,
    };
    Some(if white { of_white } else { of_black })
}

impl Notifier {
    pub fn configured(&self, channel: Channel) -> bool {
        matches!(channel, Channel::WebPush | Channel::Email) || self.ready.contains(&channel)
    }

    /// Someone asks to be told about a player, or about their own registration.
    pub fn subscribe(&mut self, t: &Tournament, number: &str, player: u32, signup: u32, channel: Channel, address: &str) -> Result<String, &'static str> {
        if !self.configured(channel) {
            return Err("channelNotSet");
        }
        if address.trim().is_empty() || (player == 0 && signup == 0) {
            return Err("needAddress");
        }
        let found = if player > 0 {
            Some(t.players.get(player as usize - 1).ok_or("notFound")?)
        } else {
            t.registrations.iter().chain(&t.players).find(|p| p.signup.as_ref().is_some_and(|s| s.number == signup))
        };
        let found = found.ok_or("notFound")?;
        let consented = found.signup.as_ref().is_some_and(|s| s.guardian_consent);
        if crate::signup::minor(&found.birth, &t.info.start_date) && !consented {
            return Err("needsGuardian");
        }
        let seen = (signup > 0).then(|| standing_of(t, signup)).flatten();
        let watched = self.events.entry(number.to_owned()).or_default();
        if let Some(old) = watched.subs.iter().find(|s| (s.player, s.signup, s.channel) == (player, signup, channel) && s.address == address) {
            return Ok(old.token.clone());
        }
        watched.next += 1;
        let token = crate::shelf::fresh(&format!("{number}|{}|{player}|{signup}|{address}", watched.next));
        watched.subs.push(Sub { id: watched.next, player, signup, channel, address: address.to_owned(), token: token.clone(), seen });
        Ok(token)
    }

    pub fn unsubscribe(&mut self, token: &str) -> bool {
        let mut gone = false;
        for watched in self.events.values_mut() {
            let ids: Vec<u32> = watched.subs.iter().filter(|s| s.token == token).map(|s| s.id).collect();
            watched.subs.retain(|s| s.token != token);
            watched.waiting.retain(|key, _| !ids.contains(&key.0));
            gone |= !ids.is_empty();
        }
        gone
    }

    /// How many people an announcement would reach.
    pub fn audience(&self, number: &str) -> usize {
        self.events.get(number).map_or(0, |w| w.subs.iter().map(|s| (s.channel, &s.address)).collect::<BTreeSet<_>>().len())
    }

    pub fn announce(&mut self, t: &Tournament, number: &str, text: &str, now: u64) -> usize {
        self.expire(t, number, now);
        if text.trim().is_empty() || !on(t, Kind::Announcement) {
            return 0;
        }
        let Some(watched) = self.events.get_mut(number) else { return 0 };
        let mut told = BTreeSet::new();
        for sub in watched.subs.clone() {
            if told.insert((sub.channel, sub.address.clone())) {
                let message = Message::Announcement { text: text.trim().to_owned() };
                deliver(watched, &mut self.sender, &sub, message, now);
            }
        }
        told.len()
    }

    /// Tells followers what is different between two published states.
    pub fn observe(&mut self, t: &Tournament, number: &str, before: Option<&Snapshot>, after: &Snapshot, now: u64) {
        self.expire(t, number, now);
        let Some(watched) = self.events.get_mut(number) else { return };
        let standings = t.standings();
        for sub in watched.subs.clone().iter().filter(|s| s.player > 0) {
            for round in &after.rounds {
                let Some(g) = game(after, round.round, sub.player) else { continue };
                let was = before.and_then(|b| game(b, round.round, sub.player));
                let white = g.white == sub.player;
                let other = if white { g.black } else { g.white };
                let them = after.players.get(other as usize - 1);
                let opponent = them.map_or_else(String::new, |p| p.name.clone());
                let same_game = was.is_some_and(|w| (w.white, w.black) == (g.white, g.black));
                let told = match was {
                    None if before.is_some_and(|b| b.rounds.iter().any(|r| r.round == round.round)) => {
                        Some(Message::Repaired { round: round.round, board: g.board, white, opponent, old_board: 0, board_only: false })
                    }
                    None => Some(Message::Pairing { round: round.round, board: g.board, white, opponent, rating: them.and_then(|p| p.rating) }),
                    Some(w) if !same_game || w.board != g.board => {
                        Some(Message::Repaired { round: round.round, board: g.board, white, opponent, old_board: w.board, board_only: same_game })
                    }
                    Some(_) => None,
                };
                if let Some(message) = told.filter(|_| on(t, Kind::Pairing)) {
                    deliver(watched, &mut self.sender, sub, message, now);
                }
                let old = was.filter(|_| same_game).and_then(|w| outcome(&w.result, white));
                if let Some(how) = outcome(&g.result, white).filter(|how| Some(*how) != old && on(t, Kind::Result)) {
                    let row = standings.iter().find(|s| s.number == sub.player);
                    let message = Message::Result { round: round.round, outcome: how, points: row.map_or(0.0, |r| r.points), rank: row.map_or(0, |r| r.rank), corrected: old.is_some() };
                    deliver(watched, &mut self.sender, sub, message, now);
                }
            }
        }
    }

    /// What time alone brings: held-back messages, reminders, registration
    /// answers, and the end of subscriptions.
    pub fn tick(&mut self, t: &Tournament, number: &str, published: Option<&Snapshot>, now: u64) {
        self.expire(t, number, now);
        let Some(watched) = self.events.get_mut(number) else { return };
        let due: Vec<Key> = watched.waiting.keys().filter(|k| watched.last.get(k).is_none_or(|(at, _)| now >= at + QUIET)).copied().collect();
        for key in due {
            let Some(message) = watched.waiting.remove(&key) else { continue };
            if watched.last.get(&key).is_some_and(|(_, last)| *last == message) {
                continue;
            }
            if let Some(sub) = watched.subs.iter().find(|s| s.id == key.0).cloned() {
                deliver(watched, &mut self.sender, &sub, message, now);
            }
        }
        for i in 0..watched.subs.len() {
            let sub = watched.subs[i].clone();
            if sub.signup > 0 {
                let here = standing_of(t, sub.signup);
                watched.subs[i].seen = here;
                if let (Some((waited, accepted, place)), Some((waits, taken, _))) = (sub.seen, here) {
                    let promoted = waited && !waits;
                    if (promoted || (taken && !accepted)) && on(t, Kind::Registration) {
                        deliver(watched, &mut self.sender, &sub, Message::Registration { promoted, place }, now);
                    }
                }
            }
        }
        let Some(snapshot) = published else { return };
        let starts: Vec<(u32, u64)> = watched.starts.iter().map(|(&r, &at)| (r, at)).filter(|&(_, at)| now + REMIND >= at && now < at).collect();
        for (round, at) in starts {
            for sub in watched.subs.clone() {
                let Some(g) = game(snapshot, round, sub.player) else { continue };
                if on(t, Kind::Reminder) && watched.reminded.insert((sub.id, round)) {
                    let message = Message::Reminder { round, board: g.board, minutes: (at - now).div_ceil(60_000) };
                    deliver(watched, &mut self.sender, &sub, message, now);
                }
            }
        }
    }

    fn expire(&mut self, t: &Tournament, number: &str, now: u64) {
        let last = if t.info.end_date.is_empty() { &t.info.start_date } else { &t.info.end_date };
        // The last day itself is still the event.
        if day_start(last).is_some_and(|end| now >= end + DAY + KEEP) {
            if let Some(watched) = self.events.get_mut(number) {
                watched.subs.clear();
                watched.waiting.clear();
            }
        }
    }

    pub fn retry(&mut self, number: &str, id: u32, now: u64) -> bool {
        let Some(entry) = self.events.get_mut(number).and_then(|w| w.log.iter_mut().find(|e| e.id == id && !e.ok)) else { return false };
        entry.ok = self.sender.send(entry.channel, &entry.address, &entry.message);
        entry.at = now;
        entry.ok
    }
}

fn on(t: &Tournament, kind: Kind) -> bool {
    let online = &t.office.online;
    online.notify_on && !online.notify_off.contains(&kind)
}

/// Waiting, accepted, and the place on the waiting list.
fn standing_of(t: &Tournament, signup: u32) -> Option<(bool, bool, u32)> {
    let is = |p: &crate::Player| p.signup.as_ref().is_some_and(|s| s.number == signup);
    if t.players.iter().any(is) {
        return Some((false, true, 0));
    }
    let mine = t.registrations.iter().find(|p| is(p))?;
    let waiting = mine.signup.as_ref().is_some_and(|s| s.waiting);
    let ahead = t.registrations.iter().filter(|p| p.signup.as_ref().is_some_and(|s| s.waiting && s.number <= signup)).count();
    Some((waiting, false, if waiting { ahead as u32 } else { 0 }))
}

/// Sends, or holds back while the same person was just told of the same thing.
fn deliver(watched: &mut Watched, sender: &mut Fake, sub: &Sub, message: Message, now: u64) {
    let key = (sub.id, message.kind(), message.round());
    if let Some((at, last)) = watched.last.get(&key) {
        if now < at + QUIET {
            if *last != message {
                watched.waiting.insert(key, message);
            } else {
                watched.waiting.remove(&key);
            }
            return;
        }
    }
    watched.waiting.remove(&key);
    let ok = sender.send(sub.channel, &sub.address, &message);
    watched.last.insert(key, (now, message.clone()));
    let id = watched.log.len() as u32 + 1;
    watched.log.push(Entry { id, sub: sub.id, channel: sub.channel, message, unsubscribe: sub.token.clone(), at: now, ok, address: sub.address.clone() });
}
