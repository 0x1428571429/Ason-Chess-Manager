//! S21: online registration, fees and check-in. The program records what is owed
//! and what the organizer (or the organizer's payment service) says was paid;
//! it never takes or moves money.

use serde::{Deserialize, Serialize};

use crate::{Player, Tournament};

mod desk;
mod intake;
mod public;
mod seekers;
mod time;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_flow;

pub use desk::{Action, Mailer, Notice, Scan, Verdict, NO_SHOW};
pub use intake::{Context, Entrant, Receipt, Submission, Ticket};
pub use public::{lookup, Request, Summary};
pub use seekers::{Invite, Seeker};
pub(crate) use time::minor;
pub use time::{seconds, stamp};

/// The organizer's own rules for taking entries; see the invitation tab.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rules {
    /// A full event refuses instead of keeping a waiting list.
    pub no_waitlist: bool,
    /// Minutes an unpaid online entry keeps its place; 0 is for good. Unset: 30.
    pub hold_minutes: Option<u32>,
    /// The entry fee in hundredths of the currency unit; 0 is free.
    pub fee_cents: u64,
    pub extras: Vec<Extra>,
    /// Taken off from the second player of one contact on.
    pub family_off_cents: u64,
    pub family_off_percent: u32,
    /// Holders of a FIDE title pay no entry fee.
    pub titled_free: bool,
    /// The last day of the early price, `YYYY-MM-DD`.
    pub early_until: String,
    pub early_off_cents: u64,
    /// A payment does not confirm the entry by itself.
    pub confirm_manually: bool,
    /// When round 1 starts, `YYYY-MM-DDTHH:MM`.
    pub first_round_at: String,
    /// Check-in closes this long before round 1. Unset: 30.
    pub check_in_minutes: Option<u32>,
    /// A confirmation from afar counts as checked in; otherwise only being there does.
    pub remote_counts: bool,
    /// Players without a team may list themselves (team events).
    pub team_seekers: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    pub label: String,
    pub cents: u64,
}

impl Rules {
    pub fn is_default(&self) -> bool {
        *self == Rules::default()
    }

    pub(crate) fn tidy(&mut self) {
        self.extras.truncate(5);
        for extra in &mut self.extras {
            extra.label = crate::form::short(&extra.label);
        }
        self.extras.retain(|e| !e.label.is_empty());
        self.family_off_percent = self.family_off_percent.min(100);
        self.early_until = crate::form::short(&self.early_until);
        self.first_round_at = crate::form::short(&self.first_round_at);
    }

    pub fn hold(&self) -> u32 {
        self.hold_minutes.unwrap_or(30)
    }

    /// Seconds (see `seconds`) at which check-in closes, when round 1 has a time.
    pub fn check_in_closes(&self) -> Option<i64> {
        Some(seconds(&self.first_round_at)? - i64::from(self.check_in_minutes.unwrap_or(30)) * 60)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    #[default]
    Online,
    Onsite,
    Import,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pay {
    #[default]
    Free,
    Unpaid,
    /// The payment service's notice failed; the organizer looks and marks it.
    Pending,
    Paid,
    Refunded,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mail {
    #[default]
    None,
    Sent,
    Undelivered,
}

/// What a player asked to change online; applied only when the arbiter says so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub group: Option<String>,
    pub club: Option<String>,
    pub contact: Option<String>,
    pub withdraw: bool,
}

/// What belongs to a registration besides the player. Never published.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Signup {
    /// The registration number shown to the player.
    pub number: u32,
    /// The secret in the player's status link and check-in code.
    pub token: String,
    /// `YYYY-MM-DDTHH:MM:SS` on the arbiter's clock.
    pub at: String,
    pub origin: Origin,
    /// The number of the first player sent in together with this one.
    pub order: u32,
    pub guardian: String,
    pub guardian_consent: bool,
    pub minor: bool,
    pub waiting: bool,
    pub held: bool,
    pub confirmed: bool,
    pub pay: Pay,
    pub due_cents: u64,
    pub paid_cents: u64,
    pub refunded_cents: u64,
    pub extras: Vec<String>,
    pub mail: Mail,
    /// Said from afar that they are coming.
    pub remote_at: String,
    /// Seen at the venue.
    pub arrived_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
}

/// What the registrations need that belongs to no single one of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intake {
    pub last_number: u32,
    pub seekers: Vec<Seeker>,
}

impl Intake {
    pub fn is_default(&self) -> bool {
        *self == Intake::default()
    }
}

impl Tournament {
    /// Unpaid for longer than the hold: the place is free again. A payment that
    /// arrives late takes it back.
    pub fn expired(&self, player: &Player, now: &str) -> bool {
        let hold = i64::from(self.form.rules.hold()) * 60;
        // Without an online way to pay, nothing could stop the clock.
        if hold == 0 || self.form.pay_link.is_empty() {
            return false;
        }
        player.signup.as_ref().is_some_and(|s| {
            s.pay == Pay::Unpaid && s.origin == Origin::Online && !s.waiting
                && matches!((seconds(&s.at), seconds(now)), (Some(at), Some(now)) if now >= at + hold)
        })
    }

    fn queued(player: &Player) -> bool {
        player.signup.as_ref().is_some_and(|s| s.waiting)
    }

    /// Places taken: entered, or registered and neither waiting nor timed out.
    pub fn places_taken(&self, now: &str) -> usize {
        self.players.len() + self.registrations.iter().filter(|p| !Self::queued(p) && !self.expired(p, now)).count()
    }

    /// The registrations on the waiting list, first come first.
    pub fn waitlist(&self) -> Vec<&Player> {
        let mut list: Vec<&Player> = self.registrations.iter().filter(|p| Self::queued(p)).collect();
        list.sort_by_key(|p| p.signup.as_ref().map(|s| s.number));
        list
    }

    /// The first on the waiting list, when a place is free.
    pub fn promotable(&self, now: &str) -> Option<&Player> {
        let cap = self.form.cap as usize;
        (cap > 0 && self.places_taken(now) < cap).then(|| self.waitlist().first().copied()).flatten()
    }
}
