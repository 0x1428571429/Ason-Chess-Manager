//! The pairing checker and the random tournament generator (S19).

use op_core::generator::{self, Params};
use op_core::{checker, Error, View};
use serde_json::Value;
use tauri::State;

use crate::store::Store;

#[tauri::command(async)]
pub fn checker_read(store: State<Store>, call: checker::Call) -> Result<Value, String> {
    call.run(&store.events()?).map_err(Error::code)
}

#[tauri::command(async)]
pub fn generate_event(store: State<Store>, params: Params, name: String) -> Result<Vec<View>, String> {
    // Made outside the store's lock: a large one takes a while.
    let event = generator::generate(&params, &name).map_err(Error::code)?;
    store.change(|all| {
        all.push(event);
        Ok(())
    })
}
