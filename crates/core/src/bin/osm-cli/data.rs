//! Files in and out: TRF, the whole event (.osm), the chess-results XML, PGN
//! and the FIDE report.

use op_core::shelf::Call;
use op_core::trf::Version;
use op_core::{pgn, Tournament};
use serde_json::{json, Value};

use crate::event::{chosen, open};
use crate::{Args, Done, Outcome};

fn bytes_of(value: &Value) -> Vec<u8> {
    value.as_array().into_iter().flatten().filter_map(|b| b.as_u64().map(|b| b as u8)).collect()
}

/// A shelf command as the screen writes it.
fn shelf(args: &Args, store: &crate::store::Store, call: Value) -> Result<Value, crate::Failure> {
    store.shelf(call).map_err(|e| args.code(&e))
}

fn done(args: &Args) -> Outcome {
    Ok(Done::new(args.lang.say("done", &[]), json!({ "ok": true })))
}

pub fn run(args: &Args, command: &str) -> Outcome {
    // `chess-results export-xml FILE`; the others are `command FILE`.
    let (command, at) = match (command, args.word(1)) {
        ("chess-results", Some("export-xml")) => ("export-sm-xml", 2),
        ("chess-results", other) => return Err(args.fail(1, "unknown", other.unwrap_or_default())),
        _ => (command, 1),
    };
    if matches!(command, "import-trf" | "import-state") {
        // These bring an event into a file, which may not be there yet.
        let path = args.word(1).ok_or_else(|| args.fail(1, "needsOption", "FILE"))?.into();
        let from = args.need("--in")?;
        let bytes = args.input(from)?;
        let store = open(args, path)?;
        if command == "import-trf" {
            let event = Tournament::from_trf(&args.text(from)?).map_err(|e| args.refused(e))?;
            store.change(|all| {
                all.push(event);
                Ok(())
            })
            .map_err(|e| args.code(&e))?;
        } else {
            let call = json!({ "import": { "bytes": bytes, "over": args.has("--over") } });
            serde_json::from_value::<Call>(call.clone()).map_err(|_| args.fail(2, "badFile", from))?;
            shelf(args, &store, call)?;
        }
        return done(args);
    }
    let store = open(args, args.file(at)?)?;
    let events = store.events().map_err(|e| args.code(&e))?;
    let index = chosen(args, &events)?;
    let t = &events[index];
    match command {
        "export-trf" => {
            let version = match args.get("--format") {
                None | Some("trf26") => Version::Trf26,
                Some("trf16") => Version::Trf16,
                Some(other) => return Err(args.fail(1, "badValue", other)),
            };
            args.write(t.trf_report(version, None).map_err(|e| args.refused(e))?.as_bytes())
        }
        "export-state" => {
            args.need("--out")?;
            let answer = shelf(args, &store, json!({ "export": { "index": index, "contacts": args.has("--contacts") } }))?;
            args.write(&bytes_of(&answer))
        }
        "diff-state" => {
            let other = args.input(args.need("--in")?)?;
            let answer = shelf(args, &store, json!({ "compare": { "index": index, "bytes": other } }))?;
            Ok(Done::new(serde_json::to_string_pretty(&answer).unwrap_or_default(), answer))
        }
        "merge-state" => {
            let other = args.input(args.need("--in")?)?;
            let picks: Vec<&str> = args.get("--take").map(|t| t.split(',').collect()).unwrap_or_default();
            shelf(args, &store, json!({ "merge": { "index": index, "bytes": other, "picks": picks } }))?;
            done(args)
        }
        "export-sm-xml" => args.write(t.chess_results_xml().map_err(|e| args.refused(e))?.as_bytes()),
        "validate-pgn" | "import-pgn" => {
            let text = args.text(args.need("--in")?)?;
            let options: pgn::Options = serde_json::from_value(json!({})).map_err(|_| args.fail(1, "badValue", "pgn"))?;
            let rows = t.pgn_preview(&text, &options).map_err(|e| args.refused(e))?;
            let json = serde_json::to_value(&rows).unwrap_or_default();
            if command == "import-pgn" {
                store.edit(index, |t| t.pgn_import(&text, &options)).map_err(|e| args.code(&e))?;
            }
            Ok(Done::new(serde_json::to_string_pretty(&json).unwrap_or_default(), json))
        }
        "adjust-pgn" => {
            let games = args.text(args.need("--in")?)?;
            args.write(t.adjust_pgn(&games).map_err(|e| args.refused(e))?.as_bytes())
        }
        "report" => {
            // Only the FIDE report is made by the program.
            match args.need("--federation")? {
                "fide" => {}
                other => return Err(args.fail(1, "badValue", other)),
            }
            let summary = serde_json::to_value(t.post_report()).unwrap_or_default();
            let report = t.trf_report(Version::Trf26, None).map_err(|e| args.refused(e))?;
            let mut made = args.write(report.as_bytes())?;
            made.json = summary;
            Ok(made)
        }
        _ => Err(args.fail(1, "unknown", command)),
    }
}
