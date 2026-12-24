//! Passes on an event that another computer on the local network publishes, so
//! that phones still get it when that computer is gone. The files are handed
//! out as they came: no key is needed, and none could be changed unnoticed.

use std::{
    fs,
    io::{self, Read, Write},
    net::{IpAddr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use op_publish::event::valid_id;
use tauri::{Manager, State};

use crate::{events, share};

const EVERY: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(3);
/// Far more than the largest event takes.
const LARGEST: usize = 4 * 1024 * 1024;

/// The event and the computer named by `chess://event/{id}?lan={address}`.
/// Only addresses of a private network: a code must not make this computer
/// call on others.
fn parse(code: &str) -> Option<(String, SocketAddr)> {
    let (id, address) = code.trim().strip_prefix("chess://event/")?.split_once("?lan=")?;
    let address: SocketAddr = address.parse().ok()?;
    let IpAddr::V4(ip) = address.ip() else { return None };
    (valid_id(id) && (ip.is_private() || ip.is_link_local())).then(|| (id.to_owned(), address))
}

fn looks_sealed(file: &[u8]) -> bool {
    file.starts_with(b"ASEV")
}

fn fetch(address: SocketAddr, id: &str) -> io::Result<Vec<u8>> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let started = Instant::now();
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    write!(stream, "GET /v1/events/{id} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")?;
    let mut reply = Vec::new();
    let mut chunk = [0; 16 * 1024];
    loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        reply.extend_from_slice(&chunk[..read]);
        // One that sends a little at a time must not hold this up for ever.
        if reply.len() > LARGEST || started.elapsed() > PATIENCE * 3 {
            return Err(bad());
        }
    }
    let end = reply.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(bad)? + 4;
    let head = String::from_utf8_lossy(&reply[..end]).to_ascii_lowercase();
    let length = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok());
    let file = reply.split_off(end);
    if !head.starts_with("http/1.1 200") || length != Some(file.len()) || !looks_sealed(&file) {
        return Err(bad());
    }
    Ok(file)
}

/// Whole or not at all, so that a power cut leaves the copy from before.
fn keep(path: &Path, file: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, file)?;
    fs::rename(temporary, path)
}

pub struct Relay {
    id: String,
    server: share::Server,
    /// Whether the other computer answered the last time.
    live: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Relay {
    /// With the other computer gone, the copy kept here from before will do.
    fn start(id: String, from: SocketAddr, dir: &Path) -> Result<Self, String> {
        let path: PathBuf = dir.join(format!("{id}.asonevent"));
        let first = fetch(from, &id);
        let live = Arc::new(AtomicBool::new(first.is_ok()));
        let file = match first {
            Ok(file) => {
                keep(&path, &file).map_err(|e| e.to_string())?;
                file
            }
            Err(_) => fs::read(&path).ok().filter(|f| looks_sealed(f)).ok_or("relayNoAnswer")?,
        };
        let held = Arc::new(Mutex::new(Arc::new(file)));
        let (served, ours) = (held.clone(), id.clone());
        let events: Arc<share::Events> = Arc::new(move |asked| (asked == ours).then(|| served.lock().ok().map(|f| f.clone())).flatten());
        let server = share::Server::start(Arc::new(|| None), None, Some(events)).map_err(|e| e.to_string())?;

        let stop = Arc::new(AtomicBool::new(false));
        let (answered, stopped, asked) = (live.clone(), stop.clone(), id.clone());
        thread::spawn(move || loop {
            thread::sleep(EVERY);
            if stopped.load(Ordering::SeqCst) {
                break;
            }
            let found = fetch(from, &asked);
            answered.store(found.is_ok(), Ordering::SeqCst);
            let Ok(file) = found else { continue };
            let Ok(mut held) = held.lock() else { break };
            if **held != file {
                // Phones get it even if the disk is full.
                let _ = keep(&path, &file);
                *held = Arc::new(file);
            }
        });
        Ok(Relay { id, server, live, stop })
    }

    fn state(&self) -> Relayed {
        Relayed { code: events::code(&self.id, &self.server.url), live: self.live.load(Ordering::SeqCst) }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
pub struct Relaying(Mutex<Option<Relay>>);

#[derive(serde::Serialize)]
pub struct Relayed {
    /// For phones, and for the next computer that wants to help.
    code: String,
    live: bool,
}

/// Starts passing on the event of this code, or stops.
#[tauri::command(async)]
pub fn set_relay(app: tauri::AppHandle, relaying: State<Relaying>, code: Option<String>) -> Result<Option<Relayed>, String> {
    let asked = code.map(|code| parse(&code).ok_or("relayBadCode")).transpose()?;
    let mut relay = relaying.0.lock().map_err(|e| e.to_string())?;
    *relay = None;
    if let Some((id, from)) = asked {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("relay");
        *relay = Some(Relay::start(id, from, &dir)?);
    }
    Ok(relay.as_ref().map(Relay::state))
}

#[tauri::command(async)]
pub fn relay(relaying: State<Relaying>) -> Result<Option<Relayed>, String> {
    Ok(relaying.0.lock().map_err(|e| e.to_string())?.as_ref().map(Relay::state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, TcpListener};

    const ID: &str = "abcdefghjkmnpqrs";

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("op-relay-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn port(url: &str) -> SocketAddr {
        let port = url.trim_end_matches('/').rsplit(':').next().unwrap().parse().unwrap();
        SocketAddr::from((Ipv4Addr::LOCALHOST, port))
    }

    /// The computer that publishes; what it hands out can be changed.
    fn origin(first: &[u8]) -> (share::Server, Arc<Mutex<Vec<u8>>>) {
        let file = Arc::new(Mutex::new(first.to_vec()));
        let served = file.clone();
        let events: Arc<share::Events> = Arc::new(move |id| (id == ID).then(|| Arc::new(served.lock().unwrap().clone())));
        (share::Server::start(Arc::new(|| None), None, Some(events)).unwrap(), file)
    }

    fn until(what: impl Fn() -> bool) {
        let started = Instant::now();
        while !what() {
            assert!(started.elapsed() < Duration::from_secs(15), "waited too long");
            thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn passes_on_every_change_and_goes_on_when_the_first_computer_is_off() {
        let dir = folder("chain");
        let (first, file) = origin(b"ASEV one");
        let relay = Relay::start(ID.into(), port(&first.url), &dir).unwrap();
        let here = port(&relay.server.url);
        assert_eq!(fetch(here, ID).unwrap(), b"ASEV one");
        assert!(relay.state().live);

        // A third computer that takes it from the second.
        let third = Relay::start(ID.into(), here, &folder("third")).unwrap();
        *file.lock().unwrap() = b"ASEV two".to_vec();
        until(|| fetch(port(&third.server.url), ID).is_ok_and(|f| f == b"ASEV two"));

        // Nonsense from there does not replace what is good.
        *file.lock().unwrap() = b"<html>sign in</html>".to_vec();
        until(|| !relay.state().live);
        assert_eq!(fetch(here, ID).unwrap(), b"ASEV two");

        drop(first);
        assert_eq!(fetch(here, ID).unwrap(), b"ASEV two");
        let from = here;
        drop(relay);
        // Started again with nobody to ask: the kept copy.
        let again = Relay::start(ID.into(), from, &dir).unwrap();
        assert_eq!(fetch(port(&again.server.url), ID).unwrap(), b"ASEV two");
        assert!(!again.state().live);
    }

    #[test]
    fn only_that_event_and_nothing_without_an_answer() {
        let (first, _) = origin(b"ASEV one");
        let relay = Relay::start(ID.into(), port(&first.url), &folder("only")).unwrap();
        assert!(fetch(port(&relay.server.url), "abcdefghjkmnpqrt").is_err());
        // Another event is not there, and there is no copy of it.
        assert_eq!(Relay::start("abcdefghjkmnpqrt".into(), port(&first.url), &folder("none")).err().as_deref(), Some("relayNoAnswer"));
    }

    #[test]
    fn an_answer_cut_short_is_not_taken() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nASEV on");
        });
        assert!(fetch(address, ID).is_err());
    }

    #[test]
    fn a_code_names_an_event_on_the_local_network() {
        let code = |address: &str| format!("chess://event/{ID}?lan={address}");
        assert_eq!(parse(&format!(" {}\n", code("192.168.1.5:8737"))), Some((ID.to_owned(), "192.168.1.5:8737".parse().unwrap())));
        for bad in ["8.8.8.8:80", "127.0.0.1:8737", "example.com:80", "192.168.1.5", "[::1]:80", ""] {
            assert_eq!(parse(&code(bad)), None, "{bad}");
        }
        assert_eq!(parse(&format!("chess://event/{ID}")), None);
        assert_eq!(parse("chess://event/../secret?lan=192.168.1.5:8737"), None);
        // What this program shows can be read back.
        assert!(parse(&events::code(ID, "http://10.0.0.7:50123/")).is_some());
    }
}
