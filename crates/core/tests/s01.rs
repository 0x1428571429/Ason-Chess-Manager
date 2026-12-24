//! S01, the cases added on 12-24, as far as the rules of the event go. What the
//! window shows of them is in app/e2e/s01-detail.spec.ts.
mod fx;

use fx::*;
use op_core::{GameResult, History, Item, Tournament};

/// Round 5 recorded, all of it but what `change` then does.
fn five() -> Tournament {
    fx02_at(5)
}

fn pairs(t: &Tournament) -> Vec<(u32, u32)> {
    t.rounds.last().unwrap().boards.iter().map(|b| (b.white, b.black)).collect()
}

#[test]
fn s01_n04_a_complete_fifth_round_pairs_twenty_boards() {
    let mut t = five();
    t.pair_next_round().unwrap();
    assert_eq!(t.rounds[5].boards.len(), 20);
}

#[test]
fn s01_n05_an_adjourned_game_gives_neither_player_a_point_yet() {
    let mut t = five();
    let before = t.standings();
    t.set_result(4, 11, None).unwrap();
    let without = t.standings();
    t.set_result(4, 11, Some(GameResult::Adjourned)).unwrap();
    let board = t.rounds[4].boards[11].clone();
    let after = t.standings();
    for number in [board.white, board.black] {
        let points = |rows: &[op_core::Standing]| rows.iter().find(|r| r.number == number).unwrap().points;
        assert_eq!(points(&after), points(&without));
        assert!(points(&after) <= points(&before));
    }
}

#[test]
fn s01_n07_checking_every_board_marks_twenty_as_verified() {
    let mut t = five();
    for board in 0..20 {
        t.verify_result(4, board, true).unwrap();
    }
    let kept: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(kept.rounds[4].boards.iter().filter(|b| b.verified == Some(true)).count(), 20);
}

#[test]
fn s01_n03_each_step_reads_back_what_it_changed() {
    let mut all = vec![fx02_at_plus(4)];
    let mut history = History::new();
    let step = |history: &mut History, all: &mut Vec<Tournament>, result| {
        let before = all.clone();
        all[0].set_result(4, 11, result).unwrap();
        history.record(before, all);
    };
    step(&mut history, &mut all, Some(GameResult::Draw));
    history.undo(&mut all);
    let undone = &history.list(&all, 0)[0];
    assert!(undone.undone);
    assert_eq!(undone.items, [Item::Result { round: 4, board: 11, was: None, now: Some(GameResult::Draw) }]);
    history.redo(&mut all);
    step(&mut history, &mut all, Some(GameResult::WhiteWins));
    let latest = &history.list(&all, 0)[0];
    assert!(!latest.undone);
    assert_eq!(latest.items, [Item::Result { round: 4, board: 11, was: Some(GameResult::Draw), now: Some(GameResult::WhiteWins) }]);
}

#[test]
fn s01_b07_zero_zero_is_a_played_game_worth_nothing_to_either() {
    let mut t = fx02_at_plus(4);
    let before = t.round_points();
    t.set_result(4, 6, Some(GameResult::ZeroZero)).unwrap();
    let board = t.rounds[4].boards[6].clone();
    let points = t.round_points();
    for number in [board.white, board.black] {
        assert_eq!(points[number as usize - 1].get(4).copied().unwrap_or(0.0), before[number as usize - 1].get(4).copied().unwrap_or(0.0));
    }
    // Played, not forfeited: both keep the colour in the report.
    let (trf, _) = t.export("trf16").unwrap();
    for (number, colour) in [(board.white, 'w'), (board.black, 'b')] {
        let line = trf.lines().filter(|l| l.starts_with("001")).nth(number as usize - 1).unwrap();
        let fifth: String = line.chars().skip(91 + 4 * 10).take(8).collect();
        assert_eq!(fifth.split_whitespace().collect::<Vec<_>>()[1..], [&colour.to_string(), "L"], "{line}");
    }
}

#[test]
fn s01_e02_an_adjourned_game_refuses_the_report() {
    let mut t = five();
    t.set_result(4, 11, Some(GameResult::Adjourned)).unwrap();
    assert!(t.export("trf16").is_err());
}

#[test]
fn s01_e11_an_adjourned_game_is_paired_as_a_draw_and_stops_the_round_after() {
    let mut adjourned = five();
    adjourned.set_result(4, 11, Some(GameResult::Adjourned)).unwrap();
    let mut drawn = five();
    drawn.set_result(4, 11, Some(GameResult::Draw)).unwrap();
    adjourned.pair_next_round().unwrap();
    drawn.pair_next_round().unwrap();
    assert_eq!(pairs(&adjourned), pairs(&drawn));
    for board in 0..20 {
        adjourned.set_result(5, board, Some(GameResult::WhiteWins)).unwrap();
    }
    assert!(adjourned.pair_next_round().is_err());
}

#[test]
fn s01_e13_the_checked_value_replaces_the_recorded_one_and_is_verified() {
    let mut t = five();
    t.set_result(4, 11, Some(GameResult::WhiteWins)).unwrap();
    t.correct_result(4, 11, GameResult::Draw).unwrap();
    assert_eq!(t.rounds[4].boards[11].result, Some(GameResult::Draw));
    assert_eq!(t.rounds[4].boards[11].verified, Some(true));
}
