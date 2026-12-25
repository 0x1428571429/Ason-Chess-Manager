//! S19: the long tests against bbpPairings. They are run by name:
//! `cargo test --release -p op-core --test s19_scale -- --ignored --nocapture`

mod fx;

use std::path::PathBuf;
use std::time::Instant;

use op_core::checker::{fuzz, run, stress, ScaleReport};
use op_core::generator::{Dice, Params};
use op_pairing::reference::pair_trf;

fn bbp(trf: &str) -> Result<Vec<(u32, u32)>, String> {
    let boards = pair_trf(trf).map_err(|e| format!("{e:?}"))?;
    Ok(boards.into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect())
}

/// Where a failing event is kept, to be run again.
fn failures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/failures")
}

fn all_three(report: &ScaleReport, what: &str, started: Instant) {
    println!("{what}: {report:?} in {:?}", started.elapsed());
    assert!(report.passed(), "{report:?}; kept under {}", failures().display());
    assert!(report.most_difference <= 2 || report.allowed > 0, "{report:?}");
    assert_eq!(report.compared, report.rounds);
}

#[test]
#[ignore = "long: a thousand events against bbpPairings"]
fn t05_a_thousand_random_events_match_bbp() {
    let started = Instant::now();
    let report = fuzz(1000, (20, 200), (5, 11), 1, Some(&bbp), &failures()).unwrap();
    assert_eq!(report.events, 1000);
    all_three(&report, "fuzz", started);
}

#[test]
#[ignore = "long: 2000 players, 23 rounds, against bbpPairings"]
fn s19_b02_fx05_passes_the_stress_test() {
    let started = Instant::now();
    let params = Params { players: 2000, rounds: 23, byes: 2, withdrawals: 0, forfeits: 1, seed: fx::SEED, ..Params::default() };
    let mut event = fx::fx05();
    event.rounds_planned = 23;
    let report = run(event, Dice(params.seed), &params, Some(&bbp), &failures()).unwrap();
    assert_eq!(report.rounds, 23);
    all_three(&report, "FX-05", started);
}

#[test]
#[ignore = "long: 2000 players, 23 rounds, against bbpPairings"]
fn t_c_156_stress_2000_players_23_rounds() {
    let started = Instant::now();
    let params = Params { players: 2000, rounds: 23, seed: 156, ..Params::default() };
    let report = stress(&params, Some(&bbp), &failures()).unwrap();
    assert_eq!(report.rounds, 23);
    all_three(&report, "stress", started);
}

#[test]
#[ignore = "long: 20000 players, 11 rounds"]
fn t06_twenty_thousand_players_are_generated_and_paired_for_11_rounds() {
    let started = Instant::now();
    let params = Params { players: 20_000, rounds: 11, seed: 6, ..Params::default() };
    let mut last = started;
    let event = op_core::generator::generate_with(&params, "T06", |t| {
        println!("round {}: {:?}", t.rounds.len(), last.elapsed());
        last = Instant::now();
    })
    .unwrap();
    println!("T06: {} players, {} rounds in {:?}", event.players.len(), event.rounds.len(), started.elapsed());
    assert_eq!(event.rounds.len(), 11);
}

#[test]
fn a_difference_is_kept_to_be_run_again() {
    let folder = failures().join("self-test");
    let _ = std::fs::remove_dir_all(&folder);
    let wrong = |trf: &str| bbp(trf).map(|mut pairs| {
        pairs.pop();
        pairs
    });
    let report = stress(&Params { players: 8, rounds: 1, seed: 3, ..Params::default() }, Some(&wrong), &folder).unwrap();
    assert!(!report.passed() && report.differing == 1);
    assert!(folder.join("seed3-players8-round1.trf").exists() && folder.join("seed3-players8.json").exists());
}
