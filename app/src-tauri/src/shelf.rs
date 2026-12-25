//! The commands for history, snapshots, the archive and the bin (S14).

use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::store::{Status, Store};
use crate::{live, Reply};

/// Events that come or go move the others, so whatever points at one by its
/// place is closed, as on deletion.
pub(crate) fn close_pointers(app: &AppHandle) -> Result<(), String> {
    live::set_sharing(app.clone(), None, false, None)?;
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn shelf(app: AppHandle, store: State<Store>, call: Value) -> Result<Value, String> {
    let before = store.views()?.len();
    let answer = store.shelf(call)?;
    if store.views()?.len() != before {
        close_pointers(&app)?;
    }
    Ok(answer)
}

#[tauri::command(async)]
pub fn shelf_read(store: State<Store>, call: Value) -> Result<Value, String> {
    store.shelf(call)
}

#[tauri::command(async)]
pub fn save_status(store: State<Store>) -> Result<Status, String> {
    store.status()
}

#[tauri::command(async)]
pub fn recover(store: State<Store>) -> Reply {
    store.recover()
}

#[tauri::command(async)]
pub fn set_backup(store: State<Store>, folder: Option<String>) -> Result<(), String> {
    store.set_backup(folder)
}

#[tauri::command(async)]
pub fn focus_other(store: State<Store>) -> Result<(), String> {
    store.ask_for_focus()
}

/// Run twice a second: a failed write is tried again, and a second copy of the
/// program that asked for this window gets it.
pub fn tick(app: &AppHandle) {
    let store = app.state::<Store>();
    store.retry();
    if store.focus_asked() {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}
