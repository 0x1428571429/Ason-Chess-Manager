//! S21 check-in and the public page: cases S21-E01, T06, T07, T-F20, T-R2-16,
//! T-R2-17, T-R2-19, T-C-104, T-C-105. Invented players only.

use serde_json::{json, Value};

use super::*;
use crate::{pair_options::PairOptions, ByeType, Error, Source, System};

const NOW: &str = "2027-01-09T10:00:00";
const SEED: &str = "a-test-seed";

fn open() -> Tournament {
    let mut t = Tournament::new("Open", System::Swiss, 3);
    t.info.start_date = "2027-01-10".into();
    t
}

fn ask(t: &mut Tournament, request: Value) -> Result<Value, Error> {
    t.answer(serde_json::from_value(request).unwrap(), NOW, SEED)
}

/// Registers one adult and gives back the secret of their status page.
fn register(t: &mut Tournament, name: &str) -> String {
    let player = json!({ "name": name, "birth": "1990", "sex": "f", "federation": "CHN", "contact": format!("{name}@example.com") });
    ask(t, json!({ "do": "register", "players": [player] })).unwrap()["players"][0]["token"].as_str().unwrap().to_owned()
}

fn accept_all(t: &mut Tournament) {
    let places = (0..t.registrations.len()).collect();
    t.signup(Action::Decide { places, verdict: Verdict::Accept }).unwrap();
}

/// `count` entered players with check-in on; the first `here` have checked in.
fn hall(count: usize, here: usize) -> Tournament {
    let mut t = open();
    let players = (0..count).map(|n| crate::Player::named(&format!("Player {n:02}"), Some(2400 - n as u32))).collect();
    t.add_players(players).unwrap();
    t.numbering.check_in = true;
    t.check_in(&(1..=here as u32).collect::<Vec<_>>(), true).unwrap();
    t
}

fn seated(t: &Tournament) -> usize {
    t.rounds[0].boards.len() * 2
}

#[test]
fn t06_after_check_in_closes_the_missing_are_listed() {
    let mut t = hall(6, 4);
    t.form.rules.first_round_at = "2027-01-10T09:00".into();
    assert_eq!(t.form.rules.check_in_closes(), seconds("2027-01-10T08:30"));
    assert_eq!(t.unseen(), [5, 6]);
    assert_eq!(stamp(seconds("2027-02-28T23:59:59").unwrap() + 1), "2027-03-01T00:00:00");
    t.check_in(&[5], true).unwrap();
    assert_eq!(t.unseen(), [6]);
}

#[test]
fn t07_marked_as_not_coming_they_are_not_paired() {
    let mut t = hall(6, 4);
    t.signup(Action::NoShow { half: false }).unwrap();
    assert!(t.unseen().is_empty());
    t.pair_next_round().unwrap();
    assert_eq!(seated(&t), 4);
    assert!(t.rounds[0].byes.iter().all(|b| b.kind == ByeType::Zero && b.source == Source::NoShow && b.player > 4));
    assert_eq!(t.signup(Action::NoShow { half: false }), Err(Error::AlreadyStarted));
}

#[test]
fn s21_e01_60_registered_40_checked_in() {
    let mut t = hall(60, 40);
    assert_eq!(t.unseen().len(), 20);
    // "Pair anyway" seats all sixty.
    let mut anyway = t.clone();
    anyway.pair_with(Some(&PairOptions { pair_unseen: true, ..anyway.pair_preview().options }), &[], "").unwrap();
    assert_eq!(seated(&anyway), 60);
    t.signup(Action::NoShow { half: false }).unwrap();
    t.pair_next_round().unwrap();
    assert_eq!(seated(&t), 40);
    assert_eq!(t.rounds[0].byes.iter().filter(|b| b.kind == ByeType::Zero).count(), 20);
}

#[test]
fn t_f20_confirmed_from_afar_is_not_being_there() {
    let mut t = open();
    let tokens: Vec<String> = ["A Example", "B Example", "C Example"].iter().map(|n| register(&mut t, n)).collect();
    accept_all(&mut t);
    t.numbering.check_in = true;
    ask(&mut t, json!({ "do": "confirm", "token": tokens[2] })).unwrap();
    for token in &tokens[..2] {
        let code = ask(&mut t, json!({ "do": "status", "token": token })).unwrap()["code"].as_str().unwrap().to_owned();
        t.scan(&code, NOW).unwrap();
    }
    let mut counting = t.clone();
    t.pair_next_round().unwrap();
    assert_eq!(seated(&t), 2);
    counting.form.rules.remote_counts = true;
    assert!(counting.unseen().is_empty());
}

#[test]
fn t_r2_16_the_form_enters_the_review_list_without_an_account() {
    let mut t = open();
    let form = ask(&mut t, json!({ "do": "form" })).unwrap();
    assert_eq!(form["format"], "open-pairing.form");
    register(&mut t, "A Example");
    assert_eq!((t.registrations.len(), t.players.len()), (1, 0));
    // A robot that fills the hidden field enters nothing.
    assert!(ask(&mut t, json!({ "do": "register", "website": "x", "players": [{ "name": "Bot" }] })).is_err());
    assert_eq!(t.registrations.len(), 1);
    assert!(!t.published().to_string().contains("example.com"));
}

#[test]
fn t_r2_17_a_second_scan_says_when_the_first_was() {
    let mut t = open();
    let token = register(&mut t, "A Example");
    accept_all(&mut t);
    let code = ask(&mut t, json!({ "do": "status", "token": token })).unwrap()["code"].as_str().unwrap().to_owned();
    let first = t.scan(&code, "2027-01-10T13:42:00").unwrap();
    assert!(first.already.is_empty() && t.players[0].present);
    let again = t.scan(&format!(" {code} "), "2027-01-10T14:00:00").unwrap();
    assert_eq!(again.already, "2027-01-10T13:42:00");
    assert_eq!(t.scan("AC-1-0000000000000000", NOW), Err(Error::NoSuchEntry));
}

#[test]
fn t_r2_19_an_online_change_waits_for_the_arbiter() {
    let mut t = open();
    let token = register(&mut t, "A Example");
    accept_all(&mut t);
    t.players[0].group = "U12".into();
    let status = ask(&mut t, json!({ "do": "change", "token": token, "group": "U14" })).unwrap();
    assert_eq!((status["changePending"].as_bool(), t.players[0].group.as_str()), (Some(true), "U12"));
    let number = t.players[0].signup.as_ref().unwrap().number;
    t.signup(Action::Change { number, apply: true }).unwrap();
    assert_eq!(t.players[0].group, "U14");
    ask(&mut t, json!({ "do": "change", "token": token, "group": "U16" })).unwrap();
    t.signup(Action::Change { number, apply: false }).unwrap();
    assert_eq!(t.players[0].group, "U14");
}

struct Bounces(&'static str, Vec<String>);

impl Mailer for Bounces {
    fn send(&mut self, to: &str, _: u32) -> bool {
        self.1.push(to.to_owned());
        to != self.0
    }
}

#[test]
fn t_c_104_a_bounced_confirmation_is_shown_and_can_be_sent_again() {
    let mut t = open();
    let token = register(&mut t, "A Example");
    let number = t.registrations[0].signup.as_ref().unwrap().number;
    let mut mailer = Bounces("A Example@example.com", Vec::new());
    t.confirm_by_mail(number, &mut mailer).unwrap();
    assert_eq!(t.registrations[0].signup.as_ref().unwrap().mail, Mail::Undelivered);
    t.signup(Action::Resend { number, contact: "right@example.com".into() }).unwrap();
    t.confirm_by_mail(number, &mut mailer).unwrap();
    assert_eq!(t.registrations[0].signup.as_ref().unwrap().mail, Mail::Sent);
    assert_eq!(mailer.1.last().unwrap(), "right@example.com");
    // The success page needs no mail: it has the number and the link's secret.
    assert!(number > 0 && !token.is_empty());
}

#[test]
fn t_c_105_looking_for_a_team_shows_no_contact_until_both_agree() {
    let mut t = open();
    let seek = json!({ "do": "seek", "name": "A Example", "rating": 1500, "message": "Weekends", "contact": "a@private.example" });
    assert!(ask(&mut t, seek.clone()).is_err());
    t.teams = Some(Box::default());
    assert!(ask(&mut t, seek.clone()).is_err(), "off by default");
    t.form.rules.team_seekers = true;
    let seeker = ask(&mut t, seek).unwrap()["token"].clone();
    let list = ask(&mut t, json!({ "do": "seekers" })).unwrap();
    assert_eq!(list[0]["name"], "A Example");
    assert!(!list.to_string().contains("private.example"));
    let captain = ask(&mut t, json!({ "do": "invite", "number": list[0]["number"], "team": "Rooks", "contact": "c@captain.example" })).unwrap()["token"].clone();
    for token in [&seeker, &captain] {
        assert!(!ask(&mut t, json!({ "do": "status", "token": token })).unwrap().to_string().contains(".example"));
    }
    ask(&mut t, json!({ "do": "agree", "token": seeker, "invite": 0 })).unwrap();
    let both = [&seeker, &captain].map(|token| ask(&mut t, json!({ "do": "status", "token": token })).unwrap().to_string());
    assert!(both[0].contains("c@captain.example") && both[1].contains("a@private.example"));
    assert!(!t.published().to_string().contains("private.example"));
}
