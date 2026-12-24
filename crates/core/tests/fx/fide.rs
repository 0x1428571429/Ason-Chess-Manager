//! FX-13: the three crosstables of FIDE's C.07 tie-break exercises, with
//! invented names. A round is written from the player's side: result (`+ = -`),
//! colour and opponent (`+B10`), a forfeit (`+F9`, or `-FW6` with a colour),
//! the allocated bye (`+BYE`), a half-point bye (`=BYE`), absent (`--`).
//! Source: https://arbiters.fide.com/wp-content/uploads/2024/04/C.07-2023-Tiebreak-exercises.pdf

use op_core::{Board, Bye, ByeType, GameResult, Player, Round, System, Tournament};

/// (rating, points, rounds), in starting-number order.
type Row = (u32, f64, &'static str);

const SWISS: [Row; 16] = [
    (2200, 3.5, "+W9 =B13 =W2 +B15 =W4"),
    (2150, 4.0, "+B10 +W7 =B1 +W16 =B3"),
    (2100, 3.5, "=W11 +B6 +W8 =B4 =W2"),
    (2050, 3.5, "+B12 =BYE +W13 =W3 =B1"),
    (2000, 2.5, "-W13 -B15 +W11 =B7 +W10"),
    (1950, 3.0, "-B14 -W3 +BYE +W10 +B8"),
    (1900, 1.5, "+W15 -B2 -B16 =W5 -B11"),
    (1850, 2.5, "=B16 +W14 -B3 +W13 -W6"),
    (1800, 1.5, "-B1 -W10 =BYE -F11 +BYE"),
    (1750, 1.0, "-W2 +B9 -W15 -B6 -B5"),
    (1700, 2.5, "=B3 -W16 -B5 +F9 +W7"),
    (1650, 2.0, "-W4 +BYE +F14 -- --"),
    (1600, 1.5, "+B5 =W1 -B4 -B8 -W14"),
    (1550, 2.0, "+W6 -B8 -F12 -- +B13"),
    (1500, 2.0, "-B7 +W5 +B10 -W1 -B16"),
    (1450, 3.5, "=W8 +B11 +W7 -B2 +W15"),
];

const ROUND_ROBIN: [Row; 6] = [
    (2200, 3.5, "=W5 +W2 +B3 -W4 +B6"),
    (2150, 3.5, "+W6 -B1 +W5 =W3 +B4"),
    (2100, 3.5, "+W4 +B6 -W1 =B2 +W5"),
    (2050, 1.5, "-B3 -B5 =W6 +B1 -W2"),
    (1950, 1.5, "=B1 +W4 -B2 -FW6 -B3"),
    (2000, 1.5, "-B2 -W3 =B4 +FB5 -W1"),
];

/// The nine rounds of the direct encounter exercise: the same field.
const NINE_ROUNDS: [Row; 16] = [
    (2200, 6.0, "+W9 =B13 =W2 +B15 =W4 =B6 =B3 =W16 +B8"),
    (2150, 6.0, "+B10 +W7 =B1 +W16 +B3 =W4 -W6 =B15 =W5"),
    (2100, 6.5, "=W11 +B6 +W8 =B4 -W2 +B16 =W1 +W14 +B10"),
    (2050, 6.0, "+B12 =BYE +W13 =W3 =B1 =B2 =W16 =B6 +W15"),
    (2000, 4.0, "-W13 -B15 +W11 =B7 +W10 -B14 +B9 -W8 =B2"),
    (1950, 6.0, "-B14 -W3 +BYE +W10 +B8 =W1 +B2 =W4 +B16"),
    (1900, 4.5, "+W15 -B2 -B16 =W5 -B11 -B10 +W13 +W9 +B14"),
    (1850, 4.5, "=B16 +W14 -B3 +W13 -W6 =B11 =W15 +B5 -W1"),
    (1800, 3.0, "-B1 -W10 =BYE -F11 +BYE +B13 -W5 -B7 =W12"),
    (1750, 4.0, "-W2 +B9 -W15 -B6 -B5 +W7 +B12 +W11 -W3"),
    (1700, 3.5, "=B3 -W16 -B5 +F9 +W7 =W8 -B14 -B10 =W13"),
    (1650, 3.0, "-W4 +BYE +F14 -- -- -B15 -W10 =B13 =B9"),
    (1600, 2.5, "+B5 =W1 -B4 -B8 -W14 -W9 -B7 =W12 =B11"),
    (1550, 4.0, "+W6 -B8 -F12 -- +B13 +W5 +W11 -B3 -W7"),
    (1500, 4.0, "-B7 +W5 +B10 -W1 -B16 +W12 =B8 =W2 -B4"),
    (1450, 4.5, "=W8 +B11 +W7 -B2 +W15 -W3 =B4 =B1 -W6"),
];

struct Game {
    score: char,
    forfeit: bool,
    white: Option<bool>,
    opponent: u32,
}

fn game(token: &str) -> Game {
    let (score, rest) = token.split_at(1);
    let forfeit = rest.starts_with('F');
    let rest = rest.strip_prefix('F').unwrap_or(rest);
    let white = match rest.chars().next() {
        Some('W') => Some(true),
        Some('B') => Some(false),
        _ => None,
    };
    let opponent = rest.trim_start_matches(['W', 'B']).parse().unwrap();
    Game { score: score.chars().next().unwrap(), forfeit, white, opponent }
}

fn build(name: &str, system: System, rows: &[Row]) -> Tournament {
    let rounds = rows[0].2.split(' ').count();
    let mut t = Tournament::new(name, system, rounds as u32);
    // Pushed as they are: the exercises number the players themselves.
    t.players = (1..).zip(rows).map(|(n, row)| Player::named(&format!("Player{n:02}"), Some(row.0))).collect();
    let table: Vec<Vec<&str>> = rows.iter().map(|row| row.2.split(' ').collect()).collect();
    for r in 0..rounds {
        let mut round = Round::default();
        for (n, tokens) in (1u32..).zip(&table) {
            let kind = match tokens[r] {
                "+BYE" => Some(ByeType::Pairing),
                "=BYE" => Some(ByeType::Half),
                "--" => Some(ByeType::Zero),
                _ => None,
            };
            if let Some(kind) = kind {
                round.byes.push(Bye { player: n, kind, source: Default::default(), note: String::new() });
                continue;
            }
            let mine = game(tokens[r]);
            let theirs = game(table[mine.opponent as usize - 1][r]);
            let at = format!("{name}, round {}, player {n}", r + 1);
            assert_eq!(theirs.opponent, n, "{at}");
            assert_eq!(theirs.forfeit, mine.forfeit, "{at}");
            assert_eq!(theirs.white, mine.white.map(|w| !w), "{at}");
            let mirrored = match mine.score {
                '+' => '-',
                '-' => '+',
                draw => draw,
            };
            assert_eq!(theirs.score, mirrored, "{at}");
            // Each board once: from white's side, or from the winner's when a
            // forfeit has no colour.
            if !mine.white.unwrap_or(mine.score == '+') {
                continue;
            }
            let result = match (mine.score, mine.forfeit) {
                ('+', false) => GameResult::WhiteWins,
                ('-', false) => GameResult::BlackWins,
                ('+', true) => GameResult::WhiteForfeitWin,
                ('-', true) => GameResult::BlackForfeitWin,
                _ => GameResult::Draw,
            };
            round.boards.push(Board { white: n, black: mine.opponent, result: Some(result), manual: false, verified: None });
        }
        t.rounds.push(round);
    }
    for (standing, n) in (1u32..).map(|n| (t.standings().into_iter().find(|s| s.number == n), n)).take(rows.len()) {
        assert_eq!(standing.unwrap().points, rows[n as usize - 1].1, "{name}, score of player {n}");
    }
    t
}

/// FX-13: the Swiss of five rounds.
pub fn swiss() -> Tournament {
    build("FX-13", System::Swiss, &SWISS)
}

/// FX-13rr: the round robin of six.
pub fn round_robin() -> Tournament {
    build("FX-13rr", System::RoundRobin, &ROUND_ROBIN)
}

/// FX-13de: the Swiss of nine rounds.
pub fn nine_rounds() -> Tournament {
    build("FX-13de", System::Swiss, &NINE_ROUNDS)
}
