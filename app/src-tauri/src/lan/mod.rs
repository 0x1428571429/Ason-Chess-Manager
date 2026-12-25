//! The local network mode (S28 R16): switching it on, the check before it, and
//! the table codes.

use std::{net::Ipv4Addr, process::Command, sync::Arc};

use op_core::phone::{
    network::{self, Adapter, Firewall},
    Action, Row, Settings,
};
use op_core::Tournament;
use serde::Serialize;
use tauri::{Manager, State};

use crate::{qr, share, Reply, Store};

mod members;
mod routes;
pub use routes::{limit, Book, Desk, Reply as PhoneReply, SCREEN_PAGE};
#[cfg(test)]
mod tests;

/// An event of the store, found by its number so that deleting another one
/// does not hand its phones to a neighbour.
struct Event {
    app: tauri::AppHandle,
    id: String,
}

impl Event {
    fn index(&self) -> Result<usize, String> {
        let all = self.app.state::<Store>().events()?;
        all.iter().position(|t| t.id == self.id).ok_or_else(|| "noSuchEntry".to_owned())
    }
}

impl Book for Event {
    fn read(&self) -> Result<Tournament, String> {
        self.app.state::<Store>().read(self.index()?, Tournament::clone)
    }

    fn take(&self, change: &mut dyn FnMut(&mut Tournament) -> bool) -> Result<(), String> {
        self.app.state::<Store>().take(self.index()?, |t| ((), change(t)))
    }
}

/// What the screen needs to know while the mode is on.
#[derive(Serialize)]
pub struct Status {
    url: String,
    devices: usize,
}

fn desk(app: &tauri::AppHandle) -> Result<Option<Arc<Desk>>, String> {
    Ok(app.state::<share::Sharing>().routes.phone.lock().map_err(|e| e.to_string())?.clone())
}

/// The server's address with the computer's chosen one in place of its own.
fn address_of(url: &str, address: Option<Ipv4Addr>) -> String {
    let port = url.trim_end_matches('/').rsplit(':').next().unwrap_or_default();
    address.map_or_else(|| url.to_owned(), |a| format!("http://{a}:{port}/"))
}

#[derive(Default)]
pub struct Chosen(pub std::sync::Mutex<Option<Ipv4Addr>>);

/// Switches the local network mode on for one event, or off.
#[tauri::command(async)]
pub fn set_lan(app: tauri::AppHandle, index: Option<usize>, address: Option<Ipv4Addr>) -> Result<Option<Status>, String> {
    let sharing = app.state::<share::Sharing>();
    *app.state::<Chosen>().0.lock().map_err(|e| e.to_string())? = address;
    let next = match index {
        None => None,
        Some(index) => {
            let id = app.state::<Store>().read(index, |t| t.id.clone())?;
            Some(Arc::new(Desk::new(Box::new(Event { app: app.clone(), id }))))
        }
    };
    *sharing.routes.phone.lock().map_err(|e| e.to_string())? = next;
    sharing.settle()?;
    lan_status(app)
}

#[tauri::command(async)]
pub fn lan_status(app: tauri::AppHandle) -> Result<Option<Status>, String> {
    let Some(desk) = desk(&app)? else { return Ok(None) };
    let chosen = *app.state::<Chosen>().0.lock().map_err(|e| e.to_string())?;
    let url = app.state::<share::Sharing>().settle()?;
    Ok(url.map(|url| Status { url: address_of(&url, chosen), devices: desk.devices() }))
}

/// A table of the round and the address its code opens.
#[derive(Serialize)]
pub struct Card {
    number: u32,
    white: String,
    black: String,
    url: String,
    qr: String,
}

#[tauri::command(async)]
pub fn table_cards(app: tauri::AppHandle, store: State<Store>, index: usize) -> Result<Vec<Card>, String> {
    let (Some(desk), Some(status)) = (desk(&app)?, lan_status(app.clone())?) else { return Ok(Vec::new()) };
    let t = store.read(index, Tournament::clone)?;
    let name = |n: u32| t.players.get(n as usize - 1).map_or_else(String::new, |p| p.name.clone());
    desk.table_codes()?
        .into_iter()
        .map(|(table, code)| {
            let url = format!("{}r#t={code}", status.url);
            let number = t.rounds.get(table.round as usize - 1).map_or(0, |r| r.board_number(table.board as usize));
            Ok(Card { number, white: name(table.white), black: name(table.black), qr: qr::svg(&url)?, url })
        })
        .collect()
}

fn run(program: &str, args: &[&str]) -> String {
    Command::new(program).args(args).output().map_or_else(|_| String::new(), |o| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn system_adapters() -> Vec<Adapter> {
    if cfg!(target_os = "macos") {
        let wifi = network::mac_wifi(&run("/usr/sbin/networksetup", &["-listallhardwareports"]));
        network::adapters(&run("/sbin/ifconfig", &["-a"]), &wifi)
    } else if cfg!(target_os = "linux") {
        network::adapters(&run("ip", &["-4", "-o", "addr"]), &[])
    } else {
        // Windows names its adapters in the system's language: only the one the
        // system would use is offered.
        let route = share::local_address().ok();
        route.and_then(|a| a.to_string().parse().ok()).map_or_else(Vec::new, |address| {
            vec![Adapter { name: String::new(), address, link: network::Link::Other }]
        })
    }
}

/// Read only: the firewall is never changed from here.
fn system_firewall() -> Firewall {
    if !cfg!(target_os = "macos") {
        return Firewall::Unknown;
    }
    const TOOL: &str = "/usr/libexec/ApplicationFirewall/socketfilterfw";
    let app = std::env::current_exe().ok().and_then(|p| p.to_str().map(str::to_owned)).unwrap_or_default();
    network::mac_firewall(&run(TOOL, &["--getglobalstate"]), &run(TOOL, &["--getappblocked", &app]))
}

#[derive(Serialize)]
pub struct Check {
    adapters: Vec<Adapter>,
    preferred: Option<Ipv4Addr>,
    firewall: Firewall,
    port: u16,
}

#[tauri::command(async)]
pub fn lan_check() -> Check {
    let adapters = system_adapters();
    let route = share::local_address().ok().and_then(|a| a.to_string().parse().ok());
    Check { preferred: network::preferred(&adapters, route), adapters, firewall: system_firewall(), port: share::PORT }
}

#[tauri::command(async)]
pub fn set_phone(store: State<Store>, index: usize, settings: Settings) -> Result<Vec<op_core::View>, String> {
    store.mark(index, |t| t.set_phone(settings))?;
    store.views()
}

#[tauri::command(async)]
pub fn phone_queue(store: State<Store>, index: usize) -> Result<Vec<Row>, String> {
    store.read(index, Tournament::phone_queue)
}

#[tauri::command(async)]
pub fn phone_act(store: State<Store>, index: usize, action: Action) -> Reply {
    store.edit(index, |t| t.phone_act(action))
}
