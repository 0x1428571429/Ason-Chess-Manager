//! What someone on the registration page may ask for. The desktop's local web
//! server and the tests pass requests straight here, so what is allowed from
//! outside is decided in one place.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{time, Change, Context, Origin, Pay, Submission};
use crate::{form::short, Error, Player, Tournament};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Request {
    /// The form, with the places and prices in force.
    Form {},
    Register {
        #[serde(flatten)]
        submission: Submission,
    },
    Status { token: String },
    Change {
        token: String,
        #[serde(flatten)]
        change: Change,
    },
    /// "I am coming", said from afar.
    Confirm { token: String },
    Seekers {},
    Seek { name: String, rating: Option<u32>, message: String, contact: String },
    Invite { number: u32, team: String, contact: String },
    Agree { token: String, invite: usize },
}

impl Request {
    /// Whether it may change the tournament, and so has to be saved.
    pub fn writes(&self) -> bool {
        !matches!(self, Request::Form {} | Request::Status { .. } | Request::Seekers {})
    }
}

/// The places and prices as they stand.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub cap: u32,
    pub taken: usize,
    pub waiting: usize,
    pub full: bool,
    pub waitlist: bool,
    pub closed: bool,
    /// Nothing is to be paid when there is no fee or no way to pay it.
    pub fee_cents: u64,
    pub family_off_cents: u64,
    pub family_off_percent: u32,
    pub extras: Vec<super::Extra>,
    pub team_seekers: bool,
}

impl Tournament {
    pub fn summary(&self, now: &str) -> Summary {
        let rules = &self.form.rules;
        let (cap, taken) = (self.form.cap, self.places_taken(now));
        let payable = !self.form.pay_link.is_empty() || !self.form.pay_note.is_empty();
        Summary {
            cap,
            taken,
            waiting: self.waitlist().len(),
            full: cap > 0 && taken >= cap as usize,
            waitlist: !rules.no_waitlist,
            closed: self.cancelled || time::closed(&self.form.deadline, now),
            fee_cents: if payable { rules.fee_cents } else { 0 },
            family_off_cents: rules.family_off_cents,
            family_off_percent: rules.family_off_percent,
            extras: if payable { rules.extras.clone() } else { Vec::new() },
            team_seekers: self.seekers_open(),
        }
    }

    pub fn form_spec(&self, now: &str) -> Value {
        let mut spec = json!({
            "format": "open-pairing.form",
            "version": 1,
            "name": self.name,
            "cancelled": self.cancelled,
            "info": {
                "organizer": self.info.organizer, "city": self.info.city, "prizes": self.info.prizes,
                "startDate": self.info.start_date, "endDate": self.info.end_date, "timeControl": self.info.time_control,
            },
            "fields": self.form.resolved(),
            "questions": self.form.questions,
            "fee": self.form.fee,
            "deadline": self.form.deadline,
            "payLink": self.form.pay_link,
            "payNote": self.form.pay_note,
            "venue": self.form.venue,
            "mapLink": self.form.map_link,
            "card": self.card.svg,
            "signup": self.summary(now),
        });
        // S33: a guardian is told how a minor's name will show on the results site.
        // Said once the event has its number there, or initials are already chosen.
        let online = &self.office.online;
        if !online.number.is_empty() || online.minor_initials {
            spec["minorName"] = json!(if online.minor_initials { "initials" } else { "full" });
        }
        spec
    }

    fn holder(&self, secret: &str) -> Option<(&Player, bool)> {
        if secret.is_empty() {
            return None;
        }
        let holds = |p: &&Player| p.signup.as_ref().is_some_and(|s| s.token == secret);
        self.players.iter().find(holds).map(|p| (p, true)).or_else(|| self.registrations.iter().find(holds).map(|p| (p, false)))
    }

    /// One registration as its owner sees it, and nobody else's.
    pub fn status(&self, secret: &str, now: &str) -> Result<Value, Error> {
        if let Some(seeker) = self.seeker_status(secret) {
            return Ok(seeker);
        }
        let (player, entered) = self.holder(secret).ok_or(Error::NoSuchEntry)?;
        let signup = player.signup.as_deref().expect("found by it");
        let position = self.waitlist().iter().position(|p| p.signup.as_ref().is_some_and(|s| s.number == signup.number));
        let state = match () {
            _ if entered => "accepted",
            _ if position.is_some() => "waiting",
            _ if self.expired(player, now) => "expired",
            _ if signup.confirmed => "confirmed",
            _ => "pending",
        };
        Ok(json!({
            "kind": "player",
            "number": signup.number,
            "name": player.name,
            "group": player.group,
            "club": player.club,
            "state": state,
            "position": position.map_or(0, |p| p + 1),
            "pay": signup.pay,
            "dueCents": if signup.pay == Pay::Free { 0 } else { signup.due_cents },
            "payLink": self.form.pay_link,
            "code": Self::check_in_code(signup),
            "changePending": signup.change.is_some(),
            "remoteAt": signup.remote_at,
            "arrivedAt": signup.arrived_at,
        }))
    }

    pub fn answer(&mut self, request: Request, now: &str, seed: &str) -> Result<Value, Error> {
        Ok(match request {
            Request::Form {} => self.form_spec(now),
            Request::Register { submission } => json!(self.submit(submission, Context { now, seed, origin: Origin::Online })?),
            Request::Status { token } => self.status(&token, now)?,
            Request::Change { token, change } => {
                let (player, entered) = self.holder(&token).ok_or(Error::NoSuchEntry)?;
                let number = player.signup.as_ref().expect("found by it").number;
                if change.withdraw && !entered {
                    // Not yet accepted: nothing of the arbiter's to conflict with.
                    self.registrations.retain(|p| p.signup.as_ref().is_none_or(|s| s.number != number));
                    return Ok(json!({ "withdrawn": true }));
                }
                let differs = |new: Option<String>, old: &str| new.map(|v| short(&v)).filter(|v| v != old);
                let next = Change {
                    group: differs(change.group, &player.group),
                    club: differs(change.club, &player.club),
                    contact: differs(change.contact, &player.contact).filter(|c| !c.is_empty()),
                    withdraw: change.withdraw,
                };
                let next = (next != Change::default()).then_some(next);
                self.signup_mut(number)?.change = next;
                self.status(&token, now)?
            }
            Request::Confirm { token } => {
                let number = self.holder(&token).and_then(|(p, _)| p.signup.as_ref()).ok_or(Error::NoSuchEntry)?.number;
                let signup = self.signup_mut(number)?;
                if signup.remote_at.is_empty() {
                    signup.remote_at = now.to_owned();
                }
                self.status(&token, now)?
            }
            Request::Seekers {} => self.seeker_list(),
            Request::Seek { name, rating, message, contact } => json!({ "token": self.seek(&name, rating, &message, &contact, seed)? }),
            Request::Invite { number, team, contact } => json!({ "token": self.invite(number, &team, &contact, seed)? }),
            Request::Agree { token, invite } => {
                self.agree(&token, invite)?;
                self.status(&token, now)?
            }
        })
    }
}

/// What the public rating list says about a FIDE ID, for the player to confirm
/// (S08). Nothing but what the list itself publishes, without the birth year.
pub fn lookup(library: &crate::ratings::Library, id: u64, kind: crate::ratings::RatingKind) -> Option<Value> {
    let player = library.find_fide(id)?.player(kind);
    Some(json!({ "name": player.name, "rating": player.rating, "title": player.title, "federation": player.federation, "sex": player.sex }))
}
