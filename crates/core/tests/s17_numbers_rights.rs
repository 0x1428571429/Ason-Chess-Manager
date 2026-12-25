//! S17, publication to the AsonChess app: numbers, titles and who may publish.
//! Against the stand-in service; tests/manual/s17.md says what is left.
//! Invented players only.

mod fx;
mod s17_support;

use fx::{fx02_at};
use op_core::online::service::{Meta};
use op_core::online::{Call};
use op_core::{GameResult, Tournament};
use serde_json::{json};
use s17_support::{A, B, NOW, DAY, connected, event, publish, view, status, published, events};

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
