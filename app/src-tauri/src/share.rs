//! Sharing on the local network: a small web server that runs only while the
//! arbiter has switched it on. Phones on the same network see the pairings and
//! standings; other programs read `data.json`. Nothing can be changed through
//! it, except that a registration can be sent in when the arbiter allows it.

use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use op_core::{Player, Tournament, RESULTS_PAGE};
use serde_json::{json, Value};

// The same file is published on the website, for registering from afar.
const PAGE_FORM: &str = include_str!("../../../docs/register.html");
const BODY: usize = 8192;
const PORT: u16 = 8737;
const CONNECTIONS: usize = 64;

type Source = dyn Fn() -> Option<String> + Send + Sync;
/// Present while the arbiter takes registrations.
pub struct Registration {
    /// Keeps one, or says why not.
    pub take: Box<dyn Fn(Player) -> Result<(), String> + Send + Sync>,
    /// The form and card as they are now: see `form`.
    pub form: Box<Source>,
}

/// The `open-pairing.form` format, read by the registration page and by apps
/// that fill a form from a player's saved details.
pub fn form(t: &Tournament) -> Value {
    json!({
        "format": "open-pairing.form",
        "version": 1,
        "name": t.name,
        "cancelled": t.cancelled,
        "info": {
            "organizer": t.info.organizer, "city": t.info.city, "prizes": t.info.prizes,
            "startDate": t.info.start_date, "endDate": t.info.end_date, "timeControl": t.info.time_control,
        },
        "fields": t.form.resolved(),
        "questions": t.form.questions,
        "fee": t.form.fee,
        "deadline": t.form.deadline,
        "payLink": t.form.pay_link,
        "payNote": t.form.pay_note,
        "venue": t.form.venue,
        "mapLink": t.form.map_link,
        "card": t.card.svg,
    })
}

/// The sealed file of the event with this id, if that is the one shared.
/// See `docs/event-format.md`.
pub type Events = dyn Fn(&str) -> Option<Arc<Vec<u8>>> + Send + Sync;

pub struct Server {
    pub url: String,
    port: u16,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn start(source: Arc<Source>, registration: Option<Arc<Registration>>, events: Option<Arc<Events>>) -> io::Result<Self> {
        let any = |port| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
        // The usual port first, so that the address survives a restart.
        let listener = any(PORT).or_else(|_| any(0))?;
        let port = listener.local_addr()?.port();
        let url = format!("http://{}:{port}/", local_address()?);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let open = Arc::new(AtomicUsize::new(0));
        thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                if open.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
                    open.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let (source, registration, events, open) = (source.clone(), registration.clone(), events.clone(), open.clone());
                thread::spawn(move || {
                    let _ = answer(stream, &*source, registration.as_deref(), events.as_deref());
                    open.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Server { url, port, stop })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the thread that waits for the next connection.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

/// The address other devices reach this computer at. Connecting a UDP socket
/// sends nothing; it only asks the system which interface it would use.
fn local_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
    Ok(socket.local_addr()?.ip())
}

fn answer(mut stream: TcpStream, source: &Source, registration: Option<&Registration>, events: Option<&Events>) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut chunk)?;
        if read == 0 || request.len() > 8192 {
            return Ok(());
        }
        request.extend_from_slice(&chunk[..read]);
    }
    let end = request.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0) + 4;
    let head = String::from_utf8_lossy(&request[..end]).into_owned();
    let header = |name: &str| {
        head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
    };
    let line = &head;
    let mut words = line.split_whitespace();
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let event = events.filter(|_| method == "GET").zip(path.strip_prefix("/v1/events/"));
    if let Some(file) = event.and_then(|(events, id)| events(id)) {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\
             Access-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
             Connection: close\r\n\r\n",
            file.len()
        )?;
        return stream.write_all(&file);
    }
    let (status, kind, body) = match (method, path) {
        ("GET", "/") => ("200 OK", "text/html", RESULTS_PAGE.to_owned()),
        ("GET", "/data.json") => match source() {
            Some(body) => ("200 OK", "application/json", body),
            None => ("404 Not Found", "text/plain", "gone".to_owned()),
        },
        ("GET", "/register") if registration.is_some() => ("200 OK", "text/html", PAGE_FORM.to_owned()),
        ("GET", "/register/form.json") if registration.is_some() => match registration.and_then(|r| (r.form)()) {
            Some(body) => ("200 OK", "application/json", body),
            None => ("404 Not Found", "text/plain", "gone".to_owned()),
        },
        ("POST", "/register") if registration.is_some() => {
            let length = header("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            // Only our own page sends JSON; another site cannot without a preflight.
            let json = header("content-type").is_some_and(|v| v.starts_with("application/json"));
            let mut body = request[end..].to_vec();
            while json && length <= BODY && body.len() < length {
                let read = stream.read(&mut chunk)?;
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..read]);
            }
            let player = (json && body.len() == length).then(|| serde_json::from_slice::<Player>(&body).ok()).flatten();
            match player.zip(registration).map(|(player, r)| (r.take)(player)) {
                Some(Ok(())) => ("200 OK", "text/plain", "ok".to_owned()),
                Some(Err(why)) => ("400 Bad Request", "text/plain", why),
                None => ("400 Bad Request", "text/plain", "not accepted".to_owned()),
            }
        }
        _ => ("404 Not Found", "text/plain", "not found".to_owned()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The running server, if the arbiter switched sharing on.
#[derive(Default)]
pub struct Sharing(pub Mutex<Option<(usize, Server)>>);

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::{Player, System};

    fn get(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    }

    #[test]
    fn serves_only_what_is_published() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        let mut a = Player::named("A", Some(1500));
        a.birth = "2015-03-04".into();
        a.club = "Secret Club".into();
        a.contact = "secret@example.com".into();
        t.add_players(vec![a, Player::named("B", None)]).unwrap();
        t.pair_next_round().unwrap();
        t.registrations.push(Player {
            answers: [("Shirt size".to_owned(), "Private-M".to_owned())].into(),
            ..Player::named("Waiting Person", None)
        });
        let server = Server::start(Arc::new(move || Some(t.published().to_string())), None, None).unwrap();
        let data = get(server.port, "/data.json");
        assert!(data.starts_with("HTTP/1.1 200"));
        assert!(data.contains("\"open-pairing.share\""));
        assert!(!data.contains("2015") && !data.contains("Secret") && !data.contains("secret@"));
        // Neither the contact nor anyone still waiting is published.
        assert!(!data.contains("contact") && !data.contains("registrations") && !data.contains("Waiting") && !data.contains("Private-M"));
        assert!(get(server.port, "/").contains("<title>"));
        assert!(get(server.port, "/tournaments.json").starts_with("HTTP/1.1 404"));
        // Registration is closed unless the arbiter opened it.
        assert!(get(server.port, "/register").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn takes_registrations_when_open() {
        let got = Arc::new(Mutex::new(Vec::new()));
        let kept = got.clone();
        let registration = Arc::new(Registration {
            take: Box::new(move |p: Player| {
                kept.lock().unwrap().push(p);
                if kept.lock().unwrap().len() > 1 { Err("full".into()) } else { Ok(()) }
            }),
            form: Box::new(|| Some(form(&Tournament::new("Open", System::Swiss, 3)).to_string())),
        });
        let server = Server::start(Arc::new(|| None), Some(registration), None).unwrap();
        let send = |kind: &str, body: &str| {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port)).unwrap();
            write!(stream, "POST /register HTTP/1.1\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            reply
        };
        assert!(get(server.port, "/register").starts_with("HTTP/1.1 200"));
        assert!(send("application/json", r#"{"name":"Li, Wei","fideId":123,"birth":"2015"}"#).starts_with("HTTP/1.1 200"));
        assert!(send("text/plain", r#"{"name":"X"}"#).starts_with("HTTP/1.1 400"));
        let spec = get(server.port, "/register/form.json");
        assert!(spec.contains("\"open-pairing.form\"") && spec.contains("\"birth\":\"required\""));
        // A refusal says why.
        assert!(send("application/json", r#"{"name":"Second"}"#).ends_with("full"));
        got.lock().unwrap().truncate(1);
        let got = got.lock().unwrap();
        assert_eq!((got.len(), got[0].name.as_str(), got[0].fide_id), (1, "Li, Wei", Some(123)));
    }
}
