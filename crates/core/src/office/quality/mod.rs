//! S34: data that would show the wrong person or the wrong event downstream is
//! caught where it is made. Only facts here: the interface puts them into words.

mod actions;
mod encoding;
pub(crate) mod fields;
mod games;
mod event;
mod exits;
mod players;
pub mod text;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::online::snapshot::Snapshot;
use crate::ratings::Library;
use crate::{Player, Tournament};

pub use actions::{fill_sections, Act};
pub use exits::{draft, findings, hub, Hub};
pub use fields::{federation_known, title_code};
pub(crate) use players::{consented, minor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// The exit stays closed until it is put right.
    Must,
    Should,
    Note,
}

/// Where a finding is shown: beside the field, before publication, before the
/// next round is paired.
pub const ENTRY: &str = "entry";
pub const PUBLISH: &str = "publish";
pub const PAIRING: &str = "pairing";
/// Before the TRF file and the report to FIDE.
pub const EXPORT: &str = "export";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// "p01" to "p52", "q45", "q45one", "q46".
    pub id: &'static str,
    pub level: Level,
    pub when: Vec<&'static str>,
    pub params: Map<String, Value>,
    /// Starting numbers.
    pub players: Vec<u32>,
    /// What "ignore for this event" records, one for each object.
    pub keys: Vec<String>,
}

/// What is kept with the event.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    /// Findings waved through for this event, object by object.
    pub ignored: BTreeSet<String>,
    /// The organiser marked the event as over, or said a play-off follows.
    pub finished: bool,
    pub playoff: bool,
    /// Tells the groups of one occasion apart where their titles are alike.
    pub section: String,
    /// Contacts and prize money taken out of the title.
    pub notice: String,
    /// "practice", "class" or "test": not to be put online (P52). Empty is a
    /// real event.
    pub kind: String,
    /// Two people play each game (Q46).
    pub pairs: bool,
    /// Findings the organiser holds to be more serious than usual.
    pub raised: BTreeMap<String, Level>,
    /// What the codes of the group column stand for (P49).
    pub group_notes: BTreeMap<String, String>,
    /// Published results that were changed, with the reason given.
    pub corrections: Vec<crate::online::snapshot::Correction>,
    /// The start date and round dates of the event this one was copied from.
    pub schedule_from: Option<(String, String)>,
    /// The old start date and the days the schedule was moved by.
    pub shifted: Option<(String, i64)>,
}

impl State {
    pub fn is_default(&self) -> bool {
        *self == State::default()
    }
}

/// Another event of the same file.
#[derive(Debug, Clone)]
pub struct Peer {
    pub name: String,
    pub occasion: String,
    pub section: String,
}

/// What the event does not say itself.
#[derive(Default)]
pub struct Context<'a> {
    /// `yyyy-mm-dd`.
    pub today: String,
    /// Every event of the file, this one included.
    pub peers: Vec<Peer>,
    pub lists: Option<&'a Library>,
    /// What is online under this event's own number.
    pub own: Option<Snapshot>,
    /// The account's other events online, by number.
    pub others: Vec<(String, Snapshot)>,
}

pub(crate) struct Found(Vec<Finding>);

impl Found {
    fn add(&mut self, id: &'static str, level: Level, when: &[&'static str], params: Value, players: Vec<u32>, keys: Vec<String>) {
        let params = match params {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        self.0.push(Finding { id, level, when: when.to_vec(), params, players, keys });
    }
}

/// Who a player is for "ignore", whatever their starting number becomes.
pub(crate) fn token(p: &Player) -> String {
    match p.fide_id.filter(|&id| id > 0) {
        Some(id) => id.to_string(),
        None => format!("{}|{}", p.name, p.birth),
    }
}

impl Tournament {
    /// Everything worth saying about the data, in the order of the prompts.
    pub fn quality(&self, context: &Context) -> Vec<Finding> {
        let mut found = Found(Vec::new());
        self.event_findings(context, &mut found);
        self.player_findings(context, &mut found);
        self.field_findings(&mut found);
        self.game_findings(&mut found);
        let mut all = found.0;
        // A level can only go up: `Must` is the smallest.
        for f in &mut all {
            if let Some(&level) = self.office.quality.raised.get(f.id) {
                f.level = if (level as u8) < f.level as u8 { level } else { f.level };
            }
        }
        // Ratings, birth years and sexes are asked for before round 1 only.
        if !self.rounds.is_empty() {
            for f in all.iter_mut().filter(|f| matches!(f.id, "p30" | "p34" | "p35")) {
                f.when.retain(|w| *w != PAIRING);
            }
        }
        all.retain(|f| f.level != Level::Should || f.keys.iter().any(|k| !self.office.quality.ignored.contains(k)));
        all.sort_by_key(|f| (f.level as u8, f.id));
        all
    }

    /// The title as it is published: the group's name follows where one is set.
    pub fn public_title(&self) -> String {
        match self.office.quality.section.trim() {
            "" => self.name.clone(),
            section => format!("{} {section}", self.name),
        }
    }
}
