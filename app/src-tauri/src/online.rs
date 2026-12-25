//! Publication and the post-event figures (S17, S18).

use op_core::fide::PostReport;
use op_core::online::{self, Call};
use op_core::View;
use serde_json::Value;
use tauri::State;

use crate::store::Store;

#[derive(serde::Serialize)]
pub struct Answered {
    answer: Value,
    all: Vec<View>,
}

#[tauri::command(async)]
pub fn online(store: State<Store>, index: usize, call: Call) -> Result<Answered, String> {
    let mut answer = Value::Null;
    let all = store.edit(index, |t| {
        answer = online::call(t, call);
        Ok(())
    })?;
    Ok(Answered { answer, all })
}

#[tauri::command(async)]
pub fn online_read(store: State<Store>, index: usize, call: Call) -> Result<Value, String> {
    store.read(index, |t| online::call(&mut t.clone(), call))
}

#[tauri::command(async)]
pub fn post_report(store: State<Store>, index: usize) -> Result<PostReport, String> {
    store.read(index, |t| t.post_report())
}
