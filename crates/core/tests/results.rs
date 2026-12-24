//! Entering results: unrated and adjourned games (result entry spec, cases
//! T17, T18, T19, T21, T24, T26; T20 moved to the scoring spec).

use op_core::{Error, GameResult, Player, System, Tournament, History};

fn ten() -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 5);
    t.add_players((0..10).map(|i| Player::named(&format!("P{i:02}"), Some(2000 - i * 10))).collect()).unwrap();
    t.pair_next_round().unwrap();
    t
}

/// The result letter of a player's last game in the report.
fn code(report: &str, player: u32) -> char {
    let line = report.lines().filter(|l| l.starts_with("001")).nth(player as usize - 1).unwrap();
    line.trim_end().chars().last().unwrap()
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
fn s01_t17_t24_an_adjourned_game_is_a_draw_for_one_pairing_and_nothing_in_the_standings() {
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
fn s01_t18_a_missing_result_stops_the_next_pairing() {
    let mut t = ten();
    finish(&mut t);
    t.set_result(0, 4, None).unwrap();
    assert_eq!(t.pair_next_round(), Err(Error::MissingResults));
}

#[test]
fn s01_t21_unrated_games_score_and_have_their_own_letters_in_the_report() {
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
    let drawn = t.rounds[0].boards[0].clone();
    assert_eq!((code(&report, drawn.white), code(&report, drawn.black)), ('D', 'D'));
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
fn s01_t26_half_and_nothing_are_played_games_with_letters_that_read_back() {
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
    // ½-0 is D for White and L for Black; 0-½ the other way round.
    t.rate_special = false;
    let report = t.export("trf").unwrap().0;
    let board = t.rounds[0].boards[0].clone();
    assert_eq!((code(&report, board.white), code(&report, board.black)), ('D', 'L'));
    let met: Vec<(u32, u32)> = t.rounds[0].boards.iter().map(|b| (b.white, b.black)).collect();
    assert_eq!(t.pair_next_round(), Ok(()));
    // Played: none of them meet again.
    for b in &t.rounds[1].boards {
        assert!(!met.contains(&(b.white, b.black)) && !met.contains(&(b.black, b.white)));
    }
}

/// S01 T19: after a forfeit, round 2 is the one bbpPairings makes from the same
/// report. The golden files are our TRF16 and bbpPairings' own answer to it
/// (see tests/golden/README.md).
#[test]
fn s01_t19_a_forfeit_pairs_the_next_round_as_bbp_does() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::WhiteForfeitWin)).unwrap();
    finish(&mut t);
    let report = t.export("trf").unwrap().0;
    let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(format!("{golden}s01-t19.trf"), &report).unwrap();
    }
    assert_eq!(report, std::fs::read_to_string(format!("{golden}s01-t19.trf")).unwrap().replace("\r\n", "\n"));
    let answer = std::fs::read_to_string(format!("{golden}s01-t19.bbp.txt")).unwrap();
    // The first line counts the boards; each of the others is "white black".
    let theirs: Vec<(u32, u32)> = answer
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(' '))
        .map(|(white, black)| (white.trim().parse().unwrap(), black.trim().parse().unwrap()))
        .collect();
    t.pair_next_round().unwrap();
    let ours: Vec<(u32, u32)> = t.rounds[1].boards.iter().map(|b| (b.white, b.black)).collect();
    assert_eq!(ours, theirs);
}

/// S01 T32: a result changed long after counts at once, and no pairing moves.
#[test]
fn s01_t32_a_late_change_moves_points_and_no_pairing() {
    let mut t = Tournament::new("T", System::Swiss, 9);
    t.add_players((0..16).map(|i| Player::named(&format!("P{i:02}"), Some(2000 - i * 10))).collect()).unwrap();
    for _ in 0..8 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    let pairings = |t: &Tournament| -> Vec<Vec<(u32, u32)>> {
        t.rounds.iter().map(|r| r.boards.iter().map(|b| (b.white, b.black)).collect()).collect()
    };
    let (before, points) = (pairings(&t), t.round_points());
    t.set_result(2, 0, Some(GameResult::BlackWins)).unwrap();
    assert_eq!(pairings(&t), before);
    let board = t.rounds[2].boards[0].clone();
    let black = board.black as usize - 1;
    assert_eq!(t.round_points()[black][2], points[black][2] + 1.0);
}

/// S01 T-F1: played with the other colors. The sides trade, each player keeps
/// the point, and each one's color for the round changes.
#[test]
fn s01_tf1_flipped_colors_keep_each_players_score() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    let was = t.rounds[0].boards[0].clone();
    // Each player's color in each round, White as true.
    let colors = |t: &Tournament| -> Vec<Vec<Option<bool>>> {
        (1..=t.players.len() as u32)
            .map(|n| t.rounds.iter().map(|r| r.boards.iter().find(|b| b.white == n || b.black == n).map(|b| b.white == n)).collect())
            .collect()
    };
    let (before, mut history, mut all) = (colors(&t), History::new(), vec![t.clone()]);
    let unflipped = all.clone();
    all[0].flip_colors(0, 0).unwrap();
    history.record(unflipped, &all);
    let after = colors(&all[0]);
    for n in 0..before.len() {
        let changed = (0..before[n].len()).filter(|&r| before[n][r] != after[n][r]).count();
        let played = [was.white, was.black].contains(&(n as u32 + 1));
        assert_eq!(changed, usize::from(played), "player {}", n + 1);
    }
    assert!(history.undo(&mut all));
    assert_eq!(all[0], t);
    t.flip_colors(0, 0).unwrap();
    let now = &t.rounds[0].boards[0];
    assert_eq!((now.white, now.black, now.result), (was.black, was.white, Some(GameResult::BlackWins)));
    assert_eq!(t.round_points()[was.white as usize - 1][0], 1.0);
    t.flip_colors(0, 0).unwrap();
    let back = &t.rounds[0].boards[0];
    assert_eq!((back.white, back.black, back.result), (was.white, was.black, was.result));
}

/// S01 T34: a check of a result is no step of its own; taking the sheet's
/// result is one, and going back over it keeps the checks made since.
#[test]
fn s01_t34_a_correction_is_one_step_and_checks_are_none() {
    let mut t = ten();
    for board in 0..5 {
        t.set_result(0, board, Some(GameResult::WhiteWins)).unwrap();
    }
    let mut history = History::new();
    let mut all = vec![t];
    let before = all.clone();
    all[0].correct_result(0, 0, GameResult::Draw).unwrap();
    history.record(before, &all);
    all[0].verify_result(0, 1, true).unwrap();
    all[0].verify_result(0, 2, false).unwrap();
    assert!(history.undo(&mut all));
    let boards = &all[0].rounds[0].boards;
    assert_eq!((boards[0].result, boards[0].verified), (Some(GameResult::WhiteWins), None));
    assert_eq!((boards[1].verified, boards[2].verified), (Some(true), Some(false)));
    assert!(!history.undo(&mut all));
    assert!(history.redo(&mut all));
    let boards = &all[0].rounds[0].boards;
    assert_eq!((boards[0].result, boards[0].verified, boards[2].verified), (Some(GameResult::Draw), Some(true), Some(false)));
}

/// S01 T35: the checks are written in the file, and a result entered again is
/// unchecked again.
#[test]
fn s01_t35_checks_stay_in_the_file_until_the_result_changes() {
    let mut t = ten();
    t.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    t.verify_result(0, 0, true).unwrap();
    let mut read: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(read.rounds[0].boards[0].verified, Some(true));
    assert_eq!(read.rounds[0].boards[1].verified, None);
    read.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    assert_eq!(read.rounds[0].boards[0].verified, Some(true));
    read.set_result(0, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(read.rounds[0].boards[0].verified, None);
}
