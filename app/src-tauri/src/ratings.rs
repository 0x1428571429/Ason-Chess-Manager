//! The imported FIDE list is kept beside the tournaments, not inside them.

use std::{fs, fs::File, io, io::BufReader, path::Path, path::PathBuf};

use op_core::ratings::{by_ids, check, search, Change, Entry, RatingKind};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::store::Store;
use op_core::View;

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("players.txt"))
}

fn open(app: &AppHandle) -> Result<BufReader<File>, String> {
    File::open(path(app)?).map(BufReader::new).map_err(|_| "noList".to_owned())
}

/// Takes the downloaded zip as it is, or the text file inside it.
fn unpack(from: &Path, to: &Path) -> io::Result<()> {
    let mut out = File::create(to)?;
    if from.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let mut zip = zip::ZipArchive::new(File::open(from)?)?;
        let name = zip.file_names().filter_map(Result::ok).find(|n| n.ends_with(".txt")).map(|n| n.into_owned());
        let mut entry = zip.by_name(&name.ok_or_else(|| io::Error::other("no list inside"))?)?;
        io::copy(&mut entry, &mut out)?;
    } else {
        io::copy(&mut File::open(from)?, &mut out)?;
    }
    Ok(())
}

/// Asks for the file; false when the arbiter cancels. The old list stays until
/// the new one has proved readable.
#[tauri::command(async)]
pub fn import_rating_list(app: AppHandle) -> Result<bool, String> {
    let Some(chosen) = app.dialog().file().add_filter("FIDE", &["zip", "txt"]).blocking_pick_file() else {
        return Ok(false);
    };
    let from = chosen.into_path().map_err(|e| e.to_string())?;
    let target = path(&app)?;
    let temporary = target.with_extension("part");
    let read = fs::create_dir_all(target.parent().unwrap_or(Path::new(".")))
        .and_then(|()| unpack(&from, &temporary))
        .and_then(|()| check(BufReader::new(File::open(&temporary)?)));
    if !matches!(read, Ok(true)) {
        let _ = fs::remove_file(&temporary);
        return Err("badFile".to_owned());
    }
    fs::rename(temporary, target).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command(async)]
pub fn search_ratings(app: AppHandle, query: String) -> Result<Vec<Entry>, String> {
    search(open(&app)?, &query, 30).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn add_rated(store: State<Store>, index: usize, entry: Entry, kind: RatingKind) -> Result<Vec<View>, String> {
    store.edit(index, |t| t.add_rated(&entry, kind))
}

/// What updating from the list would change, without changing anything.
#[tauri::command(async)]
pub fn preview_ratings(app: AppHandle, store: State<Store>, index: usize, kind: RatingKind) -> Result<Vec<Change>, String> {
    let mut copy = store.read(index, Clone::clone)?;
    let found = by_ids(open(&app)?, &copy.fide_ids()).map_err(|e| e.to_string())?;
    copy.apply_ratings(&found, kind).map_err(|_| "badFile".to_owned())
}

#[tauri::command(async)]
pub fn apply_ratings(app: AppHandle, store: State<Store>, index: usize, kind: RatingKind) -> Result<Vec<View>, String> {
    let ids = store.read(index, |t| t.fide_ids())?;
    let found = by_ids(open(&app)?, &ids).map_err(|e| e.to_string())?;
    store.edit(index, |t| t.apply_ratings(&found, kind).map(drop))
}
