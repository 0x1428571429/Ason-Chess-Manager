//! S27, why a round was paired as it was. Invented players only.

mod fx;

use std::time::{Duration, Instant};

use fx::fx02_at_plus;
use op_core::trf::{read, Version};
use op_core::{set_recording, GameResult, Player, System, Tournament, WhyNot};

fn event(players: u32, rounds: u32) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, rounds);
    t.add_players((1..=players).map(|i| Player::named(&format!("Player {i}"), Some(3000 - i))).collect()).unwrap();
    t
}

/// A round paired and played, the results drawn from `seed`.
fn play(t: &mut Tournament, seed: &mut u64) {
    let round = t.rounds.len() - 1;
    for board in 0..t.rounds[round].boards.len() {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let result = [GameResult::WhiteWins, GameResult::BlackWins, GameResult::Draw, GameResult::WhiteForfeitWin][(*seed >> 61) as usize % 4];
        t.set_result(round, board, Some(result)).unwrap();
    }
}

#[test]
fn s27_t01_the_record_changes_no_pairing_in_a_thousand_events() {
    let mut seed = 7;
    for event_number in 0..1000 {
        let players = 4 + event_number % 9;
        let mut with = event(players, 3);
        let mut without = with.clone();
        let start = seed;
        for _ in 0..3 {
            let a = with.pair_next_round();
            set_recording(false);
            let b = without.pair_next_round();
            set_recording(true);
            assert_eq!(a, b);
            if a.is_err() {
                break;
            }
            assert_eq!(with.rounds, without.rounds, "event {event_number}");
            assert!(without.desk.traces.is_empty());
            let mut other = seed;
            play(&mut with, &mut seed);
            play(&mut without, &mut other);
        }
        assert_ne!(seed, start);
    }
}

#[test]
#[ignore = "about five minutes: cargo test --release -p op-core s27_t02 -- --ignored"]
fn s27_t02_keeping_the_record_costs_at_most_a_tenth() {
    let mut t = event(2000, 9);
    let mut seed = 11;
    set_recording(false);
    for _ in 0..4 {
        t.pair_next_round().unwrap();
        play(&mut t, &mut seed);
    }
    let time = |on: bool| -> Duration {
        set_recording(on);
        (0..5)
            .map(|_| {
                let mut next = t.clone();
                let start = Instant::now();
                next.pair_next_round().unwrap();
                start.elapsed()
            })
            .min()
            .unwrap()
    };
    let (without, with) = (time(false), time(true));
    set_recording(true);
    println!("2000 players: {without:?} without the record, {with:?} with it");
    assert!(with.as_secs_f64() <= without.as_secs_f64() * 1.10, "{with:?} against {without:?}");
}

#[test]
fn s27_t03_the_colours_told_are_those_played() {
    let t = fx02_at_plus(5);
    for board in 0..t.rounds[5].boards.len() {
        let told = t.explain_pairing(6, board, false).unwrap();
        assert!(told.recorded && told.manual.is_none());
        for side in &told.sides {
            let played = |white: bool| {
                t.rounds[..5].iter().flat_map(|r| &r.boards).filter(|g| (if white { g.white } else { g.black }) == side.tpn && !g.result.is_some_and(|r| r.forfeit())).count() as u32
            };
            assert_eq!((side.white, side.black), (played(true), played(false)), "player {}", side.tpn);
        }
        if let [white, black] = &told.sides[..] {
            assert!(white.preference != "b" || black.preference == "b", "board {board}");
        }
    }
}

/// Two who met in round 3, asked about in round 6.
fn met_in_three(t: &Tournament) -> (u32, u32) {
    let game = &t.rounds[2].boards[0];
    (game.white, game.black)
}

#[test]
fn s27_t04_two_who_have_met_are_told_so() {
    let t = fx02_at_plus(5);
    let (a, b) = met_in_three(&t);
    assert_eq!(t.why_not(6, a, b), Ok(WhyNot::Met { round: 3 }));
}

#[test]
fn s27_t05_asking_why_not_changes_nothing() {
    let t = fx02_at_plus(5);
    let before = serde_json::to_string(&t).unwrap();
    for other in 1..=40 {
        let _ = t.why_not(6, t.rounds[5].boards[0].white, other);
    }
    t.candidates(6, 1).unwrap();
    assert_eq!(serde_json::to_string(&t).unwrap(), before);
}

/// Eight players after a round White won everywhere: four on a point, four on none.
fn two_groups() -> Tournament {
    let mut t = event(8, 3);
    t.pair_next_round().unwrap();
    for board in 0..4 {
        t.set_result(0, board, Some(GameResult::WhiteWins)).unwrap();
    }
    t.pair_next_round().unwrap();
    t
}

#[test]
fn s27_n01_a_pairing_that_floats_two_more_is_worse_on_the_floaters() {
    let t = two_groups();
    let trace = &t.desk.traces[&2];
    assert!(trace.boards.iter().all(|b| b.float_info == 0));
    let winner = trace.boards[0].white.clone();
    let loser = trace.boards.iter().flat_map(|b| [&b.white, &b.black]).find(|p| p.score < winner.score && t.why_not(2, winner.tpn, p.tpn) != Ok(WhyNot::Met { round: 1 })).unwrap();
    assert_eq!(t.why_not(2, winner.tpn, loser.tpn), Ok(WhyNot::Floaters { then: 2, now: 0, criterion: 6 }));
}

#[test]
fn s27_n02_another_pairing_as_good_gives_way_to_the_order_of_the_numbers() {
    let t = fx02_at_plus(5);
    let equal = t.rounds[5].boards.iter().any(|g| (1..=40).any(|x| x != g.white && x != g.black && t.why_not(6, g.white, x) == Ok(WhyNot::Equal)));
    assert!(equal);
}

#[test]
fn s27_e02_a_round_from_a_report_has_no_record_until_asked_to_work_one_out() {
    let source = fx02_at_plus(4);
    let t = read(&source.trf_report(Version::Trf16, None).unwrap(), None).unwrap().tournament;
    let told = t.explain_pairing(4, 0, false).unwrap();
    assert!(!told.recorded && told.sides.is_empty());
    let rounds = t.rounds.clone();
    assert!(t.explain_pairing(4, 0, true).unwrap().recorded);
    assert_eq!(t.rounds, rounds);
    assert!(t.desk.traces.is_empty());
}

#[test]
fn s27_e01_two_who_met_in_round_three_are_answered_with_that_round() {
    let t = fx02_at_plus(5);
    let (a, b) = met_in_three(&t);
    assert_eq!(t.why_not(6, b, a), Ok(WhyNot::Met { round: 3 }));
}

#[test]
fn s27_t07_the_results_page_tells_no_explanation_until_asked_to() {
    let mut t = two_groups();
    assert!(t.published()["rounds"][1].get("why").is_none());
    t.desk.public_explanations = true;
    let shown = t.published();
    let why = shown["rounds"][1]["why"].as_array().unwrap();
    assert_eq!(why.len(), t.rounds[1].boards.len());
    assert_eq!(why[0]["white"]["score"], 1.0);
    let text = shown.to_string();
    assert!(!text.contains("traces") && !text.contains("colorReason"));
}

#[test]
fn s27_t_r2_10_the_engine_s_opponent_leads_the_candidates() {
    let t = fx02_at_plus(5);
    for game in &t.rounds[5].boards {
        let first = &t.candidates(6, game.white).unwrap()[0];
        assert_eq!((first.player, first.suitability), (game.black, Some(100)));
    }
}

#[test]
fn s27_n04_the_column_of_the_rest_agrees_with_why_not() {
    let t = fx02_at_plus(5);
    let player = t.rounds[5].boards[0].white;
    for candidate in t.candidates(6, player).unwrap() {
        if candidate.met.is_some() || candidate.forbidden {
            continue;
        }
        let why = t.why_not(6, player, candidate.player).ok();
        assert_eq!(!candidate.rest, why == Some(WhyNot::Unpairable), "{}: {why:?}", candidate.player);
    }
}

#[test]
fn s27_each_relaxed_criterion_is_named_once() {
    let t = fx02_at_plus(5);
    for trace in t.desk.traces.values() {
        let mut once = trace.criteria_relaxed.clone();
        once.dedup();
        assert!(once == trace.criteria_relaxed && once.len() <= 8, "{once:?}");
    }
}
