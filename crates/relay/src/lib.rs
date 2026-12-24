//! Passes on an event that another computer on the local network publishes, so
//! that phones still get it when that computer is gone. The files are handed
//! out as they came: no key is needed, and none could be changed unnoticed.

use std::{
    fs,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

const CONNECTIONS: usize = 64;
const EVERY: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(3);
/// Far more than the largest event takes.
const LARGEST: usize = 4 * 1024 * 1024;

/// The event and the computer named by `chess://event/{id}?lan={address}`.
/// Only addresses of a private network: a code must not make this computer
/// call on others.
pub fn parse(code: &str) -> Option<(String, SocketAddr)> {
    let (id, address) = code.trim().strip_prefix("chess://event/")?.split_once("?lan=")?;
    let address: SocketAddr = address.parse().ok()?;
    let IpAddr::V4(ip) = address.ip() else { return None };
    (valid_id(id) && (ip.is_private() || ip.is_link_local())).then(|| (id.to_owned(), address))
}

fn looks_sealed(file: &[u8]) -> bool {
    file.starts_with(b"ASEV")
}

pub fn fetch(address: SocketAddr, id: &str) -> io::Result<Vec<u8>> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let started = Instant::now();
    let mut stream = TcpStream::connect_timeout(&address, PATIENCE)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    // In one piece: some servers answer whatever arrived first.
    let request = format!("GET /v1/events/{id} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())?;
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
    if !(head.starts_with("http/1.1 200") || head.starts_with("http/1.0 200")) || length != Some(file.len()) || !looks_sealed(&file) {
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

/// The same rule as the Manager's (`op_publish::event::valid_id`), which its
/// tests hold this to: a letter, then 15 to 63 letters or digits.
fn valid_id(id: &str) -> bool {
    (16..=64).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// An event followed from another computer, and the latest copy of its file.
pub struct Follow {
    file: Arc<Mutex<Arc<Vec<u8>>>>,
    /// Whether the other computer answered the last time.
    live: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Follow {
    /// With the other computer gone, the copy kept here from before will do.
    /// `None` when there is neither.
    pub fn start(id: &str, from: SocketAddr, dir: &Path) -> io::Result<Option<Self>> {
        let path: PathBuf = dir.join(format!("{id}.asonevent"));
        let first = fetch(from, id);
        let live = Arc::new(AtomicBool::new(first.is_ok()));
        let file = match first {
            Ok(file) => {
                keep(&path, &file)?;
                file
            }
            Err(_) => match fs::read(&path).ok().filter(|f| looks_sealed(f)) {
                Some(file) => file,
                None => return Ok(None),
            },
        };
        let held = Arc::new(Mutex::new(Arc::new(file)));
        let stop = Arc::new(AtomicBool::new(false));
        let (file, answered, stopped, asked) = (held.clone(), live.clone(), stop.clone(), id.to_owned());
        thread::spawn(move || loop {
            thread::sleep(EVERY);
            if stopped.load(Ordering::SeqCst) {
                break;
            }
            let found = fetch(from, &asked);
            answered.store(found.is_ok(), Ordering::SeqCst);
            let Ok(new) = found else { continue };
            let Ok(mut file) = file.lock() else { break };
            if **file != new {
                // Phones get it even if the disk is full.
                let _ = keep(&path, &new);
                *file = Arc::new(new);
            }
        });
        Ok(Some(Follow { file: held, live, stop }))
    }

    /// The copy as it is now, for whoever hands it out.
    pub fn file(&self) -> Arc<Mutex<Arc<Vec<u8>>>> {
        self.file.clone()
    }

    pub fn live(&self) -> bool {
        self.live.load(Ordering::SeqCst)
    }
}

impl Drop for Follow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// The address other devices reach this computer at. Connecting a UDP socket
/// sends nothing; it only asks the system which interface it would use.
pub fn local_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
    Ok(socket.local_addr()?.ip())
}

/// Hands the copy out to phones, and to the next computer that wants to help,
/// until the program ends.
pub fn serve(listener: TcpListener, id: String, file: Arc<Mutex<Arc<Vec<u8>>>>) {
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        if open.fetch_add(1, Ordering::SeqCst) >= CONNECTIONS {
            open.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let (id, file, open) = (id.clone(), file.clone(), open.clone());
        thread::spawn(move || {
            let _ = answer(stream, &id, &file);
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// One thing only: this event's file.
fn answer(mut stream: TcpStream, id: &str, file: &Mutex<Arc<Vec<u8>>>) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE * 3))?;
    let started = Instant::now();
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut chunk)?;
        if read == 0 || request.len() > 8192 || started.elapsed() > PATIENCE * 3 {
            return Ok(());
        }
        request.extend_from_slice(&chunk[..read]);
    }
    let head = String::from_utf8_lossy(&request);
    let mut words = head.split_whitespace();
    let found = words.next() == Some("GET") && words.next().and_then(|p| p.strip_prefix("/v1/events/")) == Some(id);
    let body = if found { file.lock().map(|f| f.clone()).unwrap_or_default() } else { Arc::default() };
    let status = if found { "200 OK" } else { "404 Not Found" };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghjkmnpqrs";

    /// The program on its own: what it takes, what it hands out, what it refuses.
    #[test]
    fn follows_a_computer_and_hands_the_file_on() {
        let dir = std::env::temp_dir().join(format!("op-relay-alone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let listen = || {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let at = listener.local_addr().unwrap();
            (listener, at)
        };
        let (first, from) = listen();
        let origin = Arc::new(Mutex::new(Arc::new(b"ASEV one".to_vec())));
        thread::spawn(move || serve(first, ID.into(), origin));

        let follow = Follow::start(ID, from, &dir).unwrap().unwrap();
        assert!(follow.live());
        let (second, here) = listen();
        let file = follow.file();
        thread::spawn(move || serve(second, ID.into(), file));
        assert_eq!(fetch(here, ID).unwrap(), b"ASEV one");
        assert!(fetch(here, "abcdefghjkmnpqrt").is_err());
        assert_eq!(fs::read(dir.join(format!("{ID}.asonevent"))).unwrap(), b"ASEV one");
        assert!(Follow::start("abcdefghjkmnpqrt", from, &dir).unwrap().is_none());
    }

    /// A plain file server can stand in for the first computer.
    #[test]
    fn an_answer_in_the_older_form_is_taken() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 8\r\n\r\nASEV one");
        });
        assert_eq!(fetch(address, ID).unwrap(), b"ASEV one");
    }
}
