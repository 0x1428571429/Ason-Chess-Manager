//! T-C-135: the pairings and tie-breaks of 100 events as the desktop build
//! makes them. app/tests/s10-wasm.test.ts plays the same events through the
//! WebAssembly build and compares. `WRITE_GOLDEN=1` writes the file anew.

mod fx;

use op_core::{GameResult, Player, System, Tournament};
use serde_json::{json, Value};

fn event(n: u32) -> Value {
    let players = 6 + n % 9;
    let mut t = Tournament::new("Sample Open", System::Swiss, 4);
    let list = (1..=players).map(|i| Player::named(&format!("Player {i}"), Some(2400 - i))).collect();
    t.add_players(list).unwrap();
    for r in 0..4 {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[r].boards.len() {
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(n as usize + r * 7 + board * 3 + board * board) % 3];
            t.set_result(r, board, Some(result)).unwrap();
        }
    }
    let pairs: Vec<Vec<(u32, u32)>> = t.rounds.iter().map(|r| r.boards.iter().map(|g| (g.white, g.black)).collect()).collect();
    json!({ "pairs": pairs, "standings": t.standings() })
}

#[test]
fn t_c_135_the_native_build_makes_the_recorded_pairings_and_tie_breaks() {
    let made = serde_json::to_string(&(0..100).map(event).collect::<Vec<_>>()).unwrap() + "\n";
    let file = fx::dir().join("s10-wasm.json");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&file, &made).unwrap();
    }
    assert!(std::fs::read_to_string(&file).unwrap() == made, "{} differs", file.display());
}
