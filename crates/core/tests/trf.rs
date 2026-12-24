//! S05: TRF16 and TRF26 written and read. Invented players only.

use std::collections::BTreeSet;

use op_core::trf::{self, Version, Warning};
use op_core::{ByeType, Error, GameResult, Player, Score, Scoring, System, Tournament};
use op_pairing::reference::pair_trf;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn field(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("Harbour Open", System::Swiss, rounds);
    let list = (0..players)
        .map(|i| Player {
            federation: "CHN".into(),
            fide_id: Some(u64::from(8_600_000 + i)),
            birth: format!("{}-03-05", 1990 + i % 20),
            sex: if i % 3 == 0 { "f" } else { "m" }.into(),
            title: if i == 0 { "GM".into() } else { String::new() },
            ..Player::named(&format!("Sample, Player{i:03}"), Some(2400 - i))
        })
        .collect();
    t.add_players(list).unwrap();
    t
}

/// Forfeits, requested byes and the odd withdrawal.
fn play(t: &mut Tournament, rounds: u32, seed: u64) {
    let mut dice = Dice(seed);
    for round in 1..=rounds {
        for p in &mut t.players {
            if dice.roll(20) == 0 {
                p.requested.insert(round, if dice.roll(2) == 0 { ByeType::Half } else { ByeType::Zero });
            }
            if dice.roll(150) == 0 {
                p.withdrawn_from_round.get_or_insert(round);
            }
        }
        t.pair_next_round().unwrap();
        let r = t.rounds.len() - 1;
        for board in 0..t.rounds[r].boards.len() {
            let result = match dice.roll(20) {
                0 => GameResult::WhiteForfeitWin,
                1 => GameResult::BlackForfeitWin,
                2 => GameResult::DoubleForfeit,
                3..=8 => GameResult::WhiteWins,
                9..=13 => GameResult::Draw,
                _ => GameResult::BlackWins,
            };
            t.set_result(r, board, Some(result)).unwrap();
        }
    }
}

fn nine_rounds() -> Tournament {
    let mut t = field(100, 9);
    play(&mut t, 9, 7);
    t
}

/// bbpPairings re-pairs every round from our report alone, as `-c` does.
fn check_with_bbp(t: &Tournament, version: Version) {
    for (r, round) in t.rounds.iter().enumerate() {
        let mut report = t.trf_report(version, Some(r as u32)).unwrap().replace("\r\n", "\n");
        // TRF16 has no record for who misses the round: the cell says it, as
        // in bbpPairings' own checker. TRF26 has record 240.
        if version == Version::Trf16 {
            report = report
                .lines()
                .map(|line| {
                    let away = line.starts_with("001").then(|| line[4..8].trim().parse::<u32>().unwrap()).and_then(|n| {
                        round.byes.iter().find(|b| b.player == n && b.kind != ByeType::Pairing)
                    });
                    match away {
                        Some(bye) => format!("{line}  0000 - {}\n", match bye.kind { ByeType::Half => 'H', ByeType::Full => 'F', _ => 'Z' }),
                        None => format!("{line}\n"),
                    }
                })
                .collect();
        }
        let theirs: BTreeSet<(u32, Option<u32>)> = pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black)).collect();
        let ours: BTreeSet<(u32, Option<u32>)> = round
            .boards
            .iter()
            .map(|b| (b.white, Some(b.black)))
            .chain(round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, None)))
            .collect();
        assert_eq!(theirs, ours, "{version:?} round {}", r + 1);
    }
}

#[test]
fn s05_t01_bbp_pairs_the_same_nine_rounds_from_our_trf16() {
    check_with_bbp(&nine_rounds(), Version::Trf16);
}

#[test]
fn s05_t09_bbp_pairs_the_same_from_our_trf26_with_club_protection_and_acceleration() {
    let mut t = field(40, 7);
    for (i, p) in t.players.iter_mut().enumerate() {
        p.club = format!("Club {}", i % 9);
    }
    t.protect_club = true;
    t.accelerated = true;
    play(&mut t, 7, 3);
    check_with_bbp(&t, Version::Trf26);
    check_with_bbp(&t, Version::Trf16);
}

#[test]
fn s05_t02_importing_and_exporting_again_gives_the_same_bytes() {
    let mut t = nine_rounds();
    t.info.city = "Shantou".into();
    t.info.start_date = "2026-07-01".into();
    t.info.arbiter = "Sample, Arbiter".into();
    t.info.arbiter_fide_id = "8600999".into();
    t.info.deputy_arbiters = "Sample, Deputy (8600998)\nSample, Second".into();
    t.info.round_dates = "2026-07-01,2026-07-01,2026-07-02,2026-07-03,2026-07-04,2026-07-05,2026-07-05,2026-07-06,2026-07-07".into();
    for version in [Version::Trf16, Version::Trf26] {
        let first = t.trf_report(version, None).unwrap();
        let back = Tournament::from_trf(&first).unwrap();
        assert_eq!(back.trf_report(version, None).unwrap(), first, "{version:?}");
    }
    let text = t.trf_report(Version::Trf16, None).unwrap();
    assert!(!text.starts_with('\u{feff}') && text.ends_with("\r\n") && text.matches('\n').count() == text.matches("\r\n").count());
    let codes: Vec<&str> = text.lines().take_while(|l| !l.starts_with("001")).map(|l| &l[..3]).collect();
    assert_eq!(codes, ["012", "022", "042", "062", "072", "092", "102", "112", "112", "132", "XXR", "XXC"]);
    assert!(text.lines().any(|l| l.starts_with("132") && &l[91..99] == "26/07/01" && &l[101..109] == "26/07/01"));
    let first = text.lines().find(|l| l.starts_with("001    1")).unwrap();
    assert_eq!((&first[10..13], &first[14..30], &first[69..79]), (" GM", "Sample, Player00", "1990/03/05"));
}

#[test]
fn s05_t04_scoring_and_the_allocated_bye_are_worked_out_from_the_points() {
    let mut t = field(11, 5);
    t.scoring = Scoring { win: 6, draw: 2, loss: 0, ..Scoring::default() };
    t.bye_rules.pab_points = Score::Draw;
    play(&mut t, 4, 5);
    // A report from elsewhere says nothing about the scoring but the points.
    let plain: String = t.trf_report(Version::Trf16, None).unwrap().lines().filter(|l| !l.starts_with("BB")).map(|l| format!("{l}\n")).collect();
    let read = trf::read(&plain, None).unwrap();
    assert!(!read.scoring_unknown && read.warnings.is_empty(), "{:?}", read.warnings);
    assert_eq!((read.tournament.scoring, read.tournament.bye_rules.pab_points), (t.scoring, Score::Draw));
    // And with the records that say it.
    for version in [Version::Trf16, Version::Trf26] {
        let back = Tournament::from_trf(&t.trf_report(version, None).unwrap()).unwrap();
        assert_eq!((back.scoring, back.bye_rules.pab_points), (t.scoring, Score::Draw), "{version:?}");
    }
}

#[test]
fn s05_points_that_fit_no_scoring_are_asked_about_and_a_single_slip_is_only_warned() {
    let mut t = field(8, 3);
    play(&mut t, 2, 11);
    let good = t.trf_report(Version::Trf16, None).unwrap();
    let set = |all: bool| -> String {
        good.lines()
            .map(|l| {
                if l.starts_with("001") && (all || l.starts_with("001    1")) { format!("{}9.5 {}\n", &l[..80], &l[84..]) } else { format!("{l}\n") }
            })
            .collect()
    };
    let one = trf::read(&set(false), None).unwrap();
    assert!(!one.scoring_unknown);
    assert!(matches!(one.warnings[..], [Warning::Points { number: 1, file, .. }] if file == 9.5), "{:?}", one.warnings);
    assert!(trf::read(&set(true), None).unwrap().scoring_unknown);
    let told = trf::Points { win: 6, draw: 2, loss: 0, pab: Score::Win };
    let read = trf::read(&set(true), Some(told)).unwrap();
    assert_eq!((read.scoring_unknown, read.tournament.scoring.win), (false, 6));
}

#[test]
fn s05_t05_a_chinese_name_stops_the_report_until_it_is_spelt() {
    let mut t = Tournament::new("Open", System::Swiss, 3);
    t.add_players(vec![Player::named("张伟明", Some(2000)), Player::named("Sample, Ana", Some(1900))]).unwrap();
    assert_eq!(t.trf_check().missing_latin, ["张伟明"]);
    assert_eq!(t.export("trf16").map(|_| ()), Err(Error::NotLatin));
    t.generate_latin();
    assert_eq!(t.players[0].latin_name, "Zhang, Weiming");
    assert_eq!(t.players[0].name, "张伟明");
    assert!(t.trf_check().missing_latin.is_empty());
    let (text, ending) = t.export("trf16").unwrap();
    assert!(text.contains("Zhang, Weiming") && !text.contains('张'));
    assert_eq!(op_core::file_name("Open: A/B", ending), "Open_ A_B_TRF16.txt");
    // The spelling survives the player list going out and coming back.
    assert_eq!(op_core::exchange::parse_players(&t.players_csv())[0].latin_name, "Zhang, Weiming");
}

#[test]
fn s05_t06_two_sides_that_disagree_are_refused_with_line_and_round() {
    let mut t = field(8, 3);
    play(&mut t, 2, 1);
    let good = t.trf_report(Version::Trf16, None).unwrap().replace("\r\n", "\n");
    let at = good.lines().position(|l| l.starts_with("001    1")).unwrap();
    let change = |column: usize, with: &str| -> String {
        let mut lines: Vec<String> = good.lines().map(str::to_owned).collect();
        lines[at].replace_range(column..column + with.len(), with);
        lines.join("\n")
    };
    // Round 2 of player 1 starts at column 101.
    let opponent: usize = good.lines().nth(at).unwrap()[101..105].trim().parse().unwrap();
    let other = if opponent == 2 { 3 } else { 2 };
    let error = trf::read(&change(101, &format!("{other:>4}")), None).unwrap_err();
    assert_eq!((error.kind, error.round, error.player), ("opponent", 2, 1), "{error:?}");
    assert_eq!((error.line, error.opponent), (at + 1, other));
    let colour = if &good.lines().nth(at).unwrap()[106..107] == "w" { "b" } else { "w" };
    let error = trf::read(&change(106, colour), None).unwrap_err();
    assert_eq!((error.kind, error.round), ("colour", 2));
    let result = if &good.lines().nth(at).unwrap()[108..109] == "1" { "=" } else { "1" };
    assert_eq!(trf::read(&change(108, result), None).unwrap_err().kind, "result");
    assert_eq!(Tournament::from_trf(&change(106, colour)), Err(Error::BadFile));
}

#[test]
fn s05_t07_a_report_can_stop_before_the_round_being_played() {
    let mut t = field(12, 7);
    play(&mut t, 5, 2);
    t.pair_next_round().unwrap();
    t.set_result(5, 0, Some(GameResult::Draw)).unwrap();
    let open = t.rounds[5].boards.len() as u32 - 1;
    assert_eq!(t.trf_check().unfinished, Some((6, open)));
    let five = t.export("trf16@5").unwrap().0;
    let all = t.export("trf16").unwrap().0;
    assert_eq!(Tournament::from_trf(&five).unwrap().rounds.len(), 5);
    let back = Tournament::from_trf(&all).unwrap();
    assert_eq!(back.rounds.len(), 6);
    assert_eq!(back.rounds[5].boards.iter().filter(|b| b.result == Some(GameResult::Draw)).count(), 1);
}

#[test]
fn s05_t09_the_2026_report_carries_its_records_and_the_deviations() {
    let mut t = field(12, 5);
    for p in &mut t.players[..3] {
        p.club = "Rooks".into();
    }
    t.protect_club = true;
    t.info.time_control = "90+30".into();
    play(&mut t, 2, 4);
    t.players[4].requested.insert(4, ByeType::Half);
    t.pair_next_round().unwrap();
    let r = t.rounds.len() - 1;
    let (a, b) = (t.rounds[r].boards[0].white, t.rounds[r].boards[1].white);
    t.swap_players(a, b).unwrap();
    let text = t.trf_report(Version::Trf26, None).unwrap();
    for line in ["142 5", "152 W", "162  W 1.0    D 0.5    L 0.0    Z 0.0    P 1.0", "192 FIDE_DUTCH_2026", "222 90+30", "240 H   4    5", "260   1   2    1    2    3"] {
        assert!(text.lines().any(|l| l == line), "{line}\n{text}");
    }
    assert!(text.lines().any(|l| l.starts_with("### OP manual 3 ")));
    assert!(!text.contains("XX") && !text.contains("BB"));
}

#[test]
fn s05_tf6_manual_byes_and_pairings_and_the_allocated_bye_read_back_unchanged() {
    let mut t = field(11, 6);
    play(&mut t, 2, 9);
    // A round made by hand, with a full-point, a half-point and an allocated bye.
    let playing: Vec<u32> = (1..=11).collect();
    let boards = [(playing[0], playing[1]), (playing[3], playing[2]), (playing[4], playing[5]), (playing[6], playing[7])];
    for p in &mut t.players {
        p.withdrawn_from_round = None;
        p.requested.clear();
    }
    t.pair_by_hand(&boards, &[(9, ByeType::Full), (10, ByeType::Half), (11, ByeType::Pairing)]).unwrap();
    for board in 0..4 {
        t.set_result(2, board, Some(GameResult::WhiteWins)).unwrap();
    }
    t.players[5].withdrawn_from_round = Some(4);
    t.players[6].requested.insert(5, ByeType::Half);
    let back = Tournament::from_trf(&t.trf_report(Version::Trf26, None).unwrap()).unwrap();
    assert_eq!(back.rounds.len(), 3);
    for (mine, theirs) in t.rounds.iter().zip(&back.rounds) {
        assert_eq!(mine.boards, theirs.boards);
        let byes = |r: &op_core::Round| r.byes.iter().map(|b| (b.player, b.kind as u8)).collect::<BTreeSet<_>>();
        assert_eq!(byes(mine), byes(theirs));
    }
    assert_eq!(back.players[5].withdrawn_from_round, Some(4));
    assert_eq!(back.players[6].requested.get(&5), Some(&ByeType::Half));
    assert_eq!(back.standings(), t.standings());
}

#[test]
fn s05_only_the_players_of_a_report_can_be_taken_in_without_twins() {
    let report = nine_rounds().trf_report(Version::Trf16, None).unwrap();
    let mut t = field(3, 5);
    t.add_trf_players(&report).unwrap();
    assert_eq!(t.players.len(), 100);
    assert!(t.rounds.is_empty());
}

#[test]
fn s05_unknown_records_are_listed_and_the_rest_is_read() {
    let mut t = field(4, 3);
    play(&mut t, 1, 1);
    let text = format!("999 something\n{}", t.trf_report(Version::Trf16, None).unwrap());
    let read = trf::read(&text, None).unwrap();
    assert_eq!(read.warnings, [Warning::UnknownRecords { codes: "999".into() }]);
    assert_eq!(read.version, "TRF16");
    assert_eq!(trf::read(&t.trf_report(Version::Trf26, None).unwrap(), None).unwrap().version, "TRF26");
}

/// Stands in for a file written by another program until a real one is to hand.
#[test]
fn s05_t03_a_report_from_a_desktop_program_keeps_its_table_points_and_places() {
    let text = include_str!("../../../tests/golden/s05-t03-desktop.trf");
    let read = trf::read(text, None).unwrap();
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    let t = read.tournament;
    assert_eq!((t.name.as_str(), t.players.len(), t.rounds.len(), t.rounds_planned), ("Sample Spring Open", 5, 3, 5));
    let table: Vec<(u32, u32, f64)> = t.standings().iter().map(|s| (s.rank, s.number, s.points)).collect();
    assert_eq!(table, [(1, 1, 2.5), (2, 2, 2.0), (3, 3, 1.5), (4, 4, 1.5), (5, 5, 1.0)]);
    assert_eq!(t.rounds[1].boards.iter().find(|b| b.white == 5).map(|b| (b.black, b.result)), Some((4, Some(GameResult::BlackForfeitWin))));
    // And it goes out again with every game as it came.
    let again = Tournament::from_trf(&t.trf_report(Version::Trf16, None).unwrap()).unwrap();
    assert_eq!(again.rounds, t.rounds);
}

/// Rounds a player has no entry in are written all the same.
#[test]
fn s05_a_late_entry_and_an_odd_round_robin_can_still_be_reported() {
    let mut late = field(8, 5);
    play(&mut late, 2, 13);
    late.add_players(vec![Player { federation: "CHN".into(), ..Player::named("Sample, Late", Some(1500)) }]).unwrap();
    play(&mut late, 1, 14);
    let mut robin = Tournament::new("Ring", System::RoundRobin, 0);
    robin.add_players((0..5).map(|i| Player::named(&format!("Sample, Ring{i}"), Some(1800 - i))).collect()).unwrap();
    for round in 0..3 {
        robin.pair_next_round().unwrap();
        for board in 0..robin.rounds[round].boards.len() {
            robin.set_result(round, board, Some(GameResult::Draw)).unwrap();
        }
    }
    for t in [late, robin] {
        assert_eq!(t.trf_check().mismatch, None);
        for version in [Version::Trf16, Version::Trf26] {
            assert!(t.trf_report(version, None).is_ok(), "{version:?} {}", t.name);
        }
    }
}

#[test]
fn s05_an_event_saved_before_these_fields_still_loads() {
    let mut t = field(4, 3);
    t.info.city = "Shantou".into();
    let mut saved: serde_json::Value = serde_json::from_str(&t.json().unwrap()).unwrap();
    let info = saved["info"].as_object_mut().unwrap();
    for key in ["arbiterFideId", "deputyArbiters", "roundDates"] {
        assert!(info.remove(key).is_some(), "{key}");
    }
    assert_eq!(Tournament::from_json(&saved.to_string()).unwrap().info.city, "Shantou");
}
