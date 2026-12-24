//! S16: other formats. Round robins here; see also s16_*.rs.

use op_core::reports::{Format, List, Request};
use op_core::team::TeamChange;
use op_core::{ByeType, Error, GameResult, Player, System, Tournament};

pub fn event(players: u32, cycles: u32, swap: bool) -> Tournament {
    let mut t = Tournament::new("Round Robin".into(), System::Swiss, 9);
    t.add_players((1..=players).map(|n| Player { name: format!("Player{n:02}"), rating: Some(2400 - 10 * n), ..Player::default() }).collect()).unwrap();
    t.set_system(System::RoundRobin).unwrap();
    t.cycles = cycles;
    t.set_swap_last(swap).unwrap();
    t
}

fn play_all(t: &mut Tournament) {
    for r in 0..t.round_robin_length() as usize {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[r].boards.len() {
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(r + board) % 3];
            t.set_result(r, board, Some(result)).unwrap();
        }
    }
}

fn games(t: &Tournament, round: usize) -> Vec<(u32, u32)> {
    t.rounds[round].boards.iter().map(|b| (b.white, b.black)).collect()
}

/// The longest run of black games anyone has, byes not breaking it up.
fn longest_black(t: &Tournament) -> u32 {
    (1..=t.players.len() as u32).map(|n| {
        let (mut run, mut most) = (0, 0);
        for round in &t.rounds {
            for b in &round.boards {
                if b.black == n { run += 1; most = most.max(run); }
                if b.white == n { run = 0; }
            }
        }
        most
    }).max().unwrap()
}

/// C.05 Berger table for ten players: white-black, board by board.
const BERGER_10: [&str; 9] = [
    "1-10 2-9 3-8 4-7 5-6",
    "10-6 7-5 8-4 9-3 1-2",
    "2-10 3-1 4-9 5-8 6-7",
    "10-7 8-6 9-5 1-4 2-3",
    "3-10 4-2 5-1 6-9 7-8",
    "10-8 9-7 1-6 2-5 3-4",
    "4-10 5-3 6-2 7-1 8-9",
    "10-9 1-8 2-7 3-6 4-5",
    "5-10 6-4 7-3 8-2 9-1",
];

#[test]
fn t01_ten_players_follow_the_berger_table() {
    let mut t = event(10, 1, true);
    play_all(&mut t);
    for (r, row) in BERGER_10.iter().enumerate() {
        let written: Vec<String> = games(&t, r).iter().map(|(w, b)| format!("{w}-{b}")).collect();
        let mut written_sorted = written.clone();
        let mut expected: Vec<&str> = row.split(' ').collect();
        written_sorted.sort();
        expected.sort();
        assert_eq!(written_sorted, expected, "round {}", r + 1);
    }
}

#[test]
fn t02_nine_players_nine_players_each_sit_out_once() {
    let mut t = event(9, 1, true);
    play_all(&mut t);
    assert_eq!(t.rounds.len(), 9);
    let mut out: Vec<u32> = t.rounds.iter().map(|r| {
        assert_eq!((r.byes.len(), r.boards.len()), (1, 4));
        assert_eq!(r.byes[0].kind, ByeType::Pairing);
        r.byes[0].player
    }).collect();
    out.sort();
    assert_eq!(out, (1..=9).collect::<Vec<_>>());
}

#[test]
fn t03_the_second_cycle_swaps_colours() {
    let mut t = event(6, 2, false);
    play_all(&mut t);
    for r in 0..5 {
        let back: Vec<(u32, u32)> = games(&t, r).iter().map(|&(w, b)| (b, w)).collect();
        assert_eq!(games(&t, r + 5), back);
    }
}

#[test]
fn t_f17_no_one_has_black_three_times_running() {
    // A double round robin, as C.05 and Swiss-Manager mean it: only the first
    // cycle changes, so the joins of a third and fourth cycle are not covered.
    let mut without = 0;
    for players in 3..=20 {
        let mut plain = event(players, 2, false);
        play_all(&mut plain);
        without += u32::from(longest_black(&plain) > 2);
        let mut swapped = event(players, 2, true);
        play_all(&mut swapped);
        assert!(longest_black(&swapped) <= 2, "{players} players: {}", longest_black(&swapped));
    }
    assert!(without > 0);
    let t = event(6, 2, true);
    assert_eq!(t.swapped_rounds(), Some((4, 5)));
    assert_eq!(event(6, 1, true).swapped_rounds(), None);
}

#[test]
fn t_f17_events_saved_before_keep_the_table_order() {
    let mut t = event(6, 2, false);
    let saved = serde_json::to_string(&t).unwrap();
    assert!(!saved.contains("swapLast"));
    let read: Tournament = serde_json::from_str(&saved).unwrap();
    assert_eq!(read.swapped_rounds(), None);
    t.pair_next_round().unwrap();
}

#[test]
fn t_c_162_four_cycles_and_the_cross_table() {
    let mut t = event(6, 4, true);
    play_all(&mut t);
    assert_eq!(t.rounds.len(), 20);
    let colours = |from: usize| {
        let mut all: Vec<(u32, u32)> = (from..from + 5).flat_map(|r| games(&t, r)).collect();
        all.sort();
        all
    };
    let back: Vec<(u32, u32)> = colours(0).iter().map(|&(w, b)| (b, w)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    assert_eq!(colours(5), back);
    assert_eq!(colours(10), colours(0));
    assert_eq!(colours(15), back);
    for n in 1..=6 {
        let count = |white: bool| t.rounds.iter().flat_map(|r| &r.boards).filter(|b| if white { b.white == n } else { b.black == n }).count();
        assert_eq!((count(true), count(false)), (10, 10));
    }
}

#[test]
fn s16_b01_thirty_cycles_within_a_second() {
    let mut t = event(6, 30, true);
    let start = std::time::Instant::now();
    play_all(&mut t);
    let took = start.elapsed();
    assert_eq!(t.rounds.len(), 150);
    assert!(cfg!(debug_assertions) || took.as_secs_f64() < 1.0, "{took:?}");
}

#[test]
fn t_c_162_drawn_numbers_and_lots() {
    let mut t = event(4, 1, true);
    t.draw_numbers(&[3, 1, 4, 2], 0).unwrap();
    assert_eq!(t.players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Player02", "Player04", "Player01", "Player03"]);
    assert!(t.draw_numbers(&[1, 1, 2, 3], 0).is_err());
    let mut a = event(8, 1, true);
    let mut b = event(8, 1, true);
    a.draw_numbers(&[], 77).unwrap();
    b.draw_numbers(&[], 77).unwrap();
    assert_eq!(a.players, b.players);
    assert_eq!(a.numbering.seed, 77);
}

#[test]
fn t_f17_a_team_round_robin_swaps_too() {
    let team = |swap: bool| {
        let mut t = Tournament::new("Team Robin".into(), System::RoundRobin, 9);
        t.change_teams(TeamChange::Enable { boards: 2 }).unwrap();
        for n in 1..=4 {
            let players = (1..=2).map(|b| Player::named(&format!("棋手{n}-{b}"), Some(2000 - n * 10 - b))).collect();
            t.change_teams(TeamChange::AddTeam { name: format!("Team{n}"), players }).unwrap();
        }
        t.cycles = 2;
        t.set_swap_last(swap).unwrap();
        for r in 0..6 {
            t.pair_next_round().unwrap();
            for board in 0..t.rounds[r].boards.len() {
                t.set_result(r, board, Some(GameResult::Draw)).unwrap();
            }
        }
        t
    };
    let (swapped, plain) = (team(true), team(false));
    assert_eq!(games(&swapped, 1), games(&plain, 2));
    assert_eq!(games(&swapped, 2), games(&plain, 1));
}

#[test]
fn t_c_162_each_cell_of_the_cross_table_shows_every_cycle() {
    let mut t = event(4, 3, true);
    play_all(&mut t);
    let html = t.report(&Request::of(List::CrossTable), Format::Html).text;
    let three = |cell: &str| cell.split(' ').count() == 3 && cell.split(' ').all(|s| ["1", "½", "0"].contains(&s));
    let cells = html.split("</td>").filter_map(|c| c.rsplit('>').next()).filter(|c| three(c)).count();
    assert_eq!(cells, 12);
}

fn double_swiss(players: u32) -> Tournament {
    let mut t = Tournament::new("Double".into(), System::Swiss, 3);
    t.add_players((1..=players).map(|n| Player { name: format!("Player{n:02}"), rating: Some(2400 - 10 * n), ..Player::default() }).collect()).unwrap();
    t.set_two_games(true).unwrap();
    t
}

#[test]
fn t06_double_swiss_plays_each_pairing_twice_with_colours_swapped() {
    let mut t = double_swiss(5);
    assert_eq!(t.rounds_planned, 6);
    for round in 0..3 {
        t.pair_next_round().unwrap();
        let (first, second) = (round * 2, round * 2 + 1);
        assert_eq!(games(&t, second), games(&t, first).iter().map(|&(w, b)| (b, w)).collect::<Vec<_>>());
        assert_eq!(t.rounds[first].byes[0].kind, ByeType::Pairing);
        assert_eq!(t.rounds[second].byes[0].kind, ByeType::Half);
        for r in [first, second] {
            for board in 0..t.rounds[r].boards.len() {
                t.set_result(r, board, Some(GameResult::Draw)).unwrap();
            }
        }
    }
    // Nobody meets twice outside the pair of games.
    let mut met: Vec<(u32, u32)> = t.rounds.iter().step_by(2).flat_map(|r| &r.boards).map(|b| (b.white.min(b.black), b.white.max(b.black))).collect();
    met.sort();
    met.dedup();
    assert_eq!(met.len(), 6);
    t.delete_last_round();
    assert_eq!(t.rounds.len(), 4);
}

#[test]
fn t_c_90_two_games_are_four_records_with_their_colours() {
    let mut t = double_swiss(4);
    t.pair_next_round().unwrap();
    // Table 1: each wins with white. Table 2: two draws.
    let (a, b) = games(&t, 0)[0];
    assert_eq!(games(&t, 1)[0], (b, a));
    t.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    t.set_result(1, 0, Some(GameResult::WhiteWins)).unwrap();
    t.set_result(0, 1, Some(GameResult::Draw)).unwrap();
    t.set_result(1, 1, Some(GameResult::Draw)).unwrap();
    assert!(t.standings().iter().all(|s| s.points == 1.0));
    assert_eq!(t.match_points(), [1, 1, 1, 1]);
    let trf = t.trf();
    let line = |n: u32| trf.lines().find(|l| l.starts_with("001") && l.contains(&format!("Player{n:02}"))).unwrap().to_owned();
    assert!(line(a).trim_end().ends_with(&format!("{b:>4} w 1  {b:>4} b 0")), "{}", line(a));
    assert!(line(b).trim_end().ends_with(&format!("{a:>4} b 0  {a:>4} w 1")), "{}", line(b));
    let back = op_core::trf::read(&trf, None).unwrap().tournament;
    assert_eq!(back.trf(), trf);
}

#[test]
fn t06_a_double_swiss_ranks_by_matches_first() {
    let mut t = double_swiss(4);
    t.pair_next_round().unwrap();
    let [(a, b), (c, d)] = [games(&t, 0)[0], games(&t, 0)[1]];
    // a takes its match by a win and a draw; c by two wins.
    for (round, board, result) in [(0, 0, GameResult::WhiteWins), (1, 0, GameResult::Draw), (0, 1, GameResult::WhiteWins), (1, 1, GameResult::BlackWins)] {
        t.set_result(round, board, Some(result)).unwrap();
    }
    let order: Vec<u32> = t.standings().iter().map(|s| s.number).collect();
    assert_eq!(order, [c, a, b, d]);
}

fn groups(players: u32, groups: u32, qualifiers: u32) -> Tournament {
    let mut t = Tournament::new("Cup".into(), System::Swiss, 1);
    t.add_players((1..=players).map(|n| Player { name: format!("Player{n:02}"), rating: Some(2400 - 10 * n), ..Player::default() }).collect()).unwrap();
    t.set_knockout(groups, qualifiers, 2).unwrap();
    t
}

/// Pairs and lets the player with the lower number win every game.
fn favourites(t: &mut Tournament) {
    t.pair_next_round().unwrap();
    let r = t.rounds.len() - 1;
    for board in 0..t.rounds[r].boards.len() {
        let b = &t.rounds[r].boards[board];
        let result = if b.white < b.black { GameResult::WhiteWins } else { GameResult::BlackWins };
        t.set_result(r, board, Some(result)).unwrap();
    }
}

#[test]
fn t_c_161_groups_follow_berger_and_cross_over() {
    let mut t = groups(16, 4, 2);
    let members = t.groups();
    assert_eq!(members[0], [1, 8, 9, 16]);
    assert_eq!(members[1], [2, 7, 10, 15]);
    let mut table = event(4, 1, false);
    play_all(&mut table);
    for r in 0..3 {
        favourites(&mut t);
        let expected: Vec<(u32, u32)> = members.iter().flat_map(|m| games(&table, r).into_iter().map(move |(w, b)| (m[w as usize - 1], m[b as usize - 1]))).collect();
        assert_eq!(games(&t, r), expected);
    }
    favourites(&mut t);
    let [a, b, c, d] = [0, 1, 2, 3].map(|g| (members[g][0], members[g][1]));
    assert_eq!(t.knockout.as_ref().unwrap().stages[0].matches, [(a.0, b.1), (b.0, a.1), (c.0, d.1), (d.0, c.1)]);
}

#[test]
fn t_c_161_a_level_group_is_decided_by_hand() {
    let mut t = groups(16, 4, 2);
    for r in 0..3 {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[r].boards.len() {
            let b = t.rounds[r].boards[board].clone();
            // In group A the first wins all and the rest draw.
            let result = if b.white == 1 { GameResult::WhiteWins } else if b.black == 1 { GameResult::BlackWins }
                else if [8, 9, 16].contains(&b.white) { GameResult::Draw }
                else if b.white < b.black { GameResult::WhiteWins } else { GameResult::BlackWins };
            t.set_result(r, board, Some(result)).unwrap();
        }
    }
    assert_eq!(t.pair_next_round(), Err(Error::GroupTie));
    // Changing the format drops the groups.
    let mut other = t.clone();
    other.rounds.clear();
    other.set_system(System::RoundRobin).unwrap();
    assert!(other.knockout.is_none());
    assert_eq!(t.rounds.len(), 3);
    t.set_group_places(0, &[1, 9, 8, 16]).unwrap();
    t.pair_next_round().unwrap();
    assert_eq!(t.knockout.as_ref().unwrap().stages[0].matches[1].1, 9);
}

#[test]
fn s16_e01_a_group_of_three_uses_the_table_for_four() {
    let mut t = groups(15, 4, 2);
    let small = t.groups().into_iter().find(|g| g.len() == 3).unwrap();
    for _ in 0..3 {
        favourites(&mut t);
    }
    for round in &t.rounds {
        assert_eq!(round.boards.iter().filter(|b| small.contains(&b.white)).count(), 1);
    }
    let played: usize = t.rounds.iter().flat_map(|r| &r.boards).filter(|b| small.contains(&b.white)).count();
    assert_eq!(played, 3);
}

#[test]
fn t05_a_tied_match_gets_a_playoff_and_the_bracket_finishes() {
    let mut t = groups(3, 0, 0);
    // Three players: the top seed has a bye.
    t.pair_next_round().unwrap();
    assert_eq!(games(&t, 0), [(2, 3)]);
    t.set_result(0, 0, Some(GameResult::Draw)).unwrap();
    t.pair_next_round().unwrap();
    assert_eq!(games(&t, 1), [(3, 2)]);
    t.set_result(1, 0, Some(GameResult::Draw)).unwrap();
    for (round, pair) in [(2, (2, 3)), (3, (3, 2)), (4, (2, 3))] {
        t.pair_next_round().unwrap();
        assert_eq!(games(&t, round), [pair]);
        // Rapid and blitz drawn; the armageddon draw goes to Black.
        t.set_result(round, 0, Some(GameResult::Draw)).unwrap();
    }
    t.pair_next_round().unwrap();
    assert_eq!(games(&t, 5), [(1, 3)]);
    t.set_result(5, 0, Some(GameResult::WhiteWins)).unwrap();
    t.pair_next_round().unwrap();
    t.set_result(6, 0, Some(GameResult::BlackWins)).unwrap();
    assert_eq!(t.pair_next_round(), Err(Error::AllRoundsPaired));
    assert_eq!(t.standings().iter().map(|s| s.number).collect::<Vec<_>>(), [1, 3, 2]);
    t.delete_last_round();
    t.delete_last_round();
    assert_eq!(t.knockout.as_ref().unwrap().stages.len(), 1);
}

#[test]
fn s16_b02_nine_players_play_nine_rounds_with_one_bye_each() {
    let mut t = event(9, 1, false);
    play_all(&mut t);
    assert_eq!(t.rounds.len(), 9);
    let mut met = std::collections::HashSet::new();
    for n in 1..=9 {
        let byes = t.rounds.iter().filter(|r| r.boards.iter().all(|b| b.white != n && b.black != n)).count();
        assert_eq!(byes, 1);
    }
    for b in t.rounds.iter().flat_map(|r| &r.boards) {
        assert!(met.insert((b.white.min(b.black), b.white.max(b.black))));
    }
    assert_eq!(met.len(), 36);
}
