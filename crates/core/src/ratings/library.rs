//! The lists kept on this computer: every import or download is a version that
//! is never changed (S08 R77).

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufReader, Cursor, Read};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::national::{self, Mapping};
use super::{fide, Entry, Table};

/// The name of FIDE's own list.
pub const FIDE: &str = "FIDE";
/// How many versions of one list are kept before the arbiter is told.
pub const KEPT: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Version {
    pub id: u32,
    pub source: String,
    /// Where it was downloaded from; empty for a file that was chosen.
    pub url: String,
    /// The day it was installed, "2026-12-01".
    pub date: String,
    /// The month of the list, "2026-12".
    pub month: String,
    pub sha256: String,
    pub count: usize,
    pub skipped: usize,
    pub etag: String,
    pub last_modified: String,
}

/// Everything about the library but the lists themselves.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    /// Oldest first.
    pub versions: Vec<Version>,
    /// The version of each source that is searched.
    pub current: BTreeMap<String, u32>,
    /// Which list comes first when someone is on two.
    pub order: Vec<String>,
    /// Column templates of national files, by their headings.
    pub mappings: BTreeMap<String, Mapping>,
    pub next: u32,
}

#[derive(Debug, Default)]
pub struct Library {
    pub meta: Meta,
    tables: HashMap<u32, Table>,
}

/// The text inside a zip, or the bytes as they are.
fn unpack(bytes: Vec<u8>) -> Result<Vec<u8>, &'static str> {
    if !bytes.starts_with(b"PK") {
        return Ok(bytes);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "badFile")?;
    let name = zip.file_names().filter_map(Result::ok).find(|n| n.to_lowercase().ends_with(".txt")).map(|n| n.into_owned()).ok_or("badFile")?;
    let mut out = Vec::new();
    zip.by_name(&name).map_err(|_| "badFile")?.read_to_end(&mut out).map_err(|_| "badFile")?;
    Ok(out)
}

/// What is known about a file besides its bytes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Origin {
    pub date: String,
    pub month: String,
    pub url: String,
    pub etag: String,
    pub last_modified: String,
}

impl Library {
    /// A library as it was stored: its description and the text of each version.
    pub fn restore(meta: Meta, texts: impl IntoIterator<Item = (u32, String)>) -> Library {
        let tables = texts.into_iter().map(|(id, text)| (id, Table::from_text(text))).collect();
        let mut library = Library { meta, tables };
        // A version whose text is gone is not offered.
        library.meta.versions.retain(|v| library.tables.contains_key(&v.id));
        library.meta.current.retain(|_, id| library.tables.contains_key(id));
        library
    }

    pub fn text(&self, id: u32) -> Option<&str> {
        self.tables.get(&id).map(Table::text)
    }

    /// The lists in the order of priority.
    pub fn sources(&self) -> Vec<String> {
        let mut sources: Vec<String> = self.meta.current.keys().cloned().collect();
        sources.sort_by_key(|s| (self.meta.order.iter().position(|o| o == s).unwrap_or(usize::MAX), s != FIDE, s.clone()));
        sources
    }

    pub(super) fn current_tables(&self) -> impl Iterator<Item = (String, &Table)> {
        self.sources().into_iter().filter_map(|s| {
            let table = self.tables.get(self.meta.current.get(&s)?)?;
            Some((s, table))
        })
    }

    pub fn current(&self, source: &str) -> Option<&Version> {
        let id = *self.meta.current.get(source)?;
        self.meta.versions.iter().find(|v| v.id == id)
    }

    /// "FIDE 2026-12": the version of the first list, as a report names it.
    pub fn label(&self) -> String {
        self.sources().first().and_then(|s| self.current(s)).map_or(String::new(), |v| format!("{} {}", v.source, v.month))
    }

    pub fn label_of(&self, source: &str) -> String {
        self.current(source).map_or(String::new(), |v| format!("{} {}", v.source, v.month))
    }

    /// Nothing changes unless the whole file reads.
    fn install(&mut self, source: &str, origin: Origin, hash: String, table: Table, skipped: usize) -> Result<Version, &'static str> {
        if table.is_empty() {
            return Err("badFile");
        }
        if self.meta.versions.iter().any(|v| v.source == source && v.sha256 == hash) {
            return Err("sameList");
        }
        self.meta.next += 1;
        let version = Version {
            id: self.meta.next,
            source: source.to_owned(),
            url: origin.url,
            month: if origin.month.is_empty() { origin.date.chars().take(7).collect() } else { origin.month },
            date: origin.date,
            sha256: hash,
            count: table.len(),
            skipped,
            etag: origin.etag,
            last_modified: origin.last_modified,
        };
        self.tables.insert(version.id, table);
        self.meta.versions.push(version.clone());
        self.meta.current.insert(source.to_owned(), version.id);
        Ok(version)
    }

    /// The FIDE combined list, as text or as the zip it comes in.
    pub fn add_fide(&mut self, bytes: Vec<u8>, origin: Origin) -> Result<Version, &'static str> {
        let hash = hex(&bytes);
        let text = unpack(bytes)?;
        let mut entries: Vec<Entry> = Vec::new();
        let skipped = fide::read(BufReader::new(text.as_slice()), |e| entries.push(e)).map_err(|_: io::Error| "badFile")?;
        // Far fewer people than the list in use: the file was cut short.
        if !origin.url.is_empty() && self.current(FIDE).is_some_and(|v| entries.len() < v.count / 2) {
            return Err("badFile");
        }
        drop(text);
        self.install(FIDE, origin, hash, Table::from_entries(entries), skipped)
    }

    /// A national list, its columns as mapped; the mapping is kept for files
    /// with the same headings.
    pub fn add_national(&mut self, name: &str, bytes: &[u8], mapping: Mapping, origin: Origin) -> Result<Version, &'static str> {
        let name = name.trim();
        if name.is_empty() || name.eq_ignore_ascii_case(FIDE) {
            return Err("badListName");
        }
        let (headings, entries, skipped) = national::read(bytes, &mapping)?;
        let version = self.install(name, origin, hex(bytes), Table::from_entries(entries), skipped)?;
        self.meta.mappings.insert(national::signature(&headings), mapping);
        Ok(version)
    }

    /// Changes only what is looked up from now on.
    pub fn set_current(&mut self, id: u32) -> Result<(), &'static str> {
        let version = self.meta.versions.iter().find(|v| v.id == id).ok_or("noList")?;
        self.meta.current.insert(version.source.clone(), id);
        Ok(())
    }

    pub fn delete(&mut self, id: u32) -> Result<(), &'static str> {
        if self.meta.current.values().any(|c| *c == id) {
            return Err("versionInUse");
        }
        self.meta.versions.retain(|v| v.id != id);
        self.tables.remove(&id);
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
