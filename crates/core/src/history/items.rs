//! What a step did, in the terms the list of steps words it.

use serde::{Deserialize, Serialize};

use crate::{ByeType, GameResult, Tournament};

/// One thing a step did to an event, for the list of steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Item {
    /// A game's result; `round` and `board` count from 0.
    Result { round: usize, board: usize, was: Option<GameResult>, now: Option<GameResult> },
    /// Whether a player sits a round out; `round` counts from 1.
    Entry { number: u32, round: u32, was: Option<ByeType>, now: Option<ByeType> },
    /// A player withdrawn from this round on, or back in the event.
    Withdrawal { number: u32, from: Option<u32> },
    /// Players brought up to date from a rating list.
    Ratings { version: String, players: usize },
    /// A round paired, or taken away; `round` counts from 1.
    Paired { round: u32, boards: usize },
    Unpaired { round: u32 },
    /// Players entered or struck off; `name` when it is one.
    Added { count: usize, name: String, number: u32 },
    Removed { count: usize, name: String },
    /// One field of one player.
    Player { number: u32, name: String, field: String, was: String, now: String },
    /// A round set by hand: colours, seats, or who sits where.
    Adjusted { round: u32 },
    Settings,
    Archived { archived: bool },
    Trashed { trashed: bool },
    /// Put back as a snapshot taken at `at` had it.
    Restored { at: u64 },
    /// Taken back to just before, or just after, step `seq`; `steps` withdrawn.
    Returned { seq: u64, before: bool, steps: usize },
    /// One earlier step alone taken back.
    Reverted { inner: Vec<Item> },
    Merged { count: usize },
    Other,
}

impl Item {
    /// The group the list of steps is narrowed by.
    pub fn group(&self) -> &'static str {
        match self {
            Item::Result { .. } => "results",
            Item::Entry { .. } | Item::Withdrawal { .. } | Item::Ratings { .. } => "players",
            Item::Added { .. } | Item::Removed { .. } | Item::Player { .. } => "players",
            Item::Paired { .. } | Item::Unpaired { .. } => "pairing",
            Item::Adjusted { .. } => "adjust",
            Item::Restored { .. } | Item::Returned { .. } | Item::Reverted { .. } | Item::Merged { .. } => "restore",
            Item::Settings | Item::Archived { .. } | Item::Trashed { .. } | Item::Other => "settings",
        }
    }

    /// The round it belongs to, counted from 1; 0 for none.
    pub fn round(&self) -> u32 {
        match self {
            Item::Result { round, .. } => *round as u32 + 1,
            Item::Entry { round, .. } | Item::Paired { round, .. } | Item::Unpaired { round } | Item::Adjusted { round } => *round,
            Item::Reverted { inner } => inner.first().map_or(0, Item::round),
            _ => 0,
        }
    }
}

pub(crate) fn items(old: &Tournament, new: &Tournament) -> Vec<Item> {
    if old.archived != new.archived {
        return vec![Item::Archived { archived: new.archived }];
    }
    if old.trashed.is_some() != new.trashed.is_some() {
        return vec![Item::Trashed { trashed: new.trashed.is_some() }];
    }
    if let Some(update) = new.rating_rules.updates.get(old.rating_rules.updates.len()) {
        return vec![Item::Ratings { version: update.version.clone(), players: update.players }];
    }
    if new.rounds.len() > old.rounds.len() {
        return (old.rounds.len()..new.rounds.len())
            .map(|i| Item::Paired { round: i as u32 + 1, boards: new.rounds[i].boards.len() })
            .collect();
    }
    if new.rounds.len() < old.rounds.len() {
        return (new.rounds.len()..old.rounds.len()).map(|i| Item::Unpaired { round: i as u32 + 1 }).collect();
    }
    let mut found = Vec::new();
    for (round, (a, b)) in old.rounds.iter().zip(&new.rounds).enumerate() {
        let seats = |r: &crate::Round| r.boards.iter().map(|b| (b.white, b.black)).collect::<Vec<_>>();
        if seats(a) != seats(b) {
            found.push(Item::Adjusted { round: round as u32 + 1 });
            continue;
        }
        for (board, (a, b)) in a.boards.iter().zip(&b.boards).enumerate() {
            if a.result != b.result {
                found.push(Item::Result { round, board, was: a.result, now: b.result });
            }
        }
    }
    if !found.is_empty() {
        return found;
    }
    if new.players.len() != old.players.len() {
        let added = new.players.len() > old.players.len();
        let (less, more) = if added { (old, new) } else { (new, old) };
        let count = more.players.len() - less.players.len();
        // The first place where the two lists part names the one.
        let at = (0..less.players.len()).find(|&i| less.players[i].name != more.players[i].name).unwrap_or(less.players.len());
        let name = if count == 1 { more.players[at].name.clone() } else { String::new() };
        return vec![if added { Item::Added { count, name, number: at as u32 + 1 } } else { Item::Removed { count, name } }];
    }
    for number in 1..=new.players.len() as u32 {
        let (a, b) = (&old.players[number as usize - 1], &new.players[number as usize - 1]);
        if a.withdrawn_from_round != b.withdrawn_from_round {
            found.push(Item::Withdrawal { number, from: b.withdrawn_from_round });
            continue;
        }
        for round in 1..=new.rounds_planned.max(new.rounds.len() as u32) {
            let (was, now) = (old.entry(number, round).map(|e| e.kind), new.entry(number, round).map(|e| e.kind));
            if was != now {
                found.push(Item::Entry { number, round, was, now });
            }
        }
        let rating = |p: &crate::Player| p.rating.map(|r| r.to_string()).unwrap_or_default();
        for (field, was, now) in [
            ("name", a.name.clone(), b.name.clone()),
            ("rating", rating(a), rating(b)),
            ("title", a.title.clone(), b.title.clone()),
            ("federation", a.federation.clone(), b.federation.clone()),
            ("club", a.club.clone(), b.club.clone()),
            ("birth", a.birth.clone(), b.birth.clone()),
        ] {
            if was != now {
                found.push(Item::Player { number, name: a.name.clone(), field: field.into(), was, now });
            }
        }
    }
    if found.is_empty() {
        let settings = |t: &Tournament| (t.name.clone(), t.info.clone(), t.rounds_planned, t.tie_breaks.clone(), t.scoring);
        found.push(if settings(old) != settings(new) { Item::Settings } else { Item::Other });
    }
    found
}
