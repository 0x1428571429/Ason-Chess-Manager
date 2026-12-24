//! The rating lists in a web page: held in memory, stored by the page.

use std::sync::{Mutex, MutexGuard};

use op_core::ratings::{Edit, Library, Manage, Meta, Query, Upload};
use op_core::{Error, Tournament};
use serde_json::{json, Value};

static LIBRARY: Mutex<Option<Library>> = Mutex::new(None);
/// The file the next import is of; bytes do not go through JSON.
static STAGED: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Takes over a buffer from `alloc` as the next file.
///
/// # Safety
/// `pointer` and `length` are those of one `alloc` call, not used again.
#[no_mangle]
pub unsafe extern "C" fn stage(pointer: *mut u8, length: usize) {
    let bytes = Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, length));
    if let Ok(mut staged) = STAGED.lock() {
        *staged = bytes.into_vec();
    }
}

fn library() -> Result<MutexGuard<'static, Option<Library>>, &'static str> {
    let mut held = LIBRARY.lock().map_err(|_| "engine")?;
    held.get_or_insert_with(Library::default);
    Ok(held)
}

/// The lists, for a command of another module.
pub fn lists() -> Result<std::sync::MutexGuard<'static, Option<Library>>, op_core::Error> {
    LIBRARY.lock().map_err(|_| op_core::Error::Engine)
}

pub fn query(event: Option<&Tournament>, query: Query) -> Result<Value, &'static str> {
    library()?.as_ref().ok_or("engine")?.query(event, query)
}

pub fn manage(change: Manage) -> Result<Value, &'static str> {
    library()?.as_mut().ok_or("engine")?.manage(change)?;
    Ok(Value::Null)
}

pub fn import(upload: Upload) -> Result<Value, &'static str> {
    let preview = matches!(upload, Upload::Preview);
    let mut staged = STAGED.lock().map_err(|_| "engine")?;
    // A preview leaves the file for the import that follows.
    let bytes = if preview { staged.clone() } else { std::mem::take(&mut *staged) };
    library()?.as_mut().ok_or("engine")?.upload(upload, bytes)
}

/// Everything, for the page to store.
pub fn save() -> Result<Value, &'static str> {
    let held = library()?;
    let library = held.as_ref().ok_or("engine")?;
    let texts: Vec<(u32, &str)> = library.meta.versions.iter().filter_map(|v| Some((v.id, library.text(v.id)?))).collect();
    Ok(json!({ "meta": library.meta, "texts": texts }))
}

pub fn load(meta: Meta, texts: Vec<(u32, String)>) -> Result<Value, &'static str> {
    *LIBRARY.lock().map_err(|_| "engine")? = Some(Library::restore(meta, texts));
    Ok(Value::Null)
}

pub fn edit(t: &mut Tournament, edit: Edit) -> Result<(), Error> {
    let held = library().map_err(|_| Error::Engine)?;
    held.as_ref().ok_or(Error::Engine)?.edit(t, edit)
}
