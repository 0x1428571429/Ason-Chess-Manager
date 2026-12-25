//! Publication (S17). `client` is this program's side; `service` stands in for
//! the publish service, which does not exist yet.

pub mod chess_results;
mod client;
mod client_notify;
mod publication;
pub mod notify;

pub mod push;
pub mod service;
pub mod snapshot;
pub mod title;

pub use client::{Call, Client, Site};
pub use client_notify::Ask;
pub use publication::FORMAT;

use std::sync::Mutex;

/// One for the process: the desktop commands and the web build both use it.
pub static CLIENT: Mutex<Option<Client>> = Mutex::new(None);

/// Runs one call on the shared client. A call may set the event's publication
/// number, so the caller keeps the event.
pub fn call(t: &mut crate::Tournament, call: Call) -> serde_json::Value {
    let mut held = CLIENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    held.get_or_insert_with(Client::default).run(t, call)
}
