//! The pairing tools: they take TRF or an event file and change nothing but
//! what `--out` names.

use std::path::Path;

use op_core::checker::{self, Reference, ScaleReport, Status};
use op_core::generator::{self, Params};
use op_core::Tournament;
use serde_json::json;

use crate::event::chosen;
use crate::{Args, Done, Failure, Outcome};

/// A TRF report, or one event of an event file.
fn load(args: &Args, path: &str) -> Result<Tournament, Failure> {
    let text = args.text(path)?;
    if text.trim_start().starts_with('[') {
        let mut events: Vec<Tournament> = serde_json::from_str(&text).map_err(|_| args.fail(2, "badFile", path))?;
        if !events.iter().all(Tournament::consistent) {
            return Err(args.fail(2, "badFile", path));
        }
        let index = chosen(args, &events)?;
        Ok(events.swap_remove(index))
    } else if text.trim_start().starts_with('{') {
        Tournament::from_json(&text).map_err(|_| args.fail(2, "badFile", path))
    } else {
        Tournament::from_trf(&text).map_err(|_| args.fail(2, "badFile", path))
    }
}

fn check(args: &Args) -> Outcome {
    let t = load(args, args.need("--in")?)?;
    let report = t.check_pairings();
    let lang = &args.lang;
    let mut lines = Vec::new();
    for round in &report.rounds {
        let tables = round.tables.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let key = match round.status {
            Status::Same => "same",
            Status::Differs => "differs",
            Status::Manual => "manual",
            Status::Unpairable => "unpairable",
            Status::Partial => "partial",
        };
        lines.push(format!("{}  {}", lang.say("round", &[&round.round.to_string()]), lang.say(key, &[&tables])));
    }
    for p in &report.seats {
        let name = &t.players[p.player as usize - 1].name;
        let key = if p.trouble == checker::SeatTrouble::Missing { "missing" } else { "twice" };
        lines.push(lang.say(key, &[&p.round.to_string(), name]));
    }
    let a = &report.absolute;
    let counts = [a.repeats.len(), a.thrice.len(), a.balance.len(), a.second_byes.len()].map(|n| n.to_string());
    lines.push(lang.say("absolute", &[&counts[0], &counts[1], &counts[2], &counts[3]]));
    let exit = if report.passed() { 0 } else { 2 };
    let mut done = Done::new(lines.join("\n"), serde_json::to_value(&report).unwrap_or_default());
    done.exit = exit;
    if args.get("--out").is_some() {
        args.write(done.text.as_bytes())?;
    }
    Ok(done)
}

/// Pairs one round of a TRF report from the rounds before it.
fn pair(args: &Args) -> Outcome {
    let mut t = load(args, args.need("--in")?)?;
    let round: usize = args.number("--round")?.unwrap_or(t.rounds.len() + 1);
    if round == 0 || round > t.rounds.len() + 1 {
        return Err(args.fail(1, "badNumber", "--round"));
    }
    t.rounds.truncate(round - 1);
    t.rounds_planned = t.rounds_planned.max(round as u32);
    t.pair_next_round().map_err(|e| args.refused(e))?;
    args.write(t.trf_with_pairing().as_bytes())
}

fn range(args: &Args, name: &str, usual: (u32, u32)) -> Result<(u32, u32), Failure> {
    let Some(text) = args.get(name) else { return Ok(usual) };
    let (low, high) = text.split_once("..").unwrap_or((text, text));
    match (low.parse(), high.parse()) {
        (Ok(low), Ok(high)) if low <= high => Ok((low, high)),
        _ => Err(args.fail(1, "badValue", text)),
    }
}

fn params(args: &Args) -> Result<Params, Failure> {
    let usual = Params::default();
    Ok(Params {
        players: args.number("--players")?.unwrap_or(usual.players),
        rounds: args.number("--rounds")?.unwrap_or(usual.rounds),
        mean: args.number("--mean")?.unwrap_or(usual.mean),
        deviation: args.number("--deviation")?.unwrap_or(usual.deviation),
        unrated: args.number("--unrated")?.unwrap_or(usual.unrated),
        draws: args.number("--draws")?.unwrap_or(usual.draws),
        forfeits: args.number("--forfeits")?.unwrap_or(usual.forfeits),
        byes: args.number("--byes")?.unwrap_or(usual.byes),
        withdrawals: args.number("--withdrawals")?.unwrap_or(usual.withdrawals),
        late: args.number("--late")?.unwrap_or(usual.late),
        accelerated: args.has("--accelerated"),
        seed: args.number("--seed")?.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64)),
    })
}

#[cfg(feature = "reference")]
fn bbp(_: &Args) -> Result<Option<Reference<'static>>, Failure> {
    Ok(Some(&checker::bbp))
}

#[cfg(not(feature = "reference"))]
fn bbp(args: &Args) -> Result<Option<Reference<'static>>, Failure> {
    Err(args.fail(1, "noBbp", "bbp"))
}

fn reference(args: &Args) -> Result<Option<Reference<'static>>, Failure> {
    match args.get("--compare") {
        None => Ok(None),
        Some("bbp") => bbp(args),
        Some(other) => Err(args.fail(1, "badValue", other)),
    }
}

fn scale(args: &Args, report: ScaleReport) -> Outcome {
    let lang = &args.lang;
    let numbers = [report.events, report.rounds, report.most_difference, report.thrice, report.seat_problems, report.differing].map(|n| n.to_string());
    let words: Vec<&str> = numbers.iter().map(String::as_str).collect();
    let mut done = Done::new(lang.say("scale", &words), serde_json::to_value(&report).unwrap_or_default());
    done.exit = if report.passed() { 0 } else { 2 };
    Ok(done)
}

pub fn run(args: &Args, command: &str) -> Outcome {
    match command {
        "check" => check(args),
        "pair" => pair(args),
        "generate" => {
            let params = params(args)?;
            args.need("--out")?;
            let name = format!("Test {}x{} seed {}", params.players, params.rounds, params.seed);
            let t = generator::generate(&params, &name).map_err(|e| args.refused(e))?;
            // A .json name asks for an event file, anything else for TRF.
            let out = args.need("--out")?;
            let bytes = if out.ends_with(".json") { serde_json::to_vec_pretty(&[&t]).unwrap_or_default() } else { t.trf().into_bytes() };
            let mut done = args.write(&bytes)?;
            done.json = json!({ "written": out, "players": t.players.len(), "rounds": t.rounds.len(), "seed": params.seed });
            Ok(done)
        }
        "fuzz" | "stress" => {
            let failures = Path::new(args.get("--failures").unwrap_or("failures"));
            let reference = reference(args)?;
            let report = if command == "stress" {
                checker::stress(&params(args)?, reference, failures)
            } else {
                let count = args.number("--count")?.unwrap_or(1000);
                let players = range(args, "--players", (50, 500))?;
                let rounds = range(args, "--rounds", (7, 13))?;
                checker::fuzz(count, players, rounds, args.number("--seed")?.unwrap_or(1), reference, failures)
            };
            scale(args, report.map_err(|e| args.refused(e))?)
        }
        "pairing-input" => {
            // The file is only read: nothing is locked, saved or logged.
            let path = args.word(1).ok_or_else(|| args.fail(1, "needsOption", "FILE"))?;
            let t = load(args, path)?;
            let round: u32 = args.needed("--round")?;
            let files = t.engine_files(round).map_err(|e| args.refused(e))?;
            let name = args.lang.say("inputName", &[op_core::file_name(&t.name, "_").trim_end_matches('_'), &round.to_string()]);
            let out = args.get("--out").unwrap_or(&name);
            std::fs::write(out, files.zip()).map_err(|_| args.fail(1, "notWritten", out))?;
            Ok(Done::new(args.lang.say("written", &[out]), json!({ "written": out })))
        }
        _ => Err(args.fail(1, "unknown", command)),
    }
}
