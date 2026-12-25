//! Sharing on the local network: a small web server that runs only while the
//! arbiter has switched it on. Phones on the same network see the pairings and
//! standings; other programs read `data.json`. Nothing can be changed through
//! it, except that a registration can be sent in when the arbiter allows it,
//! and results from phones while the local network mode is on (S28). Each of
//! those, and the big screen (S29), is answered only while switched on.

use std::{
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::lan::{self, Desk};

use op_core::{signup::Request, RESULTS_PAGE};
use serde_json::{json, Value};

// The same file is published on the website, for registering from afar.
const PAGE_FORM: &str = include_str!("../../../docs/register.html");
const BODY: usize = 8192;
pub const PORT: u16 = 8737;
const CONNECTIONS: usize = 64;
const WRITES: u32 = 60;

pub type Source = dyn Fn() -> Option<String> + Send + Sync;
/// Present while the arbiter takes registrations.
pub struct Registration {
    /// Answers one request from the registration page, or says why not.
    pub answer: Box<dyn Fn(Request) -> Result<Value, String> + Send + Sync>,
    /// What the public rating list says about a FIDE ID.
    pub lookup: Box<dyn Fn(u64) -> Option<Value> + Send + Sync>,
    /// Requests that change something in the current minute, against floods.
    pub writes: Mutex<(u64, u32)>,
}

impl Registration {
    fn ask(&self, request: Request) -> Result<Value, String> {
        if request.writes() {
            let minute = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
            let mut writes = self.writes.lock().map_err(|e| e.to_string())?;
            *writes = if writes.0 == minute { (minute, writes.1 + 1) } else { (minute, 1) };
            if writes.1 > WRITES {
                return Err("busy".to_owned());
            }
        }
        (self.answer)(request)
    }
}

/// The body of a registration: the page's list of players, or one player as
/// apps that fill the form send it.
fn registration_of(body: &[u8]) -> Option<Request> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let submission = if value.get("players").is_some() { value } else { json!({ "players": [value] }) };
    Some(Request::Register { submission: serde_json::from_value(submission).ok()? })
}

/// What the server answers at the moment. All closed until switched on.
#[derive(Default)]
pub struct Routes {
    /// The published results of one event, and its registrations.
    pub results: Mutex<Option<(usize, Arc<Source>, Option<Arc<Registration>>)>>,
    pub phone: Mutex<Option<Arc<Desk>>>,
    /// The big screen of one event, to be read only.
    pub screen: Mutex<Option<Arc<Source>>>,
}

fn held<T: Clone>(slot: &Mutex<Option<T>>) -> Option<T> {
    slot.lock().ok()?.clone()
}

pub struct Server {
    pub url: String,
    pub port: u16,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn start(routes: Arc<Routes>) -> io::Result<Self> {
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
                let (routes, open) = (routes.clone(), open.clone());
                thread::spawn(move || {
                    let _ = answer(stream, &routes);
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
pub fn local_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
    Ok(socket.local_addr()?.ip())
}

fn answer(mut stream: TcpStream, routes: &Routes) -> io::Result<()> {
    let results = held(&routes.results);
    let source = results.as_ref().map(|r| r.1.clone());
    let registration = results.as_ref().and_then(|r| r.2.clone());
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
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let gone = || ("404 Not Found", "text/plain", "gone".to_owned());
    let found = |body: Option<String>| body.map_or_else(gone, |body| ("200 OK", "application/json", body));
    let reply = |answer: Result<Value, String>| match answer {
        Ok(value) => ("200 OK", "application/json", value.to_string()),
        Err(why) => ("400 Bad Request", "text/plain", why),
    };
    let mut shared = true;
    let (status, kind, body) = match (method, path, registration.as_deref()) {
        (_, path, _) if path == "/r" || path == "/team" || path.starts_with("/phone/") || path.starts_with("/team/") => {
            // Another site's page gets no leave to read these.
            shared = false;
            let asked = header("content-length").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
            let json = header("content-type").is_some_and(|v| v.starts_with("application/json"));
            match held(&routes.phone) {
                Some(desk) if method == "GET" && path == "/r" => desk.page(),
                Some(desk) if method == "GET" && path == "/team" => desk.member_page(),
                Some(desk) if method == "POST" && json && asked <= lan::limit(path) => {
                    let mut body = request[end..].to_vec();
                    while body.len() < asked {
                        let read = stream.read(&mut chunk)?;
                        if read == 0 {
                            break;
                        }
                        body.extend_from_slice(&chunk[..read]);
                    }
                    let peer = stream.peer_addr()?.ip();
                    if body.len() == asked { desk.answer(path, &body, peer) } else { refused() }
                }
                Some(_) => refused(),
                None => ("404 Not Found", "text/plain", "not found".to_owned()),
            }
        }
        ("GET", "/screen", _) if held(&routes.screen).is_some() => ("200 OK", "text/html", lan::SCREEN_PAGE.to_owned()),
        ("GET", "/screen/data.json", _) if held(&routes.screen).is_some() => found(held(&routes.screen).and_then(|data| data())),
        ("GET", "/", _) if source.is_some() => ("200 OK", "text/html", RESULTS_PAGE.to_owned()),
        ("GET", "/data.json", _) if source.is_some() => found(source.and_then(|source| source())),
        ("GET", "/register", Some(_)) => ("200 OK", "text/html", PAGE_FORM.to_owned()),
        ("GET", "/register/form.json", Some(r)) => reply(r.ask(Request::Form {})),
        ("GET", "/register/lookup", Some(r)) => {
            found(query.strip_prefix("fideId=").and_then(|id| id.parse().ok()).and_then(|id| (r.lookup)(id)).map(|v| v.to_string()))
        }
        ("POST", "/register" | "/register/ask", Some(r)) => {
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
            let asked = (json && body.len() == length).then(|| {
                if path == "/register" { registration_of(&body) } else { serde_json::from_slice(&body).ok() }
            }).flatten();
            asked.map_or_else(|| ("400 Bad Request", "text/plain", "not accepted".to_owned()), |asked| reply(r.ask(asked)))
        }
        _ => ("404 Not Found", "text/plain", "not found".to_owned()),
    };
    let origin = if shared { "Access-Control-Allow-Origin: *\r\n" } else { "" };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\n\
         {origin}Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn refused() -> lan::PhoneReply {
    ("400 Bad Request", "text/plain", "not accepted".to_owned())
}

/// The server, running only while something is switched on.
#[derive(Default)]
pub struct Sharing {
    pub routes: Arc<Routes>,
    pub server: Mutex<Option<Server>>,
}

impl Sharing {
    /// Starts or stops the server to fit the switches, and gives its address.
    pub fn settle(&self) -> Result<Option<String>, String> {
        let mut server = self.server.lock().map_err(|e| e.to_string())?;
        let routes = &self.routes;
        let wanted = held(&routes.results).is_some() || held(&routes.phone).is_some() || held(&routes.screen).is_some();
        if !wanted {
            *server = None;
        } else if server.is_none() {
            *server = Some(Server::start(routes.clone()).map_err(|e| e.to_string())?);
        }
        Ok(server.as_ref().map(|s| s.url.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::{Player, System, Tournament};

    fn start(source: Arc<Source>, registration: Option<Arc<Registration>>) -> Server {
        let routes = Routes::default();
        *routes.results.lock().unwrap() = Some((0, source, registration));
        Server::start(Arc::new(routes)).unwrap()
    }

    fn get(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    }

    #[test]
    fn the_server_listens_only_while_something_is_switched_on() {
        let sharing = Sharing::default();
        assert_eq!(sharing.settle().unwrap(), None);
        assert!(sharing.server.lock().unwrap().is_none());
        let marked: Arc<Source> = Arc::new(|| Some("only-this-test".to_owned()));
        *sharing.routes.screen.lock().unwrap() = Some(marked);
        assert!(sharing.settle().unwrap().is_some());
        let port = sharing.server.lock().unwrap().as_ref().unwrap().port;
        assert!(get(port, "/screen/data.json").ends_with("only-this-test"));
        *sharing.routes.screen.lock().unwrap() = None;
        assert_eq!(sharing.settle().unwrap(), None);
        // Another test may have taken the port since; ours no longer answers on it.
        let ours = || {
            TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok_and(|mut stream| {
                let mut reply = String::new();
                let _ = write!(stream, "GET /screen/data.json HTTP/1.1\r\n\r\n");
                let _ = stream.read_to_string(&mut reply);
                reply.ends_with("only-this-test")
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!ours());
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
        let server = start(Arc::new(move || Some(t.published().to_string())), None);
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
    fn t_r2_16_takes_registrations_when_open() {
        // S21: the server passes each request to the core and answers with it.
        let t = Arc::new(Mutex::new(Tournament::new("Open", System::Swiss, 3)));
        let kept = t.clone();
        let registration = Arc::new(Registration {
            answer: Box::new(move |r| kept.lock().unwrap().answer(r, "2027-01-09T10:00:00", "seed").map_err(|e| e.code())),
            lookup: Box::new(|id| (id == 8600123).then(|| json!({ "name": "Example, Zhang", "rating": 2412 }))),
            writes: Mutex::default(),
        });
        let server = start(Arc::new(|| None), Some(registration));
        let send = |path: &str, kind: &str, body: &str| {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port)).unwrap();
            write!(stream, "POST {path} HTTP/1.1\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let mut reply = String::new();
            stream.read_to_string(&mut reply).unwrap();
            reply
        };
        assert!(get(server.port, "/register?t=abc").starts_with("HTTP/1.1 200"));
        assert!(get(server.port, "/register/lookup?fideId=8600123").contains("2412"));
        assert!(get(server.port, "/register/lookup?fideId=1").starts_with("HTTP/1.1 404"));
        // One player, as apps send it, and the page's list.
        let one = r#"{"name":"Li, Wei","birth":"1990","sex":"m","federation":"CHN","contact":"a@example.com"}"#;
        assert!(send("/register", "application/json", one).starts_with("HTTP/1.1 200"));
        assert!(send("/register", "text/plain", one).starts_with("HTTP/1.1 400"));
        assert!(send("/register/ask", "application/json", r#"{"do":"seekers"}"#).starts_with("HTTP/1.1 200"));
        let spec = get(server.port, "/register/form.json");
        assert!(spec.contains("\"open-pairing.form\"") && spec.contains("\"birth\":\"required\""));
        // A refusal says why.
        assert!(send("/register", "application/json", r#"{"name":"Second"}"#).ends_with("missingField"));
        assert_eq!(t.lock().unwrap().registrations.len(), 1);
    }
}
