//! PGN game scores (S23): T01–T06, T-C-157 and T-C-158.

use std::time::{Duration, Instant};

use op_core::pgn::{Choice, Options, Problem, Row};
use op_core::{GameResult, Player, System, Tournament};

const ANNOTATED: &str = include_str!("fixtures/annotated.pgn");

/// FX-02@R5: forty players from 2400 down in steps of twenty, five rounds
/// played, the higher rated winning except on every third board.
fn fx02() -> Tournament {
    let mut t = Tournament::new("Open", System::Swiss, 9);
    let players = (1..=40)
        .map(|n| Player { fide_id: Some(8_600_000 + n), ..Player::named(&format!("Player{n:02}"), Some(2420 - 20 * n as u32)) })
        .collect();
    t.add_players(players).unwrap();
    for round in 0..5 {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            let result = [GameResult::WhiteWins, GameResult::BlackWins, GameResult::Draw][board % 3];
            t.set_result(round, board, Some(result)).unwrap();
        }
    }
    t
}

fn names(t: &Tournament, round: usize, board: usize) -> (String, String) {
    let b = &t.rounds[round].boards[board];
    let name = |n: u32| t.players[n as usize - 1].name.clone();
    (name(b.white), name(b.black))
}

fn score(round: &str, white: &str, black: &str, result: &str, moves: &str) -> String {
    format!("[Round \"{round}\"]\n[White \"{white}\"]\n[Black \"{black}\"]\n[Result \"{result}\"]\n\n{moves} {result}\n\n")
}

fn preview(t: &Tournament, text: &str) -> Vec<Row> {
    t.pgn_preview(text, &Options::default()).unwrap()
}

fn lenient() -> Options {
    Options { lenient: true, ..Options::default() }
}

fn choose(number: usize, choice: Choice) -> Options {
    Options { choices: [(number, choice)].into(), ..Options::default() }
}

#[test]
fn t01_round_6_12_goes_to_round_6_board_12() {
    let mut t = fx02();
    t.pair_next_round().unwrap();
    let (white, black) = names(&t, 5, 11);
    for game in [score("6.12", &white, &black, "*", "1. e4"), score("6.12", "?", "?", "*", "1. e4")] {
        let row = &preview(&t, &game)[0];
        assert_eq!((row.at, row.table, row.import), (Some((5, 11)), Some(12), true), "{:?}", row.problems);
    }
    t.pgn_import(&score("6.12", &white, &black, "*", "1. e4"), &Options::default()).unwrap();
    assert!(t.rounds[5].game(11).unwrap().pgn.contains("1. e4"));
    assert_eq!(t.rounds[5].boards[11].result, None);
}

#[test]
fn t02_without_a_round_tag_the_names_find_the_board() {
    let t = fx02();
    let (white, black) = names(&t, 2, 3);
    let row = &preview(&t, &format!("[White \"{white}\"]\n[Black \"{black}\"]\n\n1. d4 *"))[0];
    assert_eq!((row.at, row.import), (Some((2, 3)), true), "{:?}", row.problems);
    // The FIDE ID comes before the name.
    let id = |n: &str| 8_600_000 + n[6..].parse::<u64>().unwrap();
    let by_id = format!("[White \"X\"]\n[Black \"Y\"]\n[WhiteFideId \"{}\"]\n[BlackFideId \"{}\"]\n\n*", id(&white), id(&black));
    assert_eq!(preview(&t, &by_id)[0].at, Some((2, 3)));
    // Someone else's ID under the right name is someone else.
    let other = format!("[White \"{white}\"]\n[Black \"{black}\"]\n[WhiteFideId \"1\"]\n\n*");
    assert_eq!(preview(&t, &other)[0].problems, [Problem::NoGame]);
}

#[test]
fn t03_pinyin_finds_players_with_chinese_names() {
    let mut t = Tournament::new("Open", System::Swiss, 3);
    t.add_players(["张三", "李四", "欧阳明", "王小明"].map(|n| Player::named(n, None)).to_vec()).unwrap();
    t.pair_next_round().unwrap();
    let latin = |name: &str| match name {
        "张三" => "Zhang San",
        "李四" => "Li, Si",
        "欧阳明" => "Ouyang Ming",
        _ => "Wang Xiaoming",
    };
    for board in 0..2 {
        let (white, black) = names(&t, 0, board);
        let row = &preview(&t, &score("1", latin(&white), latin(&black), "*", ""))[0];
        assert_eq!((row.at, row.import, row.problems.len()), (Some((0, board)), true, 0), "{:?}", row.problems);
    }
    // Written the other way round, in small letters or apart: only leniently,
    // and then the arbiter is asked.
    let (white, black) = names(&t, 0, 0);
    let variant = |name: &str| match name {
        "王小明" => "Xiao Ming Wang".to_owned(),
        other => latin(other).replace(',', "").split(' ').rev().collect::<Vec<_>>().join(" ").to_lowercase(),
    };
    let game = score("1", &variant(&white), &variant(&black), "*", "");
    assert_eq!(preview(&t, &game)[0].problems, [Problem::NoGame]);
    let row = &t.pgn_preview(&game, &lenient()).unwrap()[0];
    assert_eq!((row.problems.as_slice(), row.import), ([Problem::Variant].as_slice(), false));
    let confirmed = Options { lenient: true, ..choose(0, Choice { confirm: true, ..Choice::default() }) };
    assert!(t.pgn_preview(&game, &confirmed).unwrap()[0].import);
}

#[test]
fn t04_a_recorded_result_is_kept_and_the_difference_marked() {
    let mut t = fx02();
    let (white, black) = names(&t, 4, 2);
    assert_eq!(t.rounds[4].boards[2].result, Some(GameResult::Draw));
    let game = score("5.3", &white, &black, "1-0", "1. e4");
    assert_eq!(preview(&t, &game)[0].problems, [Problem::Result { recorded: "1/2-1/2".into() }]);
    t.pgn_import(&game, &Options::default()).unwrap();
    assert_eq!(t.rounds[4].boards[2].result, Some(GameResult::Draw));
    assert_eq!(t.rounds[4].game(2).unwrap().result, "1-0");
    // Only the arbiter changes it.
    t.pgn_import(&game, &choose(0, Choice { take_result: true, ..Choice::default() })).unwrap();
    assert_eq!(t.rounds[4].boards[2].result, Some(GameResult::WhiteWins));
}

#[test]
fn results_of_the_file_fill_only_empty_boards_and_only_when_asked() {
    let mut t = fx02();
    t.pair_next_round().unwrap();
    let (white, black) = names(&t, 5, 0);
    let game = score("6.1", &white, &black, "0-1", "1. c4");
    t.pgn_import(&game, &Options::default()).unwrap();
    assert_eq!(t.rounds[5].boards[0].result, None);
    t.pgn_import(&game, &Options { fill_results: true, ..Options::default() }).unwrap();
    assert_eq!(t.rounds[5].boards[0].result, Some(GameResult::BlackWins));
}

#[test]
fn t05_export_and_import_change_neither_moves_nor_tags() {
    let mut t = fx02();
    let mut file = String::new();
    for board in 0..4 {
        let (white, black) = names(&t, 0, board);
        file += &score(&format!("1.{}", board + 1), &white, &black, "*", "1. e4 {sharp} e5 (1... c5 $6) 2. Nf3");
    }
    // The same file saved with CRLF, as Windows does, stores the same scores.
    let mut crlf = t.clone();
    crlf.pgn_import(&file.replace('\n', "\r\n"), &Options::default()).unwrap();
    t.pgn_import(&file, &Options::default()).unwrap();
    assert_eq!((0..3).map(|b| &crlf.rounds[0].game(b).unwrap().pgn).collect::<Vec<_>>(), (0..3).map(|b| &t.rounds[0].game(b).unwrap().pgn).collect::<Vec<_>>());
    let out = t.pgn(Some(0), false, false);
    let mut again = fx02();
    again.pgn_import(&out, &Options::default()).unwrap();
    for board in 0..4 {
        assert_eq!(again.rounds[0].game(board).unwrap().pgn, t.rounds[0].game(board).unwrap().pgn);
    }
    assert_eq!(again.pgn(Some(0), false, false), out);
}

#[test]
fn an_export_has_the_tags_of_the_event() {
    let mut t = fx02();
    t.info.city = "Shanghai".into();
    t.info.start_date = "2026-12-24".into();
    t.info.time_control = "5400+30".into();
    t.players[0].title = "FM".into();
    t.set_result(0, 1, Some(GameResult::BlackForfeitWin)).unwrap();
    let out = t.pgn(Some(0), false, false);
    let (white, black) = names(&t, 0, 0);
    let first = out.split("\n\n").next().unwrap();
    for tag in [
        "Event \"Open\"", "Site \"Shanghai\"", "Date \"2026.12.24\"", "Round \"1.1\"", "Result \"1-0\"", "EventDate \"2026.12.24\"",
        "TimeControl \"5400+30\"", "WhiteElo \"", "BlackElo \"", "WhiteFideId \"86000", "BlackFideId \"86000", "WhiteTitle \"FM\"",
        &format!("White \"{white}\""), &format!("Black \"{black}\""),
    ] {
        assert!(first.contains(&format!("[{tag}")), "{tag} in {first}");
    }
    // A forfeit was not played: left out unless asked for.
    assert_eq!(out.matches("[Event ").count(), 19);
    assert_eq!(t.pgn(Some(0), true, false).matches("[Event ").count(), 20);
    assert_eq!(t.pgn(None, true, false).matches("[Event ").count(), 100);
    // The saved export: by round, with forfeits.
    assert_eq!(t.export("pgn:1+forfeits").unwrap(), (t.pgn(Some(0), true, false), "pgn"));
    assert_eq!(t.export("pgn").unwrap().0, t.pgn(None, false, false));
}

#[test]
fn t06_an_illegal_move_is_reported_with_its_number() {
    let t = fx02();
    let (white, black) = names(&t, 4, 0);
    let game = score("5.1", &white, &black, "1-0", "1. e4 e5 2. Nf3 Nc6 3. Nxe7");
    let row = &preview(&t, &game)[0];
    assert_eq!(row.problems, [Problem::Illegal { number: 3, white: true, san: "Nxe7".into() }]);
    assert!(!row.import);
    // Inside a variation too.
    let inside = score("5.1", &white, &black, "1-0", "1. e4 (1. d4 d5 2. Ke3) e5");
    assert_eq!(preview(&t, &inside)[0].problems, [Problem::Illegal { number: 2, white: true, san: "Ke3".into() }]);
    // Its tags and result can still be taken, without the moves.
    let mut t = t;
    t.pgn_import(&game, &choose(0, Choice { tags_only: true, ..Choice::default() })).unwrap();
    let stored = t.rounds[4].game(0).unwrap().pgn.clone();
    assert!(stored.contains("[Result \"1-0\"]") && !stored.contains("e4"), "{stored}");
}

#[test]
fn t_c_157_annotated_games_keep_everything() {
    let mut t = fx02();
    // The fixture's games, on three boards of round 1 whoever sits there.
    // A checkout on Windows may hand the fixture over with CRLF line ends.
    let mut file = ANNOTATED.replace("\r\n", "\n");
    for (board, (white, black)) in [("Player01", "Player21"), ("Player22", "Player02"), ("Player03", "Player23")].iter().enumerate() {
        let (w, b) = names(&t, 0, board);
        file = file.replace(&format!("\"{white}\""), &format!("\"W{board}\"")).replace(&format!("\"{black}\""), &format!("\"B{board}\""));
        file = file.replace(&format!("\"W{board}\""), &format!("\"{w}\"")).replace(&format!("\"B{board}\""), &format!("\"{b}\""));
    }
    t.players.iter_mut().for_each(|p| p.fide_id = None);
    for row in preview(&t, &file) {
        assert!(row.import, "{:?}", row.problems);
    }
    // The same file saved with CRLF, as Windows does, stores the same scores.
    let mut crlf = t.clone();
    crlf.pgn_import(&file.replace('\n', "\r\n"), &Options::default()).unwrap();
    t.pgn_import(&file, &Options::default()).unwrap();
    assert_eq!((0..3).map(|b| &crlf.rounds[0].game(b).unwrap().pgn).collect::<Vec<_>>(), (0..3).map(|b| &t.rounds[0].game(b).unwrap().pgn).collect::<Vec<_>>());
    let out: String = (0..3).map(|b| format!("{}\n\n", t.rounds[0].game(b).unwrap().pgn)).collect();
    assert_eq!(out, format!("{}\n\n", file.trim()));
    assert!(t.pgn(Some(0), false, false).starts_with(&out));
    let third = t.pgn_replay(0, 2).unwrap();
    assert_eq!(third.start.as_deref(), Some("4k3/1P6/8/3pP3/8/8/8/R3K2R w KQ d6 0 20"));
    assert_eq!(third.line.iter().map(|p| p.1.as_str()).collect::<Vec<_>>(), ["e5d6", "e8f7", "e1c1", "f7e6", "b7b8q"]);
    assert_eq!(t.pgn_replay(0, 0).unwrap().line.len(), 16);
}

#[test]
fn t_c_157_five_diagnoses_and_no_result_changed() {
    let t = fx02();
    let recorded: Vec<_> = t.rounds.iter().flat_map(|r| r.boards.iter().map(|b| b.result)).collect();
    let pair = |b| names(&t, 4, b);
    let ((w0, b0), (w1, b1), (w2, b2), (w3, b3)) = (pair(0), pair(1), pair(2), pair(3));
    let file = [
        score("5.1", &b0, &w0, "1-0", "1. e4"),                 // colours
        score("5.2", &w1, &b1, "1-0", "1. e4"),                 // result: 0-1 recorded
        score("4.3", &w2, &b2, "1/2-1/2", "1. e4"),             // round
        score("5.9", "Wang Wei", "Li Si", "1-0", "1. e4"),      // no such game
        score("5.4", &w3, &b3, "1-0", "1. e4 e5 2. Ke3"),       // illegal
    ]
    .concat();
    let rows = preview(&t, &file);
    let problems: Vec<_> = rows.iter().map(|r| r.problems.clone()).collect();
    assert_eq!(
        problems,
        [
            vec![Problem::Colours],
            vec![Problem::Result { recorded: "0-1".into() }],
            vec![Problem::Round { tagged: 4 }],
            vec![Problem::NoGame],
            vec![Problem::Illegal { number: 2, white: true, san: "Ke3".into() }],
        ]
    );
    assert_eq!(rows.iter().map(|r| r.import).collect::<Vec<_>>(), [false, true, false, false, false]);
    let mut after = t.clone();
    after.pgn_import(&file, &Options::default()).unwrap();
    assert_eq!(after.rounds.iter().flat_map(|r| r.boards.iter().map(|b| b.result)).collect::<Vec<_>>(), recorded);
    assert_eq!(after.rounds[4].games.len(), 1);
    // The round is asked about leniently; the colours follow the pairings once
    // the arbiter says so.
    let mut options = lenient();
    options.choices.insert(2, Choice { confirm: true, ..Choice::default() });
    options.choices.insert(0, Choice { use_table: true, ..Choice::default() });
    after.pgn_import(&file, &options).unwrap();
    assert!(after.rounds[4].game(2).is_some());
    let turned = after.pgn_replay(4, 0).unwrap();
    assert_eq!((turned.white, turned.black), (w0, b0));
}

#[test]
fn a_board_chosen_by_hand_takes_a_game_that_matches_nothing() {
    let mut t = fx02();
    let game = score("?", "Wang Wei", "Li Si", "*", "1. e4");
    t.pgn_import(&game, &choose(0, Choice { at: Some((4, 7)), ..Choice::default() })).unwrap();
    assert!(t.rounds[4].game(7).is_some());
    // A second game for the same board is left out.
    let (white, black) = names(&t, 4, 1);
    let twice = score("5.2", &white, &black, "*", "1. e4").repeat(2);
    let rows = preview(&t, &twice);
    assert_eq!((rows[0].import, rows[1].import, rows[1].problems.contains(&Problem::Duplicate)), (true, false, true));
}

#[test]
fn the_tags_can_be_replaced_from_the_event_without_touching_the_moves() {
    let mut t = fx02();
    t.info.city = "Shanghai".into();
    let (white, black) = names(&t, 4, 2);
    let moves = "1. e4 {kept 1-0} e5 (1... c5) 2. Nf3";
    let game = format!("[Event \"?\"]\n[Annotator \"me\"]\n{}", score("4.9", &white.to_uppercase(), &black, "1-0", moves));
    let adjusted = t.adjust_pgn(&game).unwrap();
    for part in [
        "[Event \"Open\"]", "[Annotator \"me\"]", "[Site \"Shanghai\"]", "[Round \"5.3\"]", &format!("[White \"{white}\"]"),
        "[Result \"1/2-1/2\"]", "1. e4 {kept 1-0} e5 (1... c5) 2. Nf3 1/2-1/2",
    ] {
        assert!(adjusted.contains(part), "{part} in {adjusted}");
    }
    t.pgn_import(&game, &Options { replace_tags: true, lenient: true, choices: [(0, Choice { confirm: true, ..Choice::default() })].into(), ..Options::default() }).unwrap();
    assert_eq!(t.rounds[4].game(2).unwrap().pgn.trim(), adjusted.trim());
    // Nothing to match: left as it is.
    let stranger = score("1.1", "Wang Wei", "Li Si", "1-0", "1. e4");
    assert_eq!(t.adjust_pgn(&stranger).unwrap(), stranger);
}

#[test]
fn a_score_stays_with_its_two_players() {
    let mut t = fx02();
    let (white, black) = names(&t, 4, 0);
    t.pgn_import(&score("5.1", &white, &black, "*", "1. e4"), &Options::default()).unwrap();
    t.flip_colors(4, 0).unwrap();
    assert!(t.rounds[4].game(0).is_some());
    let other = t.rounds[4].boards[1].white;
    t.rounds[4].boards[0].white = other;
    assert!(t.rounds[4].game(0).is_none() && t.rounds[4].game(1).is_none());
    // Saved and read back, the score is still there.
    let mut t = fx02();
    t.pgn_import(&score("5.1", &white, &black, "*", "1. e4"), &Options::default()).unwrap();
    let back = Tournament::from_json(&t.json().unwrap()).unwrap();
    assert_eq!(back.rounds, t.rounds);
    // The screens are told the result of a score, not the score.
    let shown = serde_json::to_string(&op_core::views(&[t])).unwrap();
    assert!(shown.contains("\"result\":\"*\"") && !shown.contains("1. e4"));
}

/// A repeatable source of noise.
struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

const PIECES: [&str; 48] = [
    "[", "]", "{", "}", "(", ")", "\"", "\\", ";", "%", "$", "\n", " ", " ", ".", "...", "1.", "e4", "e5", "Nf3", "O-O", "O-O-O", "x", "=Q", "a8", "+",
    "#", "!?", "--", "1-0", "0-1", "1/2-1/2", "*", "FEN", "SetUp", "[White \"", "[Black \"", "\"]", "[FEN \"", "8/", "k", "K", "w - - 0 1", "é", "张",
    "\u{feff}", "4294967296", "…",
];

#[test]
fn t_c_158_a_hundred_thousand_random_inputs() {
    let mut t = fx02();
    let mut rng = Rng(20_261_224);
    let mut slowest = Duration::ZERO;
    for case in 0..100_000 {
        let text = match case % 4 {
            // Raw bytes, then pieces of PGN, then damaged copies of good games.
            0 => String::from_utf8_lossy(&(0..rng.below(200)).map(|_| rng.below(256) as u8).collect::<Vec<_>>()).into_owned(),
            1 => (0..rng.below(120)).map(|_| PIECES[rng.below(PIECES.len())]).collect(),
            _ => {
                let mut chars: Vec<char> = ANNOTATED.chars().collect();
                for _ in 0..1 + rng.below(8) {
                    let at = rng.below(chars.len());
                    match rng.below(3) {
                        0 => drop(chars.drain(at..(at + 1 + rng.below(30)).min(chars.len()))),
                        1 => drop(chars.splice(at..at, PIECES[rng.below(PIECES.len())].chars())),
                        _ => chars[at] = char::from(rng.below(128) as u8),
                    }
                }
                chars.into_iter().collect()
            }
        };
        let started = Instant::now();
        // Reading must not panic; importing now and then drives the rest.
        if t.pgn_preview(&text, &lenient()).is_ok() && case % 100 == 2 {
            t.pgn_import(&text, &lenient()).unwrap();
            t.adjust_pgn(&text).unwrap();
            for board in 0..3 {
                t.pgn_replay(0, board);
            }
        }
        slowest = slowest.max(started.elapsed());
        assert!(started.elapsed() < Duration::from_secs(1), "case {case}: {text:?}");
    }
    println!("slowest input: {slowest:?}");
}

#[test]
fn t_c_158_inputs_built_to_be_slow_or_deep() {
    let t = fx02();
    for text in [
        "(".repeat(200_000),
        "1. e4 ".to_owned() + &"(1. d4 ".repeat(20_000),
        "{".repeat(200_000),
        "[".repeat(200_000),
        "[a ".repeat(50_000),
        "[White \"".repeat(20_000),
        "1-0 ".repeat(20_000),
        "[FEN \"8/8/8/8/8/8/8/8 w - - 0 99999999999\"]\n\n1. e4".to_owned(),
        "9".repeat(100_000) + ". e4",
        "N".repeat(100_000),
    ] {
        let started = Instant::now();
        let _ = t.pgn_preview(&text, &lenient());
        assert!(started.elapsed() < Duration::from_secs(1), "{}…: {:?}", &text[..20], started.elapsed());
    }
}

/// Windows editors put a byte order mark first and end lines with CRLF.
#[test]
fn a_file_with_a_byte_order_mark_and_crlf_is_read() {
    let mut t = fx02();
    let (white, black) = names(&t, 0, 0);
    let file = format!("\u{feff}{}", score("1.1", &white, &black, "*", "1. e4 e5").replace('\n', "\r\n"));
    t.pgn_import(&file, &Options::default()).unwrap();
    let stored = &t.rounds[0].game(0).unwrap().pgn;
    assert!(stored.starts_with("[Round") && !stored.contains('\r'), "{stored:?}");
}
