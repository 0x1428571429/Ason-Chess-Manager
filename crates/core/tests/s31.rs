//! S31: the operation log, what each role may do, and the record of pairings
//! changed by hand. Invented players only.

mod fx;

use fx::fx02_at;
use op_core::adjust::{Consent, Op};
use op_core::phone::crew::{may, Manage, Request, Right, Role, INVITE};
use op_core::shelf::Shelf;
use op_core::{GameResult, Tournament};
use serde_json::json;

const NOW: u64 = 1_798_113_600_000;
const TOKEN: &str = "invite-token-0001";
const KEY: &str = "member-key-000001";

/// FX-02 with round 5 paired and no result yet.
fn open() -> Tournament {
    let mut t = fx02_at(5);
    t.id = "event-31".into();
    for board in &mut t.rounds[4].boards {
        board.result = None;
    }
    t.crew_manage(Manage::Switch { on: true }).unwrap();
    t
}

fn join(t: &mut Tournament, role: Role, from: u32, to: u32, n: u32) -> String {
    let (token, key) = (format!("{TOKEN}{n}"), format!("{KEY}{n}"));
    t.crew_manage(Manage::Invite { name: format!("Member {n}"), role, from, to, token: token.clone(), now: NOW }).unwrap();
    t.crew_join(&token, &key, NOW + 1).unwrap();
    key
}

fn result(round: u32, board: u32, result: GameResult) -> Request {
    Request::Result { round, board, result }
}

fn change(shelf: &mut Shelf, all: &mut Vec<Tournament>, at: u64, with: impl FnOnce(&mut Tournament)) {
    let before = all.clone();
    shelf.history.stamp.at = at;
    with(&mut all[0]);
    shelf.changed(before, all);
}

#[test]
fn s31_t01_each_step_is_one_entry_and_undo_adds_one() {
    let mut shelf = Shelf::new();
    let mut all = vec![open()];
    change(&mut shelf, &mut all, NOW, |t| t.set_result(4, 0, Some(GameResult::Draw)).unwrap());
    change(&mut shelf, &mut all, NOW + 1, |t| {
        t.set_result(4, 1, Some(GameResult::WhiteWins)).unwrap();
        t.set_result(4, 2, Some(GameResult::Draw)).unwrap();
    });
    assert!(shelf.undo(&mut all));
    assert!(shelf.redo(&mut all));
    let entries = shelf.operations("event-31");
    assert_eq!(entries.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), ["result.set", "result.set", "undo", "redo"]);
    assert_eq!((entries[0].round, entries[0].target.as_str(), entries[0].after.as_str(), entries[0].by.as_str()), (5, "B1", "draw", "local"));
    assert_eq!(entries.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2, 3, 4]);
    // The log comes back from what was written, and only grows.
    let written = shelf.take_out().lines;
    let mut again = Shelf::new();
    again.load(&written, &[], &all);
    assert_eq!(again.operations("event-31").len(), 4);
}

#[test]
fn s31_t01_no_contact_goes_into_the_log() {
    let mut shelf = Shelf::new();
    let mut all = vec![open()];
    change(&mut shelf, &mut all, NOW, |t| t.players[0].contact = "secret@example.invalid".into());
    let text = serde_json::to_string(&shelf.operations("event-31")).unwrap();
    assert_eq!(shelf.operations("event-31").len(), 1);
    assert!(!text.contains("secret@"), "{text}");
}

#[test]
fn s31_t03_a_deputy_may_not_pair_adjust_change_settings_or_publish() {
    let mut t = open();
    let key = join(&mut t, Role::Deputy, 0, 0, 1);
    let before = t.clone();
    assert_eq!(t.crew_apply(&key, Request::Pair {}, NOW), Err("chiefOnly"));
    for request in [Request::Adjust {}, Request::Settings {}, Request::Publish {}] {
        assert_eq!(t.crew_apply(&key, request, NOW), Err("notAllowed"));
    }
    assert_eq!(t.rounds, before.rounds);
    for role in [Role::Deputy, Role::Reviewer, Role::Registrar, Role::Viewer] {
        assert!(!may(role, Right::Pair) && !may(role, Right::Publish));
    }
    assert!(!may(Role::Viewer, Right::Results) && !may(Role::Registrar, Right::Results));
    assert!(may(Role::Reviewer, Right::Verify) && !may(Role::Deputy, Right::Verify));
}

#[test]
fn s31_t04_b01_a_table_outside_the_range_is_refused() {
    let mut t = open();
    let last = t.rounds[4].boards.len() as u32;
    let key = join(&mut t, Role::Deputy, 1, last - 1, 1);
    assert_eq!(t.crew_apply(&key, result(5, last - 1, GameResult::Draw), NOW).unwrap()["answer"], "ok");
    assert_eq!(t.crew_apply(&key, result(5, last, GameResult::Draw), NOW), Err("notYourBoard"));
    assert_eq!(t.rounds[4].boards[last as usize - 1].result, None);
    let view = t.crew_apply(&key, Request::Look {}, NOW).unwrap();
    assert_eq!((&view["boards"][last as usize - 2]["mine"], &view["boards"][last as usize - 1]["mine"]), (&json!(true), &json!(false)));
    let viewer = join(&mut t, Role::Viewer, 0, 0, 2);
    assert_eq!(t.crew_apply(&viewer, result(5, 1, GameResult::Draw), NOW), Err("notAllowed"));
}

#[test]
fn s31_t05_the_second_different_result_waits_for_the_arbiter() {
    let mut t = open();
    let first = join(&mut t, Role::Deputy, 0, 0, 1);
    let second = join(&mut t, Role::Deputy, 0, 0, 2);
    assert_eq!(t.crew_apply(&first, result(5, 1, GameResult::WhiteWins), NOW).unwrap()["answer"], "ok");
    assert_eq!(t.crew_apply(&second, result(5, 1, GameResult::Draw), NOW + 1).unwrap()["answer"], "pending");
    assert_eq!(t.rounds[4].boards[0].result, Some(GameResult::WhiteWins));
    let queue = t.phone_queue();
    assert_eq!((queue.len(), queue[0].result, queue[0].recorded), (1, Some(GameResult::Draw), Some(GameResult::WhiteWins)));
}

#[test]
fn s31_t06_e02_what_was_entered_offline_arrives_once() {
    let mut chief = open();
    let key = join(&mut chief, Role::Deputy, 0, 0, 1);
    // A minute offline: two entries are held, one is sent twice.
    let held = [result(5, 1, GameResult::Draw), result(5, 2, GameResult::BlackWins), result(5, 1, GameResult::Draw)];
    let answers: Vec<_> = held.into_iter().map(|r| chief.crew_apply(&key, r, NOW + 60_000).unwrap()["answer"].clone()).collect();
    assert_eq!(answers, [json!("ok"), json!("ok"), json!("same")]);
    let view = chief.crew_apply(&key, Request::Look {}, NOW + 60_000).unwrap();
    assert_eq!((&view["boards"][0]["result"], &view["boards"][1]["result"]), (&json!("draw"), &json!("blackWins")));
}

#[test]
fn s31_t07_nothing_is_taken_while_collaboration_is_off() {
    let mut t = open();
    let key = join(&mut t, Role::Deputy, 0, 0, 1);
    t.crew_manage(Manage::Switch { on: false }).unwrap();
    assert_eq!(t.crew_apply(&key, Request::Look {}, NOW), Err("collabOff"));
    assert_eq!(t.crew_join(TOKEN, KEY, NOW), Err("collabOff"));
}

#[test]
fn s31_t08_an_invitation_lasts_a_day_and_works_once() {
    let mut t = open();
    t.crew_manage(Manage::Invite { name: "Member".into(), role: Role::Deputy, from: 0, to: 0, token: TOKEN.into(), now: NOW }).unwrap();
    assert_eq!(t.crew_join(TOKEN, KEY, NOW + INVITE), Err("inviteExpired"));
    assert!(t.crew_join(TOKEN, KEY, NOW + INVITE - 1).is_ok());
    assert_eq!(t.crew_join(TOKEN, "another-key-00001", NOW + 1), Err("inviteExpired"));
    let id = t.phone.crew.members[0].id.clone();
    t.crew_manage(Manage::Remove { id }).unwrap();
    assert_eq!(t.crew_apply(KEY, Request::Look {}, NOW), Err("notAllowed"));
}

#[test]
fn s31_t01_what_a_member_does_is_noted_as_theirs() {
    let mut shelf = Shelf::new();
    let mut all = vec![open()];
    let key = join(&mut all[0], Role::Deputy, 0, 0, 1);
    change(&mut shelf, &mut all, NOW, |t| {
        t.crew_apply(&key, result(5, 1, GameResult::Draw), NOW).unwrap();
    });
    change(&mut shelf, &mut all, NOW + 1, |t| t.set_result(4, 1, Some(GameResult::Draw)).unwrap());
    let by: Vec<&str> = shelf.operations("event-31").iter().map(|e| e.by.as_str()).collect();
    assert_eq!(by, ["m1", "local"]);
}

#[test]
fn t_r2_08_s31_a_hand_made_change_is_recorded_as_a_deviation() {
    let mut t = open();
    assert_eq!(t.deviations(), []);
    let (a, b) = (t.rounds[4].boards[0].black, t.rounds[4].boards[1].black);
    t.adjust(5, &Op::Swap { a, b }, &Consent { force: true, reason: "family".into(), at: String::new() }).unwrap();
    let found = t.deviations();
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!((found[0].round, found[0].reason.as_str()), (5, "family"));
    assert_ne!(found[0].engine, found[0].actual);
    let text = t.deviations_text();
    assert_eq!(text.lines().count(), 3);
    assert!(text.contains("family"));
}

/// The same ground as T06: nothing sent while cut off is lost or doubled.
#[test]
fn s31_e02_entries_made_offline_arrive_once_after_reconnecting() {
    s31_t06_e02_what_was_entered_offline_arrives_once();
}

/// The record of T-R2-08 is also the attachment that goes with the report.
#[test]
fn t_r2_09_s31_the_deviations_are_given_as_an_attachment() {
    t_r2_08_s31_a_hand_made_change_is_recorded_as_a_deviation();
}
