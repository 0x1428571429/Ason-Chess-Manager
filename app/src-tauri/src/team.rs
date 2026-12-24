//! The commands of team events (S15).

use op_core::team::{TeamChange, TeamView};
use tauri::State;

use crate::store::Store;

#[tauri::command(async)]
pub fn team_change(store: State<Store>, index: usize, change: TeamChange) -> Result<serde_json::Value, String> {
    let views = store.change(|all| all.get_mut(index).ok_or(op_core::Error::NoSuchEntry)?.change_teams(change))?;
    serde_json::to_value(views).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn team_view(store: State<Store>, index: usize) -> Result<TeamView, String> {
    let all = store.events()?;
    all.get(index).ok_or_else(|| op_core::Error::NoSuchEntry.code())?.team_view().map_err(|e| e.code())
}
