//! The commands for templates, copies, groups, merging and imports (S11).

use op_core::organize::{run, Call};
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::ratings::Lists;
use crate::shelf::close_pointers;
use crate::store::Store;

#[tauri::command(async)]
pub fn organize(app: AppHandle, lists: State<Lists>, store: State<Store>, call: Value) -> Result<Value, String> {
    let call: Call = serde_json::from_value(call).map_err(|_| "badFile")?;
    let before = store.views()?.len();
    let views = if call.wants_lists() {
        lists.with(&app, |library| store.change(|all| run(all, call, Some(library)).map(drop)))??
    } else {
        store.change(|all| run(all, call, None).map(drop))?
    };
    // Events that come or go move the others.
    if views.len() != before {
        close_pointers(&app)?;
    }
    serde_json::to_value(views).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn organize_read(app: AppHandle, lists: State<Lists>, store: State<Store>, call: Value) -> Result<Value, String> {
    let call: Call = serde_json::from_value(call).map_err(|_| "badFile")?;
    let mut all = store.events()?;
    let answer = if call.wants_lists() {
        lists.with(&app, |library| run(&mut all, call, Some(library)))?
    } else {
        run(&mut all, call, None)
    };
    answer.map_err(|e| e.code())
}
