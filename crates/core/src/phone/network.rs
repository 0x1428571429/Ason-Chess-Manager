//! The check before phones are let in (S28 R16): which of the computer's
//! addresses a phone should use, and what the organizer is told.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    Wifi,
    Wired,
    Virtual,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    pub name: String,
    pub address: Ipv4Addr,
    pub link: Link,
}

/// What a name says about an adapter, on the three desktop systems.
pub fn link_of(name: &str) -> Link {
    let name = name.to_ascii_lowercase();
    let starts = |all: &[&str]| all.iter().any(|p| name.starts_with(p));
    let has = |all: &[&str]| all.iter().any(|p| name.contains(p));
    if starts(&["utun", "tun", "tap", "bridge", "docker", "veth", "virbr", "vmnet", "vboxnet", "awdl", "llw", "wg"]) || has(&["virtual", "vethernet", "vpn"]) {
        Link::Virtual
    } else if starts(&["wl"]) || has(&["wi-fi", "wifi", "wlan", "wireless"]) {
        Link::Wifi
    } else if starts(&["eth", "enp", "eno"]) || has(&["ethernet"]) {
        Link::Wired
    } else {
        Link::Other
    }
}

/// The wifi adapter first; then the one the system would send through; then
/// whatever is not virtual. `adapters` hold no loopback address.
pub fn preferred(adapters: &[Adapter], route: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    let real = || adapters.iter().filter(|a| a.link != Link::Virtual);
    let on_route = |a: &&Adapter| Some(a.address) == route;
    real()
        .filter(|a| a.link == Link::Wifi)
        .find(on_route)
        .or_else(|| real().find(|a| a.link == Link::Wifi))
        .or_else(|| real().find(on_route))
        .or_else(|| real().find(|a| a.address.is_private()))
        .or_else(|| adapters.first())
        .map(|a| a.address)
}

/// The IPv4 addresses `ifconfig -a` or `ip -4 -o addr` list, loopback and
/// downed adapters left out. `wifi` names the adapters known to be wireless.
pub fn adapters(text: &str, wifi: &[String]) -> Vec<Adapter> {
    let mut name = String::new();
    let mut up = true;
    let mut out = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        // "en0: flags=8863<UP,…>" opens a block; "2: eth0    inet 10.0.0.5/24 …" is one line.
        let numbered = words.first().is_some_and(|w| w.ends_with(':') && w.trim_end_matches(':').parse::<u32>().is_ok());
        if numbered {
            (name, up) = (words.get(1).copied().unwrap_or("").to_owned(), true);
        } else if !line.starts_with([' ', '\t']) {
            if let Some((first, rest)) = line.split_once(": ") {
                (name, up) = (first.to_owned(), rest.contains("<UP") || rest.contains(",UP"));
            }
        }
        let address = words.iter().position(|&w| w == "inet").and_then(|i| words.get(i + 1));
        let Some(address) = address.and_then(|a| a.split('/').next()?.parse::<Ipv4Addr>().ok()) else { continue };
        if up && !address.is_loopback() && !address.is_link_local() {
            let link = if wifi.contains(&name) { Link::Wifi } else { link_of(&name) };
            out.push(Adapter { name: name.clone(), address, link });
        }
    }
    out
}

/// The devices `networksetup -listallhardwareports` calls Wi-Fi.
pub fn mac_wifi(text: &str) -> Vec<String> {
    let mut wireless = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(port) = line.strip_prefix("Hardware Port: ") {
            wireless = port.contains("Wi-Fi") || port.contains("AirPort");
        } else if let Some(device) = line.strip_prefix("Device: ").filter(|_| wireless) {
            out.push(device.trim().to_owned());
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Firewall {
    Open,
    Blocked,
    Unknown,
}

/// From what macOS's `socketfilterfw` answers about the firewall and this app.
pub fn mac_firewall(state: &str, app: &str) -> Firewall {
    let (state, app) = (state.to_ascii_lowercase(), app.to_ascii_lowercase());
    if state.contains("disabled") {
        Firewall::Open
    } else if app.contains("blocked") {
        Firewall::Blocked
    } else if app.contains("permitted") {
        Firewall::Open
    } else {
        Firewall::Unknown
    }
}
