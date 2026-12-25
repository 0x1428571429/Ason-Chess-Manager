//! The registration form an organizer builds, and the invitation card that goes
//! out with it. Whatever a page or an app shows, what is accepted is decided here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::signup::{Context, Entrant, Origin};
use crate::{Error, Player, Tournament};

/// The fields every form draws on. Their names are part of the public form
/// format: an app that keeps a player's details fills a form by these.
/// The name is always asked for.
pub const FIELDS: [&str; 9] = ["birth", "sex", "federation", "club", "fideId", "rating", "title", "contact", "group"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Need {
    Hidden,
    Optional,
    Required,
}

/// A question of the organizer's own: a line of text, or one of some options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    pub label: String,
    pub options: Vec<String>,
    pub required: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Form {
    /// What differs from the usual; see `need`.
    pub fields: BTreeMap<String, Need>,
    pub questions: Vec<Question>,
    /// Most players, entered and waiting together. 0 is no limit.
    pub cap: u32,
    /// Shown to players as written; no money passes through the program.
    pub fee: String,
    /// Last day to register, `YYYY-MM-DD`; the registration page closes after it.
    pub deadline: String,
    /// The organizer's own way of being paid (PayPal.me, an Alipay link); the
    /// page only links to it. Bank details or "cash at the door" go in the note.
    pub pay_link: String,
    pub pay_note: String,
    /// Where it is played: an address any map can look up.
    pub venue: String,
    /// A map link of the organizer's choosing, offered before the others.
    pub map_link: String,
    #[serde(skip_serializing_if = "crate::signup::Rules::is_default")]
    pub rules: crate::signup::Rules,
}

/// How the invitation card looks. The interface draws it; `svg` is the drawing
/// without its QR code, which the registration page shows above the form.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub template: String,
    pub headline: String,
    pub note: String,
    pub accent: String,
    /// A template the organizer brought, in place of a built-in one.
    pub custom: String,
    /// The language the card is written in; empty follows the app.
    pub language: String,
    pub svg: String,
}

const CARD_BYTES: usize = 200_000;

pub(crate) fn short(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_owned()
}

/// Only a web address is ever turned into a link on the public page.
fn link(text: &str) -> String {
    let text = text.trim();
    if text.starts_with("https://") && text.len() <= 300 && !text.contains(char::is_whitespace) { text.to_owned() } else { String::new() }
}

impl Form {
    pub fn need(&self, field: &str) -> Need {
        self.fields.get(field).copied().unwrap_or(match field {
            "birth" | "sex" | "federation" | "contact" => Need::Required,
            "group" => Need::Hidden,
            _ => Need::Optional,
        })
    }

    /// Every field with what is in force, for whoever draws the form.
    pub fn resolved(&self) -> BTreeMap<&'static str, Need> {
        FIELDS.iter().map(|&f| (f, self.need(f))).collect()
    }

    fn tidy(mut self) -> Self {
        self.fields.retain(|key, _| FIELDS.contains(&key.as_str()));
        self.questions.truncate(5);
        for question in &mut self.questions {
            question.label = short(&question.label);
            question.options = question.options.iter().map(|o| short(o)).filter(|o| !o.is_empty()).take(12).collect();
        }
        self.questions.retain(|q| !q.label.is_empty());
        self.fee = short(&self.fee);
        self.deadline = short(&self.deadline);
        self.pay_link = link(&self.pay_link);
        self.pay_note = short(&self.pay_note);
        self.venue = short(&self.venue);
        self.map_link = link(&self.map_link);
        self.rules.tidy();
        self
    }
}

impl Tournament {
    pub fn set_form(&mut self, form: Form, mut card: Card) {
        self.form = form.tidy();
        if card.svg.len() > CARD_BYTES || card.custom.len() > CARD_BYTES {
            card = Card::default();
        }
        self.card = card;
    }

    /// A registration that was pasted in; see `signup` for the public form's.
    pub fn register(&mut self, sent: Player) -> Result<(), Error> {
        let context = Context { origin: Origin::Import, ..Context::default() };
        self.admit(Entrant { player: sent, ..Entrant::default() }, context, None).map(drop)
    }

    /// A registration comes from outside, so it is cut to size and carries
    /// nothing the form did not ask for.
    pub(crate) fn clean(&self, sent: &Player) -> Result<Player, Error> {
        let form = &self.form;
        let asked = |field: &str, value: String| if form.need(field) == Need::Hidden { String::new() } else { value };
        let mut player = Player {
            name: short(&sent.name),
            rating: sent.rating.filter(|r| (1..=4000).contains(r) && form.need("rating") != Need::Hidden),
            fide_id: sent.fide_id.filter(|id| (1..10_000_000_000).contains(id) && form.need("fideId") != Need::Hidden),
            title: asked("title", short(&sent.title)),
            federation: asked("federation", short(&sent.federation).to_uppercase().chars().take(3).collect()),
            birth: asked("birth", short(&sent.birth)),
            sex: asked("sex", short(&sent.sex)),
            club: asked("club", short(&sent.club)),
            contact: asked("contact", short(&sent.contact)),
            group: asked("group", short(&sent.group)),
            reference: sent.reference.chars().filter(char::is_ascii_alphanumeric).take(12).collect::<String>().to_uppercase(),
            ..Player::default()
        };
        if player.name.is_empty() {
            return Err(Error::EmptyName);
        }
        let missing = FIELDS.iter().any(|&field| {
            form.need(field) == Need::Required
                && match field {
                    "rating" => player.rating.is_none(),
                    "fideId" => player.fide_id.is_none(),
                    "title" => player.title.is_empty(),
                    "federation" => player.federation.is_empty(),
                    "birth" => player.birth.is_empty(),
                    "sex" => player.sex.is_empty(),
                    "club" => player.club.is_empty(),
                    "group" => player.group.is_empty(),
                    _ => player.contact.is_empty(),
                }
        });
        if missing {
            return Err(Error::MissingField);
        }
        for question in &form.questions {
            let answer = sent.answers.get(&question.label).map(|a| short(a)).unwrap_or_default();
            let answer = if question.options.is_empty() || question.options.contains(&answer) { answer } else { String::new() };
            if !answer.is_empty() {
                player.answers.insert(question.label.clone(), answer);
            } else if question.required {
                return Err(Error::MissingField);
            }
        }
        Ok(player)
    }
}

impl Tournament {
    /// Marks as paid everyone whose reference code appears in `statement`, a
    /// bank or wallet statement pasted as it is. Returns how many were new.
    pub fn mark_paid(&mut self, statement: &str) -> usize {
        let words: std::collections::HashSet<String> =
            statement.split(|c: char| !c.is_ascii_alphanumeric()).map(str::to_uppercase).collect();
        let mut marked = 0;
        let confirm = !self.form.rules.confirm_manually;
        for player in self.players.iter_mut().chain(&mut self.registrations) {
            if !player.paid && !player.reference.is_empty() && words.contains(&player.reference) {
                player.paid = true;
                if let Some(signup) = player.signup.as_deref_mut() {
                    if signup.due_cents > 0 {
                        (signup.pay, signup.paid_cents) = (crate::signup::Pay::Paid, signup.due_cents);
                        signup.confirmed |= confirm;
                    }
                }
                marked += 1;
            }
        }
        marked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::System;

    fn player() -> Player {
        Player {
            birth: "2015".into(),
            sex: "f".into(),
            federation: "chn".into(),
            contact: "a@example.com".into(),
            club: "Knights".into(),
            fide_id: Some(1),
            ..Player::named("Li, Wei", None)
        }
    }

    fn with(fields: &[(&str, Need)], questions: Vec<Question>, cap: u32) -> Tournament {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        let fields = fields.iter().map(|&(k, n)| (k.to_owned(), n)).collect();
        t.set_form(Form { fields, questions, cap, ..Form::default() }, Card::default());
        t
    }

    #[test]
    fn the_usual_form_requires_what_it_shows_as_required() {
        let mut t = with(&[], Vec::new(), 0);
        assert_eq!(t.register(Player::named("A", None)), Err(Error::MissingField));
        t.register(player()).unwrap();
        assert_eq!(t.registrations[0].federation, "CHN");
    }

    #[test]
    fn a_card_keeps_its_language_and_an_oversized_one_is_dropped() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        t.set_form(Form::default(), Card { language: "ar".into(), ..Card::default() });
        assert_eq!(t.card.language, "ar");
        let read: Card = serde_json::from_str("{}").unwrap();
        assert_eq!(read.language, "", "files written before cards had a language");
        t.set_form(Form::default(), Card { svg: "x".repeat(CARD_BYTES + 1), ..Card::default() });
        assert_eq!(t.card, Card::default());
    }

    #[test]
    fn a_cancelled_tournament_takes_nothing_new_until_restored() {
        let mut t = with(&[], Vec::new(), 0);
        t.register(player()).unwrap();
        t.cancelled = true;
        assert_eq!(t.register(player()), Err(Error::Cancelled));
        assert_eq!(t.pair_next_round(), Err(Error::Cancelled));
        assert_eq!(t.pair_by_hand(&[], &[]), Err(Error::Cancelled));
        assert_eq!(t.registrations.len(), 1, "what was there stays");
        assert_eq!(t.published()["cancelled"], true);
        t.cancelled = false;
        assert_ne!(t.register(player()), Err(Error::Cancelled));
    }

    #[test]
    fn ten_thousand_players_are_told_to_split_at_once() {
        let mut t = Tournament::new("Festival", System::Swiss, 9);
        t.add_players((0..10_000).map(|i| crate::Player::named(&format!("P{i}"), Some(2800 - i / 8))).collect()).unwrap();
        assert_eq!(t.pair_next_round(), Err(Error::TooManyPlayers));
        assert_eq!(t.standings().len(), 10_000);
    }

    #[test]
    fn a_name_cannot_be_emptied() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        assert_eq!(t.rename("  "), Err(Error::EmptyName));
        t.rename(" Spring Open ").unwrap();
        assert_eq!(t.name, "Spring Open");
    }

    #[test]
    fn prizes_are_published_as_written() {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        t.info.prizes = "1st 500\n2nd 300".into();
        assert_eq!(t.published()["info"]["prizes"], "1st 500\n2nd 300");
    }

    #[test]
    fn hidden_fields_and_unasked_answers_are_dropped() {
        let mut t = with(&[("club", Need::Hidden), ("fideId", Need::Hidden)], Vec::new(), 0);
        let mut sent = player();
        sent.answers.insert("Not asked".into(), "x".into());
        t.register(sent).unwrap();
        let kept = &t.registrations[0];
        assert!(kept.club.is_empty() && kept.fide_id.is_none() && kept.answers.is_empty());
    }

    #[test]
    fn own_questions_are_checked_against_their_options() {
        let size = Question { label: "Shirt".into(), options: vec!["S".into(), "M".into()], required: true };
        let mut t = with(&[], vec![size], 0);
        let mut sent = player();
        sent.answers.insert("Shirt".into(), "XXL".into());
        assert_eq!(t.register(sent.clone()), Err(Error::MissingField));
        sent.answers.insert("Shirt".into(), "M".into());
        t.register(sent).unwrap();
        assert_eq!(t.registrations[0].answers["Shirt"], "M");
    }

    #[test]
    fn a_fide_id_enters_once_and_places_run_out() {
        let mut t = with(&[], Vec::new(), 1);
        t.form.rules.no_waitlist = true;
        t.register(player()).unwrap();
        t.register(player()).unwrap();
        assert_eq!(t.registrations.len(), 1);
        assert_eq!(t.register(Player { club: "Other".into(), ..player() }), Err(Error::Duplicate));
        assert_eq!(t.register(Player { fide_id: Some(2), ..player() }), Err(Error::Full));
    }
}
