//! S22: the event's side. Players and events are made up. No federation's own
//! file is at hand, so no file here is compared with one a federation took.

use super::*;
use crate::{GameResult, Player, System, Tournament};

fn player(name: &str, number: u32) -> Player {
    Player {
        name: name.into(),
        fide_id: Some(900 + u64::from(number)),
        rating: Some(2000 - number * 10),
        birth: "1990".into(),
        sex: "m".into(),
        club: "Test Club".into(),
        national_id: format!("{:08}", number),
        ..Player::default()
    }
}

/// A Swiss event with `rounds` rounds paired and every result in.
fn event(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament { name: "Spring Open".into(), system: System::Swiss, rounds_planned: rounds.max(1), ..Tournament::default() };
    t.info.end_date = "2026-11-28".into();
    t.info.arbiter = "Testa, Arbiter".into();
    t.add_players((1..=players).map(|n| player(&format!("Testa, P{n}"), n)).collect()).unwrap();
    for round in 0..rounds as usize {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            t.set_result(round, board, Some(GameResult::Draw)).unwrap();
        }
    }
    t
}

fn choose(t: &mut Tournament, federation: &str) {
    let change = Change::Choose { federation: federation.into(), event_id: "202611281234".into(), state: "ny".into() };
    t.filing_change(change).unwrap();
}

fn ask() -> pack::Ask {
    pack::Ask { period: "2026-12".into(), now: "2026-11-30T10:00".into(), ..pack::Ask::default() }
}

fn make(t: &mut Tournament, ask: &pack::Ask) -> Pack {
    let pack = t.filing_pack(&[], ask).unwrap();
    t.filing_change(Change::Record { sent: pack.sent.clone() }).unwrap();
    pack
}

fn submit(t: &mut Tournament, index: usize) {
    t.filing_change(Change::Submitted { index, at: "11-30".into() }).unwrap();
}

#[test]
fn t_r2_26_the_fide_pack_holds_the_report_the_arbiter_figures_and_the_changes() {
    let mut t = event(6, 3);
    choose(&mut t, "FIDE");
    let pack = make(&mut t, &ask());
    let stem = "Spring-Open_2026-11-28";
    assert_eq!(pack.files, [format!("{stem}.trf"), format!("{stem}_arbiter-report.txt"), format!("{stem}_deviations.tsv")]);
    assert_eq!(pack.name, "Spring-Open_2026-11-28_FIDE_R1-3.zip");
    let text = String::from_utf8_lossy(&pack.bytes);
    assert!(text.contains("001 ") && text.contains("Chief Arbiter: Testa, Arbiter"));
}

#[test]
fn t_r2_27_an_expired_membership_is_told_and_stops_nothing() {
    let mut t = event(4, 1);
    let csv = "ID;Name;Expires\n00000001;x;2026-11-27\n00000002;y;2026-12-31\n00000003;z;\n".to_owned();
    t.filing_change(Change::Expiry { csv }).unwrap();
    assert_eq!(t.lapsed("2026-11-20"), [(1, "2026-11-27".to_owned())]);
    choose(&mut t, "FIDE");
    assert!(t.filing_pack(&[], &ask()).is_ok());
}

#[test]
fn t_c_12_fide_asks_for_the_three_missing_birth_years() {
    let mut t = event(6, 1);
    for i in [1, 3, 4] {
        t.players[i].birth.clear();
    }
    choose(&mut t, "FIDE");
    let found = t.problems(Config::load("").profile("FIDE").unwrap(), 1);
    let who: Vec<(u32, &str)> = found.iter().map(|p| (p.number, p.field)).collect();
    assert_eq!(who, [(2, "birth"), (4, "birth"), (5, "birth")]);
}

#[test]
fn t_c_13_wrong_letters_stop_the_file_until_fixed_by_the_button() {
    let mut t = event(4, 1);
    t.players[1].latin_name = "Testa, Zoë".into();
    choose(&mut t, "FRA");
    let Err(Refused::Problems { problems }) = t.filing_pack(&[], &pack::Ask { anyway: true, ..ask() }) else { panic!("a file was made") };
    assert_eq!((problems.len(), problems[0].number, problems[0].kind), (1, 2, ProblemKind::Letters));
    assert!(problems[0].blocking && problems[0].line.is_some());
    // Looking changes nothing.
    assert_eq!(t.players[1].latin_name, "Testa, Zoë");
    t.filing_change(Change::Deaccent).unwrap();
    assert_eq!(t.players[1].latin_name, "Testa, Zoe");
    assert!(t.filing_pack(&[], &ask()).is_ok());
}

#[test]
fn t_c_15_a_round_with_two_results_missing_is_left_out() {
    let mut t = event(8, 7);
    for board in 0..2 {
        t.set_result(6, board, None).unwrap();
    }
    choose(&mut t, "FIDE");
    let pack = make(&mut t, &ask());
    assert_eq!((pack.sent.from, pack.sent.to, pack.left_out), (1, 6, 1));
}

#[test]
fn t_c_106_later_packs_start_after_the_last_submitted_round() {
    let mut t = event(16, 4);
    choose(&mut t, "FIDE");
    make(&mut t, &ask());
    submit(&mut t, 0);
    for round in 4..6 {
        t.rounds_planned = 6;
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            t.set_result(round, board, Some(GameResult::Draw)).unwrap();
        }
    }
    assert_eq!(t.filing_view("2026-12-01", "")["from"], 5);
    let pack = make(&mut t, &ask());
    assert_eq!((pack.sent.from, pack.sent.to), (5, 6));
    let again = pack::Ask { from: 3, ..ask() };
    assert_eq!(t.filing_pack(&[], &again), Err(Refused::Already { from: 1, to: 4, at: "11-30".into(), period: "2026-12".into() }));
    let log: Vec<(u32, u32, &str)> = t.filing.log.iter().map(|s| (s.from, s.to, s.submitted_at.as_str())).collect();
    assert_eq!(log, [(1, 4, "11-30"), (5, 6, "")]);
}

#[test]
fn s22_e01_rounds_already_submitted_make_no_file() {
    let mut t = event(8, 4);
    choose(&mut t, "FIDE");
    make(&mut t, &ask());
    submit(&mut t, 0);
    let again = pack::Ask { from: 1, to: 4, ..ask() };
    assert!(matches!(t.filing_pack(&[], &again), Err(Refused::Already { from: 1, to: 4, .. })));
    assert_eq!(t.filing.log.len(), 1);
}

#[test]
fn t_c_107_eight_days_after_the_event_day_five_has_three_left() {
    let mut t = event(4, 1);
    choose(&mut t, "FIDE");
    assert_eq!(t.filing_view("2026-12-03", "")["daysLeft"], serde_json::Value::Null);
    t.filing_change(Change::Deadline { rule: Some(Deadline::DaysAfter(8)) }).unwrap();
    assert_eq!(t.filing_view("2026-12-03", "")["daysLeft"], 3);
    assert_eq!(t.filing_view("2026-12-09", "")["daysLeft"], -3);
    make(&mut t, &ask());
    submit(&mut t, 0);
    assert_eq!(t.filing_view("2026-12-03", "")["daysLeft"], serde_json::Value::Null);
    assert_eq!(deadline::due(Deadline::DayOfMonth(5), "2026-12-30").as_deref(), Some("2027-01-05"));
}

#[test]
fn t_c_108_making_the_file_twice_records_both_without_a_word() {
    let mut t = event(4, 1);
    choose(&mut t, "FIDE");
    make(&mut t, &ask());
    make(&mut t, &ask());
    assert_eq!(t.filing.log.len(), 2);
    assert_eq!(t.filing.log[0].hash, t.filing.log[1].hash);
}

#[test]
fn t_c_109_numbers_are_given_only_under_a_verified_rule_and_ecf_needs_the_club() {
    let mut t = event(4, 1);
    t.players[0].national_id.clear();
    t.players[1].club.clear();
    choose(&mut t, "ECF");
    let Err(Refused::Problems { problems }) = t.filing_pack(&[], &pack::Ask { anyway: true, ..ask() }) else { panic!("a file was made") };
    assert!(problems.iter().any(|p| (p.number, p.field, p.blocking) == (2, "club", true)));
    assert_eq!(t.filing_change(Change::Placeholders { config: String::new() }), Err(crate::Error::NoSuchEntry));
    let config = r#"{"profiles":[{"code":"ECF","placeholder":"TMP"}]}"#.to_owned();
    t.filing_change(Change::Placeholders { config }).unwrap();
    assert_eq!(t.players[0].national_id, "TMP0001");
}

#[test]
fn t_c_110_two_sections_of_five_and_four_rounds_keep_their_own() {
    let mut first = event(12, 5);
    let second = event(10, 4);
    choose(&mut first, "USCF");
    let pack = first.filing_pack(&[second.clone()], &ask()).unwrap();
    assert_eq!((pack.files[0].as_str(), pack.files[1].as_str()), ("Spring-Open_2026-11-28_section1.trf", "Spring-Open_2026-11-28_section2.trf"));
    // The second section's report has four games a player and no fifth.
    let text = second.trf_report(crate::trf::Version::Trf26, None).unwrap();
    assert!(String::from_utf8_lossy(&pack.bytes).contains(&text));
}

#[test]
fn t_c_149_us_chess_shapes_are_four_separate_problems() {
    let mut t = event(66, 0);
    t.players[0].national_id = "1234567".into();
    t.filing_change(Change::Choose { federation: "USCF".into(), event_id: "20261128123".into(), state: "XX".into() }).unwrap();
    t.rounds = vec![crate::Round::default(); 33];
    let found = t.problems(Config::load("").profile("USCF").unwrap(), 0);
    let fields: Vec<&str> = found.iter().map(|p| p.field).collect();
    assert_eq!(fields, ["nationalId", "eventId", "state", "rounds"]);
}

#[test]
fn s22_b01_thirty_two_rounds_pass_and_thirty_three_do_not() {
    let mut t = event(4, 0);
    choose(&mut t, "USCF");
    let config = Config::load("");
    let count = |t: &Tournament| t.problems(config.profile("USCF").unwrap(), 0).len();
    t.rounds = vec![crate::Round::default(); 32];
    assert_eq!(count(&t), 0);
    t.rounds.push(crate::Round::default());
    assert_eq!(count(&t), 1);
}

#[test]
fn t_f21_a_fetched_file_replaces_the_shipped_one_and_a_bad_one_does_not() {
    let fetched = r#"{"profiles":[{"code":"FIDE","listUrl":"https://example.invalid/new.zip"}]}"#;
    assert_eq!(Config::load(fetched).profile("FIDE").unwrap().list_url, "https://example.invalid/new.zip");
    for broken in ["", "<html>not found</html>", "{}"] {
        assert!(Config::load(broken).profile("KNSB").is_some(), "{broken}");
    }
    // Nothing shipped claims a federation has accepted a file of ours.
    assert!(Config::load("").profiles.iter().all(|p| !p.verified && p.placeholder.is_none()));
}
