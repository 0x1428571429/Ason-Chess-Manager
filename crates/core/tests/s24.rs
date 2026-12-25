//! S24, the compliance table: the absolute rules over very many events.
//! `S24_EVENTS=100000 cargo test --release -p op-core --test s24 -- --ignored`
//! `S24_SHARD`/`S24_SHARDS` split the events between machines. The random events have
//! 8 to 128 players, so that 100000 fit a night; FX-05 is the large one.

mod fx;

use std::path::PathBuf;

use op_core::checker::{fuzz, run};
use op_core::generator::{Dice, Params};
use op_pairing::reference::pair_trf;

fn bbp(trf: &str) -> Result<Vec<(u32, u32)>, String> {
    let boards = pair_trf(trf).map_err(|e| format!("{e:?}"))?;
    Ok(boards.into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect())
}

fn from_env(name: &str, default: u32) -> u32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
#[ignore = "long: FX-05 and 100000 random events"]
fn s24_b01_absolute_rules_over_fx05_and_random_events() {
    let failures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/failures");
    let (shards, shard) = (from_env("S24_SHARDS", 1).max(1), from_env("S24_SHARD", 0));
    let events = from_env("S24_EVENTS", 100_000).div_ceil(shards);
    if shard == 0 {
        let params = Params { players: 2000, rounds: 23, byes: 2, withdrawals: 0, forfeits: 1, seed: fx::SEED, ..Params::default() };
        let mut event = fx::fx05();
        event.rounds_planned = 23;
        let report = run(event, Dice(params.seed), &params, Some(&bbp), &failures).unwrap();
        assert!(report.passed() && report.rounds == 23, "{report:?}");
    }
    let report = fuzz(events, (8, 128), (5, 11), 24 + u64::from(shard) * u64::from(events), Some(&bbp), &failures).unwrap();
    println!("{report:?}");
    assert!(report.passed() && report.events == events && report.compared == report.rounds, "{report:?}");
}
