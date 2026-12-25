//! Reporting to a federation (S22): the event's side and the association's.

use op_core::federation::{Book, Request};
use op_core::filing::{Ask, Change};
use op_core::Tournament;
use serde_json::{json, Value};
use tauri::State;

use crate::{Reply, Store};

#[tauri::command(async)]
pub fn federation(state: Option<Book>, request: Request) -> Value {
    op_core::federation::call(state, request)
}

#[tauri::command(async)]
pub fn filing(store: State<Store>, index: usize, change: Change) -> Reply {
    store.edit(index, |t| t.filing_change(change))
}

#[tauri::command(async)]
pub fn filing_view(store: State<Store>, index: usize, today: String, config: String) -> Result<Value, String> {
    store.read(index, |t| t.filing_view(&today, &config))
}

#[tauri::command(async)]
pub fn filing_pack(store: State<Store>, index: usize, sections: Vec<usize>, ask: Ask) -> Result<Value, String> {
    let others: Vec<Tournament> = sections.iter().filter(|&&i| i != index).filter_map(|&i| store.read(i, Tournament::clone).ok()).collect();
    store.read(index, |t| match t.filing_pack(&others, &ask) {
        Ok(pack) => json!({ "pack": pack }),
        Err(refused) => json!({ "refused": refused }),
    })
}

/// The newest federations file from its address; the page may not ask itself.
#[tauri::command(async)]
pub fn filing_config(url: String) -> Result<String, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("badFile".into());
    }
    ureq::get(&url).call().map_err(|_| "offline".to_owned())?.body_mut().read_to_string().map_err(|_| "offline".to_owned())
}
