//! Plays a Swiss event with forfeits, absences, byes, late entries and club
//! protection, then prints its TRF report for the engine's checker:
//! `simulate <players> <rounds> <seed>`.
use op_core::{ByeType, GameResult, Player, System, Tournament};

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (players, rounds, mut seed) = (args[0] as u32, args[1] as u32, args[2]);
    let mut roll = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut t = Tournament::new("Simulation", System::Swiss, rounds);
    for i in 0..players {
        t.add_player(Player::named(&format!("P{i:03}"), Some(2400 - i))).unwrap();
    }
    for round in 1..=rounds {
        if round == 3 {
            t.add_player(Player::named("Late", Some(1000))).unwrap();
        }
        for p in &mut t.players {
            if roll(12) == 0 {
                p.requested.insert(round, if roll(2) == 0 { ByeType::Half } else { ByeType::Zero });
            }
            if roll(60) == 0 {
                p.withdrawn_from_round.get_or_insert(round);
            }
        }
        if let Err(error) = t.pair_next_round() {
            eprintln!("stopped: {error:?}");
            break;
        }
        let index = t.rounds.len() - 1;
        for board in 0..t.rounds[index].boards.len() {
            let result = match roll(20) {
                0 => GameResult::WhiteForfeitWin,
                1 => GameResult::BlackForfeitWin,
                2 => GameResult::DoubleForfeit,
                3..=8 => GameResult::WhiteWins,
                9..=13 => GameResult::Draw,
                _ => GameResult::BlackWins,
            };
            t.set_result(index, board, Some(result)).unwrap();
        }
    }
    print!("{}", t.trf());
}
