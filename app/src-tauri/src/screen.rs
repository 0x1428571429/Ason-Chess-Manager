//! The hall's screen (S29): its window, the electronic boards' file, and the
//! read-only page on the local network.

use std::{
    io::Read,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use op_core::screen::{
    live::{LiveBoard, LARGEST},
    Data, Options,
};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::{share, Store};

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[tauri::command(async)]
pub fn screen_data(store: State<Store>, index: usize, options: Options) -> Result<Data, String> {
    store.read(index, |t| t.screen_data(&options))
}

/// The file's text; nothing when it cannot be read, is not a PGN file or is too large.
fn eboard(path: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with(".pgn") {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(LARGEST as u64 + 1).read_to_string(&mut text).ok()?;
    (text.len() <= LARGEST).then_some(text)
}

#[derive(Serialize)]
pub struct Live {
    boards: Vec<LiveBoard>,
    connected: bool,
}

fn live(store: &Store, index: usize, path: &str, boards: &[u32]) -> Result<Live, String> {
    let text = eboard(path);
    let connected = text.is_some();
    // Finished games only join the review queue, which is no step to undo.
    let boards = store.take(index, |t| {
        let live = t.live_boards(text.as_deref().unwrap_or(""), boards);
        t.live_report(&live, now());
        (live, false)
    })?;
    Ok(Live { boards, connected })
}

#[tauri::command(async)]
pub fn live_boards(store: State<Store>, index: usize, path: String, boards: Vec<u32>) -> Result<Live, String> {
    live(&store, index, &path, &boards)
}

#[tauri::command(async)]
pub fn displays(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    Ok(monitors
        .iter()
        .enumerate()
        .map(|(i, m)| format!("{}. {} {}×{}", i + 1, m.name().map_or("", String::as_str), m.size().width, m.size().height))
        .collect())
}

/// The big screen is its own window: on the chosen display it fills it.
#[tauri::command(async)]
pub fn open_screen(app: tauri::AppHandle, index: usize, display: Option<usize>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("screen") {
        window.close().map_err(|e| e.to_string())?;
    }
    let window = WebviewWindowBuilder::new(&app, "screen", WebviewUrl::App("index.html".into()))
        .title("Ason Chess Manager")
        .inner_size(1280.0, 720.0)
        .initialization_script(format!("window.__SCREEN__ = {index};"))
        .build()
        .map_err(|e| e.to_string())?;
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    if let Some(monitor) = display.and_then(|d| monitors.get(d)) {
        window.set_position(*monitor.position()).map_err(|e| e.to_string())?;
        window.set_fullscreen(true).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// F11 changes over, Esc leaves full screen.
#[tauri::command]
pub fn screen_fullscreen(window: WebviewWindow, on: Option<bool>) -> Result<(), String> {
    if window.label() != "screen" {
        return Ok(());
    }
    let full = window.is_fullscreen().map_err(|e| e.to_string())?;
    window.set_fullscreen(on.unwrap_or(!full)).map_err(|e| e.to_string())
}

/// What the network page was last asked to show, and of which event.
#[derive(Default)]
pub struct Shown(Mutex<Option<(String, Value, String)>>);

/// The page's data: the public round, the chosen boards and the look. The path
/// of the boards' file stays on this computer.
fn page_data(store: &Store, id: &str, settings: &Value, language: &str) -> Option<String> {
    let index = store.events().ok()?.iter().position(|t| t.id == id)?;
    let options: Options = serde_json::from_value(json!({ "hide": settings["hide"] })).ok()?;
    let data = store.read(index, |t| t.screen_data(&options)).ok()?;
    let boards: Vec<u32> = serde_json::from_value(settings["boards"].clone()).unwrap_or_default();
    let live = (!boards.is_empty()).then(|| live(store, index, settings["eboard"].as_str().unwrap_or(""), &boards).ok()).flatten();
    let mut settings = settings.clone();
    settings.as_object_mut()?.remove("eboard");
    Some(json!({ "data": data, "settings": settings, "language": language, "live": live }).to_string())
}

#[tauri::command(async)]
pub fn set_screen(app: tauri::AppHandle, index: Option<usize>, settings: Value, language: String) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let shown = app.state::<Shown>();
    let id = index.map(|i| app.state::<Store>().read(i, |t| t.id.clone())).transpose()?;
    *shown.0.lock().map_err(|e| e.to_string())? = id.map(|id| (id, settings, language));
    let source = index.map(|_| {
        let app = app.clone();
        Arc::new(move || {
            let (id, settings, language) = app.state::<Shown>().0.lock().ok()?.clone()?;
            page_data(&app.state::<Store>(), &id, &settings, &language)
        }) as Arc<share::Source>
    });
    *sharing.routes.screen.lock().map_err(|e| e.to_string())? = source;
    let url = sharing.settle()?;
    Ok(url.filter(|_| index.is_some()))
}

#[tauri::command(async)]
pub fn screen_sharing(app: tauri::AppHandle, index: usize) -> Result<Option<String>, String> {
    let id = app.state::<Store>().read(index, |t| t.id.clone())?;
    let on = app.state::<Shown>().0.lock().map_err(|e| e.to_string())?.as_ref().is_some_and(|(shown, ..)| *shown == id);
    let server = app.state::<share::Sharing>();
    let server = server.server.lock().map_err(|e| e.to_string())?;
    Ok(server.as_ref().filter(|_| on).map(|s| s.url.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_pgn_file_of_a_fair_size_is_read() {
        let dir = std::env::temp_dir().join(format!("op-eboard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, text: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap();
            path.to_string_lossy().into_owned()
        };
        assert_eq!(eboard(&write("boards.pgn", b"1. e4 *")).as_deref(), Some("1. e4 *"));
        assert_eq!(eboard(&write("secrets.txt", b"key")), None);
        assert_eq!(eboard(&write("huge.pgn", &vec![b' '; LARGEST + 1])), None);
        assert_eq!(eboard(&dir.join("none.pgn").to_string_lossy()), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
