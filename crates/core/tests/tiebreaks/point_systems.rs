//! Tie-breaks and standings (spec S03): other point systems than 1, ½, 0.

use super::*;

fn football() -> Scoring {
    Scoring { win: 6, draw: 2, loss: 0, ..Scoring::default() }
}

/// 1 won, 3 drew and 5 won by forfeit, counted by `scoring`.
fn first_round(scoring: Scoring) -> Tournament {
    let mut t = event(6, 3, &[WIN]);
    t.scoring = scoring;
    round(&mut t, &[(1, 2, W), (3, 4, D), (5, 6, FW)], &[]);
    t
}

#[test]
fn t_s1_three_points_for_a_win() {
    let t = first_round(football());
    assert_eq!([points(&t, 1), points(&t, 3), points(&t, 5)], [3.0, 1.0, 3.0]);
    assert_eq!([points(&t, 2), points(&t, 4), points(&t, 6)], [0.0, 1.0, 0.0]);
    assert_eq!(t.round_points()[0], [3.0]);
}

#[test]
fn t_s2_a_forfeit_win_may_count_less_than_a_win() {
    let t = first_round(Scoring { forfeit_win: Some(2), ..football() });
    assert_eq!([points(&t, 1), points(&t, 5)], [3.0, 1.0]);
}

#[test]
fn t_s3_another_scoring_counts_every_round_again() {
    let mut t = first_round(Scoring::default());
    round(&mut t, &[(1, 3, D), (5, 2, L), (4, 6, W)], &[]);
    assert_eq!([1, 2, 3, 4, 5].map(|n| points(&t, n)), [1.5, 1.0, 1.0, 1.5, 1.0]);
    t.scoring = football();
    assert_eq!([1, 2, 3, 4, 5].map(|n| points(&t, n)), [4.0, 3.0, 2.0, 4.0, 3.0]);
}

/// S03 2.1: the engine groups players by the points the event gives.
#[test]
fn pairing_follows_the_point_system() {
    let mut t = event(8, 5, &[WIN]);
    // After two rounds players 3 and 4 have two draws; 1, 2 and 5 a win and a
    // loss. Level under 1/½/0, not under 3/1/0 (2 points against 3).
    round(&mut t, &[(1, 5, W), (6, 2, W), (3, 7, D), (8, 4, D)], &[]);
    round(&mut t, &[(5, 8, W), (2, 7, W), (4, 3, D), (1, 6, L)], &[]);
    let pairs = |scoring: Scoring| {
        let mut t = t.clone();
        t.scoring = scoring;
        t.pair_next_round().unwrap();
        t.rounds[2].boards.iter().map(|b| (b.white.min(b.black), b.white.max(b.black))).collect::<Vec<_>>()
    };
    let fide = pairs(Scoring::default());
    let football = pairs(Scoring { win: 6, draw: 2, loss: 0, forfeit_win: None, forfeit_loss: None });
    assert_ne!(fide, football);
    let drew_twice_meets_won_once = |&(a, b): &(u32, u32)| [3, 4].contains(&a) && [1, 2, 5].contains(&b) || [1, 2].contains(&a) && [3, 4].contains(&b);
    assert!(fide.iter().any(drew_twice_meets_won_once), "{fide:?}");
    assert!(!football.iter().any(drew_twice_meets_won_once), "{football:?}");
}

fn board(result: GameResult) -> f64 {
    match result {
        W => 3.0,
        D => 1.0,
        _ => 0.0,
    }
}

/// 3 for each win and 1 for each draw, from the boards alone.
fn by_hand(t: &Tournament, number: u32) -> f64 {
    let boards = t.rounds.iter().flat_map(|r| &r.boards);
    boards.filter_map(|b| match (b.result?, b.white == number, b.black == number) {
        (r, true, _) => Some(board(r)),
        (W, _, true) => Some(0.0),
        (L, _, true) => Some(3.0),
        (D, _, true) => Some(1.0),
        _ => None,
    }).sum()
}

#[test]
fn s03_b03_a_round_scored_3_1_0() {
    let mut t = fx::fx02();
    t.scoring = football();
    t.pair_next_round().unwrap();
    for (i, result) in [[W; 10].as_slice(), &[D; 5], &[L; 5]].concat().into_iter().enumerate() {
        t.set_result(0, i, Some(result)).unwrap();
    }
    for b in &t.rounds[0].boards {
        let expected = match b.result.unwrap() {
            W => (3.0, 0.0),
            D => (1.0, 1.0),
            _ => (0.0, 3.0),
        };
        assert_eq!((points(&t, b.white), points(&t, b.black)), expected);
    }
}

#[test]
fn s03_e03_another_scoring_keeps_the_pairings() {
    let mut t = fx::fx02_at(3);
    let rounds = t.rounds.clone();
    t.scoring = football();
    assert_eq!(t.rounds, rounds);
    for n in 1..=40 {
        assert_eq!(points(&t, n), by_hand(&t, n), "player {n}");
    }
}

#[test]
fn s03_e05_round_6_under_3_1_0_is_the_reference_engines() {
    let mut t = fx::fx02_scored(5, football());
    for n in 1..=40 {
        assert_eq!(points(&t, n), by_hand(&t, n), "player {n}");
    }
    let report = t.trf_report(op_core::trf::Version::Trf26, Some(5)).unwrap().replace("\r\n", "\n");
    t.pair_next_round().unwrap();
    let theirs: std::collections::BTreeSet<_> = op_pairing::reference::pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black)).collect();
    let ours: std::collections::BTreeSet<_> = t.rounds[5].boards.iter().map(|b| (b.white, Some(b.black))).collect();
    assert_eq!(ours, theirs);
    // The scoring matters here: 1-½-0 pairs this round otherwise.
    let mut usual = t.clone();
    usual.rounds.pop();
    usual.scoring = Scoring::default();
    usual.pair_next_round().unwrap();
    assert_ne!(usual.rounds[5].boards, t.rounds[5].boards);
}
