use super::*;
use crate::{Player, System};

fn change(history: &mut History, all: &mut Vec<Tournament>, apply: impl FnOnce(&mut Vec<Tournament>)) {
    let before = all.clone();
    apply(all);
    history.record(before, all);
}

#[test]
fn steps_go_back_and_forth_and_a_new_change_ends_redo() {
    let (mut history, mut all) = (History::new(), vec![Tournament::new("A", System::Swiss, 3)]);
    change(&mut history, &mut all, |all| all[0].add_text("Ann").unwrap());
    change(&mut history, &mut all, |all| all.push(Tournament::new("B", System::Swiss, 3)));
    change(&mut history, &mut all, |all| {
        all.remove(0);
    });
    assert!(history.undo(&mut all));
    assert_eq!(all.len(), 2);
    assert!(history.undo(&mut all) && history.undo(&mut all));
    assert!(all.len() == 1 && all[0].players.is_empty());
    assert!(!history.undo(&mut all));
    assert!(history.redo(&mut all));
    assert_eq!(all[0].players.len(), 1);
    change(&mut history, &mut all, |all| all[0].add_text("Bo").unwrap());
    assert!(!history.redo(&mut all));
    change(&mut history, &mut all, |_| {});
    assert!(history.undo(&mut all));
    assert_eq!(all[0].players.len(), 1);
}

#[test]
fn undo_keeps_what_arrived_from_phones() {
    let (mut history, mut all) = (History::new(), vec![Tournament::new("A", System::Swiss, 3)]);
    change(&mut history, &mut all, |all| all[0].add_text("Ann").unwrap());
    all[0].registrations.push(Player::named("Cy", None));
    history.arrived("A", &all[0].registrations.clone());
    assert!(history.undo(&mut all));
    assert!(all[0].players.is_empty());
    assert_eq!(all[0].registrations.len(), 1);
}

#[test]
fn s02_tf2_undo_keeps_the_checks_on_games_that_had_moved() {
    let mut t = Tournament::new("T", System::Swiss, 9);
    t.add_players((0..11).map(|i| Player::named(&format!("P{i:02}"), Some(2200 - i * 20))).collect()).unwrap();
    t.pair_next_round().unwrap();
    let first = t.rounds[0].boards[0].white;
    let mut all = vec![t];
    let mut history = History::new();
    change(&mut history, &mut all, |all| {
        all[0].leave_paired_round(first, crate::ByeType::Zero, true, crate::Repair::Board, false).unwrap();
    });
    // Entered and checked after the board had gone.
    for board in 0..all[0].rounds[0].boards.len() {
        all[0].set_result(0, board, Some(crate::GameResult::Draw)).unwrap();
        all[0].verify_result(0, board, true).unwrap();
    }
    let checked = all[0].rounds[0].boards.clone();
    assert!(history.undo(&mut all));
    let back = &all[0].rounds[0].boards;
    assert_eq!(back.len(), checked.len() + 1);
    for board in &checked {
        assert!(back.contains(board), "{board:?} is not in {back:?}");
    }
}
