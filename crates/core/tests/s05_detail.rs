//! S05 「测试明细（12-24 自查补全）」: the [R] half of each case.

mod fx;

use op_core::{engine, file_name, trf::Version, Error, GameResult, System, Tournament};

fn report(t: &Tournament, upto: Option<u32>) -> String {
    t.trf_report(Version::Trf16, upto).unwrap()
}

/// FX-02@R5+ with the first `entered` tables of round 6 recorded.
fn sixth_round(entered: usize) -> Tournament {
    let mut t = fx::fx02_at_plus(5);
    for board in 0..entered {
        t.set_result(5, board, Some(GameResult::Draw)).unwrap();
    }
    t
}

#[test]
fn s05_n01_the_file_is_named_safely_and_has_crlf_lines_and_no_mark() {
    let mut t = fx::fx02_at(5);
    t.name = "汕头/公开:赛".into();
    let (text, ending) = t.export("trf16").unwrap();
    assert_eq!(file_name(&t.name, ending), "汕头_公开_赛_TRF16.txt");
    assert!(!text.as_bytes().starts_with(&[0xef, 0xbb, 0xbf]));
    assert!(text.ends_with("\r\n"));
    assert!(text.split_inclusive('\n').all(|line| line.ends_with("\r\n")));
}

#[test]
fn s05_n02_importing_as_a_new_event_and_exporting_again_gives_the_same_bytes() {
    let first = report(&fx::fx02_at(5), None);
    let again = Tournament::from_trf(&first).unwrap();
    assert_eq!(report(&again, None).as_bytes(), first.as_bytes());
}

#[test]
fn s05_b01_seventeen_of_twenty_games_of_round_6_leave_a_report_of_five_rounds() {
    let t = sixth_round(17);
    assert_eq!(t.trf_check().unfinished, Some((6, 3)));
    let text = report(&t, Some(5));
    assert_eq!(Tournament::from_trf(&text).unwrap().rounds.len(), 5);
    assert_eq!(text, report(&fx::fx02_at(5), None));
}

#[test]
fn s05_b02_with_all_twenty_games_recorded_round_6_is_in_the_report() {
    let t = sixth_round(20);
    assert_eq!(t.trf_check().unfinished, None);
    assert_eq!(Tournament::from_trf(&report(&t, None)).unwrap().rounds.len(), 6);
}

#[test]
fn s05_b03_a_report_of_a_heading_and_nobody_makes_an_empty_event() {
    let golden = fx::fx11("dutch_2025_C5.input");
    let heading: String = golden.lines().filter(|l| !l.starts_with("001")).map(|l| format!("{l}\n")).collect();
    let t = Tournament::from_trf(&heading).unwrap();
    assert!(t.players.is_empty() && t.rounds.is_empty());
    assert_eq!((t.name.as_str(), t.rounds_planned, t.system), ("Dutch 2025 C5 test", 3, System::Swiss));
    // A file that is no report at all is still refused.
    assert_eq!(Tournament::from_trf("some notes\nof a meeting\n").unwrap_err(), Error::BadFile);
}

#[test]
fn s05_e01_three_names_without_latin_letters_stop_the_report_until_spelt() {
    let mut t = fx::fx08();
    for p in &mut t.players[..3] {
        p.latin_name = String::new();
    }
    assert_eq!(t.trf_check().missing_latin, ["张三", "李四", "王五"]);
    assert_eq!(t.trf_report(Version::Trf16, None), Err(Error::NotLatin));
    t.generate_latin();
    let spelt: Vec<&str> = t.players[..3].iter().map(|p| p.latin_name.as_str()).collect();
    assert_eq!(spelt, ["Zhang, San", "Li, Si", "Wang, Wu"]);
    let text = report(&t, None);
    assert!(spelt.iter().all(|name| text.contains(name)));
}

/// The golden report of FX-02@R9 with 20 comment lines, so that player 12 is on
/// line 37, and in round 4: 12 names 30, 30 names 15, and 1 (who played 12)
/// sat out.
fn broken() -> String {
    let golden = std::fs::read_to_string(fx::dir().join("FX-02@R9.trf")).unwrap();
    let mut lines: Vec<String> = golden.lines().map(str::to_owned).collect();
    let first = lines.iter().position(|l| l.starts_with("001")).unwrap();
    let at = 91 + 3 * 10;
    for (player, cell) in [(1, "0000 - Z"), (12, "  30 w ="), (30, "  15 b =")] {
        lines[first + player - 1].replace_range(at..at + 8, cell);
    }
    lines.splice(first..first, std::iter::repeat_n("### padding".to_owned(), 36 - 11 - first));
    lines.join("\r\n")
}

#[test]
fn s05_e04_two_sides_of_a_game_that_disagree_stop_the_import_with_line_and_round() {
    let text = broken();
    assert!(text.lines().nth(36).unwrap().starts_with("001   12"));
    let error = op_core::trf::read(&text, None).unwrap_err();
    assert_eq!(
        (error.line, error.round, error.kind, error.player, error.opponent, error.other),
        (37, 4, "opponent", 12, 30, 15)
    );
    assert!(Tournament::from_trf(&text).is_err());
}

#[test]
fn s05_e06_an_engine_that_gives_up_leaves_round_6_unpaired_and_says_why() {
    let mut t = fx::fx02_at(5);
    engine::stand_in(Some(|| op_pairing::Error::NoValidPairing("no valid pairing".into())));
    assert_eq!(t.pair_next_round(), Err(Error::NoValidPairing));
    assert_eq!(t.engine_says(), "no valid pairing");
    assert_eq!(t.rounds.len(), 5);
    engine::stand_in(None);
    assert_eq!(t.engine_says(), "");
}
