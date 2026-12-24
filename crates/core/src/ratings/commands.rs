//! What the screens ask of the lists, the same for the desktop app and the web
//! builds: each passes these straight through.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{json, Value};

use super::library::Origin;
use super::{Candidate, Choice, Entry, Filter, Library, Mapping, RatingKind};
use crate::{Error, Tournament};

/// Shown in one go (S08 3.2).
const RESULTS: usize = 50;
/// Offered for ticking at once.
const FILTERED: usize = 500;

/// Reads nothing but the library and, when given one, the event.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Query {
    State { #[serde(default)] today: String },
    Server { #[serde(default)] etag: String, #[serde(default, rename = "lastModified")] last_modified: String },
    Search { query: String, #[serde(default)] rating: RatingKind },
    Filtered { filter: Filter, #[serde(default)] rating: RatingKind },
    ByIds { text: String },
    Refresh,
    /// Given `text`, the players of that pasted list are the candidates.
    Similar { #[serde(default)] candidates: Vec<Candidate>, #[serde(default)] text: String },
    /// The pasted list without the players at these places.
    Without { text: String, places: Vec<usize> },
}

/// Changes which lists are kept and which are used.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Manage {
    Use { id: u32 },
    Delete { id: u32 },
    Order { order: Vec<String> },
}

/// Column numbers arrive as JSON keys, which a tagged enum keeps as text.
fn columns<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Mapping, D::Error> {
    BTreeMap::<String, super::Field>::deserialize(source)?.into_iter()
        .map(|(column, field)| Ok((column.parse().map_err(serde::de::Error::custom)?, field)))
        .collect()
}

/// What to do with the bytes of a file.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Upload {
    Fide { origin: Origin },
    National { name: String, #[serde(deserialize_with = "columns")] mapping: Mapping, origin: Origin },
    Preview,
}

/// Changes an event from the lists; one step to undo.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Edit {
    Add { entry: Box<Entry> },
    AddMany { entries: Vec<Entry> },
    Refresh {
        #[serde(default)]
        choices: BTreeMap<String, Choice>,
        fields: Vec<String>,
        resort: bool,
        at: String,
    },
    Rating {
        rating: RatingKind,
        #[serde(rename = "standardFallback")]
        standard_fallback: bool,
    },
}

impl Library {
    pub fn query(&self, event: Option<&Tournament>, query: Query) -> Result<Value, &'static str> {
        let event = || event.ok_or("noSuchEntry");
        Ok(match query {
            Query::State { today } => json!({
                "meta": self.meta, "sources": self.sources(), "label": self.label(),
                "stale": self.stale(&today), "excess": self.excess(),
            }),
            Query::Server { etag, last_modified } => json!(self.server(&etag, &last_modified)),
            Query::Search { query, rating } => json!(self.search(&query, rating, RESULTS)),
            Query::Filtered { filter, rating } => {
                let (found, total) = self.filtered(&filter, rating, FILTERED);
                json!({ "found": found, "total": total })
            }
            Query::ByIds { text } => {
                let (found, unknown) = self.by_fide_ids(&text);
                json!({ "found": found, "unknown": unknown })
            }
            Query::Refresh => json!(event()?.preview_refresh(self)),
            Query::Similar { mut candidates, text } => {
                candidates.extend(crate::exchange::parse_players(&text).into_iter().map(|p| Candidate { name: p.name, birth: p.birth }));
                json!(event()?.similar(&candidates))
            }
            Query::Without { text, places } => json!(crate::exchange::without_players(&text, &places)),
        })
    }

    pub fn manage(&mut self, change: Manage) -> Result<(), &'static str> {
        match change {
            Manage::Use { id } => self.set_current(id),
            Manage::Delete { id } => self.delete(id),
            Manage::Order { order } => {
                self.meta.order = order;
                Ok(())
            }
        }
    }

    pub fn upload(&mut self, what: Upload, bytes: Vec<u8>) -> Result<Value, &'static str> {
        Ok(match what {
            Upload::Fide { origin } => json!(self.add_fide(bytes, origin)?),
            Upload::National { name, mapping, origin } => json!(self.add_national(&name, &bytes, mapping, origin)?),
            Upload::Preview => json!(super::preview(&bytes, &self.meta.mappings)?),
        })
    }

    pub fn edit(&self, t: &mut Tournament, edit: Edit) -> Result<(), Error> {
        match edit {
            Edit::Add { entry } => t.add_rated(&entry, &self.label_of(&entry.source)),
            Edit::AddMany { entries } => {
                let version = entries.first().map_or(String::new(), |e| self.label_of(&e.source));
                t.add_many_rated(&entries, &version)
            }
            Edit::Refresh { choices, fields, resort, at } => {
                let choices = choices.into_iter().filter_map(|(n, c)| Some((n.parse().ok()?, c))).collect();
                t.refresh(self, &choices, &fields, resort, &at)
            }
            Edit::Rating { rating, standard_fallback } => {
                t.set_rating(rating, standard_fallback);
                Ok(())
            }
        }
    }
}
