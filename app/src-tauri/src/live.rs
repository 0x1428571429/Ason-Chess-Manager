//! The commands that show a tournament to others: sharing on the local network,
//! the registrations it takes in, and the big screen.

use std::{
    hash::{BuildHasher, RandomState},
    time::{SystemTime, UNIX_EPOCH},
};

use op_core::signup::{lookup, stamp, Action};
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::{qr, share, Reply, Store};

/// Switches sharing on the local network on for one tournament, or off.
/// Returns the address while it is on.
#[tauri::command(async)]
pub fn set_sharing(app: tauri::AppHandle, index: Option<usize>, registration: bool, utc_offset: Option<i64>) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let mut server = sharing.0.lock().map_err(|e| e.to_string())?;
    *server = None;
    if let Some(index) = index {
        let handle = app.clone();
        let source = move || handle.state::<Store>().read(index, |t| t.published().to_string()).ok();
        let registration = registration.then(|| {
            // The window knows the time zone; the core takes the local time as text.
            let offset = utc_offset.unwrap_or(0) * 60;
            let handle = app.clone();
            let answer = move |request: op_core::signup::Request| {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                let random = RandomState::new();
                let seed = format!("{:016x}{:016x}", random.hash_one(now), RandomState::new().hash_one(1));
                let mut answer = handle.state::<Store>().public(index, request, &stamp(now + offset), &seed)?;
                // The check-in code as a picture for the player's own phone.
                if let Some(code) = answer.get("code").and_then(|c| c.as_str()) {
                    answer["qr"] = qr::svg(code)?.into();
                }
                Ok(answer)
            };
            let handle = app.clone();
            let find = move |id| {
                let kind = handle.state::<Store>().read(index, |t| t.rating_rules.kind).ok()?;
                handle.state::<crate::ratings::Lists>().with(&handle, |library| lookup(library, id, kind)).ok()?
            };
            share::Registration { answer: Box::new(answer), lookup: Box::new(find), writes: Default::default() }
        });
        let started = share::Server::start(std::sync::Arc::new(source), registration.map(std::sync::Arc::new)).map_err(|e| e.to_string())?;
        *server = Some((index, started));
    }
    Ok(server.as_ref().map(|(_, s)| s.url.clone()))
}

#[tauri::command(async)]
pub fn decide_registration(store: State<Store>, index: usize, place: usize, accept: bool) -> Reply {
    store.edit(index, |t| t.decide_registration(place, accept))
}

/// What the organizer does with registrations and check-in (S21).
#[tauri::command(async)]
pub fn signup(store: State<Store>, index: usize, action: Action) -> Reply {
    store.edit(index, |t| t.signup(action))
}

/// The address a tournament is shared at, if it is.
#[tauri::command(async)]
pub fn sharing(app: tauri::AppHandle, index: usize) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let server = sharing.0.lock().map_err(|e| e.to_string())?;
    Ok(server.as_ref().filter(|(shared, _)| *shared == index).map(|(_, s)| s.url.clone()))
}

#[tauri::command(async)]
pub fn qr_code(text: String) -> Result<String, String> {
    qr::svg(&text)
}

/// The big screen is its own window, to be dragged onto a projector while the
/// arbiter keeps working in the main one.
#[tauri::command(async)]
pub fn open_screen(app: tauri::AppHandle, index: usize) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    WebviewWindowBuilder::new(&app, "screen", WebviewUrl::App("index.html".into()))
        .title("Ason Chess Manager")
        .inner_size(1280.0, 720.0)
        .initialization_script(format!("window.__SCREEN__ = {index};"))
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
