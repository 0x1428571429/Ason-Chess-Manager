//! Team events: players looking for a team. The public list carries no contact;
//! two sides see each other's only after both have agreed.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::intake::token;
use crate::{form::short, Error, Tournament};

const MOST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seeker {
    pub number: u32,
    pub token: String,
    pub name: String,
    pub rating: Option<u32>,
    pub message: String,
    pub contact: String,
    pub invites: Vec<Invite>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Invite {
    /// The captain's own secret.
    pub token: String,
    pub team: String,
    pub contact: String,
    pub agreed: bool,
}

impl Tournament {
    pub(super) fn seekers_open(&self) -> bool {
        self.form.rules.team_seekers && self.teams.is_some() && !self.cancelled
    }

    pub fn seek(&mut self, name: &str, rating: Option<u32>, message: &str, contact: &str, seed: &str) -> Result<String, Error> {
        let (name, contact) = (short(name), short(contact));
        if !self.seekers_open() || name.is_empty() || contact.is_empty() || seed.is_empty() {
            return Err(Error::MissingField);
        }
        if self.intake.seekers.len() >= MOST {
            return Err(Error::Full);
        }
        self.intake.last_number += 1;
        let number = self.intake.last_number;
        let secret = token(seed, number);
        self.intake.seekers.push(Seeker {
            number, token: secret.clone(), name, contact, rating: rating.filter(|r| (1..=4000).contains(r)),
            message: short(message), invites: Vec::new(),
        });
        Ok(secret)
    }

    /// What anyone may see.
    pub fn seeker_list(&self) -> Value {
        if !self.seekers_open() {
            return json!([]);
        }
        self.intake.seekers.iter().map(|s| json!({ "number": s.number, "name": s.name, "rating": s.rating, "message": s.message })).collect()
    }

    pub fn invite(&mut self, number: u32, team: &str, contact: &str, seed: &str) -> Result<String, Error> {
        let (team, contact) = (short(team), short(contact));
        if !self.seekers_open() || team.is_empty() || contact.is_empty() || seed.is_empty() {
            return Err(Error::MissingField);
        }
        let seeker = self.intake.seekers.iter_mut().find(|s| s.number == number).ok_or(Error::NoSuchEntry)?;
        if seeker.invites.len() >= 10 {
            return Err(Error::Full);
        }
        let secret = token(seed, number + 1_000_000 * (seeker.invites.len() as u32 + 1));
        seeker.invites.push(Invite { token: secret.clone(), team, contact, agreed: false });
        Ok(secret)
    }

    /// The player says yes to the invitation at this place.
    pub fn agree(&mut self, secret: &str, invite: usize) -> Result<(), Error> {
        let seeker = self.intake.seekers.iter_mut().find(|s| !secret.is_empty() && s.token == secret).ok_or(Error::NoSuchEntry)?;
        seeker.invites.get_mut(invite).ok_or(Error::NoSuchEntry)?.agreed = true;
        Ok(())
    }

    /// The page of a seeker, or of a captain who invited one.
    pub(super) fn seeker_status(&self, secret: &str) -> Option<Value> {
        if secret.is_empty() {
            return None;
        }
        for s in &self.intake.seekers {
            if s.token == secret {
                let invites: Vec<Value> = s.invites.iter()
                    .map(|i| json!({ "team": i.team, "agreed": i.agreed, "contact": i.agreed.then_some(&i.contact) }))
                    .collect();
                return Some(json!({ "kind": "seeker", "name": s.name, "invites": invites }));
            }
            if let Some(i) = s.invites.iter().find(|i| i.token == secret) {
                return Some(json!({ "kind": "captain", "name": s.name, "team": i.team, "agreed": i.agreed, "contact": i.agreed.then_some(&s.contact) }));
            }
        }
        None
    }
}
