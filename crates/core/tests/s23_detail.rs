//! S23 「测试明细（12-24 自查补全）」: the [R] half of each case.

mod fx;

use op_core::pgn::{Options, Problem, Row};
use op_core::{GameResult, Tournament};

/// The golden file: a score for every table of round 5 of FX-08@R5.
const GOLDEN: &str = include_str!("../../../tests/golden/s23-fx08-r5.pgn");

/// FX-02@R5 with the names of FX-08, 张三 white against 李四 in round 5, and
/// table 12 of that round drawn.
fn fx08_r5() -> Tournament {
    let mut t = fx::fx02_at(5);
    for (p, named) in t.players.iter_mut().zip(fx::fx08().players) {
        (p.name, p.latin_name) = (named.name, named.latin_name);
    }
    let game = t.rounds[4].boards.iter().find(|b| b.white == 1 || b.black == 1).unwrap();
    for (number, name, latin) in [(game.white, "张三", "Zhang, San"), (game.black, "李四", "Li, Si")] {
        let at = number as usize - 1;
        let from = t.players.iter().position(|p| p.name == name).unwrap();
        let other = (t.players[at].name.clone(), t.players[at].latin_name.clone());
        (t.players[from].name, t.players[from].latin_name) = other;
        (t.players[at].name, t.players[at].latin_name) = (name.into(), latin.into());
    }
    t.set_result(4, 11, Some(GameResult::Draw)).unwrap();
    t
}

/// 24 moves of knights going out and home.
fn moves() -> String {
    (1..=24).map(|n| if n % 2 == 1 { format!("{n}. Nf3 Nf6") } else { format!("{n}. Ng1 Ng8") }).collect::<Vec<_>>().join(" ")
}

fn score(round: &str, white: &str, black: &str, result: &str, moves: &str) -> String {
    format!("[Round \"{round}\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n[Result \"{result}\"]\n\n{moves} {result}\n\n")
}

fn golden(t: &Tournament) -> String {
    let round = &t.rounds[4];
    round
        .boards
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let name = |n: u32| t.players[n as usize - 1].name.as_str();
            let result = match b.result.unwrap() {
                GameResult::WhiteWins => "1-0",
                GameResult::BlackWins => "0-1",
                _ => "1/2-1/2",
            };
            score(&format!("5.{}", round.board_number(i)), name(b.white), name(b.black), result, &moves())
        })
        .collect()
}

/// The golden score of table `table`.
fn of_table(table: u32) -> String {
    let tag = format!("[Round \"5.{table}\"]");
    let from = GOLDEN.find(&tag).unwrap();
    let rest = &GOLDEN[from..];
    rest[..rest[1..].find("[Round ").map_or(rest.len(), |end| end + 1)].to_owned()
}

fn zhang_table(t: &Tournament) -> u32 {
    let i = t.rounds[4].boards.iter().position(|b| t.players[b.white as usize - 1].name == "张三").unwrap();
    t.rounds[4].board_number(i)
}

fn preview(t: &Tournament, text: &str) -> Vec<Row> {
    t.pgn_preview(text, &Options::default()).unwrap()
}

#[test]
fn s23_the_golden_file_is_the_scores_of_round_5() {
    let t = fx08_r5();
    assert_eq!(GOLDEN, golden(&t));
    let rows = preview(&t, GOLDEN);
    assert!(rows.len() == 20 && rows.iter().all(|r| r.import && r.problems.is_empty()), "{rows:?}");
}

#[test]
fn s23_e01_white_and_black_the_other_way_round_is_told() {
    let t = fx08_r5();
    let game = of_table(zhang_table(&t)).replace("White \"张三\"", "White \"李四x\"").replace("Black \"李四\"", "Black \"张三\"").replace("李四x", "李四");
    let row = &preview(&t, &game)[0];
    assert_eq!(row.problems.first(), Some(&Problem::Colours));
    assert_eq!(row.at.unwrap().0, 4);
    assert!(!row.import);
}

#[test]
fn s23_e02_a_result_that_differs_is_told_and_the_recorded_one_kept() {
    let mut t = fx08_r5();
    let game = of_table(12).replace("1/2-1/2", "1-0");
    let row = &preview(&t, &game)[0];
    assert_eq!((row.table, &row.problems[..]), (Some(12), &[Problem::Result { recorded: "1/2-1/2".into() }][..]));
    t.pgn_import(&game, &Options::default()).unwrap();
    assert_eq!(t.rounds[4].boards[11].result, Some(GameResult::Draw));
}

#[test]
fn s23_e03_a_round_tag_of_4_for_a_game_of_round_5_is_told() {
    let t = fx08_r5();
    let table = zhang_table(&t);
    let game = of_table(table).replace(&format!("\"5.{table}\""), "\"4\"");
    let row = &preview(&t, &game)[0];
    assert_eq!((row.at.unwrap().0, &row.problems[..]), (4, &[Problem::Round { tagged: 4 }][..]));
}

#[test]
fn s23_e04_names_that_meet_nowhere_find_no_game() {
    let t = fx08_r5();
    let row = &preview(&t, &score("5", "Wang Wei", "Li Si", "1-0", "1. e4"))[0];
    assert_eq!((row.at, &row.problems[..], row.import), (None, &[Problem::NoGame][..], false));
    assert_eq!((row.white.as_str(), row.black.as_str()), ("Wang Wei", "Li Si"));
}

#[test]
fn s23_e05_an_illegal_23rd_move_is_told_and_the_game_not_taken() {
    let mut t = fx08_r5();
    let table = zhang_table(&t);
    let game = of_table(table).replace("23. Nf3", "23. Nxe5");
    let row = &preview(&t, &game)[0];
    assert_eq!(row.problems, [Problem::Illegal { number: 23, white: true, san: "Nxe5".into() }]);
    assert!(!row.import);
    t.pgn_import(&game, &Options::default()).unwrap();
    assert!(t.rounds[4].games.is_empty());
}

#[test]
fn s23_b01_an_empty_file_has_no_games_and_a_file_of_one_game_gives_one() {
    let mut t = fx08_r5();
    for empty in ["", "\r\n\r\n", "\u{feff}\n"] {
        assert!(preview(&t, empty).is_empty());
        t.pgn_import(empty, &Options::default()).unwrap();
    }
    assert!(t.rounds[4].games.is_empty());
    t.pgn_import(&of_table(1), &Options::default()).unwrap();
    assert_eq!(t.rounds[4].games.len(), 1);
}
