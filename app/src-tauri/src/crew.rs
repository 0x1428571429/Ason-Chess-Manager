//! The collaboration panel's commands (S31) and the record of hand-made
//! pairings.

use op_core::adjust::Deviation;
use op_core::phone::crew::{Crew, Manage};
use op_core::Tournament;
use tauri::State;

use crate::Store;

#[tauri::command(async)]
pub fn crew_state(store: State<Store>, index: usize) -> Result<Crew, String> {
    store.read(index, |t| t.phone.crew.clone())
}

#[tauri::command(async)]
pub fn crew_manage(store: State<Store>, index: usize, change: Manage) -> Result<Crew, String> {
    let mut done = Ok(());
    store.mark(index, |t| {
        done = t.crew_manage(change.clone());
        Ok(())
    })?;
    done.map_err(str::to_owned)?;
    crew_state(store, index)
}

#[tauri::command(async)]
pub fn deviations(store: State<Store>, index: usize) -> Result<(Vec<Deviation>, String), String> {
    store.read(index, |t: &Tournament| (t.deviations(), t.deviations_text()))
}
