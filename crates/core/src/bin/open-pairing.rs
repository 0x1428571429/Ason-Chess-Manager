//! The pairing tools FIDE asks of an endorsable program (C.04.A): a free
//! pairings checker and a generator of simulated tournaments, both on TRF.
//!
//! ```text
//! open-pairing check event.trf
//! open-pairing pair event.trf
//! open-pairing generate --players 100 --rounds 9 --seed 1 [--accelerated] [-o event.trf]
//! ```

use std::process::ExitCode;

use op_core::{ByeType, GameResult, Player, Round, System, Tournament};

const USAGE: &str = "usage:
  open-pairing check FILE.trf      re-pair every round and report differences
  open-pairing pair FILE.trf       pair the next round
  open-pairing generate --players N --rounds R --seed S [--accelerated] [-o FILE]
  open-pairing adjust-pgn EVENT.json GAMES.pgn   the games with tags from the event";

fn load(path: &str) -> Result<Tournament, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Tournament::from_trf(&text).map_err(|e| format!("{path}: {e:?}"))
}

/// Boards as (white, black), then the pairing-allocated bye as (player, 0).
fn seats(round: &Round) -> Vec<(u32, u32)> {
    let mut seats: Vec<(u32, u32)> = round.boards.iter().map(|b| (b.white, b.black)).collect();
    seats.extend(round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0)));
    seats.sort();
    seats
}

/// The tournament as it stood before `index` was paired, then paired again.
fn repair(event: &Tournament, index: usize) -> Result<Round, String> {
    let mut before = event.clone();
    before.rounds.truncate(index);
    for bye in event.rounds.get(index).into_iter().flat_map(|r| &r.byes) {
        if bye.kind != ByeType::Pairing {
            before.players[bye.player as usize - 1].requested.insert(index as u32 + 1, bye.kind);
        }
    }
    before.pair_next_round().map_err(|e| format!("round {}: {e:?}", index + 1))?;
    Ok(before.rounds.pop().expect("just paired"))
}

fn check(path: &str) -> Result<bool, String> {
    let event = load(path)?;
    if event.system != System::Swiss {
        return Err("only Swiss tournaments can be checked".into());
    }
    let mut differences = 0;
    for (index, round) in event.rounds.iter().enumerate() {
        let (file, ours) = (seats(round), seats(&repair(&event, index)?));
        if file != ours {
            differences += 1;
            let only = |a: &[(u32, u32)], b: &[(u32, u32)]| {
                a.iter().filter(|s| !b.contains(s)).map(|(w, b)| format!("{w}-{b}")).collect::<Vec<_>>().join(" ")
            };
            println!("round {}: file has {} / checker has {}", index + 1, only(&file, &ours), only(&ours, &file));
        }
    }
    println!("{path}: {} rounds checked, {differences} differ", event.rounds.len());
    Ok(differences == 0)
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

/// A simulated event: ratings, results by rating difference, a few forfeits and
/// absences. The same seed gives the same file.
fn generate(players: u32, rounds: u32, seed: u64, accelerated: bool) -> Result<Tournament, String> {
    let mut rng = Rng(seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1);
    let mut event = Tournament::new(&format!("Simulated {players}x{rounds} seed {seed}"), System::Swiss, rounds);
    event.accelerated = accelerated;
    event.black_first = rng.below(2) == 0;
    let list = (1..=players)
        .map(|i| Player::named(&format!("Player {i:05}"), Some(1400 + rng.below(1300) as u32)))
        .collect();
    event.add_players(list).map_err(|e| format!("{e:?}"))?;
    for index in 0..rounds as usize {
        for i in 0..event.players.len() {
            if rng.below(100) < 3 {
                let kind = if rng.below(2) == 0 { ByeType::Half } else { ByeType::Zero };
                event.players[i].requested.insert(index as u32 + 1, kind);
            }
        }
        // A small field can run out of opponents; the file then ends early.
        if event.pair_next_round().is_err() {
            break;
        }
        for board in 0..event.rounds[index].boards.len() {
            let pair = &event.rounds[index].boards[board];
            let rating = |n: u32| f64::from(event.players[n as usize - 1].rating.unwrap_or(1400));
            let expected = 1.0 / (1.0 + 10f64.powf((rating(pair.black) - rating(pair.white)) / 400.0));
            let draw = 0.3 * (1.0 - (2.0 * expected - 1.0).abs());
            let roll = rng.below(1_000_000) as f64 / 1e6;
            let result = if rng.below(100) == 0 {
                [GameResult::WhiteForfeitWin, GameResult::BlackForfeitWin, GameResult::DoubleForfeit][rng.below(3) as usize]
            } else if roll < expected - draw / 2.0 {
                GameResult::WhiteWins
            } else if roll < expected + draw / 2.0 {
                GameResult::Draw
            } else {
                GameResult::BlackWins
            };
            event.set_result(index, board, Some(result)).map_err(|e| format!("{e:?}"))?;
        }
    }
    Ok(event)
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let number = |name: &str| value(name).and_then(|v| v.parse::<u64>().ok()).ok_or(format!("{name} needs a number\n{USAGE}"));
    match (args.first().map(String::as_str), args.get(1)) {
        (Some("check"), Some(path)) => Ok(if check(path)? { ExitCode::SUCCESS } else { ExitCode::from(1) }),
        (Some("pair"), Some(path)) => {
            let event = load(path)?;
            let round = repair(&event, event.rounds.len())?;
            let seats = seats(&round);
            println!("{}", seats.len());
            for board in &round.boards {
                println!("{} {}", board.white, board.black);
            }
            for bye in round.byes.iter().filter(|b| b.kind == ByeType::Pairing) {
                println!("{} 0", bye.player);
            }
            Ok(ExitCode::SUCCESS)
        }
        (Some("adjust-pgn"), Some(event)) => {
            let games = args.get(2).ok_or(USAGE)?;
            let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
            let event = Tournament::from_json(&read(event)?).map_err(|e| format!("{event}: {e:?}"))?;
            print!("{}", event.adjust_pgn(&read(games)?).map_err(|e| format!("{games}: {e:?}"))?);
            Ok(ExitCode::SUCCESS)
        }
        (Some("generate"), _) => {
            let event = generate(
                number("--players")? as u32,
                number("--rounds")? as u32,
                number("--seed")?,
                args.iter().any(|a| a == "--accelerated"),
            )?;
            match value("-o") {
                Some(path) => std::fs::write(path, event.trf()).map_err(|e| format!("{path}: {e}"))?,
                None => print!("{}", event.trf()),
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run(&args).unwrap_or_else(|message| {
        eprintln!("{message}");
        ExitCode::from(2)
    })
}
