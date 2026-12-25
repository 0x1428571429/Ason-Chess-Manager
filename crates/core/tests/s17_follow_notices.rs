//! S17, publication to the AsonChess app: following a player, notices and printed versions.
//! Against the stand-in service; tests/manual/s17.md says what is left.
//! Invented players only.

mod fx;
mod s17_support;

use fx::{fx02_at_plus};
use op_core::online::{Call, Client};
use op_core::{GameResult, Tournament};
use serde_json::{json};
use s17_support::{A, connected, event, publish, view, status, published};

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
