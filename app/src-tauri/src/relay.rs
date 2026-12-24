//! The Manager as a helping computer: `op-relay` follows the other one, and the
//! Manager's own server hands the copy out.

use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
};

use op_relay::{parse, Follow};
use tauri::{Manager, State};

use crate::{events, share};

pub struct Relay {
    id: String,
    server: share::Server,
    follow: Follow,
}

impl Relay {
    fn start(id: String, from: SocketAddr, dir: &Path) -> Result<Self, String> {
        let follow = Follow::start(&id, from, dir).map_err(|e| e.to_string())?.ok_or("relayNoAnswer")?;
        let (held, ours) = (follow.file(), id.clone());
        let events: Arc<share::Events> = Arc::new(move |asked| (asked == ours).then(|| held.lock().ok().map(|f| f.clone())).flatten());
        let server = share::Server::start(Arc::new(|| None), None, Some(events)).map_err(|e| e.to_string())?;
        Ok(Relay { id, server, follow })
    }

    fn state(&self) -> Relayed {
        Relayed { code: events::code(&self.id, &self.server.url), live: self.follow.live() }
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
    use op_relay::fetch;
    use std::{
        fs,
        io::{Read, Write},
        net::{Ipv4Addr, TcpListener},
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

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

    /// `op-relay` checks ids by itself, so that it needs nothing else.
    #[test]
    fn every_id_the_manager_makes_is_one_the_small_program_takes() {
        for _ in 0..200 {
            let id = op_publish::event::new_id().unwrap();
            assert!(parse(&events::code(&id, "http://10.0.0.7:8737/")).is_some(), "{id}");
        }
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
