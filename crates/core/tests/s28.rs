//! S28: results from phones.

//! S28, results from phones: the queue, what counts, and what a phone may say.

use std::net::Ipv4Addr;

use op_core::phone::network::{link_of, preferred, Adapter, Link};
use op_core::phone::{Action, Deputy, Incoming, Kind, Settings, Side, Source, Submitted};
use op_core::{Error, GameResult, History, Player, System, Tournament};

use GameResult::*;

const CODE: &str = "Kx7mPq2wRt9a";

/// Twelve invented players, round 1 published, self-report on, one deputy.
fn event() -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 3);
    t.add_players((1..=12).map(|i| Player::named(&format!("Player {i}"), Some(2000 - i))).collect()).unwrap();
    t.pair_next_round().unwrap();
    t.publish_round(1).unwrap();
    let deputies = vec![Deputy { name: "Dee".into(), from: 1, to: 3, code: CODE.into() }];
    t.set_phone(Settings { self_report: true, deputies, ..Settings::default() }).unwrap();
    t
}

fn say(t: &Tournament, source: Source, board: u32, result: GameResult) -> Incoming {
    let game = &t.rounds[t.rounds.len() - 1].boards[board as usize];
    Incoming {
        source,
        round: t.rounds.len() as u32,
        board,
        white: game.white,
        black: game.black,
        result,
        side: None,
        code: CODE.into(),
        at: None,
        key: String::new(),
    }
}

fn player(t: &Tournament, board: u32, side: Side, result: GameResult) -> Incoming {
    Incoming { side: Some(side), code: String::new(), ..say(t, Source::Player, board, result) }
}

fn result(t: &Tournament, board: usize) -> Option<GameResult> {
    t.rounds[0].boards[board].result
}

#[test]
fn s28_t01_a_report_not_taken_counts_for_nothing() {
    let mut t = event();
    let (points, standings) = (t.match_points(), serde_json::to_value(t.standings()).unwrap());
    assert_eq!(t.phone_submit(player(&t, 0, Side::White, WhiteWins), 10), Ok(Submitted::Queued));
    assert_eq!(t.phone_submit(player(&t, 0, Side::Black, WhiteWins), 11), Ok(Submitted::Queued));
    assert_eq!(result(&t, 0), None);
    assert_eq!(t.match_points(), points);
    assert_eq!(serde_json::to_value(t.standings()).unwrap(), standings);
    let queue = t.phone_queue();
    assert_eq!((queue.len(), queue[0].kind, queue[0].result), (1, Kind::Agreed, Some(WhiteWins)));
}

#[test]
fn s28_t04_a_report_against_the_recorded_result_waits_and_changes_nothing() {
    let mut t = event();
    t.set_result(0, 1, Some(WhiteWins)).unwrap();
    assert!(t.stamp_publications(100));
    assert_eq!(t.phone_submit(player(&t, 1, Side::Black, Draw), 200), Ok(Submitted::Conflict));
    assert_eq!(result(&t, 1), Some(WhiteWins));
    let row = &t.phone_queue()[0];
    assert_eq!((row.kind, row.recorded, row.recorded_at, row.result), (Kind::Conflict, Some(WhiteWins), Some(100), Some(Draw)));
    // Agreeing with the record is nothing to do.
    assert_eq!(t.phone_submit(player(&t, 1, Side::White, WhiteWins), 201), Ok(Submitted::Same));
    assert_eq!(result(&t, 1), Some(WhiteWins));
}

#[test]
fn s28_t09_a_deputy_after_the_computer_waits_as_a_conflict() {
    let mut t = event();
    t.set_result(0, 0, Some(WhiteWins)).unwrap();
    assert_eq!(t.phone_submit(say(&t, Source::Deputy, 0, BlackWins), 50), Ok(Submitted::Conflict));
    assert_eq!(result(&t, 0), Some(WhiteWins));
    assert_eq!(t.phone_queue()[0].kind, Kind::Conflict);
    // Where nothing was recorded the deputy's word goes straight in.
    assert_eq!(t.phone_submit(say(&t, Source::Deputy, 1, Draw), 51), Ok(Submitted::Applied));
    assert_eq!(result(&t, 1), Some(Draw));
}

#[test]
fn t_r2_14_accepting_all_leaves_conflicts_and_using_the_phone_is_one_step() {
    let mut t = event();
    t.set_result(0, 0, Some(WhiteWins)).unwrap();
    t.phone_submit(player(&t, 0, Side::White, Draw), 1).unwrap();
    t.phone_submit(player(&t, 1, Side::White, BlackWins), 2).unwrap();
    t.phone_submit(player(&t, 2, Side::White, Draw), 3).unwrap();
    t.phone_submit(player(&t, 2, Side::Black, WhiteWins), 4).unwrap();
    t.phone_act(Action::AcceptAll { agreed: false }).unwrap();
    assert_eq!([result(&t, 0), result(&t, 1), result(&t, 2)], [Some(WhiteWins), Some(BlackWins), None]);
    assert_eq!(t.phone_queue().iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::Conflict, Kind::Disagree]);

    let mut history = History::new();
    let before = vec![t.clone()];
    let mut all = vec![t];
    all[0].phone_act(Action::Accept { round: 1, board: 0, result: None }).unwrap();
    history.record(before, &all);
    assert_eq!(result(&all[0], 0), Some(Draw));
    // A report arriving afterwards is not the arbiter's to undo.
    let later = player(&all[0], 3, Side::White, Draw);
    all[0].phone_submit(later, 9).unwrap();
    assert!(history.undo(&mut all));
    assert_eq!(result(&all[0], 0), Some(WhiteWins));
    assert_eq!(all[0].phone_queue().iter().map(|r| r.board).collect::<Vec<_>>(), [0, 2, 3]);
}

#[test]
fn s28_t02_only_agreed_games_go_in_together() {
    let mut t = event();
    for (board, side, said) in [(0, Side::White, Draw), (0, Side::Black, Draw), (1, Side::White, Draw), (2, Side::White, Draw), (2, Side::Black, BlackWins)] {
        t.phone_submit(player(&t, board, side, said), 5).unwrap();
    }
    assert_eq!(t.phone_act(Action::Accept { round: 1, board: 2, result: None }), Err(Error::NeedsCheck));
    t.phone_act(Action::AcceptAll { agreed: true }).unwrap();
    assert_eq!([result(&t, 0), result(&t, 1), result(&t, 2)], [Some(Draw), None, None]);
    t.phone_act(Action::Accept { round: 1, board: 2, result: Some(WhiteWins) }).unwrap();
    assert_eq!(result(&t, 2), Some(WhiteWins));
}

#[test]
fn s28_b01_the_third_report_of_a_side_replaces_and_the_fourth_is_refused() {
    let mut t = event();
    for (i, said) in [WhiteWins, BlackWins, Draw].into_iter().enumerate() {
        assert_eq!(t.phone_submit(player(&t, 0, Side::White, said), i as u64), Ok(Submitted::Queued));
    }
    assert_eq!(t.phone_submit(player(&t, 0, Side::White, WhiteWins), 9), Err("tooMany"));
    let queue = t.phone_queue();
    assert_eq!((queue[0].reports.len(), queue[0].result), (1, Some(Draw)));
    // The other side has its own count.
    assert_eq!(t.phone_submit(player(&t, 0, Side::Black, Draw), 10), Ok(Submitted::Queued));
}

#[test]
fn s28_b02_a_deputy_has_the_given_tables_only() {
    let mut t = event();
    let view = t.deputy_view(CODE).unwrap();
    assert_eq!(view.boards.iter().map(|b| b.number).collect::<Vec<_>>(), [1, 2, 3]);
    assert!(t.deputy_view("wrongwrong12").is_none());
    assert_eq!(t.phone_submit(say(&t, Source::Deputy, 3, Draw), 1), Err("notAllowed"));
    assert_eq!(t.phone_submit(Incoming { code: "wrongwrong12".into(), ..say(&t, Source::Deputy, 0, Draw) }, 1), Err("notAllowed"));
    assert_eq!(result(&t, 3), None);
    assert!(t.phone.reports.is_empty());
}

#[test]
fn t_r2_15_the_code_of_a_round_gone_by_says_so() {
    let mut t = event();
    let old = player(&t, 0, Side::White, Draw);
    for board in 0..6 {
        t.set_result(0, board, Some(Draw)).unwrap();
    }
    t.pair_next_round().unwrap();
    assert_eq!(t.phone_submit(old, 1), Err("roundOver"));
    // A round not yet public takes nothing either.
    assert_eq!(t.phone_submit(player(&t, 0, Side::White, Draw), 1), Err("notPublished"));
}

#[test]
fn s28_t05_an_accepted_game_takes_no_more_reports() {
    let mut t = event();
    t.phone_submit(player(&t, 0, Side::White, Draw), 1).unwrap();
    t.phone_act(Action::Accept { round: 1, board: 0, result: None }).unwrap();
    assert!(t.phone_confirmed(1, 0));
    assert_eq!(t.phone_submit(player(&t, 0, Side::Black, Draw), 2), Err("confirmed"));
}

#[test]
fn t_r2_13_a_report_put_aside_goes_last_and_is_counted() {
    let mut t = event();
    for board in 0..3 {
        t.phone_submit(player(&t, board, Side::White, Draw), u64::from(board)).unwrap();
    }
    t.phone_act(Action::Hold { round: 1, board: 0, held: true }).unwrap();
    t.phone_act(Action::Hold { round: 1, board: 1, held: true }).unwrap();
    assert_eq!(t.phone_held(), 2);
    assert_eq!(t.phone_queue().iter().map(|r| r.board).collect::<Vec<_>>(), [2, 0, 1]);
    t.phone_act(Action::AcceptAll { agreed: false }).unwrap();
    assert_eq!([result(&t, 0), result(&t, 2)], [None, Some(Draw)]);
}

#[test]
fn phone_nothing_is_taken_while_self_report_is_off() {
    let mut t = event();
    t.set_phone(Settings::default()).unwrap();
    assert_eq!(t.phone_submit(player(&t, 0, Side::White, Draw), 1), Err("notAllowed"));
    assert_eq!(t.phone_submit(say(&t, Source::Deputy, 0, Draw), 1), Err("notAllowed"));
    let short = vec![Deputy { name: "Dee".into(), from: 1, to: 3, code: "1234".into() }];
    assert_eq!(t.set_phone(Settings { deputies: short, ..Settings::default() }), Err(Error::BadDeputy));
}

#[test]
fn phone_a_player_may_not_say_what_only_the_arbiter_decides() {
    let mut t = event();
    for said in [Adjourned, WhiteWinUnrated, HalfZero] {
        assert_eq!(t.phone_submit(player(&t, 0, Side::White, said), 1), Err("badReport"));
    }
    let long = Incoming { key: "k".repeat(65), ..player(&t, 0, Side::White, Draw) };
    assert_eq!(t.phone_submit(long, 1), Err("badReport"));
    assert!(t.phone.reports.is_empty());
}

fn adapter(name: &str, address: [u8; 4]) -> Adapter {
    Adapter { name: name.into(), address: Ipv4Addr::from(address), link: link_of(name) }
}

#[test]
fn t_c_113_the_wifi_address_is_chosen_first() {
    let all = [adapter("utun3", [10, 8, 0, 2]), adapter("Ethernet", [10, 0, 0, 5]), adapter("Wi-Fi", [192, 168, 1, 23])];
    assert_eq!(all.iter().map(|a| a.link).collect::<Vec<_>>(), [Link::Virtual, Link::Wired, Link::Wifi]);
    assert_eq!(preferred(&all, Some(Ipv4Addr::new(10, 8, 0, 2))), Some(Ipv4Addr::new(192, 168, 1, 23)));
    assert_eq!(preferred(&all[..2], Some(Ipv4Addr::new(10, 8, 0, 2))), Some(Ipv4Addr::new(10, 0, 0, 5)));
}

#[test]
fn t_c_113_adapters_and_the_firewall_are_read_from_the_system() {
    use op_core::phone::network::{adapters, mac_firewall, mac_wifi, Firewall};
    let mac = "lo0: flags=8049<UP,LOOPBACK> mtu 16384\n\tinet 127.0.0.1 netmask 0xff000000\n\
               en0: flags=8863<UP,BROADCAST> mtu 1500\n\tinet 192.168.1.23 netmask 0xffffff00\n\
               en5: flags=8863<UP> mtu 1500\n\tinet 10.0.0.5 netmask 0xffffff00\n\
               en7: flags=8822<BROADCAST> mtu 1500\n\tinet 10.9.9.9 netmask 0xffffff00\n";
    let wifi = mac_wifi("Hardware Port: Wi-Fi\nDevice: en0\nEthernet Address: x\n\nHardware Port: USB LAN\nDevice: en5\n");
    let found = adapters(mac, &wifi);
    assert_eq!(found.iter().map(|a| (a.name.as_str(), a.link)).collect::<Vec<_>>(), [("en0", Link::Wifi), ("en5", Link::Other)]);
    let linux = "1: lo    inet 127.0.0.1/8 scope host lo\n2: wlan0    inet 192.168.0.4/24 brd 192.168.0.255 scope global wlan0\n";
    assert_eq!(adapters(linux, &[])[0].address, Ipv4Addr::new(192, 168, 0, 4));
    assert_eq!(mac_firewall("Firewall is enabled. (State = 1)", "Incoming connection to /a is blocked"), Firewall::Blocked);
    assert_eq!(mac_firewall("Firewall is disabled. (State = 0)", ""), Firewall::Open);
    assert_eq!(mac_firewall("Firewall is enabled.", "Incoming connection to /a is permitted"), Firewall::Open);
    assert_eq!(mac_firewall("Firewall is enabled.", "The file is not part of the firewall"), Firewall::Unknown);
}

#[test]
fn s28_t07_the_codes_of_the_assistants_stay_out_of_exported_files() {
    let mut t = event();
    t.phone_submit(player(&t, 0, Side::White, Draw), 1).unwrap();
    let (file, _) = t.export("json").unwrap();
    assert!(!file.contains(CODE) && !file.contains("\"phone\""));
    // An emptied code opens nothing.
    t.phone.deputies[0].code.clear();
    assert!(t.deputy_view("").is_none());
}

#[test]
fn phone_refusals_have_the_codes_the_interface_translates() {
    assert_eq!(op_core::Error::BadDeputy.code(), "badDeputy");
    assert_eq!(op_core::Error::NeedsCheck.code(), "needsCheck");
}
