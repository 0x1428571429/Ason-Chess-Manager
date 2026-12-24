//! Starting numbers, late entries and the lock (spec S07).

mod fx;

use op_core::adjust::Action;
use op_core::numbers::{Late, Numbering, RatingSource, SortKey};
use op_core::trf::Version;
use op_core::{ByeType, Error, GameResult, Player, System, Tournament};
use op_pairing::reference::pair_trf;

fn names(t: &Tournament) -> Vec<&str> {
    t.players.iter().map(|p| p.name.as_str()).collect()
}
fn list(players: Vec<Player>) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 5);
    t.add_players(players).unwrap();
    t
}
/// Every game of every round by name, with its result.
fn games(t: &Tournament) -> Vec<Vec<(String, String, Option<GameResult>)>> {
    let name = |n: u32| t.players[n as usize - 1].name.clone();
    t.rounds.iter().map(|r| r.boards.iter().map(|b| (name(b.white), name(b.black), b.result)).collect()).collect()
}
fn points(t: &Tournament, name: &str) -> f64 {
    let number = names(t).iter().position(|n| *n == name).unwrap() as u32 + 1;
    t.standings().iter().find(|s| s.number == number).unwrap().points
}
fn by_name() -> Numbering {
    Numbering { keys: vec![SortKey::Name], ..Numbering::default() }
}

#[test]
fn s07_t01_a_title_comes_before_none_at_the_same_rating() {
    let t = list(vec![Player::named("A", Some(2412)), Player { title: "IM".into(), ..Player::named("Z", Some(2412)) }]);
    assert_eq!(names(&t), ["Z", "A"]);
}

#[test]
fn s07_t02_the_same_rating_and_title_go_by_pinyin() {
    let t = list(["张三", "李四", "王五", "Kim, A"].map(|n| Player::named(n, Some(2000))).to_vec());
    assert_eq!(names(&t), ["Kim, A", "李四", "王五", "张三"]);
}

#[test]
fn s07_t03_the_national_rating_stands_in_for_the_fide_one() {
    let national = Player { national_rating: Some(1800), ..Player::named("N", None) };
    let mut t = list(vec![Player::named("A", Some(1700)), Player::named("B", Some(1900)), national]);
    assert_eq!(names(&t), ["B", "N", "A"]);
    t.set_numbering(Numbering { source: RatingSource::Fide, ..Numbering::default() }).unwrap();
    assert_eq!(names(&t), ["B", "A", "N"]);
}

#[test]
fn s07_t04_sorting_after_round_2_keeps_its_games_and_is_logged_once() {
    let mut t = fx::fx02_at(2);
    let before = games(&t);
    assert_eq!(t.sort_numbers(by_name(), true, " ", "now"), Err(Error::NeedReason));
    t.players[0].name = "Zz".into();
    let renamed = games(&t);
    assert_ne!(before, renamed);
    let table: Vec<_> = t.standings().iter().map(|s| (names(&t)[s.number as usize - 1].to_owned(), s.points)).collect();
    t.sort_numbers(by_name(), true, "ratings were wrong", "now").unwrap();
    assert_eq!((names(&t)[39], games(&t)), ("Zz", renamed));
    for (name, was) in table {
        assert_eq!(points(&t, &name), was);
    }
    let log: Vec<_> = t.desk.log.iter().filter(|c| c.action == Action::Renumber).collect();
    assert_eq!((log.len(), log[0].round, log[0].reason.as_str(), log[0].after.len()), (1, 3, "ratings were wrong", 40));
    assert!(t.trf_report(Version::Trf26, None).unwrap().contains("### deviation R3 renumber"));
    t.pair_next_round().unwrap();
}

#[test]
fn s07_t05_after_round_4_a_number_changes_only_with_a_reason() {
    let mut t = fx::fx02_at(4);
    let before = games(&t);
    assert_eq!(t.move_number(3, 5, "", "now"), Err(Error::NumbersLocked));
    let third = names(&t)[2].to_owned();
    t.move_number(3, 5, "typed wrongly", "now").unwrap();
    assert_eq!((names(&t)[4], games(&t)), (third.as_str(), before));
}

#[test]
fn s07_t06_a_late_entry_of_round_3_has_two_zeros() {
    let mut t = fx::fx02_at(2);
    t.add_players(vec![Player::named("Late", Some(2310))]).unwrap();
    assert_eq!(names(&t)[40], "Late");
    for round in &t.rounds {
        assert_eq!(round.byes.iter().find(|b| b.player == 41).map(|b| b.kind), Some(ByeType::Zero));
    }
    assert_eq!(points(&t, "Late"), 0.0);
}

#[test]
fn s07_t07_half_points_for_the_rounds_missed() {
    let mut t = fx::fx02_at(2);
    t.bye_rules.late_half = true;
    t.bye_rules.late_half_max = 2;
    t.add_players(vec![Player::named("Late", None)]).unwrap();
    assert!(t.rounds.iter().all(|r| r.byes.iter().any(|b| b.player == 41 && b.kind == ByeType::Half)));
    assert_eq!(points(&t, "Late"), 1.0);
    // Said on entering, for one who starts two rounds on.
    t.add_text_late("Later, 1500", Late { from: Some(5), half: Some(false) }, "").unwrap();
    assert_eq!(t.players[41].requested.iter().map(|(&r, &k)| (r, k)).collect::<Vec<_>>(), [(3, ByeType::Zero), (4, ByeType::Zero)]);
    assert_eq!(t.players[41].entered_at_round, 5);
    assert!(t.rounds.iter().all(|r| r.byes.iter().any(|b| b.player == 42 && b.kind == ByeType::Zero)));
}

#[test]
fn s07_t08_after_round_4_a_late_entry_is_last_in_any_case() {
    let mut t = fx::fx02_at(4);
    t.numbering.insert_late = true;
    let before: Vec<String> = t.players.iter().map(|p| p.name.clone()).collect();
    t.add_players(vec![Player::named("Late", Some(2600))]).unwrap();
    assert_eq!((names(&t)[40], &names(&t)[..40]), ("Late", &before.iter().map(String::as_str).collect::<Vec<_>>()[..]));
    t.numbering.last_entry = 4;
    assert_eq!(t.add_players(vec![Player::named("Too late", None)]), Err(Error::TooLate));
}

#[test]
fn s07_t09_the_report_writes_z_or_h_for_rounds_missed() {
    for (half, letter) in [(false, "0000 - Z"), (true, "0000 - H")] {
        let mut t = fx::fx02_at(2);
        t.add_text_late("Late, 1500", Late { from: None, half: Some(half) }, "").unwrap();
        let report = t.trf_report(Version::Trf26, None).unwrap();
        let line = report.lines().find(|l| l.starts_with("001   41")).unwrap();
        assert_eq!(line.matches(letter).count(), 2, "{line}");
    }
}

#[test]
fn s07_t10_the_same_seed_draws_the_same_list() {
    let lots = |seed| Numbering { keys: vec![SortKey::Random], seed, ..Numbering::default() };
    let order = |seed, first: Numbering| {
        let mut t = fx::fx02();
        t.set_numbering(first).unwrap();
        t.sort_numbers(lots(seed), true, "", "").unwrap();
        t.players.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
    };
    // Whatever order the list was in before.
    assert_eq!(order(7, Numbering::default()), order(7, by_name()));
    assert_ne!(order(7, Numbering::default()), order(8, Numbering::default()));
}

#[test]
fn s07_number_given_by_hand_stays_when_the_list_is_sorted() {
    let mut t = fx::fx02();
    let last = names(&t)[39].to_owned();
    t.move_number(40, 2, "", "").unwrap();
    assert!(t.desk.log.is_empty());
    t.add_players(vec![Player::named("New", Some(2900))]).unwrap();
    assert_eq!(names(&t)[..2], ["New", last.as_str()]);
    assert_eq!(t.number_changes(&Numbering::default(), true), []);
    assert_eq!(t.number_changes(&Numbering::default(), false).len(), 40);
    t.sort_numbers(Numbering::default(), false, "", "").unwrap();
    assert_eq!(names(&t)[40], last);
}

#[test]
fn t_f7_only_players_checked_in_are_paired() {
    let mut t = list((0..210).map(|i| Player { present: i < 182, ..Player::named(&format!("P{i:03}"), Some(2400 - i)) }).collect());
    t.numbering.check_in = true;
    t.pair_next_round().unwrap();
    assert_eq!(t.rounds[0].boards.len(), 91);
    assert!(t.rounds[0].boards.iter().all(|b| t.players[b.white as usize - 1].present && t.players[b.black as usize - 1].present));
    assert_eq!(t.rounds[0].byes.iter().filter(|b| b.kind == ByeType::Zero).count(), 28);
    for board in 0..91 {
        t.set_result(0, board, Some(GameResult::Draw)).unwrap();
    }
    t.players[200].present = true;
    t.pair_next_round().unwrap();
    let played = |n: u32| t.rounds[1].boards.iter().any(|b| b.white == n || b.black == n) || t.rounds[1].byes.iter().any(|b| b.player == n && b.kind == ByeType::Pairing);
    assert!(played(201) && !played(202));
}

#[test]
fn t_c_72_a_late_entry_takes_the_place_of_its_rating() {
    for insert in [true, false] {
        let mut t = fx::fx02_at(2);
        // Who holds each number, and every game, by FIDE ID.
        let ids = |t: &Tournament| t.players.iter().map(|p| p.fide_id).collect::<Vec<_>>();
        let played = |t: &Tournament| {
            let id = |n: u32| t.players[n as usize - 1].fide_id;
            t.rounds.iter().map(|r| r.boards.iter().map(|b| (id(b.white), id(b.black), b.result)).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        let (old, before) = (ids(&t), played(&t));
        t.numbering.insert_late = insert;
        t.add_text_late("Late, 2310", Late::default(), "now").unwrap();
        // Sixth where the rating puts them, or last with nobody else moved.
        let place = if insert { 5 } else { 40 };
        assert_eq!(names(&t)[place], "Late");
        let mut others = ids(&t);
        others.remove(place);
        assert_eq!(others, old);
        assert_eq!(played(&t), before);
        let said = t.checks(&op_core::checks::Known { printed: true, backup_minutes: None });
        assert_eq!(said.iter().find(|f| f.id == "late_numbered").map(|f| (f.round, f.count)), insert.then_some((3, 1)));
    }
}

#[test]
fn s07_b02_a_late_entry_level_with_another_goes_by_name() {
    for name in ["Aaa", "Zzz"] {
        let mut t = fx::fx02_at(2);
        let sixth = names(&t)[5].to_owned();
        assert_eq!((t.players[5].rating, t.players[5].title.as_str()), (Some(2300), ""));
        t.numbering.insert_late = true;
        t.add_players(vec![Player::named(name, Some(2300))]).unwrap();
        let at = names(&t).iter().position(|n| *n == name).unwrap();
        assert_eq!(at, if name < sixth.as_str() { 5 } else { 6 });
        // As the sorting itself would have it.
        assert_eq!(t.number_changes(&t.numbering.clone(), true), []);
    }
}

#[test]
fn s07_n02_only_the_rounds_to_come_use_the_new_numbers() {
    let mut t = fx::fx02_at(1);
    let before = games(&t);
    let first = names(&t)[0].to_owned();
    t.move_number(1, 40, "wrong rating", "").unwrap();
    assert_eq!((games(&t), names(&t)[39]), (before, first.as_str()));
}

/// T-C-71: two players miss round 1. Rounds 2 and 3 are, board and colour,
/// what bbpPairings makes of our report.
#[test]
fn t_c_71_two_absent_in_round_1_get_the_colours_of_the_reference_engine() {
    for absent in [[1, 2], [3, 40], [7, 18]] {
        let mut t = fx::fx02();
        for n in absent {
            t.players[n as usize - 1].requested.insert(1, ByeType::Zero);
        }
        for r in 0..3u32 {
            if r > 0 {
                let report = t.trf_report(Version::Trf26, Some(r)).unwrap().replace("\r\n", "\n");
                let theirs: std::collections::BTreeSet<(u32, u32)> = pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect();
                t.pair_next_round().unwrap();
                let byes = t.rounds[r as usize].byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
                let ours = t.rounds[r as usize].boards.iter().map(|b| (b.white, b.black)).chain(byes).collect();
                assert_eq!(theirs, ours, "round {}, absent {absent:?}", r + 1);
            } else {
                t.pair_next_round().unwrap();
            }
            for board in 0..t.rounds[r as usize].boards.len() {
                t.set_result(r as usize, board, Some([GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][board % 3])).unwrap();
            }
        }
    }
}

#[test]
fn s07_the_rules_can_be_set_before_anyone_has_entered() {
    let mut t = Tournament::new("T", System::Swiss, 5);
    let rules = Numbering { source: RatingSource::Fide, ..Numbering::default() };
    assert_eq!(t.number_changes(&rules, true), []);
    t.sort_numbers(rules.clone(), true, "", "").unwrap();
    assert_eq!(t.numbering, rules);
}

#[test]
fn s07_n04_one_absent_from_round_1_has_no_colour_record() {
    let mut t = fx::fx02();
    t.set_absences(1, &[(1, Some(op_core::ByeType::Zero))], "", false).unwrap();
    t.pair_next_round().unwrap();
    for board in 0..t.rounds[0].boards.len() {
        t.set_result(0, board, Some(op_core::GameResult::WhiteWins)).unwrap();
    }
    t.pair_next_round().unwrap();
    let board = t.rounds[1].boards.iter().position(|g| g.white == 1 || g.black == 1).unwrap();
    let told = t.explain_pairing(2, board, false).unwrap();
    for side in told.sides {
        assert_eq!(side.absent, if side.tpn == 1 { vec![1] } else { Vec::new() });
    }
}
