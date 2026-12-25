//! What the arbiter's office keeps about an event beyond the play itself: what
//! the reports need (S18) and where the event has been sent (S17). No secret is
//! ever kept here: the file may be passed on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Tournament;

pub mod quality;

/// The tag of the pairing engine in `Cargo.toml`; a test keeps the two alike.
pub const ENGINE: &str = "0.5.0";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Office {
    /// One of the built-in examples (S32): never published.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sample: bool,
    /// The number FIDE gave the event.
    pub fide_event: String,
    pub rated_fide: Option<bool>,
    pub rated_national: Option<bool>,
    pub online: Online,
    /// The number chess-results gave, and the event it was given to.
    pub chess_results: String,
    pub chess_results_for: String,
    /// The program and pairing engine each round was paired with.
    pub round_versions: BTreeMap<u32, Version>,
    /// What the data checks were told (S34).
    #[serde(skip_serializing_if = "quality::State::is_default")]
    pub quality: quality::State,
}

impl Office {
    pub fn is_default(&self) -> bool {
        *self == Office::default()
    }
}

/// The publication in the AsonChess app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Online {
    pub number: String,
    /// The internal id the number belongs to: a copy of the event has another
    /// id, and so no number.
    pub bound: String,
    /// Sent after every change rather than on the button.
    pub auto: bool,
    pub birth_year: bool,
    /// Under 18: the surname and the first letter of the given name.
    pub minor_initials: bool,
    /// The Chinese name with the Latin one beside it (S33).
    pub both_names: bool,
    /// Notifications are asked for (S30): off until the organiser says so.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub notify_on: bool,
    /// The kinds of message switched off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notify_off: Vec<crate::online::notify::Kind>,
}


#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub program: String,
    pub engine: String,
}

impl Tournament {
    /// Called after a round has been paired.
    pub fn note_versions(&mut self) {
        let now = Version { program: env!("CARGO_PKG_VERSION").to_owned(), engine: ENGINE.to_owned() };
        let paired = self.rounds.len() as u32;
        self.office.round_versions.retain(|&round, _| round <= paired);
        if paired > 0 {
            self.office.round_versions.entry(paired).or_insert(now);
        }
    }

    /// Whether rating figures are of any use for this event.
    pub fn rated_event(&self) -> bool {
        self.office.rated_fide != Some(false) || self.office.rated_national == Some(true)
    }
}
