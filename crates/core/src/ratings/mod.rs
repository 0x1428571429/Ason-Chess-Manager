//! Rating lists (S08): reading them, keeping their versions, searching them and
//! bringing the players of an event up to date. Everything here works on bytes
//! and dates handed in, so the desktop app and the web builds behave the same.

mod commands;
mod entering;
mod fide;
mod library;
mod national;
mod notices;
mod refresh;
mod search;
mod similar;
mod table;
pub(crate) mod unzip;

pub use commands::{Edit, Manage, Query, Upload};
pub use entering::Filter;
pub use library::{Library, Meta, Origin, Version, FIDE, KEPT};
pub use national::{preview, Field, Mapping, Preview};
pub use notices::{Excess, Server};
pub use refresh::{Choice, Doubt, FieldChange, Reason, Refresh, Row, Update};
pub use similar::{Candidate, Similar};
pub use table::Table;

use serde::{Deserialize, Serialize};

use crate::Player;

/// One person of one list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub fide_id: Option<u64>,
    pub national_id: String,
    pub name: String,
    /// The name in Latin letters when `name` is Chinese.
    pub latin_name: String,
    pub federation: String,
    pub sex: String,
    pub title: String,
    pub standard: Option<u32>,
    pub rapid: Option<u32>,
    pub blitz: Option<u32>,
    pub k: Option<u32>,
    pub rapid_k: Option<u32>,
    pub blitz_k: Option<u32>,
    pub birth: String,
    pub club: String,
    /// The list it was found in; empty until then.
    pub source: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RatingKind {
    #[default]
    Standard,
    Rapid,
    Blitz,
}

/// Which rating an event is played on (S08), and what it was last updated from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RatingRules {
    pub kind: RatingKind,
    /// "FIDE 2026-12"; empty while no list has been used.
    pub version: String,
    /// A rapid or blitz event sorts someone without that rating by the
    /// standard one; off, as Swiss-Manager has it (R37).
    pub standard_fallback: bool,
    /// Every update of the players from a list, oldest first.
    pub updates: Vec<Update>,
}

impl RatingRules {
    pub(crate) fn is_default(&self) -> bool {
        *self == RatingRules::default()
    }
}

impl Entry {
    /// The rating of this kind, with no stand-in: a player without one has none.
    pub fn rating(&self, kind: RatingKind) -> Option<u32> {
        match kind {
            RatingKind::Standard => self.standard,
            RatingKind::Rapid => self.rapid,
            RatingKind::Blitz => self.blitz,
        }
    }

    pub fn k_of(&self, kind: RatingKind) -> Option<u32> {
        match kind {
            RatingKind::Standard => self.k,
            RatingKind::Rapid => self.rapid_k,
            RatingKind::Blitz => self.blitz_k,
        }
    }

    pub fn player(&self, kind: RatingKind) -> Player {
        Player {
            name: self.name.clone(),
            latin_name: self.latin_name.clone(),
            rating: self.rating(kind),
            standard_rating: self.standard.filter(|_| kind != RatingKind::Standard),
            k: self.k_of(kind),
            fide_id: self.fide_id,
            national_id: self.national_id.clone(),
            title: self.title.clone(),
            federation: self.federation.clone(),
            birth: self.birth.clone(),
            sex: self.sex.clone(),
            club: self.club.clone(),
            ..Player::default()
        }
    }
}
