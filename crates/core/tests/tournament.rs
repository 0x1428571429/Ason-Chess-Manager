use std::collections::{HashMap, HashSet};

use op_core::{Code, ByeType, Error, GameResult, Player, System, TieBreakSpec, Tournament};

fn event(system: System, players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("Test", system, rounds);
    for i in 0..players {
        t.add_player(Player::named(&format!("Player {i:02}"), Some(2000 - i))).unwrap();
    }
    t
}

fn pairs(t: &Tournament, round: usize) -> Vec<(u32, u32)> {
    t.rounds[round].boards.iter().map(|b| (b.white, b.black)).collect()
}

fn enter_all(t: &mut Tournament, result: GameResult) {
    let round = t.rounds.len() - 1;
    for board in 0..t.rounds[round].boards.len() {
        if t.rounds[round].boards[board].result.is_none() {
            t.set_result(round, board, Some(result)).unwrap();
        }
    }
}

fn value(t: &Tournament, number: u32, kind: TieBreakSpec) -> f64 {
    let k = t.tie_break_list().iter().position(|x| *x == kind).unwrap();
    t.standings().into_iter().find(|s| s.number == number).unwrap().values[k]
}

/// The published Berger table for six players.
#[test]
fn round_robin_of_six_is_the_berger_table() {
    let mut t = event(System::RoundRobin, 6, 0);
    let expected = [
        [(1, 6), (2, 5), (3, 4)],
        [(6, 4), (5, 3), (1, 2)],
        [(2, 6), (3, 1), (4, 5)],
        [(6, 5), (1, 4), (2, 3)],
        [(3, 6), (4, 2), (5, 1)],
    ];
    for (round, boards) in expected.iter().enumerate() {
        t.pair_next_round().unwrap();
        assert_eq!(pairs(&t, round), boards, "round {}", round + 1);
        enter_all(&mut t, GameResult::Draw);
    }
    assert_eq!(t.pair_next_round(), Err(Error::AllRoundsPaired));
}

#[test]
fn double_round_robin_meets_everyone_once_with_each_colour() {
    for players in 3..=12 {
        let mut t = event(System::RoundRobin, players, 0);
        t.cycles = 2;
        let mut met = HashSet::new();
        let mut white: HashMap<u32, i32> = HashMap::new();
        while t.pair_next_round().is_ok() {
            for (w, b) in pairs(&t, t.rounds.len() - 1) {
                assert!(met.insert((w, b)), "{players} players: {w}-{b} twice");
                *white.entry(w).or_default() += 1;
                *white.entry(b).or_default() -= 1;
            }
            enter_all(&mut t, GameResult::Draw);
        }
        assert_eq!(met.len() as u32, players * (players - 1));
        assert!(white.values().all(|d| *d == 0), "{players} players: {white:?}");
    }
}

#[test]
fn swiss_waits_for_results_and_never_repeats_a_game() {
    let mut t = event(System::Swiss, 9, 4);
    t.pair_next_round().unwrap();
    assert_eq!(t.pair_next_round(), Err(Error::MissingResults));
    let mut met = HashSet::new();
    loop {
        for (w, b) in pairs(&t, t.rounds.len() - 1) {
            assert!(met.insert((w.min(b), w.max(b))));
        }
        enter_all(&mut t, GameResult::WhiteWins);
        if t.pair_next_round().is_err() {
            break;
        }
    }
    assert_eq!(t.rounds.len(), 4);
    let total: f64 = t.standings().iter().map(|s| s.points).sum();
    assert_eq!(total, 20.0, "four games and a bye in each of four rounds");
}

#[test]
fn absent_withdrawn_and_late_players() {
    let mut t = event(System::Swiss, 8, 5);
    t.players[0].requested.insert(1, ByeType::Half);
    t.players[1].withdrawn_from_round = Some(1);
    t.pair_next_round().unwrap();
    let round = &t.rounds[0];
    assert!(round.boards.iter().all(|b| ![b.white, b.black].contains(&1) && ![b.white, b.black].contains(&2)));
    assert_eq!(round.boards.len(), 3);
    enter_all(&mut t, GameResult::Draw);
    t.add_player(Player::named("Late", Some(2500))).unwrap();
    assert_eq!(t.players[8].name, "Late", "numbers do not move once paired");
    assert_eq!(t.rounds[0].byes.iter().find(|b| b.player == 9).map(|b| b.kind), Some(ByeType::Zero));
    t.pair_next_round().unwrap();
    assert!(t.rounds[1].boards.iter().any(|b| [b.white, b.black].contains(&1)));
    let points = |n| t.standings().into_iter().find(|s| s.number == n).unwrap().points;
    assert_eq!((points(1), points(2), points(9)), (0.5, 0.0, 0.0));
}

#[test]
fn players_of_one_club_are_kept_apart() {
    let mut t = event(System::Swiss, 8, 3);
    t.protect_club = true;
    for (i, p) in t.players.iter_mut().enumerate() {
        p.club = if i % 4 == 0 || i % 4 == 1 { "A".into() } else { "B".into() };
    }
    for _ in 0..2 {
        t.pair_next_round().unwrap();
        for (w, b) in pairs(&t, t.rounds.len() - 1) {
            assert_ne!(t.players[w as usize - 1].club, t.players[b as usize - 1].club);
        }
        enter_all(&mut t, GameResult::Draw);
    }
}

#[test]
fn manual_changes_stop_at_a_result() {
    let mut t = event(System::Swiss, 5, 3);
    t.pair_next_round().unwrap();
    let (white, black) = pairs(&t, 0)[0];
    let bye = t.rounds[0].byes[0].player;
    t.swap_colors(0, 0).unwrap();
    assert_eq!(pairs(&t, 0)[0], (black, white));
    t.swap_players(white, bye).unwrap();
    assert_eq!(pairs(&t, 0)[0], (black, bye));
    assert_eq!(t.rounds[0].byes[0].player, white);
    assert!(t.rounds[0].boards[0].manual);
    t.set_result(0, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.swap_colors(0, 0), Err(Error::HasResult));
    assert_eq!(t.swap_players(black, white), Err(Error::HasResult));
}

/// C.07 art. 16: a forfeit loss is cut before a lower played opponent, and an
/// unplayed round is scored against a dummy with the player's own points.
#[test]
fn unplayed_rounds_follow_the_dummy_and_cut_rules() {
    let mut t = event(System::Swiss, 4, 2);
    t.pair_next_round().unwrap(); // 1-3, 4-2
    assert_eq!(pairs(&t, 0), [(1, 3), (4, 2)]);
    t.set_result(0, 0, Some(GameResult::WhiteForfeitWin)).unwrap();
    t.set_result(0, 1, Some(GameResult::Draw)).unwrap();
    // Player 1 won by forfeit: the dummy has their 1 point, capped at the
    // opponent's 0.
    assert_eq!(value(&t, 1, TieBreakSpec::new(Code::BH)), 0.0);
    // Player 3 lost by forfeit: dummy capped at their own 0 points.
    assert_eq!(value(&t, 3, TieBreakSpec::new(Code::BH)), 0.0);
    assert_eq!(value(&t, 2, TieBreakSpec::new(Code::BH)), 0.5);
    assert_eq!(value(&t, 2, TieBreakSpec::new(Code::SB)), 0.25);
    assert_eq!(value(&t, 1, TieBreakSpec::new(Code::WIN)), 1.0);
}

#[test]
fn direct_encounter_decides_a_round_robin_tie() {
    let mut t = event(System::RoundRobin, 4, 0);
    t.tie_breaks = vec![TieBreakSpec::new(Code::DE), TieBreakSpec::new(Code::BPG)];
    // Table for four: (1-4, 2-3), (4-3, 1-2), (2-4, 3-1).
    let results = [
        [GameResult::Draw, GameResult::WhiteWins],
        [GameResult::WhiteWins, GameResult::BlackWins],
        [GameResult::Draw, GameResult::Draw],
    ];
    for row in results {
        t.pair_next_round().unwrap();
        for (board, result) in row.into_iter().enumerate() {
            t.set_result(t.rounds.len() - 1, board, Some(result)).unwrap();
        }
    }
    // 2 and 4 both have 1.5 + their meeting was drawn; 2 beat 1 and 3.
    let table = t.standings();
    let order: Vec<(u32, f64)> = table.iter().map(|s| (s.number, s.points)).collect();
    assert_eq!(order[0], (2, 2.5));
}

#[test]
fn player_lists_come_in_and_go_out() {
    let text = "姓名,等级分,FIDE ID,俱乐部\r\n王小明,1520,8600001,\"北区, 一队\"\r\n李雷,,,\r\n";
    let players = op_core::exchange::parse_players(text);
    assert_eq!(players.len(), 2);
    assert_eq!((players[0].rating, players[0].fide_id), (Some(1520), Some(8600001)));
    assert_eq!(players[0].club, "北区, 一队");
    let plain = op_core::exchange::parse_players("Anna Lee, 1520\nSaid, Omar\n");
    assert_eq!((plain[0].name.as_str(), plain[0].rating), ("Anna Lee", Some(1520)));
    assert_eq!(plain[1].name, "Said, Omar");

    let mut t = Tournament::new("Test", System::Swiss, 3);
    for p in players {
        t.add_player(p).unwrap();
    }
    assert_eq!(op_core::exchange::parse_players(&t.players_csv()), t.players);
    assert_eq!(Tournament::from_json(&t.json().unwrap()).unwrap(), t);
    assert_eq!(Tournament::from_json("{\"name\":\"x\",\"rounds\":[{\"boards\":[{\"white\":1,\"black\":2,\"result\":null}],\"byes\":[]}]}"), Err(Error::BadFile));
}

/// C.04.2 article 2.2: rating, then title, then name.
#[test]
fn starting_numbers_follow_rating_title_name() {
    let mut t = Tournament::new("Test", System::Swiss, 3);
    let titled = |name: &str, title: &str| Player { title: title.into(), ..Player::named(name, Some(2000)) };
    t.add_players(vec![
        titled("Zed", ""),
        titled("Wcm", "WCM"),
        titled("Arena", "AGM"),
        titled("Im", "IM"),
        titled("Wgm", "wgm"),
        titled("Gm", "g"),
        Player::named("Top", Some(2100)),
        Player::named("Unrated", None),
    ])
    .unwrap();
    let names = |t: &Tournament| t.players.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&t), ["Top", "Gm", "Im", "Wgm", "Wcm", "Arena", "Zed", "Unrated"]);

    let unrated = Player { rating: Some(2500), ..t.players[7].clone() };
    t.update_player(8, unrated).unwrap();
    assert_eq!(names(&t)[0], "Unrated", "sorted again before the first round");

    t.pair_next_round().unwrap();
    let last = Player { rating: Some(3000), ..t.players[7].clone() };
    t.update_player(8, last.clone()).unwrap();
    assert_eq!(t.players[7], last, "numbers do not move once paired");
}

#[test]
fn checklist_shows_colours_and_floats() {
    let mut t = event(System::Swiss, 5, 3);
    t.pair_next_round().unwrap();
    assert!(t.checklist().iter().all(|c| c.preference.is_empty()), "nothing before round 1");
    enter_all(&mut t, GameResult::WhiteWins);
    let list = t.checklist();
    let (white, black) = pairs(&t, 0)[0];
    let of = |n: u32| list[n as usize - 1].clone();
    assert_eq!((of(white).preference, of(white).strength), ("black", "strong"));
    assert_eq!((of(black).preference, of(black).strength), ("white", "strong"));
    let bye = t.rounds[0].byes[0].player;
    assert_eq!((of(bye).preference, of(bye).floats), ("", ["down", ""]));

    // While round 2 is in play the list still shows what it was paired from.
    t.pair_next_round().unwrap();
    assert_eq!(t.checklist(), list);
}
