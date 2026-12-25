//! The hall's screen (S29): its window, the electronic boards' file, and the
//! read-only page on the local network.

use std::{
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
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
    let (boards, news) = store.read(index, |t| {
        let live = t.live_boards(text.as_deref().unwrap_or(""), boards);
        let mut tried = t.clone();
        tried.live_report(&live, now());
        let news = tried.phone.reports.len() > t.phone.reports.len();
        (live, news)
    })?;
    // Saved only when a finished game joins the review queue, which is no step
    // to undo.
    if news {
        store.take(index, |t| (t.live_report(&boards, now()), false))?;
    }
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

/// How long one answer serves everyone who asks.
const FRESH: Duration = Duration::from_secs(2);

/// What the network page was last asked to show, of which event, and the answer
/// made from it last.
#[derive(Default)]
pub struct Shown {
    asked: Mutex<Option<(String, Value, String)>>,
    answer: Mutex<Option<(Instant, String)>>,
}

/// The last answer while it is fresh, else a new one: however many ask, the
/// event and the boards' file are read once in a while.
fn cached(kept: &Mutex<Option<(Instant, String)>>, make: impl FnOnce() -> Option<String>) -> Option<String> {
    let mut kept = kept.lock().ok()?;
    if let Some((_, answer)) = kept.as_ref().filter(|(at, _)| at.elapsed() < FRESH) {
        return Some(answer.clone());
    }
    let answer = make()?;
    *kept = Some((Instant::now(), answer.clone()));
    Some(answer)
}

/// The page's data: the public round, the chosen boards and the look. The path
/// of the boards' file stays on this computer.
fn page_data(store: &Store, id: &str, settings: &Value, language: &str) -> Option<String> {
    let index = store.events().ok()?.iter().position(|t| t.id == id)?;
    let options: Options = serde_json::from_value(json!({ "hide": settings["hide"] })).ok()?;
    let data = store.read(index, |t| t.screen_data(&options)).ok()?;
    let boards: Vec<u32> = serde_json::from_value(settings["boards"].clone()).unwrap_or_default();
    // Read only: finished games join the queue from the computer's own screens.
    let live = (!boards.is_empty()).then(|| {
        let text = eboard(settings["eboard"].as_str().unwrap_or(""));
        let shown = store.read(index, |t| t.live_boards(text.as_deref().unwrap_or(""), &boards)).ok()?;
        Some(Live { boards: shown, connected: text.is_some() })
    }).flatten();
    let mut settings = settings.clone();
    settings.as_object_mut()?.remove("eboard");
    Some(json!({ "data": data, "settings": settings, "language": language, "live": live }).to_string())
}

#[tauri::command(async)]
pub fn set_screen(app: tauri::AppHandle, index: Option<usize>, settings: Value, language: String) -> Result<Option<String>, String> {
    let sharing = app.state::<share::Sharing>();
    let shown = app.state::<Shown>();
    let id = index.map(|i| app.state::<Store>().read(i, |t| t.id.clone())).transpose()?;
    *shown.asked.lock().map_err(|e| e.to_string())? = id.map(|id| (id, settings, language));
    *shown.answer.lock().map_err(|e| e.to_string())? = None;
    let source = index.map(|_| {
        let app = app.clone();
        Arc::new(move || {
            let shown = app.state::<Shown>();
            cached(&shown.answer, || {
                let (id, settings, language) = shown.asked.lock().ok()?.clone()?;
                page_data(&app.state::<Store>(), &id, &settings, &language)
            })
        }) as Arc<share::Source>
    });
    *sharing.routes.screen.lock().map_err(|e| e.to_string())? = source;
    let url = sharing.settle()?;
    Ok(url.filter(|_| index.is_some()))
}

#[tauri::command(async)]
pub fn screen_sharing(app: tauri::AppHandle, index: usize) -> Result<Option<String>, String> {
    let id = app.state::<Store>().read(index, |t| t.id.clone())?;
    let on = app.state::<Shown>().asked.lock().map_err(|e| e.to_string())?.as_ref().is_some_and(|(shown, ..)| *shown == id);
    let server = app.state::<share::Sharing>();
    let server = server.server.lock().map_err(|e| e.to_string())?;
    Ok(server.as_ref().filter(|_| on).map(|s| s.url.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_data_is_made_once_in_a_while() {
        let kept = Mutex::default();
        assert_eq!(cached(&kept, || Some("one".into())).as_deref(), Some("one"));
        assert_eq!(cached(&kept, || panic!("made again")).as_deref(), Some("one"));
    }

    #[test]
    fn s29_t07_the_screen_page_on_the_network_can_only_be_read() {
        use std::{io::Write, net::{Ipv4Addr, TcpStream}};
        let routes = Arc::new(share::Routes::default());
        let data: Arc<share::Source> = Arc::new(|| Some("{\"screen\":1}".to_owned()));
        *routes.screen.lock().unwrap() = Some(data);
        let server = share::Server::start(routes).unwrap();
        let ask = |request: String| {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port)).unwrap();
            let _ = stream.write_all(request.as_bytes());
            let mut reply = Vec::new();
            let _ = stream.read_to_end(&mut reply);
            String::from_utf8_lossy(&reply).into_owned()
        };
        assert!(ask("GET /screen HTTP/1.1\r\n\r\n".into()).starts_with("HTTP/1.1 200"));
        assert!(ask("GET /screen/data.json HTTP/1.1\r\n\r\n".into()).ends_with("{\"screen\":1}"));
        for path in ["/screen", "/screen/data.json"] {
            for method in ["POST", "PUT", "DELETE"] {
                let reply = ask(format!("{method} {path} HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{{}}"));
                assert!(reply.starts_with("HTTP/1.1 404"), "{method} {path}: {reply}");
            }
        }
    }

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
