//! Entering results: unrated and adjourned games (result entry spec, cases
//! T17, T18, T20, T21, T24).

use op_core::{Error, GameResult, Player, System, Tournament};

fn ten() -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 5);
    t.add_players((0..10).map(|i| Player::named(&format!("P{i:02}"), Some(2000 - i * 10))).collect()).unwrap();
    t.pair_next_round().unwrap();
    t
}

fn finish(t: &mut Tournament) {
    let r = t.rounds.len() - 1;
    for b in 0..t.rounds[r].boards.len() {
        if t.rounds[r].boards[b].result.is_none() {
            t.set_result(r, b, Some(GameResult::WhiteWins)).unwrap();
        }
    }
}

#[test]
fn an_adjourned_game_is_a_draw_for_one_pairing_and_nothing_in_the_standings() {
    let mut t = ten();
    finish(&mut t);
    t.pair_next_round().unwrap();
    t.set_result(1, 2, Some(GameResult::Adjourned)).unwrap();
    finish(&mut t);
    let board = t.rounds[1].boards[2].clone();
    assert_eq!(t.round_points()[board.white as usize - 1][1], 0.0);
    assert_eq!(t.round_points()[board.black as usize - 1][1], 0.0);
    assert_eq!(t.export("trf").map(|_| ()), Err(Error::Adjourned));
    assert!(t.export("json").is_ok());
    t.pair_next_round().unwrap();
    finish(&mut t);
    assert_eq!(t.pair_next_round(), Err(Error::Adjourned));
    t.set_result(1, 2, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.pair_next_round(), Ok(()));
}

#[test]
fn a_missing_result_stops_the_next_pairing() {
    let mut t = ten();
    finish(&mut t);
    t.set_result(0, 4, None).unwrap();
    assert_eq!(t.pair_next_round(), Err(Error::MissingResults));
}

#[test]
fn unrated_games_score_and_have_their_own_letters_in_the_report() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::DrawUnrated)).unwrap();
    t.set_result(0, 1, Some(GameResult::WhiteWinUnrated)).unwrap();
    t.set_result(0, 2, Some(GameResult::BlackWinUnrated)).unwrap();
    finish(&mut t);
    let points = t.round_points();
    let of = |b: usize| {
        let board = &t.rounds[0].boards[b];
        (points[board.white as usize - 1][0], points[board.black as usize - 1][0])
    };
    assert_eq!((of(0), of(1), of(2)), ((0.5, 0.5), (1.0, 0.0), (0.0, 1.0)));
    let report = t.export("trf").unwrap().0;
    let codes: Vec<char> = report.lines().filter(|l| l.starts_with("001")).filter_map(|l| l.trim_end().chars().last()).collect();
    for code in ['D', 'W', 'L'] {
        assert!(codes.contains(&code), "{code} missing in {report}");
    }
    let back = Tournament::from_trf(&report).unwrap();
    assert_eq!(back.export("trf").unwrap().0, report);
}

#[test]
fn a_forfeit_is_written_as_unplayed() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::WhiteForfeitWin)).unwrap();
    finish(&mut t);
    let report = t.export("trf").unwrap().0;
    let codes: Vec<char> = report.lines().filter(|l| l.starts_with("001")).filter_map(|l| l.trim_end().chars().last()).collect();
    assert!(codes.contains(&'+') && codes.contains(&'-'), "{report}");
    assert_eq!(t.pair_next_round(), Ok(()));
}

#[test]
fn half_and_nothing_are_played_games_with_letters_that_read_back() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::HalfZero)).unwrap();
    t.set_result(0, 1, Some(GameResult::ZeroHalf)).unwrap();
    t.set_result(0, 2, Some(GameResult::ZeroZero)).unwrap();
    finish(&mut t);
    let points = t.round_points();
    let of = |t: &Tournament, b: usize| {
        let board = &t.rounds[0].boards[b];
        (points[board.white as usize - 1][0], points[board.black as usize - 1][0])
    };
    assert_eq!((of(&t, 0), of(&t, 1), of(&t, 2)), ((0.5, 0.0), (0.0, 0.5), (0.0, 0.0)));
    for rated in [false, true] {
        t.rate_special = rated;
        let report = t.export("trf").unwrap().0;
        let back = Tournament::from_trf(&report).unwrap();
        assert_eq!(back.rate_special, rated, "{report}");
        let results: Vec<_> = back.rounds[0].boards.iter().filter_map(|b| b.result).collect();
        for result in [GameResult::HalfZero, GameResult::ZeroHalf, GameResult::ZeroZero] {
            assert!(results.contains(&result), "{result:?} missing in {report}");
        }
        assert_eq!(back.export("trf").unwrap().0, report);
    }
    assert_eq!(t.pair_next_round(), Ok(()));
}
