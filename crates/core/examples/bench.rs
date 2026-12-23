//! Times pairing and standings: `bench <players> <rounds>`.
use std::time::Instant;

use op_core::{GameResult, Player, System, Tournament};

fn main() {
    let args: Vec<u32> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (players, rounds) = (args[0], args[1]);
    let mut t = Tournament::new("Bench", System::Swiss, rounds);
    let start = Instant::now();
    t.add_players((0..players).map(|i| Player::named(&format!("P{i:05}"), Some(2800 - i % 1800))).collect())
        .unwrap();
    println!("add {players}: {:?}", start.elapsed());
    let mut seed = 7u64;
    for round in 1..=rounds {
        let start = Instant::now();
        t.pair_next_round().unwrap();
        let pairing = start.elapsed();
        let index = t.rounds.len() - 1;
        for board in 0..t.rounds[index].boards.len() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(seed >> 33) as usize % 3];
            t.set_result(index, board, Some(result)).unwrap();
        }
        let start = Instant::now();
        let table = t.standings();
        println!("round {round}: pair {pairing:?}, standings {:?} ({} rows)", start.elapsed(), table.len());
    }
}
