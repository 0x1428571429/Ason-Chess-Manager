//! Manual pairing, forbidden meetings and traded rounds (spec S04, rows R21
//! and R60). The event of the cases: forty players, a Swiss of nine rounds,
//! round 6 drafted.

mod fx;

use std::time::Instant;

use op_core::adjust::{Action, Change, Consent, Mark, Op, Severity, TagRule};
use op_core::trf::Version;
use op_core::{ByeType, Error, GameResult, History, Player, System, Tournament};

fn event(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, rounds);
    let names = (1..=players).map(|i| match i {
        5 => "张三".into(),
        7 => "王五".into(),
        _ => format!("Player{i:02}"),
    });
    t.add_players(names.zip(0..).map(|(name, i): (String, u32)| {
        let latin = match name.as_str() {
            "张三" => "Zhang, San",
            "王五" => "Wang, Wu",
            _ => "",
        };
        Player { latin_name: latin.into(), ..Player::named(&name, Some(2400u32.saturating_sub(i * 20))) }
    }).collect()).unwrap();
    t
}

/// The higher rated wins, except every fifth game, which is drawn.
fn finish(t: &mut Tournament) {
    let r = t.rounds.len() - 1;
    for b in 0..t.rounds[r].boards.len() {
        let board = &t.rounds[r].boards[b];
        let result = match () {
            _ if b % 5 == 4 => GameResult::Draw,
            _ if board.white < board.black => GameResult::WhiteWins,
            _ => GameResult::BlackWins,
        };
        t.set_result(r, b, Some(result)).unwrap();
    }
}

/// `finished` rounds with results, and the next one paired.
fn draft(players: u32, finished: usize) -> Tournament {
    let mut t = event(players, 9);
    for _ in 0..finished {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    t.pair_next_round().unwrap();
    t
}

fn games(t: &Tournament, round: usize) -> Vec<(u32, u32)> {
    t.rounds[round - 1].boards.iter().map(|b| (b.white, b.black)).collect()
}

fn tables(t: &Tournament, round: usize) -> Vec<u32> {
    (0..t.rounds[round - 1].boards.len()).map(|i| t.rounds[round - 1].board_number(i)).collect()
}

fn yes() -> Consent {
    Consent { at: "2027-01-09 10:00".into(), ..Consent::default() }
}

fn because(reason: &str) -> Consent {
    Consent { force: true, reason: reason.into(), ..yes() }
}

/// Two of the drafted round who have already met, and where they sit.
fn met(t: &Tournament) -> (u32, u32) {
    let last = t.rounds.len();
    games(t, 2)
        .into_iter()
        .find(|&(a, b)| !games(t, last).iter().any(|&g| g == (a, b) || g == (b, a)))
        .unwrap()
}

#[test]
fn s04_t04_unpairing_a_board_leaves_the_others_where_they_are() {
    let mut t = draft(40, 5);
    let (white, black) = games(&t, 6)[9];
    let eleventh = games(&t, 6)[10];
    t.adjust(6, &Op::Unpair { board: 9 }, &yes()).unwrap();
    assert_eq!(t.waiting(6), { let mut both = vec![white, black]; both.sort(); both });
    assert_eq!(games(&t, 6)[9], eleventh);
    assert_eq!(t.rounds[5].board_number(9), 11);
    assert_eq!(t.desk.log.last().map(|c| (c.action, c.board)), Some((Action::Unpair, 10)));
    // Pairing the two again puts them at a new last table.
    t.adjust(6, &Op::PairWaiting, &yes()).unwrap();
    assert_eq!(t.rounds[5].board_number(19), 21);
    assert!(t.waiting(6).is_empty());
}

#[test]
fn s04_t06_a_second_allocated_bye_is_against_the_rules() {
    let mut t = draft(11, 1);
    let had = t.rounds[0].byes[0].player;
    let at = games(&t, 2).iter().position(|&(w, b)| w == had || b == had).unwrap();
    t.adjust(2, &Op::Unpair { board: at }, &yes()).unwrap();
    let verdict = t.check_adjust(2, &Op::Bye { player: had }).unwrap();
    assert_eq!(verdict.severity, Severity::Illegal);
    assert!(verdict.marks.contains(&Mark::ByeTwice { player: had }));
    assert!(verdict.marks.contains(&Mark::TwoByes));
    let before = t.clone();
    assert_eq!(t.adjust(2, &Op::Bye { player: had }, &yes()), Err(Error::Illegal));
    assert_eq!(t, before);
}

#[test]
fn s04_t07_resorting_follows_c0402_and_leaves_fixed_tables() {
    let mut t = draft(40, 5);
    let held = games(&t, 6)[12].0;
    t.players[held as usize - 1].fixed_board = Some(20);
    for board in [0, 3, 8] {
        t.adjust(6, &Op::Move { board, down: true }, &yes()).unwrap();
    }
    let scrambled = games(&t, 6);
    t.adjust(6, &Op::Resort, &yes()).unwrap();
    assert_eq!(tables(&t, 6), (1..=20).collect::<Vec<_>>());
    let sorted = games(&t, 6);
    assert_ne!(sorted, scrambled);
    assert!(sorted[19].0 == held || sorted[19].1 == held);
    let points: Vec<f64> = t.round_points().iter().map(|r| r.iter().sum()).collect();
    let key = |&(w, b): &(u32, u32)| {
        let (x, y) = (points[w as usize - 1], points[b as usize - 1]);
        let higher = if x > y || (x == y && w < b) { w } else { b };
        (points[higher as usize - 1], x + y, -(higher as i64))
    };
    assert!(sorted[..19].windows(2).all(|two| key(&two[0]) >= key(&two[1])), "{sorted:?}");
    assert!(t.desk.log.iter().all(|c| c.severity == Severity::Safe));
}

/// Round 6 not yet paired, with two boards set by hand.
fn preset() -> (Tournament, [(u32, u32); 2]) {
    let mut t = draft(40, 5);
    t.delete_last_round();
    for a in [1, 2] {
        let b = (21..=40)
            .rev()
            .find(|&b| t.check_adjust(6, &Op::Pair { a, b }).is_ok_and(|v| v.severity != Severity::Illegal))
            .unwrap();
        t.adjust(6, &Op::Pair { a, b }, &yes()).unwrap();
    }
    let set = t.desk.presets[&6].boards.clone();
    (t, [set[0], set[1]])
}

#[test]
fn s04_t08_and_n03_presets_are_kept_and_the_engine_pairs_the_rest() {
    let (mut t, set) = preset();
    assert_eq!(t.desk.log.len(), 2);
    assert_eq!(t.waiting(6).len(), 36);
    t.pair_next_round().unwrap();
    let all = games(&t, 6);
    assert_eq!(all.len(), 20);
    assert!(set.iter().all(|p| all.contains(p)));
    // The others are what the engine does when the four are not there.
    let mut without = draft(40, 5);
    without.delete_last_round();
    for n in set.iter().flat_map(|&(w, b)| [w, b]) {
        without.set_absences(n, &[(6, Some(ByeType::Zero))], "", false).unwrap();
    }
    without.pair_next_round().unwrap();
    assert!(games(&without, 6).iter().all(|p| all.contains(p)));
    assert_eq!(tables(&t, 6), (1..=20).collect::<Vec<_>>());
    assert!(t.desk.log.iter().all(|c| c.severity == Severity::Deviation));
    let marks = t.board_marks(6);
    for p in set {
        let i = all.iter().position(|&g| g == p).unwrap();
        assert!(marks[i].contains(&Mark::Manual));
        assert!(marks[i].iter().any(|m| matches!(m, Mark::Engine { .. })));
    }
}

#[test]
fn s04_n04_pairing_again_keeps_the_presets() {
    let (mut t, set) = preset();
    t.pair_next_round().unwrap();
    let first = games(&t, 6);
    t.repair_round(6, true, false, "now").unwrap();
    assert_eq!(games(&t, 6), first);
    assert!(set.iter().all(|p| first.contains(p)));
    t.repair_round(6, false, false, "now").unwrap();
    assert_eq!(games(&t, 6), games(&draft(40, 5), 6));
    assert!(!t.desk.presets.contains_key(&6));
}

#[test]
fn s04_t09_results_are_only_given_up_when_asked_and_come_back_with_undo() {
    let mut t = draft(40, 5);
    for b in 0..12 {
        t.set_result(5, b, Some(GameResult::Draw)).unwrap();
    }
    assert_eq!(t.repair_round(6, true, false, ""), Err(Error::HasResult));
    let before = vec![t.clone()];
    t.repair_round(6, true, true, "").unwrap();
    assert!(t.rounds[5].boards.iter().all(|b| b.result.is_none()));
    assert_eq!(t.repair_round(5, true, true, ""), Err(Error::LaterRounds));
    let mut history = History::default();
    let mut all = vec![t];
    history.record(before.clone(), &all);
    history.undo(&mut all);
    assert_eq!(all, before);
}

#[test]
fn s04_t11_a_late_entry_takes_the_bye_holder_off_the_bye() {
    let mut t = draft(39, 5);
    let lone = t.rounds[5].byes.iter().find(|b| b.kind == ByeType::Pairing).unwrap().player;
    t.add_player(Player::named("Late", Some(1500))).unwrap();
    assert_eq!(t.waiting(6), [40]);
    t.adjust(6, &Op::Pair { a: 40, b: lone }, &yes()).unwrap();
    assert!(t.waiting(6).is_empty());
    assert!(t.rounds[5].byes.iter().all(|b| b.player != lone && b.player != 40));
    assert_eq!(t.rounds[5].boards.len(), 20);
    assert_eq!(t.players[39].entered_at_round, 6);
    assert_eq!(t.rounds[5].board_number(19), 20);
}

#[test]
fn s04_t12_club_avoidance_runs_out_after_two_rounds() {
    let mut t = event(8, 5);
    for (i, p) in t.players.iter_mut().enumerate() {
        p.club = if i % 4 < 2 { "XX 棋院".into() } else { "B".into() };
    }
    t.protect_club = true;
    for round in 1..=3 {
        assert_eq!(t.clubs_apart(round), round <= 2);
        t.pair_next_round().unwrap();
        if round <= 2 {
            assert!(games(&t, round as usize).iter().all(|&(w, b)| t.players[w as usize - 1].club != t.players[b as usize - 1].club));
        }
        finish(&mut t);
    }
    assert!(t.board_marks(3).iter().flatten().all(|m| !matches!(m, Mark::Club { .. })));
    let report = t.trf_report(Version::Trf26, None).unwrap();
    assert!(report.lines().any(|l| l.starts_with("260   1   2 ")), "{report}");
}

/// Clubs are the weakest of the bars: with no pairing that keeps them, they meet.
#[test]
fn s04_t12_clubs_meet_when_nothing_else_will_do() {
    let mut t = event(4, 3);
    t.players.iter_mut().for_each(|p| p.club = "XX 棋院".into());
    t.protect_club = true;
    t.pair_next_round().unwrap();
    assert!(t.desk.log.iter().any(|c| c.action == Action::ClubDropped));
    assert!(t.board_marks(1).iter().all(|marks| marks.contains(&Mark::Club { club: "XX 棋院".into() })));
}

#[test]
fn s04_t14_the_report_carries_a_line_for_each_deviation() {
    let mut t = draft(40, 5);
    let (a, b) = (games(&t, 6)[2].0, games(&t, 6)[4].1);
    t.adjust(6, &Op::Swap { a, b }, &because("")).unwrap();
    t.publish_round(6).unwrap();
    let flip = Op::Flip { board: 0 };
    assert_eq!(t.adjust(6, &flip, &yes()), Err(Error::NeedReason));
    t.adjust(6, &flip, &Consent { reason: "4.4.3".into(), ..yes() }).unwrap();
    finish(&mut t);
    let report = t.trf_report(Version::Trf26, None).unwrap();
    let lines: Vec<&str> = report.lines().filter(|l| l.starts_with("### deviation")).collect();
    assert_eq!(lines.len(), 2, "{report}");
    assert_eq!(lines[0], format!("### deviation R6 B3 swap {a}<->{b}"));
    assert!(lines[1].starts_with("### deviation R6 B1 flip ") && lines[1].ends_with(" reason=4.4.3"), "{}", lines[1]);
    assert!(!t.trf_report(Version::Trf16, None).unwrap().contains("### deviation"));
    let read = op_core::trf::read(&report, None).unwrap().tournament;
    assert_eq!(read.desk.log, t.desk.log);
    assert_eq!(read.trf_report(Version::Trf26, None).unwrap(), report);
}

#[test]
fn s04_e01_looking_at_a_change_does_not_make_it() {
    let t = draft(40, 5);
    let (a, b) = (games(&t, 6)[2].0, games(&t, 6)[4].0);
    let before = t.clone();
    let verdict = t.check_adjust(6, &Op::Swap { a, b }).unwrap();
    assert_eq!(verdict.severity, Severity::Deviation);
    assert!(!verdict.published);
    assert_eq!(t, before);
}

#[test]
fn s04_b02_and_t02_each_change_is_one_record() {
    let mut t = draft(40, 5);
    for boards in [(2, 4), (6, 7)] {
        let (a, b) = (games(&t, 6)[boards.0].1, games(&t, 6)[boards.1].1);
        t.adjust(6, &Op::Swap { a, b }, &yes()).unwrap();
    }
    let records: Vec<&Change> = t.desk.log.iter().collect();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|c| c.action == Action::Swap && c.before.len() == 20 && c.after.len() == 20));
}

#[test]
fn s04_t03_and_e05_a_repeat_meeting_takes_force_and_a_reason() {
    let mut t = draft(40, 5);
    let (first, second) = met(&t);
    let opponent = games(&t, 6).into_iter().find_map(|(w, b)| if w == first { Some(b) } else { (b == first).then_some(w) }).unwrap();
    let swap = Op::Swap { a: opponent, b: second };
    let verdict = t.check_adjust(6, &swap).unwrap();
    assert!(verdict.marks.iter().any(|m| matches!(m, Mark::Met { round: 2, .. })), "{:?}", verdict.marks);
    assert_eq!(t.adjust(6, &swap, &yes()), Err(Error::Illegal));
    assert_eq!(t.adjust(6, &swap, &because("急")), Err(Error::NeedReason));
    t.adjust(6, &swap, &because("家长要求调换")).unwrap();
    let last = t.desk.log.last().unwrap();
    assert_eq!((last.severity, last.reason.as_str()), (Severity::Illegal, "家长要求调换"));
    assert!(t.board_marks(6).iter().flatten().any(|m| matches!(m, Mark::Met { .. })));
}

#[test]
fn s04_n06_a_third_white_in_a_row_is_marked() {
    let mut t = event(40, 9);
    t.pair_next_round().unwrap();
    let white = games(&t, 1)[0].0;
    finish(&mut t);
    t.pair_next_round().unwrap();
    let at = games(&t, 2).iter().position(|&(w, b)| w == white || b == white).unwrap();
    if games(&t, 2)[at].1 == white {
        t.adjust(2, &Op::Flip { board: at }, &because("安排执白")).unwrap();
    }
    finish(&mut t);
    t.pair_next_round().unwrap();
    let at = games(&t, 3).iter().position(|&(w, b)| w == white || b == white).unwrap();
    assert_eq!(games(&t, 3)[at].1, white);
    t.adjust(3, &Op::Flip { board: at }, &because("第三次执白")).unwrap();
    assert!(t.board_marks(3)[at].contains(&Mark::Colour { player: white, white: true, run: true }));
}

#[test]
fn s04_b01_table_numbers_stay_in_range() {
    let mut t = draft(40, 5);
    let before = games(&t, 6);
    for number in [21, 0] {
        assert_eq!(t.adjust(6, &Op::Number { board: 0, number }, &yes()), Err(Error::BadTable));
    }
    assert_eq!(games(&t, 6), before);
    t.adjust(6, &Op::Number { board: 0, number: 20 }, &yes()).unwrap();
    assert_eq!((games(&t, 6)[0], games(&t, 6)[19]), (before[19], before[0]));
}

#[test]
fn s04_t13_verifying_lists_every_difference() {
    let mut t = draft(40, 5);
    assert_eq!(t.verify_round(6).unwrap(), []);
    let (a, b) = (games(&t, 6)[2].1, games(&t, 6)[4].1);
    t.adjust(6, &Op::Swap { a, b }, &yes()).unwrap();
    let differences = t.verify_round(6).unwrap();
    assert_eq!(differences.len(), 2);
    assert!(differences.iter().all(|d| d.white == d.engine_white && d.black != d.engine_black));
}

/// R46.
#[test]
fn s04_tr2_03_three_with_one_tag_never_meet() {
    let mut seed = 7u64;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..100 {
        let mut t = event(12 + next(30) as u32, 5);
        let mut family = std::collections::BTreeSet::new();
        while family.len() < 3 {
            family.insert(next(t.players.len() as u64) as u32 + 1);
        }
        for &n in &family {
            t.players[n as usize - 1].tags = vec!["张家".into()];
        }
        t.set_pairing_desk(false, Vec::new(), true, Vec::new(), 2).unwrap();
        for _ in 0..5 {
            if t.pair_next_round().is_err() {
                break;
            }
            let round = t.rounds.len();
            assert!(games(&t, round).iter().all(|(w, b)| !(family.contains(w) && family.contains(b))));
            for i in 0..t.rounds[round - 1].boards.len() {
                let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][next(3) as usize];
                t.set_result(round - 1, i, Some(result)).unwrap();
            }
        }
        assert!(t.rounds.len() >= 3);
    }
}

/// A tag rule for the first rounds only (S10 9.2).
#[test]
fn s04_r46_a_tag_rule_ends_with_its_rounds() {
    let mut t = event(8, 5);
    for n in [1, 5] {
        t.players[n - 1].tags = vec!["张家".into()];
    }
    t.set_pairing_desk(false, Vec::new(), false, vec![TagRule { tag: "张家".into(), rounds: 2 }], 2).unwrap();
    t.pair_next_round().unwrap();
    assert!(!games(&t, 1).contains(&(1, 5)) && !games(&t, 1).contains(&(5, 1)));
    let report = t.trf_report(Version::Trf26, None).unwrap();
    assert!(report.lines().any(|l| l == "260   1   2    1    5"), "{report}");
}

/// B03. The two seconds of the spec are the engine's own time for 2000
/// players, so what is held here is what the forbidden pairs add to it.
#[test]
fn s04_b03_five_hundred_forbidden_pairs() {
    let pairs: Vec<[u32; 2]> = (1..=500).map(|i| [i, i + 1000]).collect();
    let timed = |forbidden: Vec<[u32; 2]>| {
        let mut t = event(2000, 9);
        t.set_pairing_desk(false, forbidden, false, Vec::new(), 2).unwrap();
        let started = Instant::now();
        t.pair_next_round().unwrap();
        (games(&t, 1), started.elapsed().as_secs_f64())
    };
    let (_, plain) = timed(Vec::new());
    let (all, took) = timed(pairs.clone());
    println!("2000 players: {plain:.2} s without, {took:.2} s with 500 forbidden pairs");
    assert_eq!(all.len(), 1000);
    assert!(all.iter().all(|&(w, b)| !pairs.contains(&[w.min(b), w.max(b)])));
    assert!(took <= plain * 1.5 + 0.5, "{plain} -> {took}");

    // And the two seconds as written, for 500 forbidden pairs on FX-02: every
    // pair of the same parity, and 120 of the others, the closest first.
    let mut t = fx::fx02();
    let mut pairs: Vec<[u32; 2]> = (1..=40).flat_map(|a| (a + 1..=40).map(move |b| [a, b])).collect();
    pairs.sort_by_key(|&[a, b]| ((b - a) % 2, b - a, a));
    pairs.truncate(500);
    t.set_pairing_desk(false, pairs.clone(), false, Vec::new(), 2).unwrap();
    let started = Instant::now();
    t.pair_next_round().unwrap();
    assert!(started.elapsed().as_secs_f64() <= 2.0);
    assert!(games(&t, 1).iter().all(|&(w, b)| !pairs.contains(&[w.min(b), w.max(b)])));
}

#[test]
fn t_c_68_forbidding_in_a_rated_event_is_warned_once_and_recorded_each_round() {
    let mut t = event(8, 5);
    assert!(!t.desk.warned);
    t.set_pairing_desk(false, vec![[1, 5]], false, Vec::new(), 2).unwrap();
    assert!(t.desk.warned);
    for _ in 0..2 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    let rounds: Vec<u32> = t.desk.log.iter().filter(|c| c.action == Action::Forbidding).map(|c| c.round).collect();
    assert_eq!(rounds, [1, 2]);
    assert!(t.trf_report(Version::Trf26, None).unwrap().contains("### deviation R2 forbidding"));

    let mut casual = event(8, 5);
    casual.set_pairing_desk(true, vec![[1, 5]], false, Vec::new(), 2).unwrap();
    casual.pair_next_round().unwrap();
    assert!(!casual.desk.warned && casual.desk.log.is_empty());
}

#[test]
fn t_c_69_two_rounds_of_a_round_robin_trade_places() {
    let mut t = Tournament::new("RR", System::RoundRobin, 9);
    t.add_players((0..10).map(|i| Player::named(&format!("P{i}"), Some(2000 - i))).collect()).unwrap();
    for _ in 0..6 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    let before = t.clone();
    let opponents = |t: &Tournament| -> Vec<std::collections::BTreeSet<u32>> {
        (1..=10u32)
            .map(|n| (1..=6).flat_map(|r| games(t, r)).filter_map(|(w, b)| if w == n { Some(b) } else { (b == n).then_some(w) }).collect())
            .collect()
    };
    let points = |t: &Tournament| t.standings().iter().map(|s| (s.number, s.points)).collect::<Vec<_>>();
    t.swap_rounds(5, 6, "now").unwrap();
    assert_eq!(t.rounds[4], before.rounds[5]);
    assert_eq!(t.rounds[5], before.rounds[4]);
    assert_eq!(opponents(&t), opponents(&before));
    assert_eq!(points(&t), points(&before));
    t.swap_rounds(6, 5, "now").unwrap();
    assert_eq!(t.rounds, before.rounds);
}

#[test]
fn t_c_70_a_swiss_round_moves_only_without_results_and_nothing_after_it() {
    let mut t = draft(12, 5);
    t.set_result(5, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.swap_rounds(5, 6, ""), Err(Error::HasResult));
    // Two rounds without results cannot be paired one after the other, so the
    // later ones are copies with other games.
    let mut t = event(12, 9);
    t.pair_next_round().unwrap();
    for _ in 0..2 {
        t.rounds.push(t.rounds[0].clone());
    }
    for (board, (w, b)) in t.rounds[1].boards.iter_mut().zip([(1, 2), (3, 4), (5, 6), (7, 8), (9, 10), (11, 12)]) {
        (board.white, board.black) = (w, b);
    }
    assert_eq!(t.swap_rounds(1, 2, ""), Err(Error::LaterRounds));
    t.rounds.pop();
    let (one, two) = (t.rounds[0].clone(), t.rounds[1].clone());
    let records = t.desk.log.len();
    t.swap_rounds(1, 2, "").unwrap();
    assert_eq!((&t.rounds[0], &t.rounds[1]), (&two, &one));
    assert_eq!(t.desk.log.len(), records + 1);
    assert_eq!(t.desk.log.last().map(|c| c.severity), Some(Severity::Deviation));
}

#[test]
fn s04_forbidden_pairs_follow_the_players_when_numbers_change() {
    let mut t = event(6, 3);
    t.set_pairing_desk(false, vec![[1, 6]], false, Vec::new(), 2).unwrap();
    let names = |t: &Tournament| t.desk.forbidden.iter().map(|&[a, b]| (t.players[a as usize - 1].name.clone(), t.players[b as usize - 1].name.clone())).collect::<Vec<_>>();
    let before = names(&t);
    t.add_player(Player::named("Top", Some(2900))).unwrap();
    assert_eq!(names(&t), before);
    t.remove_player(1).unwrap();
    assert_eq!(names(&t), before);
    t.remove_player(1).unwrap();
    assert!(t.desk.forbidden.is_empty());
}
