//! S10: the pairing window's options, accelerated pairings, and the engine
//! held to its rules. Invented players only.

mod fx;

use std::collections::{BTreeSet, HashSet};

use op_core::adjust::{Action, TagRule};
use op_core::pair_options::PairOptions;
use op_core::trf::Version;
use op_core::{ByeType, Error, GameResult, Player, System, Tournament};
use op_pairing::reference::pair_trf;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn swiss(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("Sample Open", System::Swiss, rounds);
    let list = (1..=players).map(|i| Player::named(&format!("Sample, Player{i:04}"), Some(2600 - i))).collect();
    t.add_players(list).unwrap();
    t
}

fn play(t: &mut Tournament, dice: &mut Dice) {
    let round = t.rounds.len() - 1;
    for board in 0..t.rounds[round].boards.len() {
        let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][dice.roll(3) as usize];
        t.set_result(round, board, Some(result)).unwrap();
    }
}

fn met(t: &Tournament, a: u32, b: u32) -> bool {
    t.rounds.iter().flat_map(|r| &r.boards).any(|g| (g.white.min(g.black), g.white.max(g.black)) == (a.min(b), a.max(b)))
}

/// The window's choices as they stand.
fn options(t: &Tournament) -> PairOptions {
    t.pair_preview().options
}

fn with(t: &mut Tournament, set: impl FnOnce(&mut PairOptions)) -> Result<(), Error> {
    let mut chosen = options(t);
    set(&mut chosen);
    t.pair_with(Some(&chosen), &[], "")
}

fn forbid(t: &mut Tournament, pairs: &[[u32; 2]]) {
    t.set_pairing_desk(false, pairs.to_vec(), false, Vec::new(), 2).unwrap();
}

#[test]
fn t01_the_window_starts_from_the_last_rounds_choices() {
    let mut t = swiss(12, 5);
    with(&mut t, |o| {
        (o.avoid, o.avoid_rounds, o.avoid_by, o.use_forbidden) = (true, 3, "federation".into(), false);
    })
    .unwrap();
    let next = options(&t);
    assert_eq!((next.avoid, next.avoid_rounds, next.avoid_by.as_str(), next.use_forbidden), (true, 3, "federation", false));
}

#[test]
fn t02_teammates_are_kept_apart_only_in_the_first_rounds() {
    let mut t = swiss(4, 3);
    for (i, p) in t.players.iter_mut().enumerate() {
        p.club = if i < 2 { "North" } else { "South" }.into();
    }
    let mut dice = Dice(2);
    for _ in 0..3 {
        with(&mut t, |o| o.avoid = true).unwrap();
        play(&mut t, &mut dice);
    }
    let same = |r: usize| t.rounds[r].boards.iter().filter(|g| (g.white <= 2) == (g.black <= 2)).count();
    assert_eq!((same(0), same(1), same(2)), (0, 0, 2));
    assert!(!t.desk.log.iter().any(|c| c.action == Action::ClubDropped));
}

#[test]
fn t03_a_forbidden_pair_never_meets() {
    let mut dice = Dice(3);
    for event in 0..100 {
        let players = 12 + dice.roll(20) as u32;
        let mut t = swiss(players, 5);
        let a = 1 + dice.roll(players.into()) as u32;
        let b = 1 + (a + dice.roll(u64::from(players - 1)) as u32) % players;
        forbid(&mut t, &[[a, b]]);
        for _ in 0..5 {
            t.pair_next_round().unwrap_or_else(|e| panic!("event {event}: {e:?}"));
            play(&mut t, &mut dice);
        }
        assert!(!met(&t, a, b), "event {event}: {a} met {b}");
    }
}

/// T04: the example of C.04.7 (2026-02): 161 players and nine rounds make a
/// group A of 82, five accelerated rounds, one point in three and half in two.
/// The pairings are those bbpPairings makes of our report.
#[test]
fn t04_the_baku_example_of_c_04_7() {
    let mut t = swiss(161, 9);
    let mut dice = Dice(4);
    with(&mut t, |o| o.accelerated = true).unwrap();
    assert_eq!(t.accelerated_group, 82);
    for r in 1..6u32 {
        play(&mut t, &mut dice);
        let report = t.trf_report(Version::Trf26, Some(r)).unwrap().replace("\r\n", "\n");
        let theirs: BTreeSet<(u32, u32)> = pair_trf(&report).unwrap().into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect();
        t.pair_next_round().unwrap();
        assert_eq!(games(&t, r as usize), theirs, "round {}", r + 1);
    }
    let view = serde_json::to_value(&op_core::views(std::slice::from_ref(&t))[0]).unwrap();
    let points = |n: usize| serde_json::from_value::<Vec<u32>>(view["accelerationPoints"][n - 1].clone()).unwrap();
    assert_eq!(points(1), [2, 2, 2, 1, 1, 0]);
    assert_eq!(points(82), points(1));
    // Group B has none at all.
    assert!(points(83).iter().all(|&p| p == 0));
}

fn games(t: &Tournament, r: usize) -> BTreeSet<(u32, u32)> {
    let round = &t.rounds[r];
    let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
    round.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect()
}

#[test]
fn t05_virtual_points_are_not_in_the_standings() {
    let mut t = swiss(20, 7);
    with(&mut t, |o| o.accelerated = true).unwrap();
    play(&mut t, &mut Dice(5));
    let total: f64 = t.standings().iter().map(|s| s.points).sum();
    assert_eq!(total, 10.0);
}

#[test]
fn t06_acceleration_cannot_be_switched_on_after_round_one() {
    let mut t = swiss(20, 7);
    t.pair_next_round().unwrap();
    play(&mut t, &mut Dice(6));
    assert_eq!(with(&mut t, |o| o.accelerated = true), Err(Error::AccelerationLate));
    assert_eq!((t.accelerated, t.rounds.len()), (false, 1));
}

#[test]
fn t06_switching_acceleration_off_stops_the_virtual_points_and_is_logged() {
    let mut t = swiss(20, 7);
    with(&mut t, |o| o.accelerated = true).unwrap();
    play(&mut t, &mut Dice(6));
    with(&mut t, |o| o.accelerated = false).unwrap();
    assert!(!options(&t).accelerated);
    assert!(t.desk.log.iter().any(|c| c.action == Action::AccelerationStopped && c.round == 2));
}

#[test]
fn t07_the_rest_are_paired_in_the_same_round() {
    let mut t = swiss(21, 5);
    t.pair_next_round().unwrap();
    play(&mut t, &mut Dice(7));
    with(&mut t, |o| o.tables = 5).unwrap();
    assert_eq!((t.rounds.len(), t.rounds[1].boards.len(), t.rounds[1].partial), (2, 5, true));
    assert!(t.rounds[1].byes.is_empty());
    let first: Vec<_> = t.rounds[1].boards.iter().map(|g| (g.white, g.black)).collect();
    let preview = t.pair_preview();
    assert_eq!((preview.rest, preview.round, preview.playing), (true, 2, 11));
    with(&mut t, |_| ()).unwrap();
    let round = &t.rounds[1];
    assert_eq!((t.rounds.len(), round.boards.len(), round.byes.len(), round.partial), (2, 10, 1, false));
    assert_eq!(round.boards[..5].iter().map(|g| (g.white, g.black)).collect::<Vec<_>>(), first);
    let seated: HashSet<u32> = round.boards.iter().flat_map(|g| [g.white, g.black]).chain(round.byes.iter().map(|b| b.player)).collect();
    assert_eq!(seated.len(), 21);
}

/// T08 and S10-N01: the lot for the first colour is what is paired and written.
#[test]
fn t08_s10_n01_the_drawn_colour_is_in_the_pairing_and_the_report() {
    for (seed, black) in [(2, false), (3, true)] {
        let mut t = swiss(8, 3);
        with(&mut t, |o| (o.colour, o.seed) = ("draw".into(), seed)).unwrap();
        assert_eq!((t.colour_drawn, t.black_first), (true, black));
        assert_eq!(t.rounds[0].boards.iter().any(|g| g.black == 1), black);
        let report = t.trf_report(Version::Trf26, None).unwrap();
        assert!(report.contains(if black { "152 B" } else { "152 W" }), "{report}");
    }
}

#[test]
fn s10_b02_no_more_rounds_than_the_players_can_be_paired_for() {
    let mut t = swiss(8, 5);
    let set = |t: &mut Tournament, rounds| t.set_options(Default::default(), rounds, 1, false, false, Vec::new(), false);
    assert_eq!(set(&mut t, 7), Ok(()));
    assert_eq!(set(&mut t, 8), Err(Error::TooManyRounds));
    assert_eq!(t.rounds_planned, 7);
}

#[test]
fn s10_e04_e05_with_nobody_to_meet_the_pairs_in_the_way_are_named() {
    let mut t = swiss(4, 3);
    forbid(&mut t, &[[1, 2], [1, 3], [1, 4]]);
    assert_eq!(with(&mut t, |_| ()), Err(Error::NoValidPairing));
    assert!(t.rounds.is_empty());
    let conflicts = t.pair_conflicts();
    assert_eq!((conflicts.len(), conflicts[0].player), (1, 1));
    assert_eq!(conflicts[0].pairs, [[1, 2], [1, 3], [1, 4]]);
    forbid(&mut t, &[[1, 3], [1, 4]]);
    with(&mut t, |_| ()).unwrap();
    assert_eq!(t.rounds[0].boards.len(), 2);
    assert!(met(&t, 1, 2));
}

#[test]
fn t_r2_03_three_of_a_family_never_meet() {
    let mut dice = Dice(23);
    for event in 0..100 {
        let mut t = swiss(16 + dice.roll(8) as u32, 5);
        let family = [2, 7, 11];
        for n in family {
            t.players[n - 1].tags = vec!["张家".into()];
        }
        t.set_pairing_desk(false, Vec::new(), false, vec![TagRule { tag: "张家".into(), rounds: 0 }], 2).unwrap();
        for _ in 0..5 {
            t.pair_next_round().unwrap_or_else(|e| panic!("event {event}: {e:?}"));
            play(&mut t, &mut dice);
        }
        for (a, b) in [(2, 7), (2, 11), (7, 11)] {
            assert!(!met(&t, a, b), "event {event}");
        }
    }
}

/// T-C-10. With this many rounds a Swiss can run out of opponents before the
/// last one, for bbpPairings too; such an event is checked up to there.
#[test]
fn t_c_10_nobody_gets_the_pairing_bye_twice() {
    let base = swiss(7, 6);
    let mut rounds = 0;
    for event in 0..10_000u64 {
        let mut dice = Dice(event * 31 + 7);
        let mut t = base.clone();
        for r in 0..6 {
            match t.pair_next_round() {
                Ok(()) => play(&mut t, &mut dice),
                Err(e) => {
                    assert_eq!((e, r >= 4), (Error::NoValidPairing, true), "event {event}");
                    break;
                }
            }
        }
        let byes: Vec<u32> = t.rounds.iter().flat_map(|r| &r.byes).filter(|b| b.kind == ByeType::Pairing).map(|b| b.player).collect();
        assert_eq!(byes.iter().collect::<HashSet<_>>().len(), byes.len(), "event {event}: {byes:?}");
        rounds += t.rounds.len();
    }
    assert!(rounds > 50_000, "{rounds}");
}

#[test]
fn t_c_76_eight_players_over_seven_rounds_become_a_berger_round_robin() {
    let mut t = swiss(8, 7);
    t.set_system(System::RoundRobin).unwrap();
    assert_eq!((t.system, t.rounds_planned, t.players.len()), (System::RoundRobin, 7, 8));
    let mut berger = Tournament::new("Sample Open", System::RoundRobin, 0);
    berger.add_players(t.players.clone()).unwrap();
    let mut pairs = HashSet::new();
    for r in 0..7 {
        t.pair_next_round().unwrap();
        berger.pair_next_round().unwrap();
        assert_eq!(games(&t, r), games(&berger, r));
        pairs.extend(t.rounds[r].boards.iter().map(|g| (g.white.min(g.black), g.white.max(g.black))));
        play(&mut t, &mut Dice(76));
        play(&mut berger, &mut Dice(76));
    }
    assert_eq!(pairs.len(), 28);
    assert_eq!(t.set_system(System::Swiss), Err(Error::AlreadyStarted));
}

/// T10: the rounds of 1000 random events, one by one, against bbpPairings.
#[test]
fn t10_a_thousand_random_events_agree_with_the_reference_engine() {
    let mut dice = Dice(10);
    let mut rounds_compared = 0;
    for event in 0..1000u32 {
        let rounds = 3 + dice.roll(5) as u32;
        let players = rounds + 3 + dice.roll(40) as u32;
        let mut t = swiss(players, rounds);
        for r in 0..rounds {
            let theirs: Option<BTreeSet<(u32, u32)>> = (r > 0).then(|| {
                let report = t.trf_report(Version::Trf26, Some(r)).unwrap().replace("\r\n", "\n");
                let bbp = pair_trf(&report).unwrap_or_else(|e| panic!("event {event} round {}: {e:?}\n{report}", r + 1));
                bbp.into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect()
            });
            t.pair_next_round().unwrap_or_else(|e| panic!("event {event}: {e:?}"));
            if let Some(theirs) = theirs {
                assert_eq!(games(&t, r as usize), theirs, "event {event} round {}\n{}", r + 1, t.trf());
                rounds_compared += 1;
            }
            play(&mut t, &mut dice);
        }
    }
    assert!(rounds_compared > 3000, "{rounds_compared}");
}
