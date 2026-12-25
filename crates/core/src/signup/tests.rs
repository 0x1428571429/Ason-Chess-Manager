//! S21 registration and fees: cases T01–T05, S21-B01, S21-B02, T-C-21, T-C-22, T-R2-18.
//! Invented players only.

use serde_json::{json, Value};

use super::*;
use crate::{Error, Need, System};

const NOW: &str = "2026-12-20T10:00:00";

fn open(cap: u32) -> Tournament {
    let mut t = Tournament::new("Open", System::Swiss, 3);
    t.info.start_date = "2027-01-10".into();
    t.form.cap = cap;
    t.form.pay_link = "https://pay.example/organizer".into();
    t
}

fn send(t: &mut Tournament, now: &str, players: Value) -> Result<Receipt, Error> {
    let submission: Submission = serde_json::from_value(json!({ "players": players })).unwrap();
    t.submit(submission, Context { now, seed: "a-test-seed", origin: Origin::Online })
}

fn adult(name: &str, contact: &str) -> Value {
    json!({ "name": name, "birth": "1990-05-01", "sex": "f", "federation": "CHN", "contact": contact })
}

fn child(name: &str, contact: &str) -> Value {
    json!({ "name": name, "birth": "2016-05-01", "sex": "m", "federation": "CHN", "contact": contact,
            "guardian": "Adult Example", "guardianConsent": true })
}

fn signup(t: &Tournament, at: usize) -> &Signup {
    t.registrations[at].signup.as_deref().unwrap()
}

#[test]
fn t01_a_fide_id_brings_the_name_and_rating() {
    let row = |c: [&str; 6]| {
        let [id, name, fed, sex, srtng, born] = c;
        format!("{id:<15}{name:<61}{fed:<4}{sex:<4}{:<5}{:<5}{srtng:<6}{:<4}{:<6}{:<4}{:<6}{:<4}{born:<7}Flag\n", "", "", "", "", "", "", "")
    };
    let head = row(["ID Number", "Name", "Fed", "Sex", "SRtng", "B-day"]).replacen("     SRtng", "WTit SRtng", 1);
    let list = head + &row(["8600123", "Example, Zhang", "CHN", "M", "2412", "1999"]);
    let mut library = crate::ratings::Library::default();
    library.add_fide(list.into_bytes(), crate::ratings::Origin { date: "2026-12-01".into(), ..Default::default() }).unwrap();
    let found = lookup(&library, 8600123, crate::ratings::RatingKind::Standard).unwrap();
    assert_eq!((found["name"].as_str(), found["rating"].as_u64()), (Some("Example, Zhang"), Some(2412)));
    assert!(found.get("birth").is_none());
    assert!(lookup(&library, 1, crate::ratings::RatingKind::Standard).is_none());
}

#[test]
fn t02_registering_twice_is_recognized() {
    let mut t = open(0);
    let first = send(&mut t, NOW, json!([adult("Li Example", "13800000001")])).unwrap().players[0].clone();
    // The same name, birth and phone, one field written otherwise.
    let mut again = adult("Li Example", "13800000001");
    again["club"] = json!("Another Club");
    let second = send(&mut t, NOW, json!([again])).unwrap().players[0].clone();
    assert!(second.already && second.number == first.number && second.token == first.token);
    assert_eq!(t.registrations.len(), 1);
    // A FIDE ID is public: it alone does not give the link away.
    let mut known = adult("Wang Example", "13800000002");
    known["fideId"] = json!(8600123);
    send(&mut t, NOW, json!([known.clone()])).unwrap();
    known["contact"] = json!("somebody-else@example.com");
    let stranger = send(&mut t, NOW, json!([known])).unwrap().players[0].clone();
    assert!(stranger.already && stranger.token.is_empty());
}

#[test]
fn t03_over_the_limit_joins_the_waiting_list() {
    let mut t = open(2);
    for name in ["A Example", "B Example"] {
        assert_eq!(send(&mut t, NOW, json!([adult(name, name)])).unwrap().players[0].waiting, 0);
    }
    assert_eq!(send(&mut t, NOW, json!([adult("C Example", "c")])).unwrap().players[0].waiting, 1);
    assert_eq!(send(&mut t, NOW, json!([adult("D Example", "d")])).unwrap().players[0].waiting, 2);
    assert!(t.promotable(NOW).is_none());
    t.signup(Action::Decide { places: vec![0], verdict: Verdict::Reject }).unwrap();
    assert_eq!(t.promotable(NOW).map(|p| p.name.as_str()), Some("C Example"));
    t.form.rules.no_waitlist = true;
    assert_eq!(send(&mut t, NOW, json!([adult("E Example", "e")])), Err(Error::Full));
}

#[test]
fn t04_an_unpaid_place_is_free_again_after_30_minutes() {
    let mut t = open(1);
    t.form.rules.fee_cents = 20_000;
    let first = send(&mut t, "2026-12-20T10:00:00", json!([adult("A Example", "a")])).unwrap().players[0].clone();
    assert_eq!((t.places_taken("2026-12-20T10:29:59"), t.places_taken("2026-12-20T10:30:00")), (1, 0));
    assert_eq!(t.status(&first.token, "2026-12-20T10:30:00").unwrap()["state"], "expired");
    assert_eq!(send(&mut t, "2026-12-20T10:31:00", json!([adult("B Example", "b")])).unwrap().players[0].waiting, 0);
    // A sandbox notice arriving late takes the place back.
    t.payment(Notice::Paid { number: first.number }).unwrap();
    assert_eq!(t.places_taken("2026-12-20T11:00:00"), 2);
}

#[test]
fn t05_a_minor_needs_a_guardian() {
    let mut t = open(0);
    let mut alone = child("Young Example", "p@example.com");
    alone.as_object_mut().unwrap().remove("guardian");
    assert_eq!(send(&mut t, NOW, json!([alone.clone()])), Err(Error::MissingField));
    alone["guardian"] = json!("Adult Example");
    alone["guardianConsent"] = json!(false);
    assert_eq!(send(&mut t, NOW, json!([alone.clone()])), Err(Error::MissingField));
    assert!(t.registrations.is_empty());
    alone["guardianConsent"] = json!(true);
    send(&mut t, NOW, json!([alone])).unwrap();
    assert!(signup(&t, 0).minor && signup(&t, 0).guardian_consent);
    assert!(!t.published().to_string().contains("Adult Example"));
    // A pasted list is not refused; the review list shows what is missing.
    t.add_text("name,birth,sex,federation,contact,form\nPasted Example,2016,f,CHN,x@example.com,1").unwrap();
    assert!(signup(&t, 1).minor && !signup(&t, 1).guardian_consent);
}

#[test]
fn s21_b01_the_41st_of_40_is_first_on_the_waiting_list() {
    let mut t = open(40);
    for n in 0..40 {
        send(&mut t, NOW, json!([adult(&format!("Player {n}"), &format!("p{n}"))])).unwrap();
    }
    let form = t.form_spec(NOW);
    assert_eq!((form["signup"]["full"].as_bool(), form["signup"]["waitlist"].as_bool()), (Some(true), Some(true)));
    let last = send(&mut t, NOW, json!([adult("Player 40", "p40")])).unwrap();
    assert_eq!(last.players[0].waiting, 1);
}

#[test]
fn s21_b02_closed_from_the_deadline_on() {
    let mut t = open(0);
    t.form.deadline = "2026-12-31T18:00".into();
    send(&mut t, "2026-12-31T17:59:59", json!([adult("A Example", "a")])).unwrap();
    assert_eq!(send(&mut t, "2026-12-31T18:00:00", json!([adult("B Example", "b")])), Err(Error::Closed));
    assert_eq!(t.form_spec("2026-12-31T18:00:00")["signup"]["closed"], true);
    // A date alone stays open to the end of that day.
    t.form.deadline = "2026-12-31".into();
    send(&mut t, "2026-12-31T23:59:59", json!([adult("C Example", "c")])).unwrap();
}

#[test]
fn t_c_21_one_contact_enters_three_and_pays_once() {
    let mut t = open(0);
    t.form.rules.fee_cents = 20_000;
    let mail = "family@example.com";
    let mut second = child("B Example", "");
    second["contact"] = json!("");
    let receipt = send(&mut t, NOW, json!([child("A Example", mail), second, child("C Example", mail)])).unwrap();
    assert_eq!((receipt.players.len(), receipt.total_cents), (3, 60_000));
    assert!(t.registrations.iter().all(|p| p.contact == mail && p.signup.as_ref().unwrap().order == receipt.players[0].number));
    t.payment(Notice::Paid { number: receipt.players[0].number }).unwrap();
    assert!(t.registrations.iter().all(|p| p.paid));
    // One refused: none entered.
    let mut bad = child("E Example", mail);
    bad["guardian"] = json!("");
    assert!(send(&mut t, NOW, json!([child("D Example", mail), bad])).is_err());
    assert_eq!(t.registrations.len(), 3);
    t.signup(Action::Decide { places: vec![0, 1, 2], verdict: Verdict::Accept }).unwrap();
    assert_eq!(t.players.len(), 3);
}

#[test]
fn t_c_22_family_price_total_and_refund() {
    let mut t = open(0);
    t.form.rules.fee_cents = 20_000;
    t.form.rules.family_off_cents = 5_000;
    let mail = "family@example.com";
    let receipt = send(&mut t, NOW, json!([child("A Example", mail), child("B Example", mail), child("C Example", mail)])).unwrap();
    assert_eq!(receipt.players.iter().map(|p| p.due_cents).collect::<Vec<_>>(), [20_000, 15_000, 15_000]);
    assert_eq!(receipt.total_cents, 50_000);
    let order = receipt.players[0].number;
    t.payment(Notice::Paid { number: order }).unwrap();
    t.payment(Notice::Refunded { number: receipt.players[2].number }).unwrap();
    assert_eq!(signup(&t, 2).refunded_cents, 15_000);
    assert_eq!(t.order_balance(order), 35_000);
}

#[test]
fn t_r2_18_a_sandbox_payment_confirms_unless_switched_off() {
    for (manual, state) in [(false, "confirmed"), (true, "pending")] {
        let mut t = open(0);
        t.form.rules.fee_cents = 20_000;
        t.form.rules.confirm_manually = manual;
        let ticket = send(&mut t, NOW, json!([adult("A Example", "a")])).unwrap().players[0].clone();
        t.payment(Notice::Failed { number: ticket.number }).unwrap();
        assert_eq!(signup(&t, 0).pay, Pay::Pending);
        t.payment(Notice::Paid { number: ticket.number }).unwrap();
        assert_eq!(t.status(&ticket.token, NOW).unwrap()["state"], state);
        t.payment(Notice::Refunded { number: ticket.number }).unwrap();
        assert_eq!(t.status(&ticket.token, NOW).unwrap()["state"], "pending");
    }
}

#[test]
fn nothing_is_owed_without_a_way_to_pay_and_fields_stay_as_set() {
    let mut t = open(0);
    t.form.pay_link = String::new();
    t.form.rules.fee_cents = 20_000;
    t.form.fields.insert("group".into(), Need::Required);
    assert_eq!(send(&mut t, NOW, json!([adult("A Example", "a")])), Err(Error::MissingField));
    let mut with = adult("A Example", "a");
    with["group"] = json!("U14");
    // Nobody outside can say they have paid or are present.
    with["paid"] = json!(true);
    with["present"] = json!(true);
    send(&mut t, NOW, json!([with])).unwrap();
    assert_eq!((signup(&t, 0).pay, signup(&t, 0).due_cents), (Pay::Free, 0));
    assert!(!t.registrations[0].paid && !t.registrations[0].present);
    assert_eq!(t.registrations[0].group, "U14");
}

#[test]
fn t_f20_an_export_leaves_out_what_was_given_to_register_online() {
    let mut t = open(0);
    send(&mut t, NOW, json!([adult("A Example", "13800000001")])).unwrap();
    t.signup(Action::Decide { places: vec![0], verdict: Verdict::Accept }).unwrap();
    let csv = t.players_csv();
    assert!(csv.contains("A Example") && !csv.contains("13800000001"));
}
