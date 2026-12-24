//! The rating lists are kept beside the tournaments, not inside them: a
//! `ratings` folder with what is known of them and one text per version.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::UNIX_EPOCH;

use op_core::ratings::{Edit, Library, Manage, Meta, Origin, Query, Upload};
use op_core::View;
use serde_json::Value;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};

use crate::store::Store;

/// Read from disk the first time it is asked for, so starting stays quick.
#[derive(Default)]
pub struct Lists(Mutex<Option<Library>>);

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("ratings"))
}

fn text_path(folder: &Path, id: u32) -> PathBuf {
    folder.join(format!("{id}.txt"))
}

/// Written whole or not at all.
fn replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temporary = path.with_extension("part");
    fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, path)).map_err(|_| "notStored".to_owned())
}

fn save(folder: &Path, library: &Library) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|_| "notStored".to_owned())?;
    for version in &library.meta.versions {
        let path = text_path(folder, version.id);
        if let Some(text) = library.text(version.id).filter(|_| !path.exists()) {
            replace(&path, text.as_bytes())?;
        }
    }
    replace(&folder.join("meta.json"), &serde_json::to_vec(&library.meta).map_err(|e| e.to_string())?)?;
    // What is no longer named goes only after the new record is in place.
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let id = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u32>().ok());
        if id.is_some_and(|id| !library.meta.versions.iter().any(|v| v.id == id)) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

/// The day of a time, "2026-12-01".
fn day(seconds: u64) -> String {
    // Days since 1970 to a calendar date, counting years from 1 March.
    let z = seconds / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + u64::from(m <= 2))
}

/// The one list an earlier release kept.
fn migrate(folder: &Path) -> Option<Library> {
    let old = folder.parent()?.join("players.txt");
    let modified = fs::metadata(&old).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let mut library = Library::default();
    let origin = Origin { date: day(modified.as_secs()), ..Origin::default() };
    library.add_fide(fs::read(&old).ok()?, origin).ok()?;
    save(folder, &library).ok()?;
    let _ = fs::remove_file(old);
    Some(library)
}

fn read(folder: &Path) -> Result<Library, String> {
    let Ok(meta) = fs::read(folder.join("meta.json")) else {
        return Ok(migrate(folder).unwrap_or_default());
    };
    let meta: Meta = serde_json::from_slice(&meta).map_err(|_| "badFile".to_owned())?;
    let texts: Vec<(u32, String)> = meta.versions.iter().filter_map(|v| Some((v.id, fs::read_to_string(text_path(folder, v.id)).ok()?))).collect();
    Ok(Library::restore(meta, texts))
}

impl Lists {
    fn open(&self, app: &AppHandle) -> Result<MutexGuard<'_, Option<Library>>, String> {
        let mut held = self.0.lock().map_err(|e| e.to_string())?;
        if held.is_none() {
            *held = Some(read(&folder(app)?)?);
        }
        Ok(held)
    }

    /// The lists as they are, for a look.
    pub fn with<T>(&self, app: &AppHandle, f: impl FnOnce(&Library) -> T) -> Result<T, String> {
        Ok(f(self.open(app)?.as_ref().ok_or("engine")?))
    }

    /// Makes a change and keeps it only once it is on disk.
    pub fn change<T>(&self, app: &AppHandle, f: impl FnOnce(&mut Library) -> Result<T, &'static str>) -> Result<T, String> {
        let mut held = self.open(app)?;
        let library = held.as_mut().ok_or("engine")?;
        let value = f(library)?;
        if let Err(error) = save(&folder(app)?, library) {
            // Read what the disk still holds next time.
            *held = None;
            return Err(error);
        }
        Ok(value)
    }
}

#[tauri::command(async)]
pub fn rating_query(app: AppHandle, lists: State<Lists>, store: State<Store>, index: Option<usize>, query: Query) -> Result<Value, String> {
    let event = index.map(|i| store.read(i, Clone::clone)).transpose()?;
    let held = lists.open(&app)?;
    Ok(held.as_ref().ok_or("engine")?.query(event.as_ref(), query)?)
}

#[tauri::command(async)]
pub fn rating_manage(app: AppHandle, lists: State<Lists>, change: Manage) -> Result<(), String> {
    lists.change(&app, |library| library.manage(change))
}

/// Text sent in a header comes percent-encoded.
fn decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

/// A file the page read: its bytes are the body, what to do with them a header.
#[tauri::command(async)]
pub fn rating_import(app: AppHandle, lists: State<Lists>, request: Request) -> Result<Value, String> {
    let header = request.headers().get("upload").and_then(|h| h.to_str().ok()).and_then(decode);
    let upload: Upload = header.and_then(|h| serde_json::from_str(&h).ok()).ok_or("badFile")?;
    let InvokeBody::Raw(bytes) = request.body() else { return Err("badFile".to_owned()) };
    let bytes = bytes.clone();
    if matches!(upload, Upload::Preview) {
        let mut held = lists.open(&app)?;
        return Ok(held.as_mut().ok_or("engine")?.upload(upload, bytes)?);
    }
    lists.change(&app, |library| library.upload(upload, bytes))
}

#[tauri::command(async)]
pub fn rating_edit(app: AppHandle, lists: State<Lists>, store: State<Store>, index: usize, edit: Edit) -> Result<Vec<View>, String> {
    let held = lists.open(&app)?;
    let library = held.as_ref().ok_or("engine")?;
    store.edit(index, |t| library.edit(t, edit))
}
