//! Keeps the events that the arbiter put on the web up to date there. It looks
//! every two seconds and uploads what changed, so nothing has to be queued:
//! after any time without a network only the newest version goes out.
//!
//! Only a computer with the keys and `publish-upload.json` can do this. Without
//! them nothing here shows or runs.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use op_publish::{event::Event, record, seal};
use op_upload::{Error, Target};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{Manager, State};

use crate::{events, store::Store};

/// Both in the folder where the program keeps its data.
const SETTINGS: &str = "publish-upload.json";
const CHOSEN: &str = "publish-online.json";

const EVERY: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    /// Taken down: the revision and time of the copy that says so.
    withdrawn: Option<(u64, String)>,
    /// Of what is on the web. Kept, so that a restart does not put an old copy
    /// over a newer one from another computer.
    sent: String,
}

/// By event id. The place in the list of tournaments can change.
type Items = BTreeMap<String, Item>;

#[derive(Default)]
struct Inner {
    items: Items,
    failed: BTreeMap<String, Error>,
    /// Failures in a row, and when to try again.
    failures: u32,
    wait_until: Option<Instant>,
}

pub struct Online {
    path: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// `off`, `sending`, `sent`, `waiting`, `refused`, `withdrawing` or `withdrawn`.
    state: &'static str,
    /// What the phone app scans, once the event is on the web.
    code: Option<String>,
}

fn digest(json: &[u8]) -> String {
    Sha256::digest(json).iter().map(|b| format!("{b:02x}")).collect()
}

/// `None` where there are no settings.
fn target(dir: &Path) -> Result<Option<Target>, String> {
    match fs::read(dir.join(SETTINGS)) {
        Ok(bytes) => Target::parse(&bytes).map(Some).ok_or_else(|| "badUploadSettings".to_owned()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("badUploadSettings".to_owned()),
    }
}

impl Online {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(CHOSEN);
        // Damaged means nothing is on: better than uploading what nobody chose.
        let items = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Online { path, inner: Mutex::new(Inner { items, ..Inner::default() }) }
    }

    fn save(&self, items: &Items) -> Result<(), String> {
        let write = || {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            let temporary = self.path.with_extension("tmp");
            fs::write(&temporary, serde_json::to_vec(items)?)?;
            fs::rename(temporary, &self.path)
        };
        write().map_err(|e: io::Error| e.to_string())
    }

    /// The arbiter chose: nothing to wait for.
    fn choose(&self, id: &str, withdrawn: Option<(u64, String)>) -> Result<(), String> {
        let mut inner = self.inner.lock().map_err(|e| e.to_string())?;
        let mut items = inner.items.clone();
        items.insert(id.to_owned(), Item { withdrawn, sent: String::new() });
        self.save(&items)?;
        inner.items = items;
        inner.failed.remove(id);
        inner.wait_until = None;
        inner.failures = 0;
        Ok(())
    }

    /// Uploads whatever differs from what is on the web. `current` gives an
    /// event as it is now, or nothing if its tournament is gone.
    fn pass(&self, target: &Target, keys: &seal::Keys, current: impl Fn(&str) -> Option<Vec<u8>>) {
        let items = match self.inner.lock() {
            Ok(inner) if inner.wait_until.is_none_or(|t| Instant::now() >= t) => inner.items.clone(),
            _ => return,
        };
        for (id, item) in items {
            let json = match &item.withdrawn {
                Some((revision, updated_at)) if item.sent.is_empty() => Event::withdrawn(&id, *revision, updated_at).ok().map(|e| e.json()),
                Some(_) => None,
                None => current(&id),
            };
            let Some(json) = json else { continue };
            let now = digest(&json);
            if now == item.sent {
                continue;
            }
            let Ok(file) = seal::seal(&json, keys) else { continue };
            let result = target.put(&format!("v1/events/{id}"), &file);
            let Ok(mut inner) = self.inner.lock() else { return };
            match result {
                Ok(()) => {
                    inner.failed.remove(&id);
                    inner.failures = 0;
                    inner.wait_until = None;
                    // Unless the arbiter chose something else meanwhile.
                    if let Some(held) = inner.items.get_mut(&id).filter(|held| held.withdrawn == item.withdrawn) {
                        held.sent = now;
                        let _ = self.save(&inner.items);
                    }
                }
                Err(error) => {
                    inner.failed.insert(id, error);
                    inner.failures += 1;
                    let wait = EVERY * 2u32.saturating_pow(inner.failures.min(6) - 1);
                    inner.wait_until = Some(Instant::now() + wait.min(LONGEST_WAIT));
                    // The others would fare no better.
                    return;
                }
            }
        }
    }

    fn shown(&self, id: Option<&str>) -> Shown {
        let off = Shown { state: "off", code: None };
        let Ok(inner) = self.inner.lock() else { return off };
        let Some((id, item)) = id.and_then(|id| Some((id, inner.items.get(id)?))) else { return off };
        let sent = !item.sent.is_empty();
        let state = match inner.failed.get(id) {
            Some(Error::Refused) => "refused",
            Some(_) => "waiting",
            None => match (item.withdrawn.is_some(), sent) {
                (false, false) => "sending",
                (false, true) => "sent",
                (true, false) => "withdrawing",
                (true, true) => "withdrawn",
            },
        };
        Shown { state, code: (item.withdrawn.is_none() && sent).then(|| format!("chess://event/{id}")) }
    }
}

pub fn start(app: tauri::AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(EVERY);
        let online = app.state::<Online>();
        if online.inner.lock().map_or(true, |inner| inner.items.is_empty()) {
            continue;
        }
        let Some(dir) = online.path.parent() else { continue };
        let (Ok(Some(target)), Ok(Some(keys))) = (target(dir), events::app_keys(&app)) else { continue };
        let store = app.state::<Store>();
        online.pass(&target, &keys, |id| {
            let (now, _, json) = events::current(&store, store.published(id)?).ok()?;
            (now == id).then_some(json)
        });
    });
}

/// The id this tournament was published under, if it was. A copy of a file
/// opened twice has none of its own until it is published.
fn id_of(store: &Store, index: usize) -> Result<Option<String>, String> {
    let id = store.read(index, |t| t.publication.as_ref().map(|p| p.id.clone()))?;
    Ok(id.filter(|id| store.published(id) == Some(index)))
}

fn usable(app: &tauri::AppHandle, online: &Online) -> Result<bool, String> {
    let Some(dir) = online.path.parent() else { return Ok(false) };
    Ok(events::app_keys(app)?.is_some() && target(dir)?.is_some())
}

/// Nothing on a computer that cannot upload.
#[tauri::command(async)]
pub fn online(app: tauri::AppHandle, store: State<Store>, online: State<Online>, index: usize) -> Result<Option<Shown>, String> {
    if !usable(&app, &online)? {
        return Ok(None);
    }
    Ok(Some(online.shown(id_of(&store, index)?.as_deref())))
}

/// Puts the event on the web and keeps it up to date there, or takes it down.
#[tauri::command(async)]
pub fn set_online(app: tauri::AppHandle, store: State<Store>, online: State<Online>, index: usize, on: bool) -> Result<Option<Shown>, String> {
    if !usable(&app, &online)? {
        return Ok(None);
    }
    choose(&store, &online, index, on, events::now())?;
    Ok(Some(online.shown(id_of(&store, index)?.as_deref())))
}

fn choose(store: &Store, online: &Online, index: usize, on: bool, now: u64) -> Result<(), String> {
    if on {
        put_back(store, index)?;
        let (id, ..) = events::current(store, index)?;
        return online.choose(&id, None);
    }
    let Some(id) = id_of(store, index)? else { return Ok(()) };
    let withdrawn = take_down(store, index, now)?;
    online.choose(&id, Some(withdrawn))
}

/// From now on, whatever hands the event out says only that it is taken down.
/// Gives the revision and the time of that.
fn take_down(store: &Store, index: usize, now: u64) -> Result<(u64, String), String> {
    store.publish(index, |all| {
        let (event, next) = record::withdraw(&all[index], now).ok_or("badPublishKeys")?;
        event.map_err(|e| format!("{e:?}"))?;
        Ok(((next.revision, next.updated_at.clone()), Some(next)))
    })
}

fn put_back(store: &Store, index: usize) -> Result<(), String> {
    store.publish(index, |all| {
        let back = all[index].publication.clone().filter(|p| p.withdrawn).map(|p| op_core::Published { withdrawn: false, ..p });
        Ok(((), back))
    })
}

/// Whether the event is taken down. Nothing where it was never handed out.
fn is_down(store: &Store, index: usize) -> Result<Option<bool>, String> {
    if id_of(store, index)?.is_none() {
        return Ok(None);
    }
    store.read(index, |t| t.publication.as_ref().map(|p| p.withdrawn))
}

/// The same choice where nothing can be uploaded. What was on the web before
/// stays in step, for when uploading works again.
fn set_down(store: &Store, online: &Online, index: usize, down: bool, now: u64) -> Result<(), String> {
    let Some(id) = id_of(store, index)? else { return Ok(()) };
    if online.inner.lock().map_err(|e| e.to_string())?.items.contains_key(&id) {
        return choose(store, online, index, !down, now);
    }
    if down {
        take_down(store, index, now)?;
    } else {
        put_back(store, index)?;
        // Newer than the copy that said it was gone, so phones take it.
        events::current(store, index)?;
    }
    Ok(())
}

/// Only for a computer that has the keys and cannot upload: one that can has
/// `online`.
#[tauri::command(async)]
pub fn withdrawn(app: tauri::AppHandle, store: State<Store>, online: State<Online>, index: usize) -> Result<Option<bool>, String> {
    if events::app_keys(&app)?.is_none() || usable(&app, &online)? {
        return Ok(None);
    }
    is_down(&store, index)
}

#[tauri::command(async)]
pub fn set_withdrawn(app: tauri::AppHandle, store: State<Store>, online: State<Online>, index: usize, down: bool) -> Result<Option<bool>, String> {
    if events::app_keys(&app)?.is_none() || usable(&app, &online)? {
        return Ok(None);
    }
    set_down(&store, &online, index, down, events::now())?;
    is_down(&store, index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::{GameResult, Player, System, Tournament};
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        sync::Arc,
    };

    // They protect nothing.
    fn keys() -> seal::Keys {
        seal::Keys { encryption_id: 1, encryption: [0x11; 32], signing_id: 1, signing: [0x22; 32] }
    }

    fn open(file: &[u8]) -> serde_json::Value {
        let reader = seal::Reader { encryption: vec![(1, [0x11; 32])], signing: vec![(1, seal::public(&[0x22; 32]))] };
        serde_json::from_slice(&seal::open(file, &reader).unwrap()).unwrap()
    }

    /// Stands in for the storage on the web.
    #[derive(Default)]
    struct Web {
        objects: BTreeMap<String, Vec<u8>>,
        writes: u32,
        /// 0 works, 1 the network is gone, 403 the password is wrong.
        fault: u16,
    }

    fn web() -> (String, Arc<Mutex<Web>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let web = Arc::new(Mutex::new(Web::default()));
        let held = web.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &held);
            }
        });
        (url, web)
    }

    fn answer(mut stream: TcpStream, web: &Mutex<Web>) {
        let (mut got, mut chunk) = (Vec::new(), [0; 4096]);
        let (path, body) = loop {
            if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&got[..end]).into_owned();
                let length: usize = head.to_ascii_lowercase().lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                if got.len() >= end + 4 + length {
                    break (head.split(' ').nth(1).unwrap_or("").to_owned(), got.split_off(end + 4));
                }
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return,
                Ok(read) => got.extend_from_slice(&chunk[..read]),
            }
        };
        let mut web = web.lock().unwrap();
        let status = match web.fault {
            0 => {
                web.writes += 1;
                web.objects.insert(path, body);
                200
            }
            1 => return,
            other => other,
        };
        let _ = write!(stream, "HTTP/1.1 {status} x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }

    struct Desk {
        dir: PathBuf,
        store: Store,
        online: Online,
        target: Target,
        web: Arc<Mutex<Web>>,
    }

    impl Desk {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("op-online-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            let (url, web) = web();
            let settings = format!(r#"{{"endpoint":"{url}","bucket":"events","region":"auto","accessKeyId":"EXAMPLEID","secretAccessKey":"examplesecret"}}"#);
            fs::write(dir.join(SETTINGS), settings).unwrap();
            let store = Store::open(dir.join("tournaments.json")).unwrap();
            store
                .change(|all| {
                    let mut t = Tournament::new("Open", System::Swiss, 3);
                    t.add_players(["Ann", "Bo", "Cy", "Di"].map(|n| Player::named(n, None)).into())?;
                    t.pair_next_round()?;
                    all.push(t);
                    Ok(())
                })
                .unwrap();
            let online = Online::open(&dir);
            let target = target(&dir).unwrap().unwrap();
            Desk { dir, store, online, target, web }
        }

        /// One look, as if the waiting time were over.
        fn pass(&self) {
            self.online.inner.lock().unwrap().wait_until = None;
            self.online.pass(&self.target, &keys(), |id| {
                let (now, _, json) = events::current(&self.store, self.store.published(id)?).ok()?;
                (now == id).then_some(json)
            });
        }

        fn choose(&self, on: bool) {
            choose(&self.store, &self.online, 0, on, events::now()).unwrap();
        }

        fn shown(&self) -> Shown {
            self.online.shown(id_of(&self.store, 0).unwrap().as_deref())
        }

        fn score(&self, board: usize, result: Option<GameResult>) {
            self.store.record(0, |t| t.set_result(0, board, result)).unwrap();
        }

        fn id(&self) -> String {
            id_of(&self.store, 0).unwrap().unwrap()
        }

        fn on_web(&self) -> Vec<u8> {
            self.web.lock().unwrap().objects[&format!("/events/v1/events/{}", self.id())].clone()
        }

        fn fault(&self, fault: u16) {
            self.web.lock().unwrap().fault = fault;
        }

        fn writes(&self) -> u32 {
            self.web.lock().unwrap().writes
        }

        fn here(&self) -> serde_json::Value {
            serde_json::from_slice(&events::current(&self.store, 0).unwrap().2).unwrap()
        }
    }

    #[test]
    fn nothing_goes_out_until_the_arbiter_says_so() {
        let desk = Desk::new("off");
        desk.pass();
        assert_eq!(desk.shown(), Shown { state: "off", code: None });
        assert_eq!(desk.writes(), 0);
        assert!(!desk.dir.join(CHOSEN).exists());
    }

    #[test]
    fn each_change_is_uploaded_once_and_reads_as_it_is_here() {
        let desk = Desk::new("change");
        desk.choose(true);
        assert_eq!(desk.shown().state, "sending");
        desk.pass();
        assert_eq!(desk.shown(), Shown { state: "sent", code: Some(format!("chess://event/{}", desk.id())) });
        assert_eq!(open(&desk.on_web()), desk.here());
        desk.pass();
        desk.pass();
        assert_eq!(desk.writes(), 1, "nothing changed");
        desk.score(0, Some(GameResult::WhiteWins));
        desk.pass();
        assert_eq!(desk.writes(), 2);
        assert_eq!(open(&desk.on_web()), desk.here());
    }

    #[test]
    fn without_a_network_scores_are_entered_and_only_the_newest_goes_out_later() {
        let desk = Desk::new("offline");
        desk.choose(true);
        desk.pass();
        desk.fault(1);
        for (board, result) in [(0, GameResult::WhiteWins), (1, GameResult::Draw), (0, GameResult::BlackWins)] {
            desk.score(board, Some(result));
            desk.pass();
        }
        assert_eq!(desk.shown().state, "waiting");
        assert_eq!(desk.writes(), 1);
        desk.fault(0);
        desk.pass();
        assert_eq!(desk.writes(), 2);
        assert_eq!(desk.shown().state, "sent");
        assert_eq!(open(&desk.on_web()), desk.here());
    }

    #[test]
    fn a_wrong_password_is_said_and_harms_nothing_here() {
        let desk = Desk::new("refused");
        desk.fault(403);
        desk.choose(true);
        desk.pass();
        assert_eq!(desk.shown(), Shown { state: "refused", code: None });
        let before = fs::read(desk.dir.join("tournaments.json")).unwrap();
        desk.pass();
        assert_eq!(fs::read(desk.dir.join("tournaments.json")).unwrap(), before);
        assert_eq!(desk.writes(), 0);
    }

    #[test]
    fn settings_that_are_missing_or_damaged_are_told_apart() {
        let desk = Desk::new("settings");
        fs::write(desk.dir.join(SETTINGS), "{").unwrap();
        assert!(target(&desk.dir).is_err());
        fs::remove_file(desk.dir.join(SETTINGS)).unwrap();
        assert!(target(&desk.dir).unwrap().is_none());
    }

    #[test]
    fn waits_longer_after_each_failure() {
        let desk = Desk::new("wait");
        desk.fault(503);
        desk.choose(true);
        desk.pass();
        // Without the helper, which skips the waiting.
        desk.fault(0);
        desk.online.pass(&desk.target, &keys(), |_| Some(b"{}".to_vec()));
        assert_eq!(desk.writes(), 0);
        let first = desk.online.inner.lock().unwrap().wait_until.unwrap() - Instant::now();
        desk.fault(503);
        for _ in 0..9 {
            desk.pass();
        }
        let last = desk.online.inner.lock().unwrap().wait_until.unwrap() - Instant::now();
        assert!(first <= EVERY && last > first && last <= LONGEST_WAIT, "{first:?} {last:?}");
    }

    #[test]
    fn taking_down_is_newer_than_everything_and_publishing_again_is_newer_still() {
        let desk = Desk::new("withdraw");
        desk.choose(true);
        desk.pass();
        let first = open(&desk.on_web());
        desk.choose(false);
        assert_eq!(desk.shown().state, "withdrawing");
        desk.pass();
        assert_eq!(desk.shown(), Shown { state: "withdrawn", code: None });
        let down = open(&desk.on_web());
        assert_eq!(down["status"], "withdrawn");
        assert!(down["revision"].as_u64() > first["revision"].as_u64());
        assert!(!down.to_string().contains("Ann"));
        // The local network, a saved file and relays all take it from here, also
        // after a restart.
        assert_eq!(desk.here(), down);
        let reopened = Store::open(desk.dir.join("tournaments.json")).unwrap();
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&events::current(&reopened, 0).unwrap().2).unwrap(), down);
        // Changes made while it is down stay here.
        desk.score(0, Some(GameResult::WhiteWins));
        desk.pass();
        assert_eq!(desk.writes(), 2);
        desk.choose(true);
        desk.pass();
        let again = open(&desk.on_web());
        assert_eq!(again["status"], "ongoing");
        assert!(again["revision"].as_u64() > down["revision"].as_u64());
    }

    #[test]
    fn a_restart_remembers_what_is_on_and_what_was_sent() {
        let mut desk = Desk::new("restart");
        desk.choose(true);
        desk.pass();
        desk.online = Online::open(&desk.dir);
        desk.pass();
        assert_eq!((desk.shown().state, desk.writes()), ("sent", 1));
        desk.choose(false);
        desk.online = Online::open(&desk.dir);
        desk.pass();
        assert_eq!(desk.shown().state, "withdrawn");
    }

    #[test]
    fn without_an_upload_an_event_can_still_be_taken_down_and_put_back() {
        let dir = std::env::temp_dir().join(format!("op-online-{}-local", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let store = Store::open(dir.join("tournaments.json")).unwrap();
        store
            .change(|all| {
                let mut t = Tournament::new("Open", System::Swiss, 3);
                t.add_players(["Ann", "Bo"].map(|n| Player::named(n, None)).into())?;
                all.push(t);
                Ok(())
            })
            .unwrap();
        let online = Online::open(&dir);
        let read = || {
            let (_, _, json) = events::current(&store, 0).unwrap();
            serde_json::from_slice::<serde_json::Value>(&json).unwrap()
        };

        // Never handed out: nothing to take down.
        assert_eq!(is_down(&store, 0).unwrap(), None);
        set_down(&store, &online, 0, true, 1).unwrap();
        assert_eq!(is_down(&store, 0).unwrap(), None);

        let live = read();
        assert_eq!(is_down(&store, 0).unwrap(), Some(false));
        set_down(&store, &online, 0, true, events::now()).unwrap();
        let gone = read();
        assert_eq!(is_down(&store, 0).unwrap(), Some(true));
        assert_eq!((&gone["id"], &gone["status"]), (&live["id"], &serde_json::json!("withdrawn")));
        assert!(gone.get("name").is_none(), "{gone}");
        assert!(gone["revision"].as_u64() > live["revision"].as_u64());

        set_down(&store, &online, 0, false, events::now()).unwrap();
        let back = read();
        assert_eq!((&back["id"], &back["name"]), (&live["id"], &live["name"]));
        assert!(back["revision"].as_u64() > gone["revision"].as_u64());
        // Nothing was chosen for the web.
        assert!(online.inner.lock().unwrap().items.is_empty());
    }
}
