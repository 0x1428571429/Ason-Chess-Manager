//! The data checks of S34, as commands.

use op_core::office::quality::{self, Act, Finding};
use op_core::{Player, View};
use tauri::{AppHandle, State};

use crate::ratings::Lists;
use crate::store::Store;

#[tauri::command(async)]
pub fn quality(app: AppHandle, lists: State<Lists>, store: State<Store>, index: usize, today: String, account: String) -> Result<Vec<Finding>, String> {
    let all = store.all()?;
    // Lists that cannot be read leave their three prompts out, not the rest.
    lists.with(&app, |library| quality::findings(&all, index, &today, &account, Some(library))).or_else(|_| Ok(quality::findings(&all, index, &today, &account, None)))
}

#[tauri::command(async)]
pub fn quality_hub(app: AppHandle, lists: State<Lists>, store: State<Store>, index: usize, today: String, account: String) -> Result<quality::Hub, String> {
    let all = store.all()?;
    lists.with(&app, |library| quality::hub(&all, index, &today, &account, Some(library))).or_else(|_| Ok(quality::hub(&all, index, &today, &account, None)))
}

#[tauri::command(async)]
pub fn quality_draft(players: Vec<Player>, text: String) -> Vec<Finding> {
    quality::draft(players, &text)
}

#[tauri::command(async)]
pub fn quality_act(store: State<Store>, index: usize, act: Act) -> Result<Vec<View>, String> {
    store.edit(index, |t| t.quality_act(&act))
}

#[tauri::command(async)]
pub fn quality_sections(store: State<Store>, index: usize, names: Vec<String>) -> Result<Vec<View>, String> {
    store.change(|all| {
        quality::fill_sections(all, index, &names);
        Ok(())
    })
}
