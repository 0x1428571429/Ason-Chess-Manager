//! S19: the pairing checker, the random tournament generator and the engine
//! input. Invented players only.

mod fx;

use op_core::adjust::{Consent, Op};
use op_core::checker::{SeatTrouble, Status};
use op_core::engine::record_inputs;
use op_core::generator::{generate, Params};
use op_core::{Bye, ByeType, Source, System, Tournament};

/// Events of many shapes, none touched by hand.
fn event(seed: u64) -> Tournament {
    let params = Params {
        players: 10 + (seed % 51) as u32,
        rounds: 5 + (seed % 5) as u32,
        forfeits: 3,
        byes: 4,
        withdrawals: 2,
        late: (seed % 3) as u32,
        accelerated: seed % 7 == 0,
        seed,
        ..Params::default()
    };
    generate(&params, "Harbour Open").unwrap()
}

#[test]
fn t01_events_without_manual_changes_all_agree() {
    for seed in 1..=40 {
        let report = event(seed).check_pairings();
        assert!(report.rounds.iter().all(|r| r.status == Status::Same), "seed {seed}: {:?}", report.rounds);
        assert!(report.passed(), "seed {seed}: {report:?}");
    }
    // As the program's own events are, byes asked for and all.
    let report = fx::fx02_at(9).check_pairings();
    assert_eq!(report.rounds.len(), 9);
    assert!(report.passed(), "{report:?}");
    // And read back from its own report file.
    let again = Tournament::from_trf(&fx::fx02_at(9).trf()).unwrap().check_pairings();
    assert!(again.passed(), "{again:?}");
}

#[test]
fn t02_a_pair_swapped_by_hand_is_marked_as_manual() {
    let mut t = fx::fx02_at_plus(3);
    let (a, b) = (t.rounds[3].boards[6].black, t.rounds[3].boards[7].black);
    let forced = Consent { force: true, reason: "test change".into(), ..Consent::default() };
    t.adjust(4, &Op::Swap { a, b }, &forced).unwrap();
    let report = t.check_pairings();
    let round = &report.rounds[3];
    assert_eq!((round.status, round.tables.clone(), round.changes), (Status::Manual, vec![7, 8], 1));
    assert!(round.reason.is_some());
    assert!(report.rounds[..3].iter().all(|r| r.status == Status::Same));
    assert_eq!(report.differing(), 0);
}

#[test]
fn s19_n01_two_swapped_tables_differ_as_expected() {
    let mut t = fx::fx02_at_plus(5);
    for board in [0, 1] {
        t.adjust(6, &Op::Flip { board }, &Consent { force: true, reason: "test change".into(), ..Consent::default() }).unwrap();
    }
    let round = t.check_pairings().rounds.pop().unwrap();
    assert_eq!((round.round, round.status, round.tables, round.changes), (6, Status::Manual, vec![1, 2], 2));
}

#[test]
fn a_change_nobody_recorded_is_a_difference() {
    let mut t = fx::fx02_at(4);
    let board = &mut t.rounds[2].boards[0];
    std::mem::swap(&mut board.white, &mut board.black);
    let report = t.check_pairings();
    assert_eq!((report.rounds[2].status, report.rounds[2].tables.clone()), (Status::Differs, vec![1]));
    assert!(!report.passed());
}

#[test]
fn t03_a_repeated_game_breaks_an_absolute_condition() {
    let mut t = fx::fx02_at(3);
    let first = t.rounds[0].boards[0].clone();
    // The same two again in round 3, in a file read from a report.
    let (white, black) = (t.rounds[2].boards[0].white, t.rounds[2].boards[0].black);
    for board in &mut t.rounds[2].boards {
        for seat in [&mut board.white, &mut board.black] {
            *seat = match *seat {
                n if n == white => first.white,
                n if n == black => first.black,
                n if n == first.white => white,
                n if n == first.black => black,
                n => n,
            };
        }
    }
    let read = Tournament::from_trf(&t.trf_report(op_core::trf::Version::Trf16, None).unwrap()).unwrap();
    let repeats = read.check_pairings().absolute.repeats;
    let pair = (first.white.min(first.black), first.white.max(first.black));
    assert!(repeats.iter().any(|r| (r.a, r.b, r.first, r.again) == (pair.0, pair.1, 1, 3)), "{repeats:?}");
}

#[test]
fn colours_and_byes_are_held_to_their_limits() {
    let mut t = fx::fx03();
    t.rounds_planned = 9;
    let mut dice_event = t.clone();
    for _ in 0..4 {
        dice_event.pair_next_round().unwrap();
        let r = dice_event.rounds.len() - 1;
        for board in 0..dice_event.rounds[r].boards.len() {
            dice_event.set_result(r, board, Some(op_core::GameResult::Draw)).unwrap();
        }
    }
    // Player 1 is given White throughout and the bye twice.
    for round in &mut dice_event.rounds {
        for board in &mut round.boards {
            if board.black == 1 {
                std::mem::swap(&mut board.white, &mut board.black);
            }
        }
    }
    let pab = |player| Bye { player, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() };
    dice_event.rounds[0].byes.push(pab(2));
    dice_event.rounds[1].byes.push(pab(2));
    let absolute = dice_event.check_pairings().absolute;
    assert!(absolute.thrice.iter().any(|c| c.player == 1), "{absolute:?}");
    assert!(absolute.balance.iter().any(|c| c.player == 1), "{absolute:?}");
    assert!(absolute.second_byes.iter().any(|b| b.player == 2), "{absolute:?}");
}

#[test]
fn t04_one_seed_gives_the_same_tournament_twice() {
    let params = Params { players: 64, rounds: 7, late: 3, seed: 42, ..Params::default() };
    let (a, b) = (generate(&params, "Harbour Open").unwrap(), generate(&params, "Harbour Open").unwrap());
    // Each new event draws its own id.
    let trf = |t: &Tournament| t.trf();
    assert_eq!(trf(&a), trf(&b));
    let same = |mut t: Tournament| {
        t.id = String::new();
        serde_json::to_string(&t).unwrap()
    };
    assert_eq!(same(a.clone()), same(b));
    assert_ne!(trf(&a), trf(&generate(&Params { seed: 43, ..params }, "Harbour Open").unwrap()));
    assert!(a.test && a.players.len() == 64 && a.rounds.len() == 7);
}

#[test]
fn the_generator_keeps_to_its_parameters() {
    let params = Params { players: 2000, rounds: 1, seed: 5, ..Params::default() };
    let t = generate(&params, "Harbour Open").unwrap();
    let rated: Vec<f64> = t.players.iter().filter_map(|p| p.rating).map(f64::from).collect();
    let mean = rated.iter().sum::<f64>() / rated.len() as f64;
    let deviation = (rated.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / rated.len() as f64).sqrt();
    assert!((1770.0..1830.0).contains(&mean), "{mean}");
    assert!((280.0..320.0).contains(&deviation), "{deviation}");
    assert!((150..250).contains(&(2000 - rated.len())), "unrated {}", 2000 - rated.len());
    assert!(generate(&Params { players: 1, ..Params::default() }, "Harbour Open").is_err());
    assert!(generate(&Params { rounds: 31, ..Params::default() }, "Harbour Open").is_err());
}

/// Round 4 leaves one player out; round 5 seats one twice.
fn broken() -> [(Tournament, u32, SeatTrouble, u32); 2] {
    let mut missing = fx::fx02_at(4);
    let player = missing.rounds[3].boards.last().unwrap().black;
    let last = missing.rounds[3].boards.pop().unwrap();
    missing.rounds[3].byes.push(Bye { player: last.white, kind: ByeType::Zero, source: Source::Arbiter, note: String::new() });
    let mut twice = fx::fx02_at(5);
    let again = twice.rounds[4].boards[0].white;
    twice.rounds[4].byes.push(Bye { player: again, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() });
    [(missing, 4, SeatTrouble::Missing, player), (twice, 5, SeatTrouble::Twice, again)]
}

#[test]
fn t_c_32_a_player_left_out_or_seated_twice_is_named() {
    for (t, round, trouble, player) in broken() {
        let report = t.check_pairings();
        let found: Vec<_> = report.seats.iter().map(|p| (p.round, p.player, p.trouble)).collect();
        assert_eq!(found, [(round, player, trouble)]);
        assert_eq!(report.violations(), 1, "{report:?}");
        assert!(!t.seats_in_order());
        // It opens all the same, so that it can be put right.
        assert!(!Tournament::from_json(&t.json().unwrap()).unwrap().seats_in_order());
    }
    for seed in 1..=1000 {
        let report = event(seed).check_pairings();
        assert_eq!(report.violations(), 0, "seed {seed}: {report:?}");
    }
}

#[test]
fn t_c_153_the_engine_input_is_what_the_engine_was_handed() {
    let mut t = Tournament::new("Harbour Open", System::Swiss, 7);
    let mut players = fx::fx02().players;
    for p in &mut players {
        p.contact = "family@example.org".into();
        p.birth = "2015-03-09".into();
    }
    t.add_players(players).unwrap();
    for round in 1..=5u32 {
        t.players[3].requested.insert(round, ByeType::Half);
        record_inputs(true);
        t.pair_next_round().unwrap();
        let handed = record_inputs(false);
        let before = t.clone();
        let files = t.engine_files(round).unwrap();
        assert_eq!(files.trf.as_bytes(), handed[0].as_bytes(), "round {round}");
        assert_eq!(files.zip(), t.engine_files(round).unwrap().zip());
        assert_eq!(t, before, "exporting changes nothing");
        for text in [&files.trf, &files.note] {
            assert!(!text.contains("2015") && !text.contains("example.org") && !text.contains("Player"), "{text}");
        }
        assert!(files.note.contains("ason-chess-engine v0.5.0") && files.note.contains("seat check: passed"));
        for board in 0..t.rounds[round as usize - 1].boards.len() {
            t.set_result(round as usize - 1, board, Some(op_core::GameResult::Draw)).unwrap();
        }
    }
    // Long after, an earlier round still gives the same bytes.
    record_inputs(true);
    let mut early = t.clone();
    early.rounds.truncate(2);
    early.pair_next_round().unwrap();
    assert_eq!(t.engine_files(3).unwrap().trf, record_inputs(false)[0]);
    assert!(t.engine_files(0).is_err() && t.engine_files(9).is_err());
}
