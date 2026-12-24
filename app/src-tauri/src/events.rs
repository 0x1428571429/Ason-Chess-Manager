//! Hands events to the phone app without the internet: as a sealed file, and
//! from this computer over the local network. See `docs/event-format.md`.
//!
//! Only a computer with the keys can do this. Without them nothing here shows.

use std::{
    fs, io,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use op_publish::{record, seal};
use serde::Deserialize;
use tauri::{Manager, State};

use crate::{share, store::Store};

/// In the folder where the program keeps its data.
const KEYS: &str = "publish-keys.json";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeyFile {
    encryption_id: u8,
    /// 64 hexadecimal digits, like the next one.
    encryption: String,
    signing_id: u8,
    signing: String,
}

fn key(hex: &str) -> Option<[u8; 32]> {
    let hex = hex.trim();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut key = [0; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(key)
}

/// `None` where there are none. A file that cannot be read is an error, never
/// the same as no file; what is in it is not repeated.
fn keys(dir: &Path) -> Result<Option<seal::Keys>, String> {
    let bytes = match fs::read(dir.join(KEYS)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("badPublishKeys".to_owned()),
    };
    let read = || {
        let file: KeyFile = serde_json::from_slice(&bytes).ok()?;
        Some(seal::Keys {
            encryption_id: file.encryption_id,
            encryption: key(&file.encryption)?,
            signing_id: file.signing_id,
            signing: key(&file.signing)?,
        })
    };
    read().map(Some).ok_or_else(|| "badPublishKeys".to_owned())
}

pub(crate) fn app_keys(app: &tauri::AppHandle) -> Result<Option<seal::Keys>, String> {
    keys(&app.path().app_data_dir().map_err(|e| e.to_string())?)
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// The event as it is now: its id, its name and what is published of it.
pub(crate) fn current(store: &Store, index: usize) -> Result<(String, String, Vec<u8>), String> {
    store.publish(index, |all| {
        let ready = record::prepare(all, index, now()).map_err(|e| format!("{e:?}"))?;
        Ok(((ready.event.id.clone(), all[index].name.clone(), ready.event.json()), ready.record))
    })
}

fn sealed(json: &[u8], keys: &seal::Keys) -> Result<Vec<u8>, String> {
    seal::seal(json, keys).map_err(|e| format!("{e:?}"))
}

/// What many phones ask for at once is made once, so that they cannot keep the
/// arbiter waiting.
const FRESH: Duration = Duration::from_secs(1);

/// Answers for one event only, and for as long as its place in the list holds
/// that event.
fn answers(id: String, index: usize, keys: seal::Keys, store: impl Fn(usize) -> Result<(String, String, Vec<u8>), String> + Send + Sync + 'static) -> Arc<share::Events> {
    let last: Mutex<Option<(Instant, Vec<u8>, Arc<Vec<u8>>)>> = Mutex::new(None);
    Arc::new(move |asked| {
        if asked != id {
            return None;
        }
        let mut last = last.lock().ok()?;
        if let Some((_, _, file)) = last.as_ref().filter(|(made, ..)| made.elapsed() < FRESH) {
            return Some(file.clone());
        }
        let (now, _, json) = store(index).ok()?;
        if now != id {
            return None;
        }
        let file = match last.take() {
            Some((_, before, file)) if before == json => file,
            _ => Arc::new(sealed(&json, &keys).ok()?),
        };
        *last = Some((Instant::now(), json, file.clone()));
        Some(file)
    })
}

/// For the server that shares this tournament. Whatever is wrong here must not
/// keep the results page from being shared.
pub fn node(app: &tauri::AppHandle, index: usize) -> Option<Arc<share::Events>> {
    let keys = app_keys(app).ok()??;
    let (id, ..) = current(&app.state::<Store>(), index).ok()?;
    let app = app.clone();
    Some(answers(id, index, keys, move |index| current(&app.state::<Store>(), index)))
}

/// `chess://event/{id}?lan=192.168.1.5:8737`
pub fn code(id: &str, url: &str) -> String {
    format!("chess://event/{id}?lan={}", url.trim_start_matches("http://").trim_end_matches('/'))
}

#[derive(serde::Serialize)]
pub struct Code {
    /// What the phone app scans, while the tournament is shared.
    code: Option<String>,
}

/// Nothing on a computer that has no keys.
#[tauri::command(async)]
pub fn event_code(app: tauri::AppHandle, store: State<Store>, index: usize) -> Result<Option<Code>, String> {
    if app_keys(&app)?.is_none() {
        return Ok(None);
    }
    let Some(url) = crate::live::sharing(app, index)? else { return Ok(Some(Code { code: None })) };
    let (id, ..) = current(&store, index)?;
    Ok(Some(Code { code: Some(code(&id, &url)) }))
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Listed {
    name: String,
    hidden: bool,
}

/// Every player in the order of the list, and whether the phone app may know
/// who they are.
fn listed(store: &Store, index: usize) -> Result<Vec<Listed>, String> {
    store.read(index, |t| {
        t.players.iter().zip(record::hidden(t)).map(|(p, hidden)| Listed { name: p.name.clone(), hidden }).collect()
    })
}

/// `name` is who the arbiter saw at that place: the list may have changed since.
fn hide(store: &Store, index: usize, place: usize, name: &str, hidden: bool) -> Result<(), String> {
    store.publish(index, |all| {
        if all[index].players.get(place).is_none_or(|p| p.name != name) {
            return Err("hideNamesChanged".to_owned());
        }
        Ok(((), record::hide(&all[index], place, hidden).map_err(|e| format!("{e:?}"))?))
    })
}

#[tauri::command(async)]
pub fn hidden_players(app: tauri::AppHandle, store: State<Store>, index: usize) -> Result<Vec<Listed>, String> {
    if app_keys(&app)?.is_none() {
        return Ok(Vec::new());
    }
    listed(&store, index)
}

#[tauri::command(async)]
pub fn set_hidden(app: tauri::AppHandle, store: State<Store>, index: usize, place: usize, name: String, hidden: bool) -> Result<Vec<Listed>, String> {
    if app_keys(&app)?.is_none() {
        return Ok(Vec::new());
    }
    hide(&store, index, place, &name, hidden)?;
    listed(&store, index)
}

/// Saves the event as a file for the phone app and says where.
#[tauri::command(async)]
pub fn save_event(app: tauri::AppHandle, store: State<Store>, index: usize) -> Result<String, String> {
    let keys = app_keys(&app)?.ok_or("badPublishKeys")?;
    let (_, name, json) = current(&store, index)?;
    crate::files::download(&app, &name, "asonevent", &sealed(&json, &keys)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::{file_name, GameResult, Player, System, Tournament};
    use std::{
        io::{Read, Write},
        net::TcpStream,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    // They protect nothing.
    fn test_keys() -> seal::Keys {
        seal::Keys { encryption_id: 1, encryption: [0x11; 32], signing_id: 1, signing: [0x22; 32] }
    }

    /// Opens a file as a phone does, which has only the public key.
    fn open(file: &[u8]) -> serde_json::Value {
        let reader = seal::Reader { encryption: vec![(1, [0x11; 32])], signing: vec![(1, seal::public(&[0x22; 32]))] };
        serde_json::from_slice(&seal::open(file, &reader).unwrap()).unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("op-events-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn store(dir: &Path) -> Arc<Store> {
        let store = Store::open(dir.join("tournaments.json")).unwrap();
        store
            .change(|all| {
                let mut t = Tournament::new("Open", System::Swiss, 3);
                t.add_players(["Ann", "Bo"].map(|n| Player { contact: "secret@example.com".into(), ..Player::named(n, None) }).into())?;
                t.pair_next_round()?;
                all.push(t);
                all.push(Tournament::new("Other", System::Swiss, 3));
                Ok(())
            })
            .unwrap();
        Arc::new(store)
    }

    fn get(url: &str, path: &str) -> (String, Vec<u8>) {
        let port = url.trim_end_matches('/').rsplit(':').next().unwrap();
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).unwrap();
        let end = reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        (String::from_utf8(reply[..end].to_vec()).unwrap(), reply[end..].to_vec())
    }

    fn serve(store: &Arc<Store>) -> (share::Server, String) {
        let (id, ..) = current(store, 0).unwrap();
        let (data, live) = (store.clone(), store.clone());
        let events = answers(id.clone(), 0, test_keys(), move |i| current(&live, i));
        let source = move || data.read(0, |t| t.published().to_string()).ok();
        (share::Server::start(Arc::new(source), None, Some(events)).unwrap(), id)
    }

    #[test]
    fn a_phone_reads_the_event_and_then_a_new_result_from_this_computer() {
        let store = store(&folder("node"));
        let (server, id) = serve(&store);
        let path = format!("/v1/events/{id}");
        let (head, file) = get(&server.url, &path);
        assert!(head.starts_with("HTTP/1.1 200") && head.contains("application/octet-stream"));
        assert!(head.contains(&format!("Content-Length: {}\r\n", file.len())));
        let first = open(&file);
        assert_eq!((&first["id"], &first["name"]), (&serde_json::json!(id), &serde_json::json!("Open")));
        assert!(!first.to_string().contains("secret@"));

        // Asking again is not news.
        std::thread::sleep(FRESH);
        assert_eq!(get(&server.url, &path).1, file);

        store.edit(0, |t| t.set_result(0, 0, Some(GameResult::Draw))).unwrap();
        std::thread::sleep(FRESH);
        let second = open(&get(&server.url, &path).1);
        assert_eq!(second["rounds"][0]["boards"][0]["result"], "draw");
        assert!(second["revision"].as_u64() > first["revision"].as_u64());

        // Undone: a newer file again, not an older one.
        store.step(false).unwrap();
        std::thread::sleep(FRESH);
        let third = open(&get(&server.url, &path).1);
        assert!(third["rounds"][0]["boards"][0].get("result").is_none());
        assert!(third["revision"].as_u64() > second["revision"].as_u64());
    }

    #[test]
    fn nothing_else_is_served_and_the_rest_stays_as_it_was() {
        let store = store(&folder("other"));
        let (server, id) = serve(&store);
        let (other, ..) = current(&store, 1).unwrap();
        for path in [format!("/v1/events/{other}"), format!("/v1/events/{id}x"), "/v1/events/".into(), "/v1/events".into(), format!("/v1/events/../{id}"), "/publish-keys.json".into()] {
            assert!(get(&server.url, &path).0.starts_with("HTTP/1.1 404"), "{path}");
        }
        let (head, body) = get(&server.url, "/data.json");
        assert!(head.contains("Content-Type: application/json; charset=utf-8"));
        assert_eq!(String::from_utf8(body).unwrap(), store.read(0, |t| t.published().to_string()).unwrap());
        assert!(get(&server.url, "/").0.starts_with("HTTP/1.1 200"));
        assert!(get(&server.url, "/register").0.starts_with("HTTP/1.1 404"));
        // Without keys there is no such address.
        let plain = share::Server::start(Arc::new(|| None), None, None).unwrap();
        assert!(get(&plain.url, &format!("/v1/events/{id}")).0.starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn another_event_in_its_place_is_not_handed_out() {
        let store = store(&folder("place"));
        let (server, id) = serve(&store);
        store
            .change(|all| {
                all.remove(0);
                Ok(())
            })
            .unwrap();
        assert!(get(&server.url, &format!("/v1/events/{id}")).0.starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn many_phones_at_once_make_one_file() {
        let made = Arc::new(AtomicUsize::new(0));
        let count = made.clone();
        let events = answers("a".into(), 0, test_keys(), move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(("a".into(), "Open".into(), b"{}".to_vec()))
        });
        let started = Instant::now();
        for _ in 0..500 {
            events("a").unwrap();
        }
        assert!(started.elapsed() > FRESH || made.load(Ordering::SeqCst) == 1);
    }

    #[test]
    fn the_id_and_revision_are_there_after_a_restart() {
        let dir = folder("restart");
        let first = current(&store(&dir), 0).unwrap();
        let again = Store::open(dir.join("tournaments.json")).unwrap();
        assert_eq!(current(&again, 0).unwrap(), first);
    }

    #[test]
    fn a_saved_file_opens_and_has_its_own_ending() {
        let store = store(&folder("file"));
        let (id, name, json) = current(&store, 0).unwrap();
        assert_eq!(open(&sealed(&json, &test_keys()).unwrap())["id"], id);
        assert_eq!(file_name(&name, "asonevent"), "Open.asonevent");
    }

    #[test]
    fn keys_are_read_from_their_file_or_refused() {
        let dir = folder("keys");
        assert!(keys(&dir).unwrap().is_none());
        let write = |text: String| fs::write(dir.join(KEYS), text).unwrap();
        let (a, b) = ("11".repeat(32), "22".repeat(32));
        write(format!(r#"{{"encryptionId":1,"encryption":"{a}","signingId":1,"signing":"{b}"}}"#));
        let read = keys(&dir).unwrap().unwrap();
        assert_eq!((read.encryption_id, read.encryption, read.signing_id, read.signing), (1, [0x11; 32], 1, [0x22; 32]));
        for bad in ["".to_owned(), "{}".to_owned(), format!(r#"{{"encryptionId":1,"encryption":"{a}","signingId":1,"signing":"{}"}}"#, &b[2..]), format!(r#"{{"encryptionId":1,"encryption":"é{}","signingId":1,"signing":"{b}"}}"#, &a[2..])] {
            write(bad);
            assert_eq!(keys(&dir).err().as_deref(), Some("badPublishKeys"));
        }
    }

    #[test]
    fn the_code_names_the_event_and_this_computer() {
        assert_eq!(code("abc", "http://192.168.1.5:8737/"), "chess://event/abc?lan=192.168.1.5:8737");
    }

    #[test]
    fn a_hidden_name_is_not_in_the_saved_file_and_is_still_hidden_after_a_restart() {
        let dir = folder("hidden");
        let first = store(&dir);
        let names: Vec<String> = listed(&first, 0).unwrap().into_iter().map(|l| l.name).collect();
        assert_eq!(hide(&first, 0, 0, &names[1], true), Err("hideNamesChanged".into()));
        assert_eq!(hide(&first, 0, 99, &names[0], true), Err("hideNamesChanged".into()));
        assert!(listed(&first, 0).unwrap().iter().all(|l| !l.hidden));
        hide(&first, 0, 0, &names[0], true).unwrap();
        drop(first);

        let again = Store::open(dir.join("tournaments.json")).unwrap();
        let now = listed(&again, 0).unwrap();
        assert_eq!(now.iter().map(|l| l.hidden).collect::<Vec<_>>().iter().filter(|h| **h).count(), 1);
        assert!(now[0].hidden);
        let (_, _, json) = current(&again, 0).unwrap();
        let json = String::from_utf8(json).unwrap();
        assert!(!json.contains(&format!("\"{}\"", names[0])), "{json}");
        assert!(json.contains(&format!("\"{}\"", names[1])));
    }
}
