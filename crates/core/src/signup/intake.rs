//! Taking registrations in: one player or a family at once.

use serde::{Deserialize, Serialize};

use super::{time, Origin, Pay, Rules, Signup};
use crate::{Error, Player, Tournament};

/// Most players one submission may carry.
const TOGETHER: usize = 10;
const MOST: usize = 500;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entrant {
    #[serde(flatten)]
    pub player: Player,
    pub guardian: String,
    pub guardian_consent: bool,
    pub extras: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Submission {
    pub players: Vec<Entrant>,
    /// A field people never see; only a robot fills it.
    pub website: String,
}

/// What the caller knows that the core cannot.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
    pub now: &'a str,
    /// Unpredictable text for the players' secret links.
    pub seed: &'a str,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub number: u32,
    /// Empty when the sender has not shown the link is theirs.
    pub token: String,
    pub name: String,
    /// Place on the waiting list, from 1; 0 is not waiting.
    pub waiting: usize,
    /// Registered before: nothing new was entered.
    pub already: bool,
    pub due_cents: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub players: Vec<Ticket>,
    pub total_cents: u64,
}

/// What the player at `place` (from 0) among those of one contact is to pay.
pub(super) fn price(rules: &Rules, title: &str, extras: &[String], place: usize, day: &str) -> u64 {
    let mut fee = rules.fee_cents;
    if !rules.early_until.is_empty() && day.len() >= 10 && &day[..10] <= rules.early_until.as_str() {
        fee = fee.saturating_sub(rules.early_off_cents);
    }
    if place > 0 {
        fee = fee.saturating_sub(rules.family_off_cents);
        fee -= fee * u64::from(rules.family_off_percent.min(100)) / 100;
    }
    if rules.titled_free && !title.is_empty() {
        fee = 0;
    }
    fee + rules.extras.iter().filter(|e| extras.contains(&e.label)).map(|e| e.cents).sum::<u64>()
}

/// Lasting and unguessable as long as the seed is.
pub(super) fn token(seed: &str, number: u32) -> String {
    if seed.is_empty() {
        return String::new();
    }
    let hash = |start: u64| format!("{seed}|{number}").bytes().fold(start, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let mix = |mut h: u64| {
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^ (h >> 31)
    };
    format!("{:016x}", mix(hash(0xcbf2_9ce4_8422_2325)))
}

fn same_person(a: &Player, b: &Player) -> bool {
    let other_ids = matches!((a.fide_id, b.fide_id), (Some(x), Some(y)) if x != y);
    !other_ids && a.name == b.name && !a.birth.is_empty() && a.birth == b.birth && !a.contact.is_empty() && a.contact == b.contact
}

impl Tournament {
    /// Every player of one submission, or none of them.
    pub fn submit(&mut self, sent: Submission, context: Context) -> Result<Receipt, Error> {
        if !sent.website.is_empty() || sent.players.is_empty() || sent.players.len() > TOGETHER {
            return Err(Error::MissingField);
        }
        if time::closed(&self.form.deadline, context.now) {
            return Err(Error::Closed);
        }
        let mut next = self.clone();
        let mut receipt = Receipt::default();
        for mut entrant in sent.players {
            // One family, one contact.
            if entrant.player.contact.trim().is_empty() {
                entrant.player.contact = receipt.players.first().and_then(|t: &Ticket| next.by_number(t.number)).map(|p| p.contact.clone()).unwrap_or_default();
            }
            let order = receipt.players.iter().find(|t| !t.already).map(|t| t.number);
            let ticket = next.admit(entrant, context, order)?;
            receipt.total_cents += if ticket.already { 0 } else { ticket.due_cents };
            receipt.players.push(ticket);
        }
        *self = next;
        Ok(receipt)
    }

    pub(super) fn by_number(&self, number: u32) -> Option<&Player> {
        self.players.iter().chain(&self.registrations).find(|p| p.signup.as_ref().is_some_and(|s| s.number == number))
    }

    fn ticket(&self, player: &Player, already: bool, owns: bool) -> Ticket {
        let signup = player.signup.as_deref().cloned().unwrap_or_default();
        let waiting = self.waitlist().iter().position(|p| p.signup.as_ref().is_some_and(|s| s.number == signup.number));
        Ticket {
            number: signup.number,
            token: if owns { signup.token } else { String::new() },
            name: player.name.clone(),
            waiting: waiting.map_or(0, |at| at + 1),
            already,
            due_cents: signup.due_cents,
        }
    }

    pub(crate) fn admit(&mut self, sent: Entrant, context: Context, order: Option<u32>) -> Result<Ticket, Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        let mut player = self.clean(&sent.player)?;
        let asked = sent.player.signup.as_deref();
        let guardian = if sent.guardian.is_empty() { asked.map(|s| s.guardian.clone()).unwrap_or_default() } else { sent.guardian };
        let guardian = crate::form::short(&guardian);
        let consent = sent.guardian_consent || asked.is_some_and(|s| s.guardian_consent);
        let day = if context.now.is_empty() { self.info.start_date.as_str() } else { context.now };
        let minor = time::minor(&player.birth, day);
        // What comes through the public form is refused; a pasted list is shown
        // to the arbiter with the consent missing.
        if minor && context.origin == Origin::Online && (guardian.is_empty() || !consent) {
            return Err(Error::MissingField);
        }
        // Sent twice is entered once.
        let bare = |p: &Player| Player { signup: None, ..p.clone() };
        let twice = self.registrations.iter().find(|p| bare(p) == bare(&player));
        if let Some(found) = twice {
            return Ok(self.ticket(found, true, context.origin == Origin::Online && same_person(found, &player)));
        }
        // The same person written otherwise gets the first entry back. The link
        // to it only goes to someone who knows the private contact too.
        let found = self.players.iter().chain(&self.registrations).find(|p| {
            same_person(p, &player) || (player.fide_id.is_some() && p.fide_id == player.fide_id)
        });
        if let Some(found) = found {
            if context.origin != Origin::Online || found.signup.is_none() {
                return Err(Error::Duplicate);
            }
            return Ok(self.ticket(found, true, same_person(found, &player)));
        }
        let cap = self.form.cap as usize;
        let full = cap > 0 && (self.places_taken(context.now) >= cap || !self.waitlist().is_empty());
        if self.registrations.len() >= MOST || (full && self.form.rules.no_waitlist) {
            return Err(Error::Full);
        }
        let place = if player.contact.is_empty() {
            0
        } else {
            self.players.iter().chain(&self.registrations)
                .filter(|p| p.contact == player.contact && p.signup.as_ref().is_none_or(|s| s.pay != Pay::Refunded)).count()
        };
        let rules = &self.form.rules;
        let payable = !self.form.pay_link.is_empty() || !self.form.pay_note.is_empty();
        let due = if payable { price(rules, &player.title, &sent.extras, place, day) } else { 0 };
        let extras = rules.extras.iter().map(|e| e.label.clone()).filter(|l| sent.extras.contains(l)).collect();
        self.intake.last_number += 1;
        let number = self.intake.last_number;
        player.signup = Some(Box::new(Signup {
            number,
            token: token(context.seed, number),
            at: context.now.to_owned(),
            origin: context.origin,
            order: order.unwrap_or(number),
            guardian,
            guardian_consent: consent,
            minor,
            waiting: full,
            pay: if due > 0 { Pay::Unpaid } else { Pay::Free },
            due_cents: due,
            extras,
            ..Signup::default()
        }));
        self.registrations.push(player);
        Ok(self.ticket(self.registrations.last().expect("just pushed"), false, true))
    }
}
