//! The commands that make files: lists, templates and cards, saved into the
//! Downloads folder.

use std::{fs, path::Path};

use op_core::reports::{Format, Output, Request};
use op_core::{file_name, Error};
use tauri::{Manager, State};

use crate::Store;

/// A list as pages, text, CSV or a spreadsheet.
#[tauri::command(async)]
pub fn report(store: State<Store>, index: usize, request: Request, format: Format) -> Result<Output, String> {
    store.read(index, |t| t.report(&request, format))
}

/// A list or a print template saved as a file.
#[tauri::command(async)]
pub fn save_file(app: tauri::AppHandle, name: String, extension: String, bytes: Vec<u8>) -> Result<String, String> {
    let extension = match extension.as_str() {
        "html" | "txt" | "csv" | "xlsx" | "osm" | "xml" | "event.json" => extension,
        _ => "print.json".to_owned(),
    };
    download(&app, &name, &extension, &bytes)
}

/// Writes into the Downloads folder without replacing anything, and says where.
#[tauri::command(async)]
pub fn export(app: tauri::AppHandle, store: State<Store>, index: usize, kind: String) -> Result<String, String> {
    let (name, made) = store.read(index, |t| (t.name.clone(), t.export(&kind)))?;
    let (text, extension) = made.map_err(Error::code)?;
    download(&app, &name, extension, text.as_bytes())
}

/// An invitation card as a picture, a card template to work on, or a
/// tournament template to pass on.
#[tauri::command(async)]
pub fn save_card(app: tauri::AppHandle, name: String, extension: String, bytes: Vec<u8>) -> Result<String, String> {
    let extension = match extension.as_str() {
        "png" => "card.png",
        "svg" => "card.svg",
        "osmtpl" => "osmtpl",
        _ => "template.json",
    };
    download(&app, &name, extension, &bytes)
}

/// Shows a file just made in the system's file manager. Only what was written
/// into the Downloads folder.
#[tauri::command(async)]
pub fn reveal_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
    let file = Path::new(&path).canonicalize().map_err(|e| e.to_string())?;
    if file.parent() != Some(dir.as_path()) {
        return Err("file".to_owned());
    }
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(&file);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        // Explorer does not take the long form `canonicalize` gives.
        c.arg("/select,").arg(&path);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&dir);
        c
    };
    command.spawn().map(drop).map_err(|e| e.to_string())
}

fn download(app: &tauri::AppHandle, name: &str, extension: &str, bytes: &[u8]) -> Result<String, String> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    // Endings such as "_TRF16.txt" follow the name without a dot.
    let path = (1..1000)
        .map(|n| dir.join(file_name(&if n == 1 { safe.clone() } else { format!("{safe} {n}") }, extension)))
        .find(|p| !Path::exists(p))
        .ok_or_else(|| "file".to_owned())?;
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}
