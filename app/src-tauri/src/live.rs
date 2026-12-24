//! The commands that show a tournament to others: sharing on the local network,
//! the registrations it takes in, and the big screen.

use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::{events, qr, share, Reply, Store};

/// Switches sharing on the local network on for one tournament, or off.
/// Returns the address while it is on.
#[tauri::command(async)]
pub fn set_sharing(app: tauri::AppHandle, index: Option<usize>, registration: bool) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let mut server = sharing.0.lock().map_err(|e| e.to_string())?;
    *server = None;
    if let Some(index) = index {
        let handle = app.clone();
        let source = move || handle.state::<Store>().read(index, |t| op_publish::record::shared(t).to_string()).ok();
        let registration = registration.then(|| {
            let handle = app.clone();
            let take = move |player| handle.state::<Store>().register(index, player);
            let handle = app.clone();
            let form = move || handle.state::<Store>().read(index, |t| share::form(t).to_string()).ok();
            share::Registration { take: Box::new(take), form: Box::new(form) }
        });
        let started = share::Server::start(std::sync::Arc::new(source), registration.map(std::sync::Arc::new), events::node(&app, index)).map_err(|e| e.to_string())?;
        *server = Some((index, started));
    }
    Ok(server.as_ref().map(|(_, s)| s.url.clone()))
}

#[tauri::command(async)]
pub fn decide_registration(store: State<Store>, index: usize, place: usize, accept: bool) -> Reply {
    store.edit(index, |t| t.decide_registration(place, accept))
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
