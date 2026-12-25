//! S17, publication to the AsonChess app, against the stand-in service. Where
//! a case also asks for something the app shows, only this program's side is
//! tested here; tests/manual/s17.md says what is left. Invented players only.

mod fx;

use fx::{fx02_at, fx02_at_plus};
use op_core::online::service::Meta;
use op_core::online::{Call, Client};
use op_core::{GameResult, Tournament};
use serde_json::{json, Value};

const A: &str = "arbiter-a";
const B: &str = "arbiter-b";
/// 2026-12-24 12:00 UTC.
const NOW: u64 = 1_798_113_600_000;
const DAY: u64 = 86_400_000;

fn connected() -> Client {
    let mut c = Client::default();
    c.run(&mut fx02_at(1), Call::Connect);
    c
}

/// FX-14: FX-02 after round 5, with a title that says its year.
fn event() -> Tournament {
    let mut t = fx02_at(5);
    t.id = "event-1".into();
    t.name = "2026 汕头公开赛".into();
    t.info.start_date = "2026-12-20".into();
    t.info.city = "汕头".into();
    t.info.organizer = "汕头棋协".into();
    t
}

fn publish(c: &mut Client, t: &mut Tournament, account: &str) -> Value {
    c.run(t, Call::Publish { account: account.into(), at: NOW })
}

fn view(c: &mut Client, t: &mut Tournament, number: &str) -> Value {
    c.run(t, Call::View { number: number.into() })
}

fn status(c: &mut Client, t: &mut Tournament) -> Value {
    c.run(t, Call::Status {})
}

fn published(c: &mut Client) -> (Tournament, String) {
    let mut t = event();
    let answer = publish(c, &mut t, A);
    let number = answer["number"].as_str().unwrap_or_else(|| panic!("{answer}")).to_owned();
    (t, number)
}

fn events(c: &Client) -> usize {
    c.service.as_ref().unwrap().events.len()
}

#[test]
fn t_c_54_three_tries_with_a_timeout_make_one_event() {
    let mut c = connected();
    let mut t = event();
    c.run(&mut t, Call::Network { online: true, timeouts: 1 });
    assert_eq!(publish(&mut c, &mut t, A)["refused"], "timeout");
    let first = t.office.online.number.clone();
    publish(&mut c, &mut t, A);
    t.set_result(4, 0, Some(GameResult::Draw)).unwrap();
    let last = publish(&mut c, &mut t, A);
    assert_eq!(last["number"], json!(first));
    assert_eq!(events(&c), 1);
    assert_eq!(view(&mut c, &mut t, &first)["snapshot"]["rounds"][4]["games"][0]["result"], "draw");
}

#[test]
fn t_c_55_the_same_title_is_stopped_and_t_c_56_can_take_the_number_over() {
    let mut c = connected();
    let (_, number) = published(&mut c);
    let mut other = fx02_at(2);
    other.id = "event-2".into();
    other.name = "２０２６ 汕头公开赛  ".into();
    let answer = publish(&mut c, &mut other, A);
    assert_eq!(answer["refused"], "sameTitle");
    let listed = &answer["events"][0];
    assert_eq!((&listed["title"], &listed["date"], &listed["place"], &listed["publisher"]), (&json!("2026 汕头公开赛"), &json!("2026-12-20"), &json!("汕头"), &json!("汕头棋协")));
    assert_eq!((listed["number"].as_str(), listed["own"].as_bool()), (Some(number.as_str()), Some(true)));
    assert_eq!(events(&c), 1);

    let adopted = c.run(&mut other, Call::Adopt { account: A.into(), number: number.clone(), at: NOW });
    assert_eq!(adopted["number"], json!(number));
    assert_eq!(view(&mut c, &mut other, &number)["snapshot"]["rounds"].as_array().unwrap().len(), 2);
    assert_eq!(events(&c), 1);
}

#[test]
fn t_c_57_another_account_can_neither_update_nor_take_over() {
    let mut c = connected();
    let (_, number) = published(&mut c);
    let mut other = event();
    other.id = "event-2".into();
    let answer = publish(&mut c, &mut other, B);
    assert_eq!((&answer["refused"], &answer["events"][0]["own"]), (&json!("sameTitle"), &json!(false)));
    let forced = c.run(&mut other, Call::Adopt { account: B.into(), number, at: NOW });
    assert_eq!(forced["refused"], "notAllowed");
}

#[test]
fn t_c_58_a_copy_gets_its_own_link_and_leaves_the_first_alone() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    let before = view(&mut c, &mut t, &number);
    let mut copy = t.clone();
    copy.id = "event-copy".into();
    assert_eq!(publish(&mut c, &mut copy, A)["refused"], "sameTitle");
    copy.name = "2026 汕头公开赛（少年组）".into();
    // Another title is not enough for the same players on the same day (S34 P01).
    assert_eq!(publish(&mut c, &mut copy, A)["findings"][0]["id"], "p01");
    copy.info.start_date = "2027-01-20".into();
    copy.info.end_date = "2027-01-24".into();
    let answer = publish(&mut c, &mut copy, A);
    assert_ne!(answer["number"], json!(number));
    assert_eq!(view(&mut c, &mut t, &number), before);
}

#[test]
fn t_c_60_the_file_keeps_its_number_and_a_rebuilt_one_is_stopped() {
    let mut c = connected();
    let (t, number) = published(&mut c);
    let mut moved = Tournament::from_json(&t.json().unwrap()).unwrap();
    assert_eq!(publish(&mut c, &mut moved, A)["number"], json!(number));
    let mut rebuilt = Tournament::from_trf(&t.trf()).unwrap();
    rebuilt.id = "from-trf".into();
    rebuilt.name = t.name.clone();
    assert_eq!(publish(&mut c, &mut rebuilt, A)["refused"], "sameTitle");
    assert_eq!(c.run(&mut rebuilt, Call::Adopt { account: A.into(), number: number.clone(), at: NOW })["number"], json!(number));
}

#[test]
fn t_c_62_two_events_of_one_title_are_named_and_merged() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    // Old data: a second event a letter away.
    let meta = Meta { title: "2026 汕头公开赛A".into(), ..Meta::default() };
    let second = c.run(&mut t, Call::Site { change: op_core::online::Site::Publish { account: A.into(), internal_id: "old".into(), meta, at: NOW } });
    let second = second["number"].as_str().unwrap().to_owned();
    let owned = c.run(&mut t, Call::Owned { account: A.into() });
    assert_eq!(owned["near"], json!([[number, second]]));
    c.run(&mut t, Call::Merge { account: A.into(), keep: number.clone(), drop: second.clone() });
    assert_eq!(view(&mut c, &mut t, &second)["number"], json!(number));
}

#[test]
fn t_c_96_an_event_removed_on_the_site_says_so_and_can_be_published_anew() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    let site = |change| Call::Site { change };
    c.run(&mut t, site(op_core::online::Site::Trash { account: A.into(), number: number.clone(), at: NOW }));
    assert_eq!(publish(&mut c, &mut t, A)["refused"], "inBin");
    let restored = c.run(&mut t, Call::Restore { account: A.into(), at: NOW });
    assert_eq!(restored["number"], json!(number));
    c.run(&mut t, site(op_core::online::Site::Delete { account: A.into(), number: number.clone(), at: NOW - 4 * DAY }));
    let answer = publish(&mut c, &mut t, A);
    assert_eq!((&answer["refused"], &answer["removed"]), (&json!("deleted"), &json!(NOW - 4 * DAY)));
    let anew = c.run(&mut t, Call::Renew { account: A.into(), at: NOW });
    assert!(anew["number"].as_str().is_some_and(|n| n != number), "{anew}");
}

#[test]
fn t_c_97_what_the_service_holds_is_checked_against_what_is_here() {
    let mut c = connected();
    let (mut t, _) = published(&mut c);
    let same = status(&mut c, &mut t);
    assert_eq!((&same["upToDate"], &same["remote"]["checksum"]), (&json!(true), &same["digest"]));
    t.set_result(4, 0, Some(GameResult::Draw)).unwrap();
    let behind = status(&mut c, &mut t);
    assert_eq!((&behind["upToDate"], &behind["remote"]["round"]), (&json!(false), &json!(5)));
    assert!(behind["changes"].as_u64().unwrap() >= 1);
    publish(&mut c, &mut t, A);
    assert_eq!(status(&mut c, &mut t)["upToDate"], true);
}

#[test]
fn t_c_100_the_right_to_publish_can_be_handed_on() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    assert_eq!(publish(&mut c, &mut t, B)["refused"], "notAllowed");
    c.run(&mut t, Call::Offer { account: A.into(), to: B.into() });
    c.run(&mut t, Call::Accept { account: B.into(), number: number.clone() });
    let mut elsewhere = Tournament::from_json(&t.json().unwrap()).unwrap();
    assert_eq!(publish(&mut c, &mut elsewhere, B)["number"], json!(number));
    assert_eq!(publish(&mut c, &mut t, A)["refused"], "notAllowed");
    assert_eq!(publish(&mut c, &mut t, "arbiter-c")["refused"], "notAllowed");
}

#[test]
fn t_c_102_only_the_year_of_birth_leaves_and_only_when_asked() {
    let mut t = event();
    for p in &mut t.players {
        p.birth = "2014-03-09".into();
        p.contact = "someone@example.invalid".into();
    }
    let without = serde_json::to_string(&t.snapshot()).unwrap();
    assert!(!without.contains("birthYear") && !without.contains("03-09") && !without.contains("example.invalid"));
    t.office.online.birth_year = true;
    let with = serde_json::to_string(&t.snapshot()).unwrap();
    assert!(with.contains("\"birthYear\":2014") && !with.contains("03-09"));
    // The results page and the standings file carry neither. The TRF report to the federation keeps the full date, which it asks for.
    for kind in ["page", "standings"] {
        let (text, _) = t.export(kind).unwrap();
        assert!(!text.contains("2014-03-09") && !text.contains("example.invalid"), "{kind}");
    }
}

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

fn follow(c: &mut Client, t: &mut Tournament, number: &str, player: u32) {
    c.run(t, Call::Follow { number: number.into(), players: vec![player] });
}

fn pushed(c: &mut Client, t: &mut Tournament, number: &str) -> Vec<String> {
    view(c, t, number)["pushed"].as_array().unwrap().iter().map(|p| p["text"].as_str().unwrap().to_owned()).collect()
}

/// Round 6 published, with the players of its board 12 named.
fn board_twelve() -> (Client, Tournament, String, u32) {
    let mut c = connected();
    let mut t = fx02_at_plus(5);
    t.name = "2026 汕头公开赛".into();
    let (white, black) = (t.rounds[5].boards[11].white, t.rounds[5].boards[11].black);
    t.players[white as usize - 1].name = "杨某某".into();
    t.players[black as usize - 1].name = "张某某".into();
    t.players[black as usize - 1].rating = Some(1856);
    let number = publish(&mut c, &mut t, A)["number"].as_str().unwrap().to_owned();
    follow(&mut c, &mut t, &number, white);
    t.publish_round(6).unwrap();
    publish(&mut c, &mut t, A);
    (c, t, number, white)
}

#[test]
fn s17_n08_the_new_pairing_is_told() {
    let (mut c, mut t, number, _) = board_twelve();
    assert_eq!(pushed(&mut c, &mut t, &number), ["杨某某 第 6 轮：第 12 台执白，对手 张某某（1856）"]);
}

#[test]
fn s17_n09_a_corrected_result_is_told() {
    let (mut c, mut t, number, _) = board_twelve();
    for result in [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins] {
        t.set_result(5, 11, Some(result)).unwrap();
        publish(&mut c, &mut t, A);
    }
    let all = pushed(&mut c, &mut t, &number);
    assert_eq!(all[2], "第 6 轮成绩已更正：杨某某 对 张某某 由 1-0 改为 ½-½");
    assert_eq!(all.len(), 3);
}

#[test]
fn s17_n10_the_final_place_is_told_once() {
    let mut c = connected();
    let mut t = fx02_at_plus(8);
    t.name = "2026 汕头公开赛".into();
    t.publish_round(9).unwrap();
    for board in 0..t.rounds[8].boards.len() {
        t.set_result(8, board, Some(GameResult::Draw)).unwrap();
    }
    let done = t.clone();
    let place = done.standings().into_iter().nth(7).unwrap();
    t.players[place.number as usize - 1].name = "杨某某".into();
    t.set_result(8, 0, None).unwrap();
    let number = publish(&mut c, &mut t, A)["number"].as_str().unwrap().to_owned();
    follow(&mut c, &mut t, &number, place.number);
    t.set_result(8, 0, Some(GameResult::Draw)).unwrap();
    publish(&mut c, &mut t, A);
    publish(&mut c, &mut t, A);
    let text = format!("2026 汕头公开赛已结束，杨某某 第 8 名，{} 分", place.points);
    assert_eq!(pushed(&mut c, &mut t, &number).iter().filter(|p| **p == text).count(), 1);
}

#[test]
fn s17_n01_a_changed_published_pairing_carries_its_reason() {
    let mut c = connected();
    let mut t = fx02_at_plus(5);
    t.name = "2026 汕头公开赛".into();
    t.publish_round(6).unwrap();
    let number = publish(&mut c, &mut t, A)["number"].as_str().unwrap().to_owned();
    let flip = op_core::adjust::Op::Flip { board: 0 };
    let consent = |reason: &str| op_core::adjust::Consent { force: true, reason: reason.into(), at: "2026-12-24".into() };
    assert_eq!(t.adjust(6, &flip, &consent("")), Err(op_core::Error::NeedReason));
    t.adjust(6, &flip, &consent("colours entered wrongly")).unwrap();
    publish(&mut c, &mut t, A);
    let seen = view(&mut c, &mut t, &number);
    assert_eq!(seen["snapshot"]["corrections"][0], json!({ "round": 6, "reason": "colours entered wrongly" }));
}

#[test]
fn s17_b01_no_more_than_three_messages_a_round() {
    let (mut c, mut t, number, _) = board_twelve();
    for result in [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins, GameResult::Draw, GameResult::WhiteWins] {
        t.set_result(5, 11, Some(result)).unwrap();
        publish(&mut c, &mut t, A);
    }
    assert_eq!(pushed(&mut c, &mut t, &number).len(), 3);
}

#[test]
fn t_c_05_a_copy_is_given_a_number_of_its_own() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    let before = view(&mut c, &mut t, &number);
    let mut copy = t.clone();
    copy.id = "event-copy".into();
    copy.name = "2027 汕头公开赛".into();
    assert_eq!(status(&mut c, &mut copy)["number"], "");
    assert_ne!(publish(&mut c, &mut copy, A)["number"], json!(number));
    assert_eq!(view(&mut c, &mut t, &number), before);
}

#[test]
fn t_c_06_what_is_sent_lists_every_tie_break_value_as_here() {
    let t = event();
    let snapshot = t.snapshot();
    let last = snapshot.standings.last().unwrap();
    assert_eq!(snapshot.info.tie_breaks.len(), t.tie_break_list().len());
    for (sent, here) in last.places.iter().zip(t.standings()) {
        assert_eq!(sent.values, here.values);
    }
}

#[test]
fn t04_a_published_pairing_is_not_changed_without_a_reason() {
    let mut t = fx02_at_plus(5);
    t.publish_round(6).unwrap();
    let consent = op_core::adjust::Consent { force: true, reason: String::new(), at: "2026-12-24".into() };
    assert_eq!(t.adjust(6, &op_core::adjust::Op::Flip { board: 0 }, &consent), Err(op_core::Error::NeedReason));
}

#[test]
fn t_c_59_a_published_event_is_not_asked_for_a_year_again() {
    let mut c = connected();
    let (mut t, number) = published(&mut c);
    t.name = "汕头公开赛".into();
    assert_eq!(publish(&mut c, &mut t, A)["number"], json!(number));
}

#[test]
fn t_c_99_printed_lists_name_the_versions_that_paired_each_round() {
    use op_core::office::Version;
    use op_core::reports::{Format, List, Request};
    let mut t = fx02_at_plus(5);
    let version = |program: &str| Version { program: program.into(), engine: "0.5.0".into() };
    for round in 1..=5 {
        t.office.round_versions.insert(round, version(if round < 4 { "1.4.1" } else { "1.4.2" }));
    }
    let mut request = Request::of(List::Standings);
    request.labels = [("footer.engine".to_owned(), "A {n} E {m} R {k}".to_owned())].into();
    let text = t.report(&request, Format::Html).text;
    assert!(text.contains("A 1.4.1 E 0.5.0 R 1–3"), "{text}");
    assert!(text.contains("A 1.4.2 E 0.5.0 R 4–5"));
    assert!(!text.contains("Open Swiss Manager"));
}
