//! Fetches a rating list for the desktop app. A page could not: the sites
//! that publish them do not allow it.

use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use op_core::ratings::{Origin, Upload};
use serde_json::{json, Value};
use tauri::{AppHandle, State};

use crate::ratings::Lists;

const AGENT: &str = concat!("AsonChessManager/", env!("CARGO_PKG_VERSION"));

static RECEIVED: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

fn header<B>(response: &ureq::http::Response<B>, name: &str) -> String {
    response.headers().get(name).and_then(|h| h.to_str().ok()).unwrap_or_default().to_owned()
}

/// The reason in words the page knows: the status, or no network at all.
fn reason(error: ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(status) => format!("http{status}"),
        _ => "offline".to_owned(),
    }
}

/// Asks what the server holds, without fetching it.
#[tauri::command(async)]
pub fn rating_check(url: String) -> Result<Value, String> {
    let response = ureq::head(&url).header("User-Agent", AGENT).call().map_err(reason)?;
    Ok(json!({ "etag": header(&response, "etag"), "lastModified": header(&response, "last-modified") }))
}

#[tauri::command]
pub fn rating_progress() -> Option<Value> {
    RUNNING.load(Ordering::SeqCst)
        .then(|| json!({ "received": RECEIVED.load(Ordering::SeqCst), "total": TOTAL.load(Ordering::SeqCst) }))
}

#[tauri::command]
pub fn rating_cancel() {
    CANCELLED.store(true, Ordering::SeqCst);
}

fn fetch(url: &str, date: String) -> Result<(Vec<u8>, Origin), String> {
    let mut response = ureq::get(url).header("User-Agent", AGENT).call().map_err(reason)?;
    TOTAL.store(response.body().content_length().unwrap_or(0), Ordering::SeqCst);
    let (etag, last_modified) = (header(&response, "etag"), header(&response, "last-modified"));
    let mut body = response.body_mut().as_reader();
    let (mut bytes, mut part) = (Vec::new(), [0; 64 * 1024]);
    loop {
        if CANCELLED.load(Ordering::SeqCst) {
            return Err("cancelled".to_owned());
        }
        let read = body.read(&mut part).map_err(|_| "offline".to_owned())?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&part[..read]);
        RECEIVED.store(bytes.len() as u64, Ordering::SeqCst);
    }
    let origin = Origin { date, url: url.to_owned(), etag, last_modified, ..Origin::default() };
    Ok((bytes, origin))
}

/// Downloads and installs; the list in use stays until the new one is whole.
#[tauri::command(async)]
pub fn rating_download(app: AppHandle, lists: State<Lists>, url: String, today: String) -> Result<Value, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("downloading".to_owned());
    }
    CANCELLED.store(false, Ordering::SeqCst);
    RECEIVED.store(0, Ordering::SeqCst);
    TOTAL.store(0, Ordering::SeqCst);
    let done = fetch(&url, today).and_then(|(bytes, origin)| {
        lists.change(&app, |library| library.upload(Upload::Fide { origin }, bytes))
    });
    RUNNING.store(false, Ordering::SeqCst);
    done
}
