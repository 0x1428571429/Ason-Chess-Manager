//! What an event looks like when it is published for the phone app: the data
//! ([`event`]) and the sealed file it travels in ([`seal`]). The same file is
//! put on the web, shared as a file and served on the local network.
//! Described in `docs/event-format.md`.

pub mod event;
pub mod list;
pub mod record;
pub mod seal;

#[cfg(test)]
mod samples;
