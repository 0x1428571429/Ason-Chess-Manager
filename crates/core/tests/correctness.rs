//! Rules that must hold in every event, and the tie-break branches.

use std::collections::HashSet;

use op_core::{Code, Modifier, ByeType, Error, GameResult, Player, System, TieBreakSpec, Tournament};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn field(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, rounds);
    t.add_players((0..players).map(|i| Player::named(&format!("P{i:03}"), Some(2400 - i))).collect()).unwrap();
    t
}

/// A messy event: forfeits, requested byes, a withdrawal now and then.
fn play(players: u32, rounds: u32, seed: u64) -> Tournament {
    let mut dice = Dice(seed);
    let mut t = field(players, rounds);
    for round in 1..=rounds {
        for p in &mut t.players {
            if dice.roll(15) == 0 {
                p.requested.insert(round, if dice.roll(2) == 0 { ByeType::Half } else { ByeType::Zero });
            }
            if dice.roll(80) == 0 {
                p.withdrawn_from_round.get_or_insert(round);
            }
        }
        if t.pair_next_round().is_err() {
            break;
        }
        let r = t.rounds.len() - 1;
        for board in 0..t.rounds[r].boards.len() {
            let result = match dice.roll(20) {
                0 => GameResult::WhiteForfeitWin,
                1 => GameResult::BlackForfeitWin,
                2 => GameResult::DoubleForfeit,
                3..=8 => GameResult::WhiteWins,
                9..=13 => GameResult::Draw,
                _ => GameResult::BlackWins,
            };
            t.set_result(r, board, Some(result)).unwrap();
        }
    }
    t
}

fn check(t: &Tournament, label: &str) {
    let mut met = HashSet::new();
    for (r, round) in t.rounds.iter().enumerate() {
        let mut seated: Vec<u32> = round.boards.iter().flat_map(|b| [b.white, b.black]).collect();
        seated.extend(round.byes.iter().map(|b| b.player));
        seated.sort_unstable();
        assert_eq!(seated, (1..=t.players.len() as u32).collect::<Vec<_>>(), "{label} round {r}: everyone once");
        for b in &round.boards {
            if !b.result.unwrap().forfeit() {
                assert!(met.insert((b.white.min(b.black), b.white.max(b.black))), "{label} round {r}: rematch");
            }
        }
    }
    let table = t.standings();
    let histories = t.histories();
    assert_eq!(table.len(), t.players.len());
    for pair in table.windows(2) {
        assert!(pair[0].points >= pair[1].points, "{label}: standings order");
    }
    for row in &table {
        assert_eq!(histories[row.number as usize - 1].len(), t.rounds.len(), "{label}: history length");
        assert!(row.points <= t.rounds.len() as f64 && row.values.iter().all(|v| v.is_finite()), "{label}");
    }
}

#[test]
fn invariants_hold_over_many_events() {
    for players in [4, 5, 9, 16, 33] {
        for seed in 0..12 {
            let t = play(players, 6, seed);
            check(&t, &format!("{players} players, seed {seed}"));
        }
    }
}

#[test]
fn trf_and_json_round_trips_keep_every_score() {
    for seed in 0..20 {
        let t = play(17, 5, seed);
        assert_eq!(Tournament::from_json(&t.json().unwrap()).unwrap(), t);
        let back = Tournament::from_trf(&t.trf()).unwrap();
        assert_eq!(back.histories(), t.histories(), "seed {seed}");
        assert_eq!(back.trf(), t.trf(), "seed {seed}");
        assert_eq!(back.standings(), t.standings(), "seed {seed}");
    }
}

#[test]
fn broken_trf_is_refused() {
    let good = play(8, 3, 1).trf();
    for bad in ["001 abc", &good.replace("001    2", "001    9"), &good[..good.len() - 40]] {
        assert_eq!(Tournament::from_trf(bad), Err(Error::BadFile), "{bad:.40}");
    }
}

#[test]
fn a_hand_made_round_must_seat_everyone_once() {
    let mut t = field(5, 3);
    t.players[4].withdrawn_from_round = Some(1);
    for bad in [&[(1, 2)][..], &[(1, 2), (3, 3)], &[(1, 2), (3, 4), (5, 1)], &[(1, 2), (3, 9)]] {
        assert_eq!(t.pair_by_hand(bad, &[]), Err(Error::BadRound), "{bad:?}");
    }
    t.pair_by_hand(&[(1, 2), (3, 4)], &[]).unwrap();
    assert_eq!(t.rounds[0].byes[0].kind, ByeType::Zero);
    assert_eq!(t.pair_by_hand(&[(1, 3), (2, 4)], &[]), Err(Error::MissingResults));
}

/// Plays a hand-made round with the given (white, black, result).
fn round(t: &mut Tournament, games: &[(u32, u32, GameResult)]) {
    let boards: Vec<(u32, u32)> = games.iter().map(|g| (g.0, g.1)).collect();
    let seated: HashSet<u32> = boards.iter().flat_map(|b| [b.0, b.1]).collect();
    let byes: Vec<(u32, ByeType)> =
        (1..=t.players.len() as u32).filter(|n| !seated.contains(n)).map(|n| (n, ByeType::Zero)).collect();
    t.pair_by_hand(&boards, &byes).unwrap();
    let r = t.rounds.len() - 1;
    for (i, game) in games.iter().enumerate() {
        t.set_result(r, i, Some(game.2)).unwrap();
    }
}

fn row(t: &Tournament, number: u32) -> (u32, Vec<f64>) {
    let s = t.standings().into_iter().find(|s| s.number == number).unwrap();
    (s.rank, s.values)
}

#[test]
fn direct_encounter_breaks_a_real_tie() {
    use GameResult::*;
    let mut t = field(4, 2);
    t.tie_breaks = vec![TieBreakSpec::new(Code::DE)];
    round(&mut t, &[(1, 2, BlackWins), (3, 4, WhiteWins)]);
    round(&mut t, &[(1, 3, WhiteWins), (2, 4, BlackWins)]);
    // Players 1 to 4 all have one point. 1 and 2 ... have not all met.
    assert_eq!(row(&t, 2).1, [0.0]);
    let mut t = field(4, 2);
    t.tie_breaks = vec![TieBreakSpec::new(Code::DE)];
    round(&mut t, &[(1, 2, BlackWins), (3, 4, Draw)]);
    round(&mut t, &[(1, 3, WhiteWins), (2, 4, BlackWins)]);
    // 1 and 2 have one point each and 2 beat 1; 4 leads, 3 is last.
    assert_eq!((row(&t, 4).0, row(&t, 2).0, row(&t, 1).0, row(&t, 3).0), (1, 2, 3, 4));
}

#[test]
fn direct_encounter_waits_until_all_tied_players_have_met() {
    use GameResult::*;
    let mut t = field(6, 1);
    t.tie_breaks = vec![TieBreakSpec::new(Code::DE)];
    round(&mut t, &[(3, 4, WhiteWins), (2, 5, WhiteWins), (1, 6, WhiteWins)]);
    for number in [1, 2, 3] {
        assert_eq!(row(&t, number).1, [0.0]);
    }
    assert_eq!((row(&t, 1).0, row(&t, 2).0, row(&t, 3).0), (1, 2, 3));
}

/// C.07 art. 16.5.1: Cut-1 drops the voluntary unplayed round, even when a
/// played opponent scored less.
#[test]
fn cut_one_drops_a_forfeit_loss_first() {
    use GameResult::*;
    let mut t = field(4, 3);
    t.tie_breaks = vec![TieBreakSpec::new(Code::BH), TieBreakSpec::with(Code::BH, Modifier::C1)];
    round(&mut t, &[(1, 2, WhiteWins), (3, 4, Draw)]);
    round(&mut t, &[(1, 3, BlackForfeitWin), (2, 4, Draw)]);
    // Player 1: 1 point. Opponent 2 has 0.5; the forfeit dummy is worth
    // min(own 1, player 3's adjusted 1.5) = 1. Total 1.5; the cut takes the
    // voluntary round (1), not the lower played opponent (0.5).
    assert_eq!(row(&t, 1).1, [1.5, 0.5]);
}
