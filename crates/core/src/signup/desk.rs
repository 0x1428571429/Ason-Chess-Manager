//! The organizer's side: review, payments, check-in and mail.

use serde::{Deserialize, Serialize};

use super::{Change, Mail, Pay, Signup};
use crate::{ByeType, Error, Player, System, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Accept,
    Reject,
    /// To the waiting list, or back from it.
    Wait,
    Hold,
    Confirm,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Action {
    /// Places in the list of registrations.
    Decide { places: Vec<usize>, verdict: Verdict },
    /// The organizer has seen the money arrive.
    Paid { number: u32 },
    /// The organizer has refunded it in their own payment service.
    Refunded { number: u32 },
    /// Takes or drops what the player asked to change online.
    Change { number: u32, apply: bool },
    /// A check-in code read at the desk.
    Scan { code: String, now: String },
    /// Whoever has not checked in misses round 1.
    NoShow { half: bool },
    /// A corrected address for a confirmation that came back.
    Resend { number: u32, contact: String },
}

/// What a payment service says. The program only records it.
#[derive(Debug, Clone, Copy)]
pub enum Notice {
    /// Everything sent in under this number's order was paid.
    Paid { number: u32 },
    /// The notice could not be read: to be looked at.
    Failed { number: u32 },
    Refunded { number: u32 },
}

/// Who sends confirmations. The program ships none: tests use a stand-in.
pub trait Mailer {
    /// False when the message came back.
    fn send(&mut self, to: &str, number: u32) -> bool;
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub name: String,
    /// The time of the first scan, when this one is not the first.
    pub already: String,
}

pub const NO_SHOW: &str = "no_show";

impl Tournament {
    fn everyone(&mut self) -> impl Iterator<Item = &mut Player> {
        self.players.iter_mut().chain(&mut self.registrations)
    }

    pub(super) fn signup_mut(&mut self, number: u32) -> Result<&mut Signup, Error> {
        self.everyone().filter_map(|p| p.signup.as_deref_mut()).find(|s| s.number == number).ok_or(Error::NoSuchEntry)
    }

    pub fn payment(&mut self, notice: Notice) -> Result<(), Error> {
        let confirm = !self.form.rules.confirm_manually;
        match notice {
            Notice::Paid { number } => {
                let order = self.signup_mut(number)?.order;
                for signup in self.everyone().filter_map(|p| p.signup.as_deref_mut()).filter(|s| s.order == order) {
                    if matches!(signup.pay, Pay::Unpaid | Pay::Pending) {
                        settle(signup, confirm);
                    }
                }
            }
            Notice::Failed { number } => {
                let signup = self.signup_mut(number)?;
                if signup.pay == Pay::Unpaid {
                    signup.pay = Pay::Pending;
                }
            }
            Notice::Refunded { number } => {
                let signup = self.signup_mut(number)?;
                if signup.pay != Pay::Paid {
                    return Err(Error::NoSuchEntry);
                }
                signup.pay = Pay::Refunded;
                signup.refunded_cents = signup.paid_cents;
                signup.confirmed = false;
            }
        }
        for player in self.everyone() {
            if player.signup.as_ref().is_some_and(|s| s.pay == Pay::Paid) {
                player.paid = true;
            } else if player.signup.as_ref().is_some_and(|s| s.pay == Pay::Refunded) {
                player.paid = false;
            }
        }
        Ok(())
    }

    /// What is left of one order after refunds.
    pub fn order_balance(&self, order: u32) -> u64 {
        self.players.iter().chain(&self.registrations).filter_map(|p| p.signup.as_deref())
            .filter(|s| s.order == order).map(|s| s.paid_cents - s.refunded_cents).sum()
    }

    /// The code on a player's confirmation.
    pub fn check_in_code(signup: &Signup) -> String {
        if signup.token.is_empty() { String::new() } else { format!("AC-{}-{}", signup.number, signup.token) }
    }

    pub fn scan(&mut self, code: &str, now: &str) -> Result<Scan, Error> {
        let code = code.trim();
        let player = self.everyone()
            .find(|p| p.signup.as_ref().is_some_and(|s| !s.token.is_empty() && Self::check_in_code(s).eq_ignore_ascii_case(code)))
            .ok_or(Error::NoSuchEntry)?;
        let signup = player.signup.as_mut().expect("found by it");
        let already = signup.arrived_at.clone();
        if already.is_empty() {
            signup.arrived_at = now.to_owned();
        }
        player.present = true;
        Ok(Scan { name: player.name.clone(), already })
    }

    /// Those round 1 would leave out: check-in is on and they are not there.
    pub fn unseen(&self) -> Vec<u32> {
        if !self.numbering.check_in || self.system != System::Swiss {
            return Vec::new();
        }
        (1..).zip(&self.players).filter(|(_, p)| !self.here(p) && !p.requested.contains_key(&1)).map(|(n, _)| n).collect()
    }

    /// Checked in: seen at the venue, or, where the rules let it count, confirmed from afar.
    pub(crate) fn here(&self, player: &Player) -> bool {
        player.present || (self.form.rules.remote_counts && player.signup.as_ref().is_some_and(|s| !s.remote_at.is_empty()))
    }

    pub fn signup(&mut self, action: Action) -> Result<(), Error> {
        match action {
            Action::Decide { places, verdict } => self.decide(places, verdict),
            Action::Paid { number } => {
                let confirm = !self.form.rules.confirm_manually;
                settle(self.signup_mut(number)?, confirm);
                self.everyone().filter(|p| p.signup.as_ref().is_some_and(|s| s.number == number)).for_each(|p| p.paid = true);
                Ok(())
            }
            Action::Refunded { number } => self.payment(Notice::Refunded { number }),
            Action::Change { number, apply } => self.change(number, apply),
            Action::Scan { code, now } => self.scan(&code, &now).map(drop),
            Action::NoShow { half } => {
                if !self.rounds.is_empty() {
                    return Err(Error::AlreadyStarted);
                }
                let kind = if half { ByeType::Half } else { ByeType::Zero };
                for number in self.unseen() {
                    let player = &mut self.players[number as usize - 1];
                    player.requested.insert(1, kind);
                    player.request_notes.insert(1, NO_SHOW.to_owned());
                }
                Ok(())
            }
            Action::Resend { number, contact } => {
                let contact = crate::form::short(&contact);
                if contact.is_empty() {
                    return Err(Error::MissingField);
                }
                let player = self.everyone().find(|p| p.signup.as_ref().is_some_and(|s| s.number == number)).ok_or(Error::NoSuchEntry)?;
                player.contact = contact;
                player.signup.as_mut().expect("found by it").mail = Mail::None;
                Ok(())
            }
        }
    }

    /// Sends the confirmation and keeps whether it arrived.
    pub fn confirm_by_mail(&mut self, number: u32, mailer: &mut dyn Mailer) -> Result<(), Error> {
        let to = self.by_number(number).ok_or(Error::NoSuchEntry)?.contact.clone();
        let mail = if !to.contains('@') { Mail::None } else if mailer.send(&to, number) { Mail::Sent } else { Mail::Undelivered };
        self.signup_mut(number)?.mail = mail;
        Ok(())
    }

    fn decide(&mut self, mut places: Vec<usize>, verdict: Verdict) -> Result<(), Error> {
        places.sort_unstable();
        places.dedup();
        if places.iter().any(|&p| p >= self.registrations.len()) {
            return Err(Error::NoSuchEntry);
        }
        match verdict {
            Verdict::Accept | Verdict::Reject => {
                // Accepted in the order they are listed; removed from the end.
                if verdict == Verdict::Accept {
                    let accepted = places.iter().map(|&p| {
                        let mut player = self.registrations[p].clone();
                        if let Some(signup) = player.signup.as_deref_mut() {
                            (signup.waiting, signup.held) = (false, false);
                            player.present = !signup.arrived_at.is_empty();
                        }
                        player
                    }).collect();
                    self.add_players(accepted)?;
                }
                for &place in places.iter().rev() {
                    self.registrations.remove(place);
                }
            }
            _ => {
                for place in places {
                    let Some(signup) = self.registrations[place].signup.as_deref_mut() else { continue };
                    match verdict {
                        Verdict::Wait => signup.waiting = !signup.waiting,
                        Verdict::Hold => signup.held = !signup.held,
                        _ => (signup.confirmed, signup.held) = (true, false),
                    }
                }
            }
        }
        Ok(())
    }

    fn change(&mut self, number: u32, apply: bool) -> Result<(), Error> {
        let change: Change = self.signup_mut(number)?.change.take().ok_or(Error::NoSuchEntry)?;
        if !apply {
            return Ok(());
        }
        if change.withdraw {
            let found = self.players.iter().position(|p| p.signup.as_ref().is_some_and(|s| s.number == number));
            return match found {
                Some(at) if self.rounds.is_empty() => self.remove_player(at as u32 + 1),
                Some(at) => {
                    self.players[at].withdrawn_from_round = Some(self.rounds.len() as u32 + 1);
                    Ok(())
                }
                None => {
                    self.registrations.retain(|p| p.signup.as_ref().is_none_or(|s| s.number != number));
                    Ok(())
                }
            };
        }
        let player = self.everyone().find(|p| p.signup.as_ref().is_some_and(|s| s.number == number)).ok_or(Error::NoSuchEntry)?;
        if let Some(group) = change.group {
            player.group = group;
        }
        if let Some(club) = change.club {
            player.club = club;
        }
        if let Some(contact) = change.contact {
            player.contact = contact;
        }
        Ok(())
    }
}

fn settle(signup: &mut Signup, confirm: bool) {
    signup.pay = Pay::Paid;
    signup.paid_cents = signup.due_cents;
    signup.refunded_cents = 0;
    signup.confirmed |= confirm;
}
