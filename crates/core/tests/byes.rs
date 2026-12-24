//! Absences, byes and withdrawal (spec S02). The event of section 10: eleven
//! players, a Swiss of nine rounds, at most two half-point byes each.

use op_core::{ByeType, Error, GameResult, Player, Repair, Score, Source, System, Tournament};

fn eleven() -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 9);
    t.add_players((0..11).map(|i| Player::named(&format!("P{i:02}"), Some(2200 - i * 20))).collect()).unwrap();
    t
}

/// The higher rated wins every game still open.
fn finish(t: &mut Tournament) {
    let r = t.rounds.len() - 1;
    for b in 0..t.rounds[r].boards.len() {
        let board = &t.rounds[r].boards[b];
        if board.result.is_none() {
            let result = if board.white < board.black { GameResult::WhiteWins } else { GameResult::BlackWins };
            t.set_result(r, b, Some(result)).unwrap();
        }
    }
}

fn play(t: &mut Tournament, rounds: usize) {
    while t.rounds.len() < rounds {
        t.pair_next_round().unwrap();
        finish(t);
    }
}

fn seated(t: &Tournament, round: usize, player: u32) -> bool {
    t.rounds[round - 1].boards.iter().any(|b| b.white == player || b.black == player)
}

fn pab(t: &Tournament, round: usize) -> Vec<u32> {
    t.rounds[round - 1].byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| b.player).collect()
}

fn points(t: &Tournament, player: u32) -> f64 {
    t.standings().into_iter().find(|s| s.number == player).unwrap().points
}

/// One round's cell of a player in the report: opponent, colour, result.
fn cell(t: &Tournament, player: u32, round: usize) -> String {
    let report = t.trf();
    let line = report.lines().filter(|l| l.starts_with("001")).nth(player as usize - 1).unwrap();
    let start = 91 + 10 * (round - 1);
    line.chars().skip(start).take(8).collect()
}

fn golden(name: &str) -> String {
    let path = format!("{}/../../tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// Our report is the golden file, and our next round is bbpPairings' answer to it.
/// `absent` sit that round out: the report only holds rounds already paired, so
/// each gets the column a pairing engine is told this with.
fn pairs_as_bbp_does(t: &mut Tournament, name: &str, absent: &[u32]) {
    let report: String = t
        .trf()
        .lines()
        .map(|line| {
            let away = absent.iter().any(|n| line.starts_with(&format!("001 {n:>4} ")));
            format!("{line}{}\n", if away { "  0000 - Z" } else { "" })
        })
        .collect();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(format!("{}/../../tests/golden/{name}.trf", env!("CARGO_MANIFEST_DIR")), &report).unwrap();
    }
    assert_eq!(report, golden(&format!("{name}.trf")));
    // The first line counts the boards; then "white black", black 0 for the bye.
    let theirs: Vec<(u32, u32)> = golden(&format!("{name}.bbp.txt"))
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(' '))
        .map(|(white, black)| (white.trim().parse().unwrap(), black.trim().parse().unwrap()))
        .filter(|&(_, black)| black != 0)
        .collect();
    t.pair_next_round().unwrap();
    let ours: Vec<(u32, u32)> = t.rounds.last().unwrap().boards.iter().map(|b| (b.white, b.black)).collect();
    assert_eq!(ours, theirs);
}

#[test]
fn s02_t01_one_allocated_bye_worth_a_win() {
    let mut t = eleven();
    play(&mut t, 1);
    let byes = pab(&t, 1);
    assert_eq!(byes.len(), 1);
    assert_eq!(points(&t, byes[0]), 1.0);
    assert_eq!(cell(&t, byes[0], 1), "0000 - U");
    pairs_as_bbp_does(&mut t, "s02-t01", &[]);
}

#[test]
fn s02_t02_a_half_point_bye_sits_the_round_out() {
    let mut t = eleven();
    t.set_absences(5, &[(3, Some(ByeType::Half))], "", false).unwrap();
    play(&mut t, 2);
    let before = points(&t, 5);
    play(&mut t, 3);
    assert!(!seated(&t, 3, 5));
    assert_eq!(points(&t, 5), before + 0.5);
    assert_eq!(t.rounds[2].boards.len(), 5, "ten play");
    assert!(pab(&t, 3).is_empty());
}

#[test]
fn s02_t03_the_third_half_point_bye_is_refused_until_overruled() {
    let mut t = eleven();
    t.set_absences(5, &[(3, Some(ByeType::Half))], "", false).unwrap();
    t.set_absences(5, &[(4, Some(ByeType::Half))], "", false).unwrap();
    let third = [(5, Some(ByeType::Half))];
    assert_eq!(t.set_absences(5, &third, "", false), Err(Error::HalfLimit));
    assert!(t.entry(5, 5).is_none() && t.exceptions.is_empty());
    t.set_absences(5, &third, "", true).unwrap();
    assert_eq!(t.entry(5, 5).map(|e| e.kind), Some(ByeType::Half));
    assert_eq!((t.exceptions.len(), t.exceptions[0].player, t.exceptions[0].round, t.exceptions[0].rule), (1, 5, 5, Error::HalfLimit));
}

#[test]
fn s02_t04_nobody_gets_a_second_allocated_bye() {
    let mut t = eleven();
    let mut had = Vec::new();
    for round in 1..=9 {
        play(&mut t, round);
        let byes = pab(&t, round);
        assert_eq!(byes.len(), 1, "round {round}");
        assert!(!had.contains(&byes[0]), "round {round}");
        had.push(byes[0]);
    }
}

/// S02 T04, against bbpPairings: neither a full-point bye nor a forfeit win may
/// be followed by the allocated bye (C.04.1 article 4).
#[test]
fn s02_t04_no_allocated_bye_after_a_full_point_or_forfeit_win() {
    let mut t = eleven();
    t.bye_rules.full_allowed = true;
    t.set_absences(11, &[(1, Some(ByeType::Full))], "", false).unwrap();
    t.pair_next_round().unwrap();
    assert!(pab(&t, 1).is_empty());
    let board = t.rounds[0].boards.iter().position(|b| b.white == 10 || b.black == 10).unwrap();
    let forfeit = if t.rounds[0].boards[board].white == 10 { GameResult::WhiteForfeitWin } else { GameResult::BlackForfeitWin };
    t.set_result(0, board, Some(forfeit)).unwrap();
    finish(&mut t);
    pairs_as_bbp_does(&mut t, "s02-t04", &[]);
    finish(&mut t);
    for round in 3..=6 {
        play(&mut t, round);
    }
    for round in 2..=6 {
        assert!(pab(&t, round).iter().all(|&p| p != 10 && p != 11), "round {round}");
    }
}

#[test]
fn s02_t05_a_full_point_bye_the_event_does_not_allow() {
    let mut t = eleven();
    let full = [(2, Some(ByeType::Full))];
    assert_eq!(t.set_absences(7, &full, "", false), Err(Error::FullNotAllowed));
    assert_eq!(t.set_absences(7, &full, "", true), Err(Error::FullNotAllowed));
    assert!(t.entry(7, 2).is_none());
}

#[test]
fn s02_t06_withdrawal_takes_every_round_from_the_one_named() {
    let mut t = eleven();
    play(&mut t, 5);
    t.set_absences(9, &[(7, Some(ByeType::Half))], "", false).unwrap();
    t.withdraw(9, 6, false).unwrap();
    for round in 6..=9 {
        let entry = t.entry(9, round).unwrap();
        assert_eq!((entry.kind, entry.source), (ByeType::Zero, Source::Withdrawal), "round {round}");
    }
    play(&mut t, 6);
    assert!(!seated(&t, 6, 9));
}

#[test]
fn s02_t07_a_paired_round_cannot_be_withdrawn_from() {
    let mut t = eleven();
    play(&mut t, 5);
    assert_eq!(t.withdraw(9, 5, false), Err(Error::RoundPaired));
    assert_eq!(t.players[8].withdrawn_from_round, None);
}

#[test]
fn s02_t08_reinstated_for_the_rounds_still_to_be_paired() {
    let mut t = eleven();
    play(&mut t, 5);
    t.set_absences(9, &[(7, Some(ByeType::Half))], "", false).unwrap();
    t.withdraw(9, 6, false).unwrap();
    play(&mut t, 6);
    t.reinstate(9).unwrap();
    assert_eq!(t.entry(9, 6).map(|e| e.kind), Some(ByeType::Zero));
    assert!((7..=9).all(|round| t.entry(9, round).is_none()), "nothing asked for earlier comes back");
    play(&mut t, 7);
    assert!(seated(&t, 7, 9) || pab(&t, 7) == [9]);
}

#[test]
fn s02_t08_playing_one_round_again_in_the_dialog_reinstates_from_it() {
    let mut t = eleven();
    play(&mut t, 5);
    t.withdraw(9, 6, false).unwrap();
    t.set_absences(9, &[(7, None)], "", false).unwrap();
    assert_eq!(t.players[8].withdrawn_from_round, None);
}

#[test]
fn s02_t09_the_report_writes_z_for_a_withdrawn_round() {
    let mut t = eleven();
    play(&mut t, 5);
    t.withdraw(9, 6, false).unwrap();
    play(&mut t, 6);
    assert_eq!(cell(&t, 9, 6), "0000 - Z");
}

#[test]
fn s02_t12_a_late_entry_has_zero_for_the_rounds_missed() {
    let mut t = eleven();
    play(&mut t, 3);
    t.add_player(Player::named("Late", Some(2500))).unwrap();
    for round in 1..=3 {
        let entry = t.entry(12, round).unwrap();
        assert_eq!((entry.kind, entry.source), (ByeType::Zero, Source::LateEntry), "round {round}");
    }
    assert_eq!((points(&t, 12), t.players[11].entered_at_round), (0.0, 4));
    play(&mut t, 4);
    assert!(seated(&t, 4, 12) || pab(&t, 4) == [12]);
}

#[test]
fn a_late_entry_may_have_half_points_where_the_event_says_so() {
    let mut t = eleven();
    (t.bye_rules.late_half, t.bye_rules.late_half_max) = (true, 1);
    play(&mut t, 3);
    t.add_player(Player::named("Late", Some(2500))).unwrap();
    assert_eq!((1..=3).map(|r| t.entry(12, r).unwrap().kind).collect::<Vec<_>>(), [ByeType::Half, ByeType::Zero, ByeType::Zero]);
}

#[test]
fn s02_t13_categories_of_the_unplayed_rounds() {
    let mut t = eleven();
    t.set_absences(5, &[(3, Some(ByeType::Half))], "", false).unwrap();
    t.set_absences(6, &[(9, Some(ByeType::Half))], "", true).unwrap();
    // White wins throughout: with these two absences the field can still be
    // paired for nine rounds.
    while t.rounds.len() < 9 {
        t.pair_next_round().unwrap();
        let r = t.rounds.len() - 1;
        for b in 0..t.rounds[r].boards.len() {
            t.set_result(r, b, Some(GameResult::WhiteWins)).unwrap();
        }
    }
    assert_eq!(t.unplayed_category(5, 3), Some(3));
    assert_eq!(t.unplayed_category(6, 9), Some(5));
    let first = pab(&t, 1)[0];
    assert_eq!(t.unplayed_category(first, 1), Some(1));
}

#[test]
fn s02_t14_an_entry_of_a_paired_round_changes_between_the_three() {
    let mut t = eleven();
    t.set_absences(5, &[(3, Some(ByeType::Half))], "", false).unwrap();
    play(&mut t, 3);
    let before = points(&t, 5);
    t.set_absences(5, &[(3, Some(ByeType::Zero))], "", false).unwrap();
    assert_eq!(points(&t, 5), before - 0.5);
    assert_eq!(t.set_absences(5, &[(3, None)], "", false), Err(Error::RoundPaired));
    assert_eq!(t.set_absences(5, &[(1, Some(ByeType::Zero))], "", false), Err(Error::RoundPaired), "a game was played");
}

#[test]
fn the_allocated_bye_is_worth_what_the_event_says_and_then_it_is_fixed() {
    for (score, worth, line) in [(Score::Draw, 0.5, "BBU  0.5"), (Score::Loss, 0.0, "BBU  0.0")] {
        let mut t = eleven();
        let mut rules = t.bye_rules.clone();
        rules.pab_points = score;
        t.set_bye_rules(rules.clone()).unwrap();
        play(&mut t, 2);
        let first = pab(&t, 1)[0];
        let won = t.rounds[1].boards.iter().any(|b| b.white.min(b.black) == first);
        assert_eq!(points(&t, first), worth + f64::from(u8::from(won)));
        assert!(t.trf().lines().any(|l| l == line));
        assert_eq!(Tournament::from_trf(&t.trf()).unwrap().bye_rules.pab_points, score);
        rules.pab_points = Score::Win;
        assert_eq!(t.set_bye_rules(rules), Err(Error::ByeScoreLocked));
    }
}

#[test]
fn a_file_saved_before_still_opens() {
    let mut t = eleven();
    play(&mut t, 1);
    let mut saved: serde_json::Value = serde_json::from_str(&t.json().unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("byeRules");
    saved["players"][0]["withdrawn"] = true.into();
    saved["players"][1]["withdrawn"] = false.into();
    for bye in saved["rounds"][0]["byes"].as_array_mut().unwrap() {
        bye.as_object_mut().unwrap().remove("source");
    }
    let old = Tournament::from_json(&saved.to_string()).unwrap();
    assert_eq!(old.players[0].withdrawn_from_round, Some(1));
    assert_eq!(old.players[1].withdrawn_from_round, None);
    assert_eq!(old.bye_rules, t.bye_rules);
}

fn round_robin_without_three(counts: bool) -> Tournament {
    let mut t = Tournament::new("R", System::RoundRobin, 7);
    t.cycles = 1;
    t.add_players((0..8).map(|i| Player::named(&format!("P{i}"), Some(2000 - i * 10))).collect()).unwrap();
    play(&mut t, 4);
    t.withdraw(3, 5, counts).unwrap();
    while t.rounds.len() < 7 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    for round in &t.rounds[4..] {
        let board = round.boards.iter().find(|b| b.white == 3 || b.black == 3).unwrap();
        let forfeit = if board.white == 3 { GameResult::BlackForfeitWin } else { GameResult::WhiteForfeitWin };
        assert_eq!(board.result, Some(forfeit));
        assert!(round.byes.is_empty());
    }
    t
}

#[test]
fn s02_t10_round_robin_withdrawal_whose_games_do_not_count() {
    let t = round_robin_without_three(false);
    let rows = t.standings();
    assert!(t.struck_out(3));
    assert_eq!(rows.len(), 7);
    assert!(rows.iter().all(|r| r.number != 3));
    assert_eq!(rows.iter().map(|r| r.points).sum::<f64>(), 21.0, "the games among the seven others");
    assert_eq!(rows.iter().map(|r| r.rank).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7]);
    // The games themselves are still reported for rating.
    assert_ne!(cell(&t, 3, 1), "0000 - Z");
}

#[test]
fn s02_t11_round_robin_withdrawal_whose_games_count() {
    let t = round_robin_without_three(true);
    let rows = t.standings();
    assert!(!t.struck_out(3));
    assert_eq!(rows.len(), 8);
    assert_eq!(rows.iter().map(|r| r.points).sum::<f64>(), 28.0);
}

/// The event with round 3 paired and not played: what T-F2 and T-F3 start from.
fn published() -> Tournament {
    let mut t = eleven();
    play(&mut t, 2);
    t.pair_next_round().unwrap();
    t
}

fn games(t: &Tournament) -> Vec<(u32, u32)> {
    t.rounds[2].boards.iter().map(|b| (b.white, b.black)).collect()
}

/// S02 T-F2, the board left empty alone; then round 4 against bbpPairings.
#[test]
fn s02_tf2_only_the_board_left_empty_changes() {
    let mut t = published();
    let mut boards = games(&t);
    let at = boards.iter().position(|&(w, b)| w == 5 || b == 5).expect("5 plays round 3");
    let other = if boards[at].0 == 5 { boards[at].1 } else { boards[at].0 };
    let lone = pab(&t, 3)[0];
    let before = points(&t, other);
    assert!(at + 1 < boards.len(), "5 is not on the last board, so numbers could move");
    t.leave_paired_round(5, ByeType::Zero, true, Repair::Board, false).unwrap();
    // Every other game is still on the table it was printed for.
    let tables: Vec<u32> = (0..boards.len() - 1).map(|i| t.rounds[2].board_number(i)).collect();
    assert_eq!(tables, (1..=boards.len() as u32).filter(|&n| n != at as u32 + 1).collect::<Vec<_>>());
    boards.remove(at);
    assert_eq!(games(&t), boards);
    assert_eq!(pab(&t, 3), [lone, other]);
    assert_eq!(points(&t, other), before + 1.0);
    assert_eq!(t.entry(5, 3).unwrap().source, Source::Withdrawal);
    assert_eq!(t.entry(5, 9).unwrap().kind, ByeType::Zero);
    finish(&mut t);
    pairs_as_bbp_does(&mut t, "s02-tf2", &[5]);
}

#[test]
fn s02_tf2_the_one_left_over_can_take_the_empty_chair() {
    let mut t = published();
    let mut boards = games(&t);
    let at = boards.iter().position(|&(w, b)| w == 5 || b == 5).unwrap();
    let lone = t.lone_for(5).expect("eleven players leave one over");
    t.leave_paired_round(5, ByeType::Half, false, Repair::Lone, false).unwrap();
    if boards[at].0 == 5 {
        boards[at].0 = lone;
    } else {
        boards[at].1 = lone;
    }
    assert_eq!(games(&t), boards);
    assert!(pab(&t, 3).is_empty());
    assert_eq!(t.entry(5, 3).unwrap().kind, ByeType::Half);
    assert_eq!(t.entry(5, 4), None);
}

/// The opponent's bye is the allocated one: it is worth what the event says.
#[test]
fn s02_tf2_the_bye_is_worth_what_the_event_gives() {
    let mut t = eleven();
    let mut rules = t.bye_rules.clone();
    rules.pab_points = Score::Draw;
    t.set_bye_rules(rules).unwrap();
    play(&mut t, 2);
    t.pair_next_round().unwrap();
    let (white, other) = games(&t)[0];
    let before = points(&t, other);
    t.leave_paired_round(white, ByeType::Zero, true, Repair::Board, false).unwrap();
    assert_eq!(points(&t, other), before + 0.5);
}

#[test]
fn s02_tf3_pairing_again_is_pairing_after_the_withdrawal() {
    let mut late = published();
    late.leave_paired_round(5, ByeType::Zero, true, Repair::Round, false).unwrap();
    let mut early = eleven();
    play(&mut early, 2);
    early.withdraw(5, 3, false).unwrap();
    pairs_as_bbp_does(&mut early, "s02-tf3", &[5]);
    assert_eq!(games(&late), games(&early));
    assert_eq!(pab(&late, 3), pab(&early, 3));

    let mut t = published();
    t.set_result(2, 0, Some(GameResult::Draw)).unwrap();
    let (white, _) = games(&t)[1];
    assert_eq!(t.leave_paired_round(white, ByeType::Zero, true, Repair::Round, false), Err(Error::HasResult));
    assert_eq!(games(&t).len(), 5);
}

fn kinds(t: &Tournament, round: usize) -> Vec<(u32, ByeType)> {
    let mut byes: Vec<(u32, ByeType)> = t.rounds[round - 1].byes.iter().filter(|b| b.kind != ByeType::Pairing).map(|b| (b.player, b.kind)).collect();
    byes.sort_by_key(|b| b.0);
    byes
}

/// Two absent and one on a half-point bye entered before round 3 is paired, one
/// more taken off a board after it, and a later round's request.
fn entered_late() -> Tournament {
    let mut t = eleven();
    play(&mut t, 2);
    t.set_absences(2, &[(3, Some(ByeType::Zero))], "", false).unwrap();
    t.set_absences(3, &[(3, Some(ByeType::Zero))], "", false).unwrap();
    t.set_absences(4, &[(3, Some(ByeType::Half))], "", false).unwrap();
    t.pair_next_round().unwrap();
    let dropped = t.rounds[2].boards[0].white;
    t.leave_paired_round(dropped, ByeType::Half, false, Repair::Board, false).unwrap();
    t.set_absences(6, &[(4, Some(ByeType::Half))], "school", false).unwrap();
    t
}

/// S02 T-C-63, with the two locked boards of S04.
#[test]
fn t_c_63_deleting_a_round_keeps_what_was_entered_and_locked_boards() {
    let mut t = entered_late();
    let entered = kinds(&t, 3);
    t.delete_last_round();
    assert_eq!(t.entry(2, 3).map(|e| e.kind), Some(ByeType::Zero));
    assert_eq!(t.entry(4, 3).map(|e| e.kind), Some(ByeType::Half));
    assert_eq!(t.entry(6, 4).map(|e| (e.kind, e.note)), Some((ByeType::Half, "school".into())));
    t.pair_next_round().unwrap();
    assert_eq!(kinds(&t, 3), entered);
    assert_eq!(entered.len(), 4);
    assert!(entered.iter().all(|&(n, _)| !seated(&t, 3, n)));
    assert_eq!(cell(&t, 4, 3), cell(&entered_late(), 4, 3));

    // Round 6 of a larger event: four absent, two excused, one excluded and two
    // boards set by hand before pairing.
    let mut t = Tournament::new("T", System::Swiss, 9);
    t.add_players((0..24).map(|i| Player::named(&format!("P{i:02}"), Some(2200 - i * 20))).collect()).unwrap();
    play(&mut t, 5);
    for n in 1..=4 {
        t.set_absences(n, &[(6, Some(ByeType::Zero))], "", false).unwrap();
    }
    for n in 5..=6 {
        t.set_absences(n, &[(6, Some(ByeType::Half))], "", false).unwrap();
    }
    t.withdraw(7, 6, true).unwrap();
    let consent = op_core::adjust::Consent::default();
    for (a, b) in [(8, 9), (10, 11)] {
        t.adjust(6, &op_core::adjust::Op::Pair { a, b }, &consent).unwrap();
    }
    t.pair_next_round().unwrap();
    let locked = |t: &Tournament| {
        let mut boards: Vec<(u32, u32)> = t.rounds[5].boards.iter().filter(|b| b.manual).map(|b| (b.white, b.black)).collect();
        boards.sort_unstable();
        boards
    };
    let before = locked(&t);
    assert_eq!(before.len(), 2);
    let away = kinds(&t, 6);
    t.delete_last_round();
    assert!((1..=7).all(|n| t.entry(n, 6).is_some()));
    t.pair_next_round().unwrap();
    assert_eq!(locked(&t), before);
    assert_eq!(kinds(&t, 6), away);
    assert!((1..=7).all(|n| !seated(&t, 6, n)));
    let report = t.standings();
    let of = |n: u32| report.iter().find(|s| s.number == n).unwrap().points;
    let mut earlier = t.clone();
    earlier.delete_last_round();
    let had = |n: u32| earlier.standings().into_iter().find(|s| s.number == n).unwrap().points;
    assert_eq!((of(5) - had(5), of(6) - had(6)), (0.5, 0.5));
}

/// S02 T-C-64.
#[test]
fn s02_tc64_pairing_the_round_again_keeps_what_was_entered() {
    let mut deleted = entered_late();
    deleted.delete_last_round();
    deleted.pair_next_round().unwrap();
    let mut again = entered_late();
    again.pair_again().unwrap();
    assert_eq!(games(&again), games(&deleted));
    assert_eq!(kinds(&again, 3), kinds(&deleted, 3));
    finish(&mut again);
    assert_eq!(again.pair_again(), Err(Error::HasResult));
}

/// S02 T-C-65: the game stays, the player is out from the next round.
#[test]
fn s02_tc65_a_player_with_games_is_withdrawn_not_removed() {
    let mut t = eleven();
    play(&mut t, 1);
    let before = points(&t, 5);
    assert_eq!(t.remove_player(5), Err(Error::AlreadyStarted));
    t.withdraw(5, 2, false).unwrap();
    t.pair_next_round().unwrap();
    assert!(!seated(&t, 2, 5));
    assert_eq!(points(&t, 5), before);
}

/// S02 T-C-67: three reasons, scored as set and unplayed for the tie-breaks.
#[test]
fn s02_tc67_an_absence_reason_sets_what_the_round_is_worth() {
    let reason = |name: &str, kind| op_core::Reason { name: name.into(), kind };
    let mut t = eleven();
    let mut rules = t.bye_rules.clone();
    rules.reasons = vec![reason("no excuse", ByeType::Zero), reason("asked ahead", ByeType::Half), reason("for the club", ByeType::Full)];
    assert_eq!(t.set_bye_rules(rules.clone()), Err(Error::FideReason));
    t.scoring.win = 6;
    t.scoring.draw = 2;
    t.set_bye_rules(rules.clone()).unwrap();
    for (n, r) in rules.reasons.iter().enumerate() {
        t.set_absences(n as u32 + 1, &[(1, Some(r.kind))], &r.name, false).unwrap();
    }
    t.pair_next_round().unwrap();
    assert_eq!((points(&t, 1), points(&t, 2)), (0.0, 1.0));
    assert!((1..=3).all(|n| t.unplayed_category(n, 1).is_some()));
    assert_eq!(t.entry(3, 1).map(|e| e.note), Some("for the club".into()));
}

/// S02 T-C-33: three rounds asked for ahead, one taken back again.
#[test]
fn s02_tc33_leave_for_several_rounds_is_applied_as_each_is_paired() {
    let mut t = eleven();
    play(&mut t, 2);
    t.pair_next_round().unwrap();
    let ahead = [(4, Some(ByeType::Half)), (5, Some(ByeType::Zero)), (6, Some(ByeType::Half))];
    t.set_absences(5, &ahead, "", false).unwrap();
    finish(&mut t);
    for (round, kind) in [(4, ByeType::Half), (5, ByeType::Zero)] {
        play(&mut t, round);
        assert_eq!(t.entry(5, round as u32).map(|e| e.kind), Some(kind));
        assert!(!seated(&t, round, 5));
    }
    t.set_absences(5, &[(6, None)], "", false).unwrap();
    play(&mut t, 6);
    assert!(seated(&t, 6, 5) || pab(&t, 6) == [5]);
}
