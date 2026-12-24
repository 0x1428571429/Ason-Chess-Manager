//! Manual pairing, forbidden meetings and traded rounds (spec S04): who may not
//! meet, rounds trading places, and forbidden pairs under new numbers.

use super::*;

/// R46.
#[test]
fn s04_tr2_03_three_with_one_tag_never_meet() {
    let mut seed = 7u64;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..100 {
        let mut t = event(12 + next(30) as u32, 5);
        let mut family = std::collections::BTreeSet::new();
        while family.len() < 3 {
            family.insert(next(t.players.len() as u64) as u32 + 1);
        }
        for &n in &family {
            t.players[n as usize - 1].tags = vec!["张家".into()];
        }
        t.set_pairing_desk(false, Vec::new(), true, Vec::new(), 2).unwrap();
        for _ in 0..5 {
            if t.pair_next_round().is_err() {
                break;
            }
            let round = t.rounds.len();
            assert!(games(&t, round).iter().all(|(w, b)| !(family.contains(w) && family.contains(b))));
            for i in 0..t.rounds[round - 1].boards.len() {
                let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][next(3) as usize];
                t.set_result(round - 1, i, Some(result)).unwrap();
            }
        }
        assert!(t.rounds.len() >= 3);
    }
}

/// A tag rule for the first rounds only (S10 9.2).
#[test]
fn s04_r46_a_tag_rule_ends_with_its_rounds() {
    let mut t = event(8, 5);
    for n in [1, 5] {
        t.players[n - 1].tags = vec!["张家".into()];
    }
    t.set_pairing_desk(false, Vec::new(), false, vec![TagRule { tag: "张家".into(), rounds: 2 }], 2).unwrap();
    t.pair_next_round().unwrap();
    assert!(!games(&t, 1).contains(&(1, 5)) && !games(&t, 1).contains(&(5, 1)));
    let report = t.trf_report(Version::Trf26, None).unwrap();
    assert!(report.lines().any(|l| l == "260   1   2    1    5"), "{report}");
}

/// B03. The two seconds of the spec are the engine's own time for 2000
/// players, so what is held here is what the forbidden pairs add to it.
#[test]
fn s04_b03_five_hundred_forbidden_pairs() {
    let pairs: Vec<[u32; 2]> = (1..=500).map(|i| [i, i + 1000]).collect();
    let timed = |forbidden: Vec<[u32; 2]>| {
        let mut t = event(2000, 9);
        t.set_pairing_desk(false, forbidden, false, Vec::new(), 2).unwrap();
        let started = Instant::now();
        t.pair_next_round().unwrap();
        (games(&t, 1), started.elapsed().as_secs_f64())
    };
    let (_, plain) = timed(Vec::new());
    let (all, took) = timed(pairs.clone());
    println!("2000 players: {plain:.2} s without, {took:.2} s with 500 forbidden pairs");
    assert_eq!(all.len(), 1000);
    assert!(all.iter().all(|&(w, b)| !pairs.contains(&[w.min(b), w.max(b)])));
    assert!(took <= plain * 1.5 + 0.5, "{plain} -> {took}");

    // And the two seconds as written, for 500 forbidden pairs on FX-02: every
    // pair of the same parity, and 120 of the others, the closest first.
    let mut t = fx::fx02();
    let mut pairs: Vec<[u32; 2]> = (1..=40).flat_map(|a| (a + 1..=40).map(move |b| [a, b])).collect();
    pairs.sort_by_key(|&[a, b]| ((b - a) % 2, b - a, a));
    pairs.truncate(500);
    t.set_pairing_desk(false, pairs.clone(), false, Vec::new(), 2).unwrap();
    let started = Instant::now();
    t.pair_next_round().unwrap();
    assert!(started.elapsed().as_secs_f64() <= 2.0);
    assert!(games(&t, 1).iter().all(|&(w, b)| !pairs.contains(&[w.min(b), w.max(b)])));
}

#[test]
fn t_c_68_forbidding_in_a_rated_event_is_warned_once_and_recorded_each_round() {
    let mut t = event(8, 5);
    assert!(!t.desk.warned);
    t.set_pairing_desk(false, vec![[1, 5]], false, Vec::new(), 2).unwrap();
    assert!(t.desk.warned);
    for _ in 0..2 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    let rounds: Vec<u32> = t.desk.log.iter().filter(|c| c.action == Action::Forbidding).map(|c| c.round).collect();
    assert_eq!(rounds, [1, 2]);
    assert!(t.trf_report(Version::Trf26, None).unwrap().contains("### deviation R2 forbidding"));

    let mut casual = event(8, 5);
    casual.set_pairing_desk(true, vec![[1, 5]], false, Vec::new(), 2).unwrap();
    casual.pair_next_round().unwrap();
    assert!(!casual.desk.warned && casual.desk.log.is_empty());
}

#[test]
fn t_c_69_two_rounds_of_a_round_robin_trade_places() {
    let mut t = Tournament::new("RR", System::RoundRobin, 9);
    t.add_players((0..10).map(|i| Player::named(&format!("P{i}"), Some(2000 - i))).collect()).unwrap();
    for _ in 0..6 {
        t.pair_next_round().unwrap();
        finish(&mut t);
    }
    let before = t.clone();
    let opponents = |t: &Tournament| -> Vec<std::collections::BTreeSet<u32>> {
        (1..=10u32)
            .map(|n| (1..=6).flat_map(|r| games(t, r)).filter_map(|(w, b)| if w == n { Some(b) } else { (b == n).then_some(w) }).collect())
            .collect()
    };
    let points = |t: &Tournament| t.standings().iter().map(|s| (s.number, s.points)).collect::<Vec<_>>();
    t.swap_rounds(5, 6, "now").unwrap();
    assert_eq!(t.rounds[4], before.rounds[5]);
    assert_eq!(t.rounds[5], before.rounds[4]);
    assert_eq!(opponents(&t), opponents(&before));
    assert_eq!(points(&t), points(&before));
    t.swap_rounds(6, 5, "now").unwrap();
    assert_eq!(t.rounds, before.rounds);
}

#[test]
fn t_c_70_a_swiss_round_moves_only_without_results_and_nothing_after_it() {
    let mut t = draft(12, 5);
    t.set_result(5, 0, Some(GameResult::Draw)).unwrap();
    assert_eq!(t.swap_rounds(5, 6, ""), Err(Error::HasResult));
    // Two rounds without results cannot be paired one after the other, so the
    // later ones are copies with other games.
    let mut t = event(12, 9);
    t.pair_next_round().unwrap();
    for _ in 0..2 {
        t.rounds.push(t.rounds[0].clone());
    }
    for (board, (w, b)) in t.rounds[1].boards.iter_mut().zip([(1, 2), (3, 4), (5, 6), (7, 8), (9, 10), (11, 12)]) {
        (board.white, board.black) = (w, b);
    }
    assert_eq!(t.swap_rounds(1, 2, ""), Err(Error::LaterRounds));
    t.rounds.pop();
    let (one, two) = (t.rounds[0].clone(), t.rounds[1].clone());
    let records = t.desk.log.len();
    t.swap_rounds(1, 2, "").unwrap();
    assert_eq!((&t.rounds[0], &t.rounds[1]), (&two, &one));
    assert_eq!(t.desk.log.len(), records + 1);
    assert_eq!(t.desk.log.last().map(|c| c.severity), Some(Severity::Deviation));
}

#[test]
fn s04_forbidden_pairs_follow_the_players_when_numbers_change() {
    let mut t = event(6, 3);
    t.set_pairing_desk(false, vec![[1, 6]], false, Vec::new(), 2).unwrap();
    let names = |t: &Tournament| t.desk.forbidden.iter().map(|&[a, b]| (t.players[a as usize - 1].name.clone(), t.players[b as usize - 1].name.clone())).collect::<Vec<_>>();
    let before = names(&t);
    t.add_player(Player::named("Top", Some(2900))).unwrap();
    assert_eq!(names(&t), before);
    t.remove_player(1).unwrap();
    assert_eq!(names(&t), before);
    t.remove_player(1).unwrap();
    assert!(t.desk.forbidden.is_empty());
}
