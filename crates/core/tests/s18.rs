//! S18, after the event: rating changes, title norms and the report figures.
//! Invented players only. The expected values are worked from table 8.1.2 of
//! FIDE B.02 (difference to expected score), not from FIDE's calculator.

mod fx;

use fx::fx02_at;
use op_core::{GameResult, Player, System, Tournament};

/// Two players and one game between them.
fn game(white: u32, black: u32, k: u32, result: GameResult) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 1);
    let player = |name: &str, rating| Player { k: Some(k), ..Player::named(name, Some(rating)) };
    t.add_players(vec![player("Alpha", white), player("Beta", black)]).unwrap();
    t.pair_next_round().unwrap();
    // Starting numbers go by rating, so Alpha is not always number 1.
    let first_is_white = t.players[t.rounds[0].boards[0].white as usize - 1].name == "Alpha";
    if !first_is_white {
        t.swap_colors(0, 0).unwrap();
    }
    t.set_result(0, 0, Some(result)).unwrap();
    t
}

fn row(t: &Tournament, name: &str) -> op_core::fide::Changed {
    t.rating_changes(t.rounds.len() as u32).into_iter().find(|c| c.name == name).unwrap()
}

fn change_of(t: &Tournament, name: &str) -> f64 {
    row(t, name).change.unwrap()
}

#[test]
fn t01_twenty_samples_from_the_table() {
    use GameResult::{BlackWins as L, Draw as D, WhiteWins as W};
    // White's rating, black's, K, the result, white's change.
    let samples: [(u32, u32, u32, GameResult, f64); 20] = [
        (2000, 2000, 20, W, 10.0), (2000, 2000, 20, D, 0.0), (2000, 2000, 20, L, -10.0),
        (2100, 2000, 20, W, 7.2), (2100, 2000, 20, L, -12.8), (2000, 2100, 20, W, 12.8),
        (2000, 2100, 20, D, 2.8), (2400, 2200, 10, W, 2.4), (2400, 2200, 10, D, -2.6),
        (2200, 2400, 10, W, 7.6), (1500, 1700, 40, W, 30.4), (1500, 1700, 40, L, -9.6),
        (1700, 1500, 40, D, -10.4), (1800, 1803, 20, W, 10.0), (1804, 1800, 20, W, 9.8),
        (1800, 1826, 20, D, 0.8), (2300, 1900, 10, W, 0.8), (1900, 2300, 10, D, 4.2),
        (2500, 2000, 10, W, 0.8), (2000, 2500, 10, W, 9.2),
    ];
    for (i, (own, other, k, result, expected)) in samples.into_iter().enumerate() {
        let got = change_of(&game(own, other, k, result), "Alpha");
        assert!((got - expected).abs() < 1e-9, "sample {i}: {got} instead of {expected}");
    }
}

#[test]
fn t02_a_difference_of_500_counts_as_400() {
    let t = game(2500, 2000, 20, GameResult::Draw);
    let same = game(2400, 2000, 20, GameResult::Draw);
    assert_eq!(change_of(&t, "Alpha"), change_of(&same, "Alpha"));
    assert_eq!(change_of(&t, "Beta"), -change_of(&t, "Alpha"));
}

#[test]
fn t03_a_forfeit_is_not_counted() {
    let t = game(2000, 1900, 20, GameResult::WhiteForfeitWin);
    let row = row(&t, "Alpha");
    assert_eq!((row.games, row.change, row.performance), (0, Some(0.0), None));
    assert!(!row.rounds[0].counted);
}

#[test]
fn t_r2_24_each_game_and_the_performance() {
    let t = game(2000, 2100, 40, GameResult::WhiteWins);
    let row = row(&t, "Alpha");
    // Expected 0.36 at 100 below: 40 × 0.64. Won them all: 2100 + 800.
    assert_eq!(row.rounds[0].change, Some(25.6));
    assert_eq!((row.expected, row.performance), (Some(0.36), Some(2900)));
}

#[test]
fn t_r2_25_byes_and_forfeits_are_marked_and_left_out() {
    let mut t = fx02_at(3);
    let number = t.rounds[1].boards[0].white;
    t.set_result(1, 0, Some(GameResult::BlackForfeitWin)).unwrap();
    let row = t.rating_changes(3).into_iter().find(|c| c.number == number).unwrap();
    assert!(!row.rounds[1].counted && row.rounds[1].change.is_none());
    assert_eq!(row.games, 2);
    let sum: f64 = row.rounds.iter().filter_map(|g| g.change).sum();
    assert_eq!(row.change, Some(sum));

    let mut odd = Tournament::new("T", System::Swiss, 3);
    odd.add_players((1..=3).map(|i| Player::named(&format!("Player {i}"), Some(2000 - i))).collect()).unwrap();
    odd.pair_next_round().unwrap();
    odd.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    let bye = odd.rounds[0].byes[0].player;
    let row = &odd.rating_changes(1)[bye as usize - 1];
    assert!(!row.rounds[0].counted && row.games == 0);
}

/// Player 1, rated 2450, against nine opponents from `federations`, scoring 7.
fn norm_event(federations: &[&str], rounds: u32) -> Tournament {
    let mut t = Tournament::new("Norm", System::Swiss, rounds);
    let mut players = vec![Player { federation: "CHN".into(), ..Player::named("Candidate", Some(2450)) }];
    players.extend((0..9).map(|i| Player {
        federation: federations[i % federations.len()].into(),
        title: if i < 3 { "GM" } else { "IM" }.into(),
        ..Player::named(&format!("Opponent {}", i + 1), Some(2420))
    }));
    t.add_players(players).unwrap();
    for i in 0..9u32 {
        let result = if i < 7 { GameResult::WhiteWins } else { GameResult::BlackWins };
        t.rounds.push(op_core::Round { boards: vec![op_core::Board { white: 1, black: i + 2, result: Some(result), manual: true, verified: None }], byes: Vec::new(), ..Default::default() });
    }
    t
}

fn im(t: &Tournament) -> op_core::fide::Norm {
    t.title_norms().into_iter().find(|r| r.number == 1).unwrap().norms.into_iter().find(|n| n.title == "IM").unwrap()
}

#[test]
fn t04_one_foreign_federation_is_not_enough() {
    let three = im(&norm_event(&["FRA", "GER", "ESP"], 9));
    assert!(three.met, "{:?}", three.missed);
    // B.01 1.4.3: at least two federations other than the applicant's.
    let two = im(&norm_event(&["FRA", "GER", "CHN"], 9));
    assert!(two.met, "{:?}", two.missed);
    let one = im(&norm_event(&["FRA", "CHN"], 9));
    assert!(!one.met);
    assert_eq!(one.missed, vec![op_core::fide::Missed { item: "foreign", actual: 1, required: 2 }]);
}

#[test]
fn t02_from_2650_the_whole_difference_counts() {
    let below = row(&game(2649, 2149, 10, GameResult::Draw), "Alpha").change;
    let above = row(&game(2650, 2150, 10, GameResult::Draw), "Alpha").change;
    // 500 apart: 400 expects 0.92, 500 expects 0.96.
    assert_eq!(below, Some(-4.2));
    assert_eq!(above, Some(-4.6));
}

#[test]
fn s18_n_points_still_needed_while_rounds_are_left() {
    let mut t = norm_event(&["FRA", "GER", "ESP"], 9);
    t.rounds.truncate(7);
    let norm = im(&t);
    assert!(!norm.met);
    let needed = norm.needed.unwrap();
    assert_eq!(needed.games, 2);
    assert!(needed.points <= 2.0);
}

#[test]
fn s18_b01_the_performance_counts_a_difference_of_450_as_400() {
    let t = game(2450, 2000, 20, GameResult::WhiteWins);
    // The opponent counts as 2050, and a full score adds 800.
    assert_eq!(row(&t, "Alpha").performance, Some(2850));
}

#[test]
fn s18_e01_boards_without_a_result_are_counted() {
    let mut t = fx::fx02_at_plus(8);
    let boards = t.rounds[8].boards.len();
    for board in 2..boards {
        t.set_result(8, board, Some(GameResult::Draw)).unwrap();
    }
    let report = t.post_report();
    assert_eq!((report.unrecorded, report.finished), (2, false));
}

#[test]
fn s18_e02_an_event_after_the_year_of_the_rules_says_so() {
    let mut t = fx02_at(1);
    t.info.end_date = "2026-12-31".into();
    assert!(!t.post_report().rules_outdated);
    t.info.end_date = "2027-03-01".into();
    let report = t.post_report();
    assert!(report.rules_outdated);
    assert_eq!(report.rules_version, 2026);
}

#[test]
fn s18_n_arbiters_and_their_ids() {
    let mut t = fx02_at(1);
    t.info.arbiter = "Arbiter One".into();
    t.info.deputy_arbiters = "Deputy Two 8600999\nDeputy Three".into();
    let report = t.post_report();
    assert_eq!(report.deputies[0].fide_id, "8600999");
    assert_eq!(report.missing_ids, ["Arbiter One", "Deputy Three"]);
}
