//! S17, publication to the AsonChess app: what is sent, and changes made offline.
//! Against the stand-in service; tests/manual/s17.md says what is left.
//! Invented players only.

mod fx;
mod s17_support;

use fx::{fx02_at, fx02_at_plus};
use op_core::online::{Call};
use op_core::{GameResult};
use serde_json::{json, Value};
use s17_support::{A, NOW, connected, event, publish, view, status, published};

#[test]
fn t01_no_date_of_birth_is_sent_by_default() {
    assert!(event().snapshot().players.iter().all(|p| p.birth_year.is_none()));
}

#[test]
fn t02_a_fresh_pairing_is_not_shown() {
    let mut t = fx02_at_plus(5);
    assert_eq!(t.snapshot().rounds.len(), 5);
    t.publish_round(6).unwrap();
    assert_eq!(t.snapshot().rounds.len(), 6);
}

#[test]
fn t_c_122_the_snapshot_matches_and_older_ones_are_refused() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    let got = view(&mut c, &mut t, &number)["snapshot"].clone();
    for (i, round) in t.rounds.iter().enumerate() {
        for (b, board) in round.boards.iter().enumerate() {
            let sent = &got["rounds"][i]["games"][b];
            assert_eq!((&sent["white"], &sent["black"], &sent["result"]), (&json!(board.white), &json!(board.black), &json!(board.result)));
        }
    }
    let places = got["standings"][4]["places"].as_array().unwrap();
    for (sent, here) in places.iter().zip(t.standings()) {
        assert_eq!((&sent["number"], &sent["points"], &sent["values"]), (&json!(here.number), &json!(here.points), &json!(here.values)));
    }
    assert!(got["players"][0].get("birthYear").is_none());
    let mut old = t.snapshot();
    old.seal(1, NOW);
    let service = c.service.as_mut().unwrap();
    assert_eq!(service.put(A, &number, &old, NOW), Err(op_core::online::service::Refusal::Older));
}

#[test]
fn t_c_25_every_round_has_its_standings_however_late_it_is_published() {
    let mut t = fx02_at(9);
    t.name = "2026 Open".into();
    let snapshot = t.snapshot();
    assert_eq!(snapshot.standings.len(), 9);
    for table in &snapshot.standings {
        let here: Vec<u32> = t.standings_after(table.round).iter().map(|s| s.number).collect();
        assert_eq!(table.places.iter().map(|p| p.number).collect::<Vec<_>>(), here);
        assert!(table.places.iter().all(|p| p.values.len() == snapshot.info.tie_breaks.len()));
    }
}

#[test]
fn t_c_99_the_versions_of_each_round_are_sent() {
    let mut t = event();
    for round in 1..=5 {
        let program = if round <= 3 { "1.4.2" } else { "1.5.0" };
        t.office.round_versions.insert(round, op_core::office::Version { program: program.into(), engine: "0.5.0".into() });
    }
    let used: Vec<_> = t.snapshot().source.into_iter().map(|u| (u.from, u.to, u.program)).collect();
    assert_eq!(used, [(1, 3, "1.4.2".into()), (4, 5, "1.5.0".into())]);
}

#[test]
fn s17_n_the_engine_version_is_the_one_built_with() {
    assert!(include_str!("../Cargo.toml").contains(&format!("tag = \"v{}\"", op_core::office::ENGINE)));
}

#[test]
fn s17_e01_a_result_entered_offline_goes_out_when_the_network_is_back() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    c.run(&mut t, Call::Network { online: false, timeouts: 0 });
    t.set_result(4, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(publish(&mut c, &mut t, A)["queued"], 1);
    assert_eq!(status(&mut c, &mut t)["offline"], true);
    c.run(&mut t, Call::Network { online: true, timeouts: 0 });
    publish(&mut c, &mut t, A);
    assert_eq!(view(&mut c, &mut t, &number)["snapshot"]["rounds"][4]["games"][0]["result"], "draw");
}

#[test]
fn t_c_125_three_boards_offline_are_sent_in_order() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    let seq = status(&mut c, &mut t)["remote"]["seq"].as_u64().unwrap();
    c.run(&mut t, Call::Network { online: false, timeouts: 0 });
    for board in 0..3 {
        t.set_result(4, board, Some(GameResult::Draw)).unwrap();
        publish(&mut c, &mut t, A);
    }
    assert_eq!(status(&mut c, &mut t)["queued"], 3);
    c.run(&mut t, Call::Network { online: true, timeouts: 0 });
    assert_eq!(publish(&mut c, &mut t, A)["sent"], 3);
    let now = status(&mut c, &mut t);
    assert_eq!((&now["upToDate"], &now["remote"]["seq"], &now["queued"]), (&json!(true), &json!(seq + 3), &json!(0)));
    assert_eq!(view(&mut c, &mut t, &number)["snapshot"]["checksum"], now["digest"]);
}

#[test]
fn t05_offline_changes_wait_and_t_c_98_the_finished_event_is_known() {
    let mut c = connected();
    let mut t = fx02_at_plus(8);
    t.name = "2026 Open".into();
    t.publish_round(9).unwrap();
    publish(&mut c, &mut t, A);
    assert_eq!(status(&mut c, &mut t)["finished"], false);
    for board in 0..t.rounds[8].boards.len() {
        t.set_result(8, board, Some(GameResult::Draw)).unwrap();
    }
    let after = status(&mut c, &mut t);
    assert_eq!((&after["finished"], &after["upToDate"]), (&json!(true), &json!(false)));
}

#[test]
fn t_c_126_withdrawn_and_published_again_keeps_the_number() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    c.run(&mut t, Call::Withdraw { account: A.into(), at: NOW });
    let seen = view(&mut c, &mut t, &number);
    assert_eq!((&seen["state"], &seen["snapshot"]), (&json!("withdrawn"), &Value::Null));
    assert_eq!(publish(&mut c, &mut t, A)["number"], json!(number));
    assert_eq!(view(&mut c, &mut t, &number)["state"], "live");
}

#[test]
fn t07_a_withdrawn_event_shows_nothing() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    c.run(&mut t, Call::Withdraw { account: A.into(), at: NOW });
    assert!(view(&mut c, &mut t, &number)["snapshot"].is_null());
}

#[test]
fn t_c_127_the_chess_results_number_is_sent_along() {
    let mut c = connected();
    let mut t = event();
    c.run(&mut t, Call::ChessResults { account: A.into(), number: "https://chess-results.com/tnr123456.aspx".into(), at: NOW });
    assert_eq!(t.snapshot().chess_results, "123456");
}

#[test]
fn t_c_128_each_group_has_a_number_and_the_overview_lists_them() {
    let mut c = connected();
    let mut numbers = Vec::new();
    for group in ["甲组", "乙组", "丙组"] {
        let mut t = event();
        t.id = format!("event-{group}");
        t.name = format!("2026 汕头公开赛 {group}");
        t.group = "2026 汕头公开赛".into();
        // Each group has its own players; one list twice would be one event (S34 P01).
        for p in &mut t.players {
            p.name = format!("{group}{}", p.name);
            p.fide_id = None;
        }
        numbers.push(publish(&mut c, &mut t, A)["number"].clone());
    }
    let overview = c.run(&mut event(), Call::Overview { number: numbers[0].as_str().unwrap().into() });
    let listed: Vec<Value> = overview["events"].as_array().unwrap().iter().map(|e| e["number"].clone()).collect();
    assert_eq!(listed, numbers);
}

#[test]
fn t_c_29_the_chess_results_file_carries_the_event_and_says_what_is_missing() {
    let mut c = connected();
    let mut t = event();
    t.office.rated_fide = Some(true);
    let answer = c.run(&mut t, Call::Export { account: A.into(), at: NOW });
    assert_eq!(answer["missing"], json!(["fideEvent", "ratedNational"]));
    t.office.fide_event = "400123".into();
    t.office.rated_national = Some(false);
    let answer = c.run(&mut t, Call::Export { account: A.into(), at: NOW });
    let xml = answer["xml"].as_str().unwrap();
    assert_eq!(answer["missing"], json!([]));
    for part in ["<fideEventId>400123</fideEventId>", "<ratedFide>1</ratedFide>", "<ratedNational>0</ratedNational>", "<name>2026 汕头公开赛</name>"] {
        assert!(xml.contains(part), "{part}");
    }
}

#[test]
fn t_c_61_the_number_stays_with_its_event_and_an_earlier_upload_is_remembered() {
    let mut c = connected();
    let mut t = event();
    c.run(&mut t, Call::ChessResults { account: A.into(), number: "123456".into(), at: NOW });
    for _ in 0..2 {
        let xml = c.run(&mut t, Call::Export { account: A.into(), at: NOW })["xml"].clone();
        assert!(xml.as_str().unwrap().contains("<tournament number=\"123456\">"));
    }
    let mut copy = t.clone();
    copy.id = "event-copy".into();
    assert!(copy.chess_results_xml().unwrap().contains("<tournament number=\"\">"));
    let asked = c.run(&mut copy, Call::Export { account: A.into(), at: NOW });
    assert_eq!((&asked["refused"], &asked["number"]), (&json!("crSameTitle"), &json!("123456")));
}
