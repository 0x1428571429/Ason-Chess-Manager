//! S04 against bbpPairings: the reference engine pairs every round again from
//! our report alone. Events with withdrawals, absences, forfeits, late entries,
//! forbidden meetings, boards set before pairing, fixed tables and changes by
//! hand. Invented players only.

use std::collections::BTreeSet;

use op_core::adjust::{Consent, Op, Severity, TagRule};
use op_core::trf::Version;
use op_core::{ByeType, GameResult, Player, System, Tournament};
use op_pairing::reference::pair_trf;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

#[derive(Clone, Copy, Default)]
struct Case {
    forbidding: bool,
    presets: bool,
    by_hand: bool,
}

fn player(i: u32) -> Player {
    let mut p = Player {
        federation: "CHN".into(),
        club: format!("Club {}", i % 11),
        ..Player::named(&format!("Sample, Player{i:03}"), Some(2400u32.saturating_sub(i)))
    };
    if i % 13 == 0 {
        p.tags = vec![format!("family{}", i % 3)];
    }
    if i % 17 == 3 {
        p.fixed_board = Some(i % 7 + 1);
    }
    p
}

fn unordered(boards: impl Iterator<Item = (u32, u32)>) -> BTreeSet<(u32, Option<u32>)> {
    boards.map(|(w, b)| (w, (b != 0).then_some(b))).collect()
}

/// What bbpPairings makes of round `r` (from 0), with `held` players out of it.
fn bbp(t: &Tournament, r: usize, held: &[u32], version: Version) -> BTreeSet<(u32, Option<u32>)> {
    // Someone who entered later was not there for this round.
    let late = (1..).zip(&t.players).filter(|(_, p)| p.entered_at_round > r as u32 + 1).map(|p| p.0);
    let held: Vec<u32> = held.iter().copied().chain(late).collect();
    let mut from = t.clone();
    for &n in &held {
        from.players[n as usize - 1].requested.insert(r as u32 + 1, ByeType::Zero);
    }
    let mut report = from.trf_report(version, Some(r as u32)).unwrap().replace("\r\n", "\n");
    // TRF16 has no record for who misses the round: the cell says it.
    if version == Version::Trf16 {
        report = report
            .lines()
            .map(|line| {
                let number = line.starts_with("001").then(|| line[4..8].trim().parse::<u32>().unwrap());
                let away = number.and_then(|n| {
                    let bye = t.rounds[r].byes.iter().find(|b| b.player == n && b.kind != ByeType::Pairing);
                    bye.map(|b| b.kind).or(held.contains(&n).then_some(ByeType::Zero))
                });
                match away {
                    Some(ByeType::Half) => format!("{line}  0000 - H\n"),
                    Some(ByeType::Full) => format!("{line}  0000 - F\n"),
                    Some(_) => format!("{line}  0000 - Z\n"),
                    None => format!("{line}\n"),
                }
            })
            .collect();
    }
    pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black)).collect()
}

/// Returns how many rounds and boards were compared.
fn run(players: u32, rounds: u32, seed: u64, case: Case) -> (usize, usize) {
    let mut dice = Dice(seed);
    let mut t = Tournament::new("Harbour Open", System::Swiss, rounds);
    t.add_players((0..players).map(player).collect()).unwrap();
    if case.forbidding {
        t.protect_club = true;
        let pairs = vec![[1, players / 2 + 1], [2, players / 2 + 2], [3, 4]];
        let rules = vec![TagRule { tag: "family1".into(), rounds: 4 }, TagRule { tag: "family2".into(), rounds: 0 }];
        t.set_pairing_desk(false, pairs, false, rules, 2).unwrap();
    }
    // What was held back from the engine, per round: the boards and the byes.
    let mut preset: Vec<Vec<(u32, u32)>> = Vec::new();
    for round in 1..=rounds {
        for p in &mut t.players {
            if dice.roll(18) == 0 {
                p.requested.insert(round, if dice.roll(2) == 0 { ByeType::Half } else { ByeType::Zero });
            }
            if dice.roll(120) == 0 {
                p.withdrawn_from_round.get_or_insert(round);
            }
        }
        if round == 4 {
            t.add_player(player(players)).unwrap();
        }
        let mut held = Vec::new();
        if case.presets && round % 2 == 0 {
            let wanted = 1 + dice.roll(3) as usize;
            for _ in 0..200 {
                if held.len() == wanted {
                    break;
                }
                let waiting = t.waiting(round);
                let a = waiting[dice.roll(waiting.len() as u64) as usize];
                let b = waiting[dice.roll(waiting.len() as u64) as usize];
                let op = Op::Pair { a, b };
                if t.check_adjust(round, &op).is_ok_and(|v| v.severity != Severity::Illegal) {
                    t.adjust(round, &op, &Consent::default()).unwrap();
                    held.push(*t.desk.presets[&round].boards.last().unwrap());
                }
            }
        }
        t.pair_next_round().unwrap();
        preset.push(held);
        let r = t.rounds.len() - 1;
        if case.by_hand {
            // A new order of the tables, then two players trade places.
            t.adjust(round, &Op::Move { board: 0, down: true }, &Consent::default()).unwrap();
            t.adjust(round, &Op::Resort, &Consent::default()).unwrap();
            let (a, b) = (t.rounds[r].boards[2].white, t.rounds[r].boards[5].black);
            let forced = Consent { force: true, reason: "test change".into(), ..Consent::default() };
            t.adjust(round, &Op::Swap { a, b }, &forced).unwrap();
        }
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

    let mut boards = 0;
    for (r, round) in t.rounds.iter().enumerate() {
        let number = r as u32 + 1;
        let held: Vec<u32> = preset[r].iter().flat_map(|&(w, b)| [w, b]).collect();
        let theirs = bbp(&t, r, &held, Version::Trf26);
        // TRF16 has no record for bars that run out: only compare it without.
        if !case.forbidding {
            assert_eq!(bbp(&t, r, &held, Version::Trf16), theirs, "seed {seed} round {number}");
        }
        let manual: BTreeSet<(u32, u32)> = round.boards.iter().filter(|b| b.manual).map(|b| (b.white, b.black)).collect();
        if case.by_hand {
            // The engine's answer is bbp's; every board left alone is in it.
            assert_eq!(unordered(t.desk.engine[&number].iter().copied()), theirs, "seed {seed} round {number}");
            let kept = unordered(round.boards.iter().filter(|b| !b.manual).map(|b| (b.white, b.black)));
            assert!(kept.is_subset(&theirs), "seed {seed} round {number}");
            assert!(manual.len() <= 2 + preset[r].len(), "seed {seed} round {number}: {manual:?}");
            boards += kept.len();
        } else {
            let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
            let ours = unordered(round.boards.iter().map(|b| (b.white, b.black)).filter(|p| !preset[r].contains(p)).chain(byes));
            assert_eq!(ours, theirs, "seed {seed} round {number}");
            assert_eq!(manual, preset[r].iter().copied().collect(), "seed {seed} round {number}");
            boards += ours.len();
        }
    }
    (t.rounds.len(), boards)
}

fn all(case: Case, what: &str) {
    let (mut rounds, mut boards) = (0, 0);
    for seed in 1..=6 {
        let (r, b) = run(40 + seed as u32 * 7, 9, seed, case);
        rounds += r;
        boards += b;
    }
    println!("{what}: {rounds} rounds, {boards} pairs and byes equal to bbpPairings");
}

#[test]
fn s04_bbp_withdrawals_absences_and_fixed_tables() {
    all(Case::default(), "plain");
}

#[test]
fn s04_bbp_forbidden_pairs_tags_and_clubs() {
    all(Case { forbidding: true, ..Case::default() }, "forbidding");

    // The bar is a real one: without it the engine makes exactly this game.
    let first = |forbidden: bool| {
        let mut t = Tournament::new("Harbour Open", System::Swiss, 5);
        t.add_players((0..40).map(player).collect()).unwrap();
        if forbidden {
            t.set_pairing_desk(false, vec![[1, 21]], false, Vec::new(), 2).unwrap();
        }
        t.pair_next_round().unwrap();
        (unordered(t.rounds[0].boards.iter().map(|b| (b.white.min(b.black), b.white.max(b.black)))), bbp(&t, 0, &[], Version::Trf26))
    };
    assert!(first(false).0.contains(&(1, Some(21))));
    let (ours, theirs) = first(true);
    assert!(!ours.contains(&(1, Some(21))));
    assert!(!theirs.iter().any(|&(w, b)| (w, b) == (1, Some(21)) || (w, b) == (21, Some(1))));
}

#[test]
fn s04_bbp_the_rest_around_boards_set_by_hand() {
    all(Case { presets: true, ..Case::default() }, "presets");
}

#[test]
fn s04_bbp_rounds_after_changes_by_hand() {
    all(Case { by_hand: true, ..Case::default() }, "changes by hand");
}
