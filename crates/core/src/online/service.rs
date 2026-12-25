//! A stand-in for the publish service, held in memory. It keeps the rules the
//! real service will have to keep: one number an event, no second event of the
//! same title, only those with the right may send, older data never replaces
//! newer. Nothing leaves the computer.

use std::collections::BTreeMap;

use serde::Serialize;

use super::push::{pushes, Push};
use super::snapshot::Snapshot;
use super::title::{distance, normalise};

/// How long a removed event keeps its title, in milliseconds.
const BIN: u64 = 30 * 24 * 3600 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Live,
    Withdrawn,
    Trashed,
    Deleted,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub owner: String,
    pub publishers: Vec<String>,
    pub offered: Option<String>,
    pub meta: Meta,
    pub state: State,
    /// When it was removed.
    pub removed: u64,
    pub snapshot: Option<Snapshot>,
    pub follows: Vec<u32>,
    pub pushed: Vec<Push>,
    counts: BTreeMap<(u32, u32), u32>,
}

/// What a list of events shows; never a contact.
#[derive(Debug, Clone, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    pub title: String,
    pub group: String,
    pub date: String,
    pub place: String,
    pub publisher: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub number: String,
    #[serde(flatten)]
    pub meta: Meta,
    pub round: u32,
    pub state: State,
    /// Whether the asker may update it.
    pub own: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "refused", rename_all = "camelCase")]
pub enum Refusal {
    NotFound,
    NotAllowed,
    Deleted { removed: u64 },
    InBin,
    Older,
    Damaged,
    SameTitle { events: Vec<Listed> },
}

#[derive(Debug, Default)]
pub struct Service {
    next: u64,
    pub events: BTreeMap<String, Event>,
    /// Internal id to number: one event is given one number.
    reserved: BTreeMap<String, String>,
    pub redirects: BTreeMap<String, String>,
}

fn key(meta: &Meta) -> String {
    format!("{}|{}", normalise(&meta.title), normalise(&meta.group))
}

impl Event {
    pub fn may_send(&self, account: &str) -> bool {
        self.owner == account || self.publishers.iter().any(|p| p == account)
    }

    fn listed(&self, number: &str, account: &str) -> Listed {
        Listed {
            number: number.to_owned(),
            meta: self.meta.clone(),
            round: self.snapshot.as_ref().map_or(0, |s| s.status.round),
            state: self.state,
            own: self.may_send(account),
        }
    }

    /// Whether the title is still taken.
    fn holds_title(&self, at: u64) -> bool {
        match self.state {
            State::Live | State::Withdrawn => true,
            State::Trashed => at.saturating_sub(self.removed) <= BIN,
            State::Deleted => false,
        }
    }
}

impl Service {
    pub fn number_of(&self, internal_id: &str) -> Option<&str> {
        self.reserved.get(internal_id).map(String::as_str)
    }

    pub(super) fn same_title(&self, account: &str, meta: &Meta, except: &str, at: u64) -> Vec<Listed> {
        let wanted = key(meta);
        self.events
            .iter()
            .filter(|(n, e)| n.as_str() != except && e.holds_title(at) && !self.redirects.contains_key(*n) && key(&e.meta) == wanted)
            .map(|(n, e)| e.listed(n, account))
            .collect()
    }

    /// The number of an event, a new one only where the title is free.
    pub fn reserve(&mut self, account: &str, internal_id: &str, meta: &Meta, at: u64) -> Result<String, Refusal> {
        if let Some(number) = self.reserved.get(internal_id).cloned() {
            let event = self.events.get(&number).ok_or(Refusal::NotFound)?;
            if event.state != State::Deleted {
                return if event.may_send(account) { Ok(number) } else { Err(Refusal::NotAllowed) };
            }
        }
        let events = self.same_title(account, meta, "", at);
        if !events.is_empty() {
            return Err(Refusal::SameTitle { events });
        }
        self.next += 1;
        let number = format!("acm-{}", 10_000 + self.next);
        self.reserved.insert(internal_id.to_owned(), number.clone());
        self.events.insert(number.clone(), Event {
            owner: account.to_owned(),
            publishers: Vec::new(),
            offered: None,
            meta: meta.clone(),
            state: State::Live,
            removed: 0,
            snapshot: None,
            follows: Vec::new(),
            pushed: Vec::new(),
            counts: BTreeMap::new(),
        });
        Ok(number)
    }

    fn mine(&mut self, account: &str, number: &str) -> Result<&mut Event, Refusal> {
        let event = self.events.get_mut(number).ok_or(Refusal::NotFound)?;
        if !event.may_send(account) {
            return Err(Refusal::NotAllowed);
        }
        Ok(event)
    }

    /// Another file of the same event takes the number over.
    pub fn adopt(&mut self, account: &str, internal_id: &str, number: &str) -> Result<(), Refusal> {
        self.mine(account, number)?;
        self.reserved.insert(internal_id.to_owned(), number.to_owned());
        Ok(())
    }

    pub fn put(&mut self, account: &str, number: &str, snapshot: &Snapshot, at: u64) -> Result<(), Refusal> {
        let meta = {
            let event = self.mine(account, number)?;
            match event.state {
                State::Deleted => return Err(Refusal::Deleted { removed: event.removed }),
                State::Trashed => return Err(Refusal::InBin),
                State::Live | State::Withdrawn => {}
            }
            if snapshot.checksum != snapshot.digest() {
                return Err(Refusal::Damaged);
            }
            if event.snapshot.as_ref().is_some_and(|s| snapshot.seq <= s.seq) {
                return Err(Refusal::Older);
            }
            Meta { title: snapshot.info.title.clone(), group: snapshot.info.group.clone(), ..event.meta.clone() }
        };
        if key(&meta) != key(&self.events[number].meta) {
            let events = self.same_title(account, &meta, number, at);
            if !events.is_empty() {
                return Err(Refusal::SameTitle { events });
            }
        }
        let event = self.mine(account, number)?;
        let made = pushes(event.snapshot.as_ref(), snapshot, &event.follows, &mut event.counts);
        event.pushed.extend(made);
        event.meta = meta;
        event.state = State::Live;
        event.snapshot = Some(snapshot.clone());
        Ok(())
    }

    /// What the app would be given, following a merged link.
    pub fn get(&self, number: &str) -> Result<(&str, &Event), Refusal> {
        let number = self.redirects.get(number).map_or(number, String::as_str);
        let (number, event) = self.events.get_key_value(number).ok_or(Refusal::NotFound)?;
        Ok((number, event))
    }

    pub fn set_state(&mut self, account: &str, number: &str, state: State, at: u64) -> Result<(), Refusal> {
        let event = self.mine(account, number)?;
        if event.state == State::Deleted {
            return Err(Refusal::Deleted { removed: event.removed });
        }
        event.state = state;
        event.removed = at;
        if state == State::Deleted {
            event.snapshot = None;
        }
        Ok(())
    }

    pub fn offer(&mut self, account: &str, number: &str, to: &str) -> Result<(), Refusal> {
        let event = self.events.get_mut(number).ok_or(Refusal::NotFound)?;
        if event.owner != account {
            return Err(Refusal::NotAllowed);
        }
        event.offered = Some(to.to_owned());
        Ok(())
    }

    /// The transfer takes effect when the other account accepts it.
    pub fn accept(&mut self, account: &str, number: &str) -> Result<(), Refusal> {
        let event = self.events.get_mut(number).ok_or(Refusal::NotFound)?;
        if event.offered.as_deref() != Some(account) {
            return Err(Refusal::NotAllowed);
        }
        (event.owner, event.offered) = (account.to_owned(), None);
        event.publishers.clear();
        Ok(())
    }

    pub fn grant(&mut self, account: &str, number: &str, to: &str) -> Result<(), Refusal> {
        let event = self.events.get_mut(number).ok_or(Refusal::NotFound)?;
        if event.owner != account {
            return Err(Refusal::NotAllowed);
        }
        event.publishers.push(to.to_owned());
        Ok(())
    }

    /// The account's events, and which pairs look like one event twice.
    pub fn owned(&self, account: &str) -> (Vec<Listed>, Vec<(String, String)>) {
        let mine: Vec<Listed> = self
            .events
            .iter()
            .filter(|(n, e)| e.may_send(account) && e.state != State::Deleted && !self.redirects.contains_key(*n))
            .map(|(n, e)| e.listed(n, account))
            .collect();
        let mut near = Vec::new();
        for (i, a) in mine.iter().enumerate() {
            for b in &mine[i + 1..] {
                if distance(&key(&a.meta), &key(&b.meta)) <= 2 {
                    near.push((a.number.clone(), b.number.clone()));
                }
            }
        }
        (mine, near)
    }

    /// Keeps one of two; the other's link leads to it.
    pub fn merge(&mut self, account: &str, keep: &str, drop: &str) -> Result<(), Refusal> {
        self.mine(account, keep)?;
        self.mine(account, drop)?;
        if keep == drop {
            return Err(Refusal::NotFound);
        }
        for target in self.redirects.values_mut().filter(|t| *t == drop) {
            keep.clone_into(target);
        }
        self.redirects.insert(drop.to_owned(), keep.to_owned());
        for number in self.reserved.values_mut().filter(|n| *n == drop) {
            keep.clone_into(number);
        }
        Ok(())
    }
}
