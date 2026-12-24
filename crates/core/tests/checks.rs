//! The checks before a round is paired (spec S06, section 2).

mod fx;

use op_core::checks::{Finding, Known, Level};
use op_core::{ByeType, GameResult, Tournament};

fn found(t: &Tournament) -> Vec<Finding> {
    t.checks(&Known { printed: true, backup_minutes: None })
}
fn one(t: &Tournament, id: &str) -> Option<Finding> {
    found(t).into_iter().find(|f| f.id == id)
}

#[test]
fn s06_t03_an_adjourned_game_is_a_draw_for_the_pairing_only() {
    let mut t = fx::fx02_at(5);
    t.rounds[4].boards[11].result = Some(GameResult::Adjourned);
    let warned = one(&t, "adjourned").unwrap();
    assert_eq!((warned.level, warned.round, warned.count), (Level::Warn, 5, 1));
    let mut drawn = t.clone();
    drawn.rounds[4].boards[11].result = Some(GameResult::Draw);
    let mut lost = t.clone();
    lost.rounds[4].boards[11].result = Some(GameResult::ZeroZero);
    for t in [&mut t, &mut drawn, &mut lost] {
        t.pair_next_round().unwrap();
    }
    let pairs = |t: &Tournament| t.rounds[5].boards.iter().map(|b| (b.white, b.black)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(pairs(&t), pairs(&drawn));
    assert_ne!(pairs(&t), pairs(&lost));
}

#[test]
fn s06_t04_two_players_with_one_fide_id_stop_the_pairing() {
    let mut t = fx::fx02_at(5);
    assert_eq!(one(&t, "duplicate_fide"), None);
    t.players[0].fide_id = Some(99_000_001);
    t.players[1].fide_id = Some(99_000_001);
    let same = one(&t, "duplicate_fide").unwrap();
    assert_eq!((same.level, same.players), (Level::Error, vec![1, 2]));
}

#[test]
fn s06_t10_a_warning_passed_over_is_in_the_log_with_its_round() {
    let mut t = fx::fx02_at(5);
    let before = t.desk.log.len();
    t.pair_past(&["warned".into()], "10:00").unwrap();
    let log = &t.desk.log[before..];
    assert_eq!(log.len(), 1);
    assert_eq!((log[0].round, log[0].reason.as_str(), log[0].at.as_str()), (6, "warned", "10:00"));
}

/// S06-N05: more than 30 minutes, and not 30.
#[test]
fn a_backup_is_old_after_30_minutes() {
    let t = fx::fx02_at(5);
    let after = |minutes| t.checks(&Known { printed: true, backup_minutes: Some(minutes) }).iter().any(|f| f.id == "unsaved_backup");
    assert_eq!([30, 31, 45].map(after), [false, true, true]);
}

#[test]
fn a_player_who_has_left_is_neither_asked_about_nor_counted() {
    let mut t = fx::fx02_at(5);
    let game = &mut t.rounds[4].boards[0];
    game.result = Some(GameResult::BlackForfeitWin);
    let white = game.white;
    assert_eq!(one(&t, "unknown_absence").unwrap().players, [white]);
    let mut left = t.clone();
    left.players[white as usize - 1].withdrawn_from_round = Some(6);
    assert_eq!((one(&left, "unknown_absence"), one(&left, "known_absence")), (None, None));
    assert_eq!(one(&left, "odd_players").unwrap().count, 39);
    t.players[white as usize - 1].requested.insert(6, ByeType::Zero);
    assert_eq!(one(&t, "unknown_absence"), None);
    assert_eq!(one(&t, "known_absence").unwrap().players, [white]);
}

/// S06-B03: 2000 players before round 10.
#[test]
fn s06_b03_the_checks_take_less_than_100_ms() {
    let mut t = fx::fx04();
    // Every pairing by halves: what counts here is how much there is to read.
    let half = t.players.len() as u32 / 2;
    for round in 0..9 {
        let boards: Vec<(u32, u32)> = (1..=half).map(|w| (w, half + (w - 1 + round) % half + 1)).collect();
        t.pair_by_hand(&boards, &[]).unwrap();
        for board in 0..boards.len() {
            t.rounds[round as usize].boards[board].result = Some(GameResult::Draw);
        }
    }
    t.desk.forbidden = (1..200).map(|n| [n, n + 1]).collect();
    let begun = std::time::Instant::now();
    let found = found(&t);
    let took = begun.elapsed();
    assert!(!found.is_empty());
    assert!(took.as_millis() <= 100, "{took:?}");
}
