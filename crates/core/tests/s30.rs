//! S30, notifications, against the stand-in service and the fake channels.
//! The words of each message are tested in app/tests/s30.test.ts. Invented
//! players only.

mod fx;

use fx::fx02_at;
use op_core::online::notify::{day_start, Channel, Kind, Message, Outcome, QUIET};
use op_core::online::{Ask, Call, Client};
use op_core::{GameResult, Tournament};
use serde_json::{json, Value};

const A: &str = "arbiter-a";
/// 2026-12-24 12:00 UTC.
const NOW: u64 = 1_798_113_600_000;
const DAY: u64 = 86_400_000;
const MIN: u64 = 60_000;

fn ask(c: &mut Client, t: &mut Tournament, ask: Ask) -> Value {
    c.run(t, Call::Notify { ask })
}

fn publish(c: &mut Client, t: &mut Tournament, at: u64) -> Value {
    c.run(t, Call::Publish { account: A.into(), at, reason: String::new() })
}

/// The first `rounds` rounds of FX-02, published, with notifications on.
fn setup(rounds: u32) -> (Client, Tournament) {
    let mut c = Client::default();
    let mut t = fx02_at(rounds);
    t.id = "event-30".into();
    t.name = "2026 通知测试赛".into();
    t.info.start_date = "2026-12-24".into();
    t.info.end_date = "2026-12-26".into();
    t.office.online.notify_on = true;
    for player in &mut t.players {
        player.birth.clear();
    }
    c.run(&mut t, Call::Connect);
    assert!(publish(&mut c, &mut t, NOW)["number"].is_string());
    (c, t)
}

fn follow(c: &mut Client, t: &mut Tournament, player: u32) -> String {
    let answer = ask(c, t, Ask::Subscribe { player, signup: 0, channel: Channel::Email, address: format!("p{player}@example.invalid") });
    answer["token"].as_str().unwrap_or_else(|| panic!("{answer}")).to_owned()
}

fn sent(c: &Client) -> Vec<Message> {
    c.notifier.sender.delivered.iter().map(|(_, _, m)| m.clone()).collect()
}

/// Round `n` of the event again, without results, published or not.
fn next_round(t: &mut Tournament, n: u32, publish: bool) {
    let mut round = fx02_at(n).rounds[n as usize - 1].clone();
    for board in &mut round.boards {
        board.result = None;
    }
    t.rounds.push(round);
    if publish {
        t.publish_round(n).unwrap();
    }
}

fn white_of(t: &Tournament, round: usize) -> u32 {
    t.rounds[round].boards[0].white
}

#[test]
fn s30_n01_t01_a_published_pairing_is_told_and_a_draft_is_not() {
    let (mut c, mut t) = setup(4);
    let mut draft = t.clone();
    next_round(&mut draft, 5, false);
    let player = white_of(&draft, 4);
    follow(&mut c, &mut t, player);
    publish(&mut c, &mut draft, NOW + MIN);
    assert_eq!(sent(&c), []);
    draft.publish_round(5).unwrap();
    publish(&mut c, &mut draft, NOW + 2 * MIN);
    let name = draft.players[draft.rounds[4].boards[0].black as usize - 1].name.clone();
    match &sent(&c)[..] {
        [Message::Pairing { round: 5, board: 1, white: true, opponent, .. }] => assert_eq!(opponent, &name),
        other => panic!("{other:?}"),
    }
}

#[test]
fn s30_n02_t03_a_changed_pairing_tells_only_those_affected() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let first = white_of(&t, 4);
    let bystander = t.rounds[4].boards.last().unwrap().white;
    follow(&mut c, &mut t, first);
    follow(&mut c, &mut t, bystander);
    let other = t.rounds[4].boards[1].black;
    t.rounds[4].boards[1].black = t.rounds[4].boards[0].black;
    t.rounds[4].boards[0].black = other;
    publish(&mut c, &mut t, NOW + 3 * MIN);
    match &sent(&c)[..] {
        [Message::Repaired { round: 5, board: 1, white: true, board_only: false, .. }] => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn s30_n02_a_table_change_says_from_and_to() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let player = white_of(&t, 4);
    follow(&mut c, &mut t, player);
    t.rounds[4].boards.swap(0, 2);
    publish(&mut c, &mut t, NOW + 3 * MIN);
    assert!(matches!(sent(&c)[..], [Message::Repaired { board: 3, old_board: 1, board_only: true, .. }]), "{:?}", sent(&c));
}

#[test]
fn s30_n03_t02_a_confirmed_result_is_told_and_nothing_before() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let player = white_of(&t, 4);
    follow(&mut c, &mut t, player);
    // A report from a phone that waits for the arbiter is no result yet.
    publish(&mut c, &mut t, NOW + 2 * MIN);
    assert_eq!(sent(&c), []);
    t.set_result(4, 0, Some(GameResult::WhiteWins)).unwrap();
    publish(&mut c, &mut t, NOW + 3 * MIN);
    let row = t.standings().into_iter().find(|s| s.number == player).unwrap();
    assert_eq!(sent(&c), [Message::Result { round: 5, outcome: Outcome::Win, points: row.points, rank: row.rank, corrected: false }]);
}

#[test]
fn s30_t03_a_corrected_result_is_told_once() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let player = white_of(&t, 4);
    follow(&mut c, &mut t, player);
    t.set_result(4, 0, Some(GameResult::WhiteWins)).unwrap();
    publish(&mut c, &mut t, NOW + 2 * MIN);
    t.set_result(4, 0, Some(GameResult::Draw)).unwrap();
    publish(&mut c, &mut t, NOW + 5 * MIN);
    publish(&mut c, &mut t, NOW + 8 * MIN);
    let messages = sent(&c);
    assert_eq!(messages.len(), 2);
    assert!(matches!(messages[1], Message::Result { outcome: Outcome::Draw, corrected: true, .. }));
}

#[test]
fn s30_t04_the_same_thing_goes_once_a_minute() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let player = white_of(&t, 4);
    follow(&mut c, &mut t, player);
    let at = NOW + 2 * MIN;
    for (i, result) in [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins].into_iter().enumerate() {
        t.set_result(4, 0, Some(result)).unwrap();
        publish(&mut c, &mut t, at + i as u64 * 10_000);
    }
    assert_eq!(sent(&c).len(), 1);
    ask(&mut c, &mut t, Ask::Tick { now: at + QUIET - 1 });
    assert_eq!(sent(&c).len(), 1);
    ask(&mut c, &mut t, Ask::Tick { now: at + QUIET });
    ask(&mut c, &mut t, Ask::Tick { now: at + 3 * QUIET });
    let messages = sent(&c);
    assert_eq!(messages.len(), 2);
    assert!(matches!(messages[1], Message::Result { outcome: Outcome::Loss, .. }));
}

#[test]
fn s30_t05_every_message_has_the_way_out_and_it_works() {
    let (mut c, mut t) = setup(4);
    let player = white_of(&fx02_at(5), 4);
    let token = follow(&mut c, &mut t, player);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let state = ask(&mut c, &mut t, Ask::State {});
    assert_eq!(state["log"][0]["unsubscribe"], json!(token));
    assert_eq!(ask(&mut c, &mut t, Ask::Unsubscribe { token })["ok"], true);
    t.set_result(4, 0, Some(GameResult::Draw)).unwrap();
    publish(&mut c, &mut t, NOW + 5 * MIN);
    assert_eq!(sent(&c).len(), 1);
}

#[test]
fn s30_t06_subscriptions_end_seven_days_after_the_event() {
    let (mut c, mut t) = setup(4);
    follow(&mut c, &mut t, 1);
    let end = day_start("2026-12-26").unwrap() + DAY;
    ask(&mut c, &mut t, Ask::Tick { now: end + 7 * DAY - 1 });
    assert_eq!(ask(&mut c, &mut t, Ask::State {})["audience"], 1);
    ask(&mut c, &mut t, Ask::Tick { now: end + 7 * DAY });
    assert_eq!(ask(&mut c, &mut t, Ask::State {})["audience"], 0);
}

#[test]
fn s30_n04_the_round_is_announced_to_the_player_fifteen_minutes_before() {
    let (mut c, mut t) = setup(4);
    next_round(&mut t, 5, true);
    publish(&mut c, &mut t, NOW + MIN);
    let player = white_of(&t, 4);
    follow(&mut c, &mut t, player);
    let start = NOW + 180 * MIN;
    ask(&mut c, &mut t, Ask::Start { round: 5, at: start });
    ask(&mut c, &mut t, Ask::Tick { now: start - 16 * MIN });
    assert_eq!(sent(&c), []);
    ask(&mut c, &mut t, Ask::Tick { now: start - 15 * MIN });
    ask(&mut c, &mut t, Ask::Tick { now: start - 14 * MIN });
    assert_eq!(sent(&c), [Message::Reminder { round: 5, board: 1, minutes: 15 }]);
}

#[test]
fn s30_n05_a_registrant_hears_of_acceptance_and_of_leaving_the_waiting_list() {
    use op_core::signup::{Action, Verdict};
    let (mut c, mut t) = setup(4);
    for (number, waiting) in [(1, false), (2, true)] {
        let mut player = t.players[0].clone();
        player.name = format!("Applicant {number}");
        player.signup = Some(Box::new(op_core::signup::Signup { number, waiting, ..Default::default() }));
        t.registrations.push(player);
        let answer = ask(&mut c, &mut t, Ask::Subscribe { player: 0, signup: number, channel: Channel::Email, address: format!("a{number}@example.invalid") });
        assert!(answer["token"].is_string(), "{answer}");
    }
    t.signup(Action::Decide { places: vec![0], verdict: Verdict::Accept }).unwrap();
    ask(&mut c, &mut t, Ask::Tick { now: NOW + MIN });
    t.signup(Action::Decide { places: vec![0], verdict: Verdict::Wait }).unwrap();
    ask(&mut c, &mut t, Ask::Tick { now: NOW + 3 * MIN });
    assert_eq!(sent(&c), [Message::Registration { promoted: false, place: 0 }, Message::Registration { promoted: true, place: 1 }]);
}

#[test]
fn s30_n06_an_announcement_says_how_many_and_reaches_each() {
    let (mut c, mut t) = setup(4);
    for i in 0..312 {
        ask(&mut c, &mut t, Ask::Subscribe { player: 1 + i % 8, signup: 0, channel: Channel::Email, address: format!("s{i}@example.invalid") });
    }
    assert_eq!(ask(&mut c, &mut t, Ask::State {})["audience"], 312);
    assert_eq!(ask(&mut c, &mut t, Ask::Announce { text: "下一轮推迟 10 分钟".into(), now: NOW + MIN })["told"], 312);
    assert_eq!(sent(&c).len(), 312);
}

#[test]
fn s30_t07_five_thousand_are_told_within_thirty_seconds() {
    let (mut c, mut t) = setup(4);
    for i in 0..5000 {
        ask(&mut c, &mut t, Ask::Subscribe { player: 1, signup: 0, channel: Channel::WebPush, address: format!("device-{i}") });
    }
    let began = std::time::Instant::now();
    assert_eq!(ask(&mut c, &mut t, Ask::Announce { text: "hello".into(), now: NOW + MIN })["told"], 5000);
    assert!(began.elapsed().as_secs() < 30);
}

#[test]
fn s30_t05_off_by_default_minors_need_consent_and_channels_need_setting_up() {
    let (mut c, mut t) = setup(4);
    assert!(!Tournament::default().office.online.notify_on);
    let sms = Ask::Subscribe { player: 1, signup: 0, channel: Channel::Sms, address: "000".into() };
    assert_eq!(ask(&mut c, &mut t, sms.clone())["refused"], "channelNotSet");
    ask(&mut c, &mut t, Ask::Channel { channel: Channel::Sms, key: "test-key".into() });
    assert!(ask(&mut c, &mut t, sms)["token"].is_string());
    t.players[1].birth = "2016-03-01".into();
    let mine = Ask::Subscribe { player: 2, signup: 0, channel: Channel::Email, address: "g@example.invalid".into() };
    assert_eq!(ask(&mut c, &mut t, mine.clone())["refused"], "needsGuardian");
    t.players[1].signup = Some(Box::new(op_core::signup::Signup { number: 9, guardian_consent: true, ..Default::default() }));
    assert!(ask(&mut c, &mut t, mine)["token"].is_string());
    let mut unpublished = fx02_at(1);
    unpublished.id = "other".into();
    assert_eq!(ask(&mut c, &mut unpublished, Ask::Announce { text: "x".into(), now: NOW })["refused"], "needPublish");
    ask(&mut c, &mut t, Ask::Settings { on: true, off: vec![Kind::Announcement] });
    assert_eq!(ask(&mut c, &mut t, Ask::Announce { text: "x".into(), now: NOW + MIN })["told"], 0);
}

#[test]
fn s30_t05_a_failed_message_is_listed_and_can_be_sent_again() {
    let (mut c, mut t) = setup(4);
    follow(&mut c, &mut t, 1);
    ask(&mut c, &mut t, Ask::Fail { channel: Channel::Email, fail: true });
    ask(&mut c, &mut t, Ask::Announce { text: "x".into(), now: NOW + MIN });
    let state = ask(&mut c, &mut t, Ask::State {});
    assert_eq!((state["sent"].as_u64(), state["failed"].as_u64()), (Some(0), Some(1)));
    ask(&mut c, &mut t, Ask::Fail { channel: Channel::Email, fail: false });
    assert_eq!(ask(&mut c, &mut t, Ask::Retry { id: 1, now: NOW + 2 * MIN })["ok"], true);
    assert_eq!(ask(&mut c, &mut t, Ask::State {})["failed"], 0);
}

/// Said by the same run as N03: only a confirmed result is sent.
#[test]
fn s30_t02_a_result_goes_out_only_once_confirmed() {
    s30_n03_t02_a_confirmed_result_is_told_and_nothing_before();
}
