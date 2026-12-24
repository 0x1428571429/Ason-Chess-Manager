//! The public list: what the app searches. Only events the organizer made
//! public are given to it; one that is reached by its link is not.

use serde::Serialize;

use crate::event::{Event, Status};

pub const FORMAT: &str = "open-pairing.list";
pub const VERSION: u32 = 1;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct List {
    pub format: &'static str,
    pub version: u32,
    pub revision: u64,
    pub updated_at: String,
    pub events: Vec<Entry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub federation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_date: Option<String>,
    pub status: Status,
    /// Who plays, for those who follow a player. Hidden players have none.
    pub fide_ids: Vec<u64>,
}

impl Entry {
    /// None for an event that was taken down: it leaves the list.
    pub fn new(event: &Event) -> Option<Self> {
        let details = event.details.as_ref()?;
        Some(Entry {
            id: event.id.clone(),
            name: details.name.clone(),
            city: details.city.clone(),
            federation: details.federation.clone(),
            start_date: details.start_date.clone(),
            end_date: details.end_date.clone(),
            status: event.status,
            fide_ids: details.players.iter().filter_map(|p| p.fide_id).collect(),
        })
    }
}

impl List {
    pub fn new(revision: u64, updated_at: &str, events: Vec<Entry>) -> Self {
        List { format: FORMAT, version: VERSION, revision, updated_at: updated_at.to_owned(), events }
    }

    pub fn json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("only plain values")
    }
}
