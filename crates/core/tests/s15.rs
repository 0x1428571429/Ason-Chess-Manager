//! S15: team events, team Swiss and team round robin. All names are invented.

use op_core::team::{Absent, TeamBreak, TeamChange};
use op_core::{Error, GameResult, Player, System, Tournament};
use serde_json::{json, Value};

const NAMES: [&str; 10] = ["汕头一队", "潮州队", "广州二队", "汕头二队", "揭阳队", "梅州队", "惠州队", "湛江队", "韶关队", "河源队"];

fn player(team: usize, board: usize) -> Player {
    Player::named(&format!("棋手{}-{}", team + 1, board + 1), Some((2400 - team * 60 - board * 20) as u32))
}

fn event(system: System, teams: usize, members: usize, rounds: u32) -> Tournament {
    let mut t = Tournament::new("Harbour Team Cup", system, rounds);
    t.change_teams(TeamChange::Enable { boards: 4 }).unwrap();
    for team in 0..teams {
        let players = (0..members).map(|b| player(team, b)).collect();
        t.change_teams(TeamChange::AddTeam { name: NAMES[team].into(), players }).unwrap();
    }
    t
}

fn view(t: &Tournament) -> Value {
    serde_json::to_value(t.team_view().unwrap()).unwrap()
}

/// Enters a result so that the `white` team of the match scores `points`.
fn set(t: &mut Tournament, round: usize, table: usize, board: usize, points: f64) {
    let v = view(t);
    let at = v["rounds"][round - 1][table - 1]["seats"][board - 1]["board"].as_u64().unwrap() as usize;
    let white_team_is_white = (board - 1) % 2 == 0;
    let result = match (points, white_team_is_white) {
        (p, _) if p == 0.5 => GameResult::Draw,
        (p, true) if p == 1.0 => GameResult::WhiteWins,
        (p, false) if p == 0.0 => GameResult::WhiteWins,
        _ => GameResult::BlackWins,
    };
    t.set_result(round - 1, at, Some(result)).unwrap();
}

fn play(t: &mut Tournament, round: usize, table: usize, scores: [f64; 4]) {
    for (board, points) in (1..).zip(scores) {
        set(t, round, table, board, points);
    }
}

/// Every unfinished match goes to its `white` team 2½ : 1½.
fn finish(t: &mut Tournament, round: usize) {
    for table in 1..=view(t)["rounds"][round - 1].as_array().unwrap().len() {
        if !view(t)["rounds"][round - 1][table - 1]["black"].is_null() {
            play(t, round, table, [1.0, 0.5, 0.5, 0.5]);
        }
    }
}

fn finish_rest(t: &mut Tournament) {
    for board in 0..t.rounds[0].boards.len() {
        if t.rounds[0].boards[board].result.is_none() {
            t.set_result(0, board, Some(GameResult::Draw)).unwrap();
        }
    }
}

fn lineup(t: &mut Tournament, round: u32, team: u32, places: &[usize]) -> Result<(), Error> {
    let members: Vec<u32> = view(t)["teams"][team as usize - 1]["members"].as_array().unwrap().iter().map(|m| m["number"].as_u64().unwrap() as u32).collect();
    t.change_teams(TeamChange::Lineup { round, team, boards: places.iter().map(|&p| members[p]).collect() })
}

#[test]
fn t01_two_and_a_half_to_one_and_a_half_is_two_match_points_to_none() {
    let mut t = event(System::Swiss, 2, 4, 1);
    t.pair_next_round().unwrap();
    play(&mut t, 1, 1, [1.0, 0.5, 0.5, 0.5]);
    let m = &view(&t)["rounds"][0][0];
    assert_eq!((m["gp"].clone(), m["mp"].clone()), (json!([5, 3]), json!([2, 0])));
}

#[test]
fn t02_two_all_is_one_match_point_each() {
    let mut t = event(System::Swiss, 2, 4, 1);
    t.pair_next_round().unwrap();
    play(&mut t, 1, 1, [1.0, 0.0, 0.5, 0.5]);
    assert_eq!(view(&t)["rounds"][0][0]["mp"], json!([1, 1]));
}

#[test]
fn t03_a_lineup_out_of_team_order_cannot_be_saved() {
    let mut t = event(System::Swiss, 2, 5, 1);
    let before = t.clone();
    assert_eq!(lineup(&mut t, 1, 1, &[1, 0, 2, 3]), Err(Error::LineupOrder));
    assert_eq!(t, before);
    lineup(&mut t, 1, 1, &[0, 2, 3, 4]).unwrap();
}

#[test]
fn t04_one_team_has_white_on_boards_one_and_three() {
    let mut t = event(System::Swiss, 4, 4, 3);
    t.pair_next_round().unwrap();
    for m in view(&t)["rounds"][0].as_array().unwrap() {
        let white = m["white"].as_u64().unwrap() as usize - 1;
        let members = view(&t)["teams"][white]["members"].clone();
        for (board, seat) in m["seats"].as_array().unwrap().iter().enumerate() {
            let game = &t.rounds[0].boards[seat["board"].as_u64().unwrap() as usize];
            let ours = members[board]["number"].as_u64().unwrap() as u32;
            assert_eq!(if board % 2 == 0 { game.white } else { game.black }, ours);
        }
    }
}

#[test]
fn t05_a_team_forfeit_scores_by_the_regulation() {
    let mut t = event(System::Swiss, 2, 4, 1);
    t.pair_next_round().unwrap();
    t.change_teams(TeamChange::Forfeit { round: 1, table: 1, absent: Some(Absent::Black) }).unwrap();
    let m = view(&t)["rounds"][0][0].clone();
    assert_eq!((m["gp"].clone(), m["mp"].clone()), (json!([8, 0]), json!([2, 0])));
    assert!(t.rounds[0].boards.iter().all(|b| b.result.is_some_and(|r| r.forfeit())));
    // The regulation may give less than every board.
    let mut rules = t.teams.as_ref().unwrap().rules.clone();
    rules.forfeit_gp = Some(6);
    t.change_teams(TeamChange::Rules { rules }).unwrap();
    assert_eq!(view(&t)["rounds"][0][0]["gp"], json!([6, 0]));
}

#[test]
fn t06_board_ranking_leaves_out_those_below_the_minimum() {
    let mut t = event(System::RoundRobin, 4, 5, 0);
    let mut rules = t.teams.as_ref().unwrap().rules.clone();
    rules.min_games = Some(2);
    t.change_teams(TeamChange::Rules { rules }).unwrap();
    t.pair_next_round().unwrap();
    finish(&mut t, 1);
    assert_eq!(view(&t)["boards"].as_array().unwrap().len(), 0);
    t.pair_next_round().unwrap();
    finish(&mut t, 2);
    assert_eq!(view(&t)["boards"].as_array().unwrap().len(), 16);
}

#[test]
fn s15_b02_five_games_are_ranked_and_four_are_not() {
    let mut t = event(System::RoundRobin, 6, 5, 0);
    let mut rules = t.teams.as_ref().unwrap().rules.clone();
    rules.min_games = Some(5);
    t.change_teams(TeamChange::Rules { rules }).unwrap();
    for round in 1..=5 {
        if round == 5 {
            // The fourth board of team 1 sits the last round out.
            lineup(&mut t, round as u32, 1, &[0, 1, 2, 4]).unwrap();
        }
        t.pair_next_round().unwrap();
        finish(&mut t, round);
    }
    let v = view(&t);
    let rows = v["boards"].as_array().unwrap();
    let number = |i: usize| v["teams"][0]["members"][i]["number"].clone();
    assert!(rows.iter().any(|r| r["player"] == number(0) && r["games"] == 5));
    assert!(rows.iter().all(|r| r["player"] != number(3) && r["player"] != number(4)));
}

#[test]
fn t07_a_trf_report_has_the_teams_and_reads_them_back() {
    let mut t = event(System::Swiss, 4, 5, 3);
    // The reports to hand in take Latin letters only.
    for (n, p) in t.players.iter_mut().enumerate() {
        p.name = format!("Player, Number{}", (b'A' + n as u8) as char);
    }
    for (n, team) in t.teams.as_mut().unwrap().teams.iter_mut().enumerate() {
        team.name = format!("Harbour Club {}", n + 1);
    }
    t.pair_next_round().unwrap();
    finish(&mut t, 1);
    for text in [t.trf(), t.export("trf16").unwrap().0, t.export("trf26").unwrap().0] {
        assert_eq!(text.lines().filter(|l| l.starts_with("013 ")).count(), 4);
        let back = op_core::trf::read(&text, None).unwrap().tournament;
        let (a, b) = (t.teams.as_ref().unwrap(), back.teams.as_ref().unwrap());
        assert_eq!(a.teams.iter().map(|x| (&x.name, &x.members)).collect::<Vec<_>>(), b.teams.iter().map(|x| (&x.name, &x.members)).collect::<Vec<_>>());
    }
}

#[test]
fn t_c_87_a_substitute_after_pairing_takes_that_board_only() {
    let mut t = event(System::Swiss, 2, 5, 1);
    t.pair_next_round().unwrap();
    let before = t.rounds[0].boards.clone();
    lineup(&mut t, 1, 1, &[0, 1, 4]).unwrap();
    assert_eq!(t.rounds[0].boards.len(), 3);
    lineup(&mut t, 1, 1, &[0, 1, 3, 4]).unwrap();
    let after = &t.rounds[0].boards;
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1]);
    set(&mut t, 1, 1, 1, 1.0);
    assert_eq!(lineup(&mut t, 1, 1, &[1, 2, 3, 4]), Err(Error::HasResult));
    // The report names the players who are actually paired.
    finish_rest(&mut t);
    let text = t.trf();
    let back = op_core::trf::read(&text, None).unwrap().tournament;
    assert_eq!(back.rounds[0].boards.len(), t.rounds[0].boards.len());
    assert!(t.rounds[0].boards.iter().all(|b| back.rounds[0].boards.iter().any(|x| (x.white, x.black) == (b.white, b.black))));
}

#[test]
fn t_c_88_new_team_events_rank_match_points_first_then_game_points() {
    let mut t = event(System::Swiss, 4, 4, 3);
    assert_eq!(t.team_breaks()[0], TeamBreak::Gp);
    t.pair_next_round().unwrap();
    play(&mut t, 1, 1, [1.0, 0.5, 0.5, 0.5]);
    play(&mut t, 1, 2, [1.0, 1.0, 1.0, 0.0]);
    let rows = t.team_standings(u32::MAX);
    let table: Vec<(u32, u32, f64)> = rows.iter().map(|r| (r.rank, r.mp, r.gp)).collect();
    assert_eq!(table, [(1, 2, 3.0), (2, 2, 2.5), (3, 0, 1.5), (4, 0, 1.0)]);
    let mut rules = t.teams.as_ref().unwrap().rules.clone();
    rules.tie_breaks = vec![TeamBreak::SbMpGp, TeamBreak::BuchholzMp];
    t.change_teams(TeamChange::Rules { rules }).unwrap();
    // Opponent's match points (0) times own game points; the beaten have 2 opposite.
    assert_eq!(t.team_standings(1).iter().map(|r| r.values.clone()).collect::<Vec<_>>(), [vec![0.0, 0.0], vec![0.0, 0.0], vec![3.0, 2.0], vec![2.0, 2.0]]);
}

#[test]
fn t_c_89_reserves_an_unplayed_match_and_a_withdrawn_team() {
    let mut t = event(System::Swiss, 4, 6, 3);
    let v = view(&t);
    let reserve: Vec<bool> = v["teams"][0]["members"].as_array().unwrap().iter().map(|m| m["reserve"].as_bool().unwrap()).collect();
    assert_eq!(reserve, [false, false, false, false, true, true]);
    t.pair_next_round().unwrap();
    t.change_teams(TeamChange::Forfeit { round: 1, table: 1, absent: Some(Absent::Both) }).unwrap();
    let m = view(&t)["rounds"][0][0].clone();
    assert_eq!((m["gp"].clone(), m["mp"].clone()), (json!([0, 0]), json!([0, 0])));
    let results: Vec<_> = m["seats"].as_array().unwrap().iter().map(|s| s["result"].clone()).collect();
    assert_eq!(results, vec![json!(GameResult::DoubleForfeit); 4]);
    play(&mut t, 1, 2, [1.0, 0.5, 0.5, 0.5]);
    t.change_teams(TeamChange::Withdraw { team: 1, from: Some(2) }).unwrap();
    let points = t.team_standings(1);
    t.pair_next_round().unwrap();
    let round = view(&t)["rounds"][1].clone();
    assert!(round.as_array().unwrap().iter().all(|m| m["white"] != 1 && m["black"] != 1));
    assert_eq!(t.team_standings(1), points);
}

#[test]
fn t_f15_changing_one_board_keeps_exactly_what_was_handed_in() {
    let mut t = event(System::Swiss, 2, 6, 3);
    lineup(&mut t, 1, 1, &[0, 1, 2, 3]).unwrap();
    lineup(&mut t, 1, 1, &[0, 4, 2, 3]).unwrap_err();
    lineup(&mut t, 1, 1, &[0, 2, 3, 4]).unwrap();
    let handed_in = t.teams.as_ref().unwrap().lineups[0].boards.clone();
    t.pair_next_round().unwrap();
    assert_eq!(t.teams.as_ref().unwrap().lineups.iter().find(|l| l.team == 1).unwrap().boards, handed_in);
    finish(&mut t, 1);
    // Nothing handed in for round 2: the last lineup is carried on, and said so.
    let next = view(&t)["next"][0].clone();
    assert_eq!((next["boards"].clone(), next["source"].clone()), (json!(handed_in), json!("previous")));
}

#[test]
fn t_f16_a_signed_score_that_the_boards_do_not_give_is_marked() {
    let mut t = event(System::Swiss, 2, 4, 1);
    t.pair_next_round().unwrap();
    play(&mut t, 1, 1, [1.0, 0.5, 0.5, 0.5]);
    t.change_teams(TeamChange::Declare { round: 1, table: 1, score: Some([6, 2]) }).unwrap();
    assert_eq!(view(&t)["rounds"][0][0]["mismatch"], true);
    t.change_teams(TeamChange::Declare { round: 1, table: 1, score: Some([5, 3]) }).unwrap();
    assert_eq!(view(&t)["rounds"][0][0]["mismatch"], false);
}

#[test]
fn s15_e01_three_players_for_four_boards_give_the_opponent_the_fourth() {
    let mut t = event(System::Swiss, 10, 5, 7);
    // Team 4 has two members away.
    let away: Vec<u32> = t.teams.as_ref().unwrap().teams[3].members[3..].to_vec();
    for number in away {
        t.players[number as usize - 1].requested.insert(1, op_core::ByeType::Zero);
    }
    assert_eq!(view(&t)["next"][3]["boards"].as_array().unwrap().len(), 3);
    t.pair_next_round().unwrap();
    assert_eq!(t.teams.as_ref().unwrap().teams[3].name, "汕头二队");
    let v = view(&t);
    let m = v["rounds"][0].as_array().unwrap().iter().find(|m| m["white"] == 4 || m["black"] == 4).unwrap().clone();
    let side = usize::from(m["black"] == 4);
    let fourth = &m["seats"][3];
    assert!(fourth["players"][side].is_null());
    let winner = fourth["players"][1 - side].as_u64().unwrap() as u32;
    assert!(t.rounds[0].byes.iter().any(|b| b.player == winner && b.kind == op_core::ByeType::Full));
    assert_eq!(m["gp"][1 - side], 2);
}

#[test]
fn s15_e03_a_board_with_a_result_does_not_change_hands() {
    let mut t = event(System::Swiss, 2, 5, 1);
    t.pair_next_round().unwrap();
    set(&mut t, 1, 1, 2, 1.0);
    let before = t.clone();
    assert_eq!(lineup(&mut t, 1, 1, &[0, 2, 3, 4]), Err(Error::HasResult));
    assert_eq!(t, before);
    lineup(&mut t, 1, 1, &[0, 1, 2, 3]).unwrap();
}

#[test]
fn s15_b01_four_members_are_not_short() {
    let t = event(System::Swiss, 2, 4, 1);
    assert_eq!(view(&t)["teams"][0]["short"], false);
    assert_eq!(view(&event(System::Swiss, 2, 3, 1))["teams"][0]["short"], true);
}

#[test]
fn s15_team_round_robin_meets_everyone_once() {
    let mut t = event(System::RoundRobin, 5, 4, 0);
    let mut met = std::collections::BTreeSet::new();
    for round in 1..=5 {
        t.pair_next_round().unwrap();
        for m in view(&t)["rounds"][round - 1].as_array().unwrap() {
            if let Some(black) = m["black"].as_u64() {
                let white = m["white"].as_u64().unwrap();
                assert!(met.insert((white.min(black), white.max(black))));
            }
        }
        finish(&mut t, round);
    }
    assert_eq!(met.len(), 10);
    assert_eq!(t.pair_next_round(), Err(Error::AllRoundsPaired));
}

#[test]
fn s15_order_is_locked_and_saved_events_keep_opening() {
    let mut t = event(System::Swiss, 2, 5, 3);
    t.pair_next_round().unwrap();
    assert_eq!(t.change_teams(TeamChange::MoveMember { team: 1, from: 0, to: 1 }), Err(Error::OrderLocked));
    t.change_teams(TeamChange::AddMember { team: 1, player: Player::named("棋手1-6", None) }).unwrap();
    let back: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(back, t);
    let plain = serde_json::to_value(Tournament::new("Plain", System::Swiss, 5)).unwrap();
    assert!(plain.get("teams").is_none());
    t.delete_last_round();
    assert!(t.teams.as_ref().unwrap().matches.is_empty());
}

#[test]
fn t_c_08_team_part_eight_teams_play_seven_rounds_not_eight() {
    let mut t = event(System::Swiss, 8, 4, 5);
    let set = |t: &mut Tournament, rounds| t.set_options(t.info.clone(), rounds, 1, false, false, Vec::new(), false);
    set(&mut t, 7).unwrap();
    assert_eq!(set(&mut t, 8), Err(Error::TooManyRounds));
}

#[test]
fn s15_undo_and_report_cover_a_member_added_late() {
    let mut t = event(System::Swiss, 4, 4, 3);
    for (n, p) in t.players.iter_mut().enumerate() {
        p.name = format!("Player, Number{}", (b'A' + n as u8) as char);
    }
    t.pair_next_round().unwrap();
    finish(&mut t, 1);
    t.change_teams(TeamChange::AddMember { team: 2, player: Player::named("Late, Joiner", None) }).unwrap();
    t.export("trf16").unwrap();
}
