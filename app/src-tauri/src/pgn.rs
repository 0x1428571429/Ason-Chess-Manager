//! The desktop commands for game scores.

use op_core::pgn::{Options, Replay, Row};
use tauri::State;

use crate::{store::Store, Reply};

#[tauri::command(async)]
pub fn pgn_preview(store: State<Store>, index: usize, text: String, options: Options) -> Result<Vec<Row>, String> {
    store.read(index, |t| t.pgn_preview(&text, &options))?.map_err(op_core::Error::code)
}

#[tauri::command(async)]
pub fn pgn_import(store: State<Store>, index: usize, text: String, options: Options) -> Reply {
    store.edit(index, |t| t.pgn_import(&text, &options))
}

#[tauri::command(async)]
pub fn pgn_view(store: State<Store>, index: usize, round: usize, board: usize) -> Result<Option<Replay>, String> {
    store.read(index, |t| t.pgn_replay(round, board))
}
