//! S11: templates, copies, groups, merging and importing a file of players. One
//! command each way, so the apps stay the same.

mod columns;
pub mod copy;
pub mod import;
pub mod merge;
mod people;
mod sheet;
pub mod split;
mod xml;

pub use sheet::decode;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::ratings::Library;
use crate::{views, Error, Tournament};

#[derive(Debug, Deserialize)]
#[serde(tag = "call", rename_all = "camelCase")]
pub enum Call {
    // Reads.
    SplitPreview { index: usize, plan: split::SplitPlan },
    MergePreview { indexes: Vec<usize> },
    ImportPreview { index: usize, bytes: Vec<u8>, #[serde(default)] options: import::Options },
    Settings { index: usize, parts: copy::Parts },
    // Changes.
    Split { index: usize, plan: split::SplitPlan, names: Vec<String>, keep: bool },
    Copy { index: usize, name: String, players: bool, results: bool },
    Create { name: String, settings: Box<Tournament> },
    Merge { indexes: Vec<usize>, name: String, picks: Vec<Option<usize>> },
    Import { index: usize, bytes: Vec<u8>, #[serde(default)] options: import::Options },
}

impl Call {
    /// Whether it looks at the rating lists.
    pub fn wants_lists(&self) -> bool {
        matches!(self, Call::ImportPreview { .. } | Call::Import { .. })
    }
}

/// Answers a read, or makes a change and answers with every event.
pub fn run(all: &mut Vec<Tournament>, call: Call, library: Option<&Library>) -> Result<Value, Error> {
    let get = |all: &[Tournament], index: usize| all.get(index).cloned().ok_or(Error::NoSuchEntry);
    match call {
        Call::SplitPreview { index, plan } => return Ok(json!(split::preview(&get(all, index)?, &plan)?)),
        Call::MergePreview { indexes } => return Ok(json!(merge::preview(all, &indexes)?)),
        Call::ImportPreview { index, bytes, options } => return Ok(json!(import::preview(&get(all, index)?, &bytes, &options, library)?)),
        Call::Settings { index, parts } => return Ok(json!(copy::settings(&get(all, index)?, parts))),
        Call::Split { index, plan, names, keep } => split::split(all, index, &plan, &names, keep)?,
        Call::Copy { index, name, players, results } => copy::copy(all, index, &name, players, results)?,
        Call::Create { name, settings } => copy::create(all, &name, &settings)?,
        Call::Merge { indexes, name, picks } => merge::merge(all, &indexes, &name, &picks)?,
        Call::Import { index, bytes, options } => import::apply(all.get_mut(index).ok_or(Error::NoSuchEntry)?, &bytes, &options, library)?,
    }
    Ok(json!(views(all)))
}

/// Maps keyed by a number. The keys arrive from JSON as text, and serde does not
/// read those as numbers inside a tagged call.
pub(crate) fn numbered<'de, D: serde::Deserializer<'de>, V: Deserialize<'de>>(d: D) -> Result<std::collections::BTreeMap<u32, V>, D::Error> {
    let read = std::collections::BTreeMap::<String, V>::deserialize(d)?;
    read.into_iter().map(|(k, v)| k.parse().map(|k| (k, v)).map_err(serde::de::Error::custom)).collect()
}
