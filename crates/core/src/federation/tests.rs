//! S22: the federation's side. Players and events are made up.

use std::collections::BTreeMap;

use super::*;
use crate::{GameResult, Player, System, Tournament};

fn player(name: &str, fide: u64, rating: u32) -> Player {
    Player { name: name.into(), fide_id: Some(fide), rating: Some(rating), birth: "1990".into(), federation: "TST".into(), ..Player::default() }
}

/// A round robin of `names`, every game won by white, as a TRF report.
fn report(event: &str, names: &[(&str, u64, u32)], day: &str) -> String {
    let mut t = Tournament { name: event.into(), system: System::RoundRobin, rounds_planned: names.len() as u32 - 1, ..Tournament::default() };
    (t.info.start_date, t.info.end_date) = (day.into(), day.into());
    t.add_players(names.iter().map(|n| player(n.0, n.1, n.2)).collect()).unwrap();
    for round in 0..t.rounds_planned as usize {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            t.set_result(round, board, Some(GameResult::WhiteWins)).unwrap();
        }
    }
    t.trf_report(crate::trf::Version::Trf26, None).unwrap()
}

const PEOPLE: [(&str, u64, u32); 4] = [("Testa, Ada", 101, 1800), ("Testa, Bo", 102, 1700), ("Testa, Cy", 103, 1600), ("Testa, Di", 104, 1500)];

fn book() -> Book {
    let mut book = Book::default();
    book.handle(Request::Setup { code: "tst".into(), name: "Test Federation".into(), quarterly: false }).unwrap();
    let mut csv = String::from("ID;FideID;Name;Birth;Rating;Games\r\n");
    for (i, p) in PEOPLE.iter().enumerate() {
        csv.push_str(&format!("N{i};{};\"{}\";1990;{};40\r\n", p.1, p.0, p.2));
    }
    book.handle(Request::Members { csv }).unwrap();
    book
}

fn upload(book: &mut Book, period: &str, trf: String) -> u32 {
    let sent = Request::Upload { period: period.into(), trf, ids: BTreeMap::new(), by: "arbiter".into(), at: "2027-01-10".into() };
    book.handle(sent).unwrap().as_u64().unwrap() as u32
}

fn ask(book: &mut Book, request: Request) -> serde_json::Value {
    book.handle(request).unwrap()
}

#[test]
fn t01_elo_gives_the_same_changes_as_the_fide_estimate() {
    let trf = report("One", &PEOPLE, "2027/01/05");
    let fide = Tournament::from_trf(&trf).unwrap().rating_changes(3);
    let mut book = book();
    let id = upload(&mut book, "2027-01", trf);
    ask(&mut book, Request::Accept { submission: id });
    let changes = book.compute("2027-01").unwrap();
    assert_eq!(changes.len(), 4);
    for (i, change) in changes.iter().enumerate() {
        let own = f64::from(PEOPLE[i].2);
        let expected = (own + fide[i].change.unwrap()).round() as u32;
        assert_eq!(change.after, Some(expected), "{}", change.name);
        assert_eq!(change.k, 20.0);
    }
}

#[test]
fn t02_dwz_reproduces_the_example_tournament_of_the_dsb_rules() {
    // Wertungsordnung appendix 3.1 (valid from 8 June 2026): rating, index, age,
    // points, the opponents' ratings as the example counts them, We and Rn.
    // D's table prints 1200 for H where H is 1300; its We is that of 1300.
    type Row = (u32, u32, u32, f64, &'static [u32], f64, u32);
    let rows: [Row; 7] = [
        (2220, 31, 40, 7.0, &[2100, 2000, 1950, 1800, 1700, 1961, 1476], 5.990, 2245),
        (2100, 55, 22, 2.5, &[2220, 1800, 1961, 1179, 2329], 3.088, 2081),
        (2000, 25, 55, 1.0, &[2220, 1950, 2329, 1494], 1.873, 1978),
        (1950, 15, 16, 4.5, &[2220, 2000, 1800, 1961, 1300, 1476, 2329], 3.818, 1973),
        (1700, 8, 43, 3.0, &[2220, 1800, 1961, 1300, 1179, 2329, 1494], 3.241, 1692),
        (1640, 3, 24, 3.5, &[2220, 2100, 1950, 1800, 1700, 1476], 1.630, 1730),
        (1300, 77, 66, 1.0, &[1950, 1800, 1700, 1476, 1179, 1494], 1.308, 1292),
    ];
    for (rating, index, age, points, opponents, we, rn) in rows {
        let expected: f64 = opponents.iter().map(|&o| dwz_expected(i64::from(rating) - i64::from(o))).sum();
        assert!((expected - we).abs() < 0.0015, "{rating}: We {expected} {we}");
        let factor = dwz_factor(rating, index, age, points, expected);
        assert_eq!(dwz_new(rating, factor, points, expected), rn, "{rating}: K {factor}");
    }
}

#[test]
fn t03_a_report_with_three_unknown_players_lists_those_three() {
    let names = [PEOPLE[0], ("Nobody, Eve", 0, 1400), ("Nobody, Fay", 0, 1300), ("Nobody, Gil", 0, 1200)];
    let mut book = book();
    upload(&mut book, "2027-01", report("New people", &names, "2027/01/05"));
    let seen = ask(&mut book, Request::Overview { period: "2027-01".into() });
    let unmatched: Vec<&str> = seen["reports"][0]["unmatched"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(unmatched, ["Nobody, Eve", "Nobody, Fay", "Nobody, Gil"]);
    ask(&mut book, Request::NewMember { submission: 1, number: 2, national_id: "N9".into() });
    ask(&mut book, Request::Assign { submission: 1, number: 3, national_id: "N3".into() });
    let seen = ask(&mut book, Request::Overview { period: "2027-01".into() });
    assert_eq!(seen["reports"][0]["unmatched"].as_array().unwrap().len(), 1);
}

#[test]
fn t04_the_same_game_in_two_events_is_reported_as_twice() {
    let mut book = book();
    upload(&mut book, "2027-01", report("One", &PEOPLE[..2], "2027/01/05"));
    upload(&mut book, "2027-01", report("Again", &PEOPLE[..2], "2027/01/05"));
    upload(&mut book, "2027-01", report("Later", &PEOPLE[..2], "2027/01/20"));
    let twice = book.twice("2027-01");
    assert_eq!(twice.len(), 1);
    assert_eq!((twice[0].submission, twice[0].other, twice[0].round), (2, 1, 1));
}

#[test]
fn t05_nothing_is_published_while_a_report_waits() {
    let mut book = book();
    upload(&mut book, "2027-01", report("One", &PEOPLE, "2027/01/05"));
    let publish = Request::Publish { period: "2027-01".into(), at: "2027-02-01".into() };
    assert_eq!(book.handle(publish.clone()), Err("fedPending"));
    ask(&mut book, Request::Accept { submission: 1 });
    ask(&mut book, publish);
}

#[test]
fn t06_a_published_period_is_locked_and_not_computed_again() {
    let mut book = book();
    upload(&mut book, "2027-01", report("One", &PEOPLE, "2027/01/05"));
    ask(&mut book, Request::Accept { submission: 1 });
    ask(&mut book, Request::Publish { period: "2027-01".into(), at: "2027-02-01".into() });
    assert_eq!(book.handle(Request::Compute { period: "2027-01".into() }), Err("fedPeriodLocked"));
    assert_eq!(book.handle(Request::Publish { period: "2027-01".into(), at: "x".into() }), Err("fedPeriodLocked"));
    assert_eq!(book.handle(Request::Return { submission: 1, note: "late".into() }), Err("fedPeriodLocked"));
    ask(&mut book, Request::Unlock { period: "2027-01".into(), by: "admin".into(), at: "2027-02-02".into() });
    assert_eq!(book.log, ["2027-02-02\tunlock\t2027-01\tadmin"]);
    ask(&mut book, Request::Compute { period: "2027-01".into() });
}

#[test]
fn t07_new_rules_leave_an_old_period_as_it_was() {
    let mut book = book();
    upload(&mut book, "2027-01", report("One", &PEOPLE, "2027/01/05"));
    ask(&mut book, Request::Accept { submission: 1 });
    let before = book.compute("2027-01").unwrap();
    let mut system = RatingSystem { version: "2027-02".into(), ..RatingSystem::default() };
    system.params.k_table = vec![KRow { k: 40, ..KRow::default() }];
    ask(&mut book, Request::System { system });
    assert_eq!(book.compute("2027-01").unwrap(), before);
    upload(&mut book, "2027-02", report("Two", &PEOPLE, "2027/02/05"));
    ask(&mut book, Request::Accept { submission: 2 });
    assert_eq!(book.compute("2027-02").unwrap()[0].k, 40.0);
}

#[test]
fn t08_the_published_list_is_read_by_the_desktop_national_lists() {
    let mut book = book();
    upload(&mut book, "2027-01", report("One", &PEOPLE, "2027/01/05"));
    ask(&mut book, Request::Accept { submission: 1 });
    ask(&mut book, Request::Publish { period: "2027-01".into(), at: "2027-02-01".into() });
    let list = ask(&mut book, Request::List { period: "2027-01".into() });
    let bytes = list.as_str().unwrap().as_bytes();
    let preview = crate::ratings::preview(bytes, &BTreeMap::new()).unwrap();
    let mut library = crate::ratings::Library::default();
    let origin = crate::ratings::Origin::default();
    assert_eq!(library.add_national("TST", bytes, preview.mapping, origin).unwrap().count, 4);
    let found = library.query(None, crate::ratings::Query::ByIds { text: "101".into() }).unwrap();
    let after = ask(&mut book, Request::History { national_id: "N0".into() })[0]["rating"].as_u64().unwrap();
    assert!(found.to_string().contains(&format!("\"standard\":{after}")), "{found}");
    assert!(found.to_string().contains("\"nationalId\":\"N0\""), "{found}");
}

#[test]
fn t09_ten_thousand_members_and_a_thousand_events_in_thirty_seconds() {
    let mut book = Book::default();
    let mut csv = String::from("ID;Name;Birth;Rating\n");
    for i in 0..10_000 {
        csv.push_str(&format!("M{i};\"Member, {i}\";1990;{}\n", 1200 + i % 900));
    }
    book.handle(Request::Members { csv }).unwrap();
    // Ten players and five rounds an event, sent as the sender's national IDs.
    let names: Vec<(String, u64, u32)> = (0..10).map(|i| (format!("Seat, {i}"), 0, 2000 - i * 10)).collect();
    let seats: Vec<(&str, u64, u32)> = names.iter().map(|n| (n.0.as_str(), n.1, n.2)).collect();
    let trf = report("Batch", &seats, "2027/01/05");
    let start = std::time::Instant::now();
    for event in 0..1000u32 {
        let ids = (1..=10).map(|n| (n.to_string(), format!("M{}", (event * 10 + n - 1) % 10_000))).collect();
        let sent = Request::Upload { period: "2027-01".into(), trf: trf.clone(), ids, by: "a".into(), at: "b".into() };
        let id = book.handle(sent).unwrap().as_u64().unwrap() as u32;
        book.handle(Request::Accept { submission: id }).unwrap();
    }
    book.handle(Request::Overview { period: "2027-01".into() }).unwrap();
    assert_eq!(book.compute("2027-01").unwrap().len(), 10_000);
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
}

/// The request as the screens send it: the member numbers arrive under text keys.
#[test]
fn s22_n01_an_upload_from_the_screen_is_read() {
    let sent = serde_json::json!({ "do": "upload", "period": "2027-01", "trf": "", "ids": { "1": "M1" }, "by": "", "at": "" });
    assert!(serde_json::from_value::<Request>(sent).is_ok());
}
