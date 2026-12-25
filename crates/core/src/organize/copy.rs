//! S11 sections 1 and 2: the settings of an event as a template, and copies.

use serde::Deserialize;

use crate::adjust::Desk;
use crate::{Error, Info, Player, Tournament};

/// Which settings a template takes along. The system, the rounds and the cycles
/// always go; print layouts and screen presets are the app's own.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Parts {
    /// Event details, the form, the card, categories and prizes.
    pub event: bool,
    /// Byes, numbering, acceleration and who is kept apart.
    pub pairing: bool,
    /// Scoring, tie-breaks, ranking and ratings.
    pub ties: bool,
}

impl Default for Parts {
    fn default() -> Self {
        Parts { event: true, pairing: true, ties: true }
    }
}

/// The settings alone: no name, players, games, dates or publishing number.
pub fn settings(t: &Tournament, parts: Parts) -> Tournament {
    let mut out = Tournament { system: t.system, rounds_planned: t.rounds_planned, cycles: t.cycles.max(1), ..Tournament::default() };
    if parts.event {
        out.info = Info { start_date: String::new(), end_date: String::new(), round_dates: String::new(), ..t.info.clone() };
        out.form = t.form.clone();
        out.form.deadline = String::new();
        out.card = t.card.clone();
        out.card.svg = String::new();
        out.categories = t.categories.clone();
        out.prize_table = t.prize_table.clone();
    }
    if parts.pairing {
        out.bye_rules = t.bye_rules.clone();
        out.numbering = t.numbering.clone();
        out.protect_club = t.protect_club;
        out.accelerated = t.accelerated;
        out.black_first = t.black_first;
        // Pairs and boards named by starting number are the players', not the event's.
        out.desk = Desk {
            casual: t.desk.casual,
            avoid_tags: t.desk.avoid_tags,
            tag_rules: t.desk.tag_rules.clone(),
            club_rounds: t.desk.club_rounds,
            avoid_by: t.desk.avoid_by.clone(),
            ..Desk::default()
        };
    }
    if parts.ties {
        out.tie_breaks = t.tie_breaks.clone();
        out.scoring = t.scoring.clone();
        out.ranking = t.ranking.clone();
        out.rating_rules = t.rating_rules.clone();
        out.rate_special = t.rate_special;
    }
    out
}

/// A new event with a template's settings. The template is someone's file, so
/// only what a template may hold is taken from it.
pub fn create(all: &mut Vec<Tournament>, name: &str, template: &Tournament) -> Result<(), Error> {
    if name.trim().is_empty() {
        return Err(Error::EmptyName);
    }
    let mut made = settings(template, Parts::default());
    made.name = name.trim().to_owned();
    all.push(made);
    Ok(())
}

/// A copy of the event at `index`: its settings, its players if asked for, and
/// their games only if asked for too.
pub fn copy(all: &mut Vec<Tournament>, index: usize, name: &str, players: bool, results: bool) -> Result<(), Error> {
    let t = all.get(index).ok_or(Error::NoSuchEntry)?;
    if name.trim().is_empty() {
        return Err(Error::EmptyName);
    }
    let mut made = if players && results {
        t.clone()
    } else {
        let mut made = settings(t, Parts::default());
        made.info = t.info.clone();
        made.group = t.group.clone();
        if players {
            made.desk = Desk {
                presets: Default::default(),
                engine: Default::default(),
                published: Default::default(),
                log: Default::default(),
                acceleration_stopped: None,
                group_a: None,
                ..t.desk.clone()
            };
            made.players = t.players.iter().map(fresh_entry).collect();
            made.registrations = t.registrations.clone();
            made.rank_players();
        }
        made
    };
    // No number of its own yet, so publishing gives it a new one.
    made.id = String::new();
    made.office.online = Default::default();
    made.archived = false;
    made.trashed = None;
    made.cancelled = false;
    made.name = name.trim().to_owned();
    // What was waved through belongs to the original; its schedule is what a new start date moves (S34 P07).
    made.office.quality = crate::office::quality::State {
        schedule_from: Some((made.info.start_date.clone(), made.info.round_dates.clone())),
        ..Default::default()
    };
    all.push(made);
    Ok(())
}

/// The player as they were before this event began.
pub(super) fn fresh_entry(p: &Player) -> Player {
    Player {
        withdrawn_from_round: None,
        entered_at_round: 0,
        requested: Default::default(),
        request_notes: Default::default(),
        paid: false,
        present: false,
        signup: None,
        reference: String::new(),
        rank_correction: None,
        playoff_points: None,
        ..p.clone()
    }
}
