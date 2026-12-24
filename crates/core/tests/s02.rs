//! S02, the cases added on 12-24, as far as the rules of the event go. What the
//! dialog shows of them is in app/e2e/s02-detail.spec.ts.
mod fx;

use fx::*;
use op_core::{ByeType, Error, GameResult, Player, Source, System, Tournament};

/// FX-03 with every game of `rounds` rounds won by the higher rated.
fn played(rounds: usize) -> Tournament {
    let mut t = fx03();
    while t.rounds.len() < rounds {
        play(&mut t);
    }
    t
}

fn play(t: &mut Tournament) {
    t.pair_next_round().unwrap();
    let r = t.rounds.len() - 1;
    for b in 0..t.rounds[r].boards.len() {
        if t.rounds[r].boards[b].result.is_none() {
            t.set_result(r, b, Some(GameResult::WhiteWins)).unwrap();
        }
    }
}

fn kind(t: &Tournament, number: u32, round: u32) -> Option<ByeType> {
    t.entry(number, round).map(|e| e.kind)
}

#[test]
fn s02_b01_past_the_limit_is_refused_until_the_arbiter_saves_it_anyway() {
    let mut t = fx03();
    t.bye_rules.half_max = 0;
    assert_eq!(t.set_absences(5, &[(6, Some(ByeType::Half))], "", false), Err(Error::HalfLimit));
    assert_eq!(kind(&t, 5, 6), None);
    t.set_absences(5, &[(6, Some(ByeType::Half))], "", true).unwrap();
    assert_eq!(kind(&t, 5, 6), Some(ByeType::Half));
}

#[test]
fn s02_b08_counting_a_withdrawn_players_games_decides_whether_they_stand() {
    let mut t = fx06b();
    for _ in 0..3 {
        play(&mut t);
    }
    let out = |counts| {
        let mut t = t.clone();
        t.withdraw(3, t.rounds.len() as u32 + 1, counts).unwrap();
        t.struck_out(3)
    };
    assert!(!out(true));
    assert!(out(false));
}

#[test]
fn s02_e01_no_half_point_bye_where_the_event_allows_none() {
    let mut t = fx03();
    t.bye_rules.half_allowed = false;
    assert_eq!(t.set_absences(5, &[(6, Some(ByeType::Half))], "", false), Err(Error::HalfNotAllowed));
    assert_eq!(kind(&t, 5, 6), None);
}

#[test]
fn s02_e05_a_full_point_bye_rules_out_the_pairing_bye_afterwards() {
    let mut t = fx03();
    t.bye_rules.full_allowed = true;
    // The lowest rated would otherwise be first in line for the bye.
    t.set_absences(11, &[(1, Some(ByeType::Full))], "", false).unwrap();
    for _ in 0..9 {
        play(&mut t);
    }
    assert_eq!(t.rounds[0].byes.iter().find(|b| b.player == 11).map(|b| b.kind), Some(ByeType::Full));
    for round in &t.rounds[1..] {
        assert!(round.byes.iter().all(|b| b.player != 11 || b.kind != ByeType::Pairing));
    }
}

#[test]
fn s02_e07_withdrawing_overrides_what_was_entered_for_later_rounds() {
    let mut t = fx03();
    t.bye_rules.full_allowed = true;
    t.set_absences(5, &[(6, Some(ByeType::Half)), (7, Some(ByeType::Full))], "", false).unwrap();
    for _ in 0..5 {
        play(&mut t);
    }
    t.withdraw(5, 6, false).unwrap();
    for round in 6..=9 {
        let entry = t.entry(5, round).unwrap();
        assert_eq!((entry.kind, entry.source), (ByeType::Zero, Source::Withdrawal), "round {round}");
    }
}

#[test]
fn s02_n05_reinstating_keeps_the_missed_rounds_and_frees_the_rest() {
    let mut t = played(5);
    t.withdraw(5, 6, false).unwrap();
    play(&mut t);
    play(&mut t);
    t.reinstate(5).unwrap();
    for round in [6, 7] {
        assert_eq!(kind(&t, 5, round), Some(ByeType::Zero), "round {round}");
    }
    for round in [8, 9] {
        assert_eq!(kind(&t, 5, round), None, "round {round}");
    }
}

#[test]
fn s02_n06_counted_games_stand_and_the_rest_are_forfeit_to_the_opponents() {
    let mut t = Tournament::new("R", System::RoundRobin, 7);
    t.add_players((0..8).map(|i| Player::named(&format!("Player{i}"), Some(2000 - i * 20))).collect()).unwrap();
    for _ in 0..3 {
        play(&mut t);
    }
    t.withdraw(3, 4, true).unwrap();
    while t.rounds.len() < 7 {
        play(&mut t);
    }
    let after: Vec<_> = t.rounds[3..].iter().flat_map(|r| &r.boards).filter(|b| b.white == 3 || b.black == 3).collect();
    assert_eq!(after.len(), 4);
    for board in after {
        let expected = if board.white == 3 { GameResult::BlackForfeitWin } else { GameResult::WhiteForfeitWin };
        assert_eq!(board.result, Some(expected));
    }
    assert!(t.standings().iter().any(|s| s.number == 3));
}

#[test]
fn t_f2_one_board_of_twenty_changes_when_5_leaves_a_published_round() {
    let mut t = fx02_at_plus(2);
    let seats = |t: &Tournament| (0..t.rounds[2].boards.len())
        .map(|i| (t.rounds[2].board_number(i), t.rounds[2].boards[i].white, t.rounds[2].boards[i].black))
        .collect::<Vec<_>>();
    let before = seats(&t);
    let was = t.standings();
    let gone = *before.iter().find(|&&(_, w, b)| w == 5 || b == 5).unwrap();
    let other = if gone.1 == 5 { gone.2 } else { gone.1 };
    t.leave_paired_round(5, ByeType::Zero, true, op_core::Repair::Board, false).unwrap();
    assert_eq!(seats(&t), before.iter().copied().filter(|&s| s != gone).collect::<Vec<_>>());
    assert_eq!(t.entry(other, 3).map(|e| e.kind), Some(ByeType::Pairing));
    let points = |rows: &[op_core::Standing]| rows.iter().find(|r| r.number == other).unwrap().points;
    assert_eq!(points(&t.standings()), points(&was) + 1.0);
    // The report: U against nobody for the opponent.
    let (trf, _) = t.export("trf16").unwrap();
    let line = trf.lines().filter(|l| l.starts_with("001")).nth(other as usize - 1).unwrap();
    assert!(line.trim_end().ends_with("0000 - U"), "{line}");
}
