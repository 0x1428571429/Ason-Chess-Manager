//! `osm-tui FILE` (S19 R90): players, pairings and standings in a terminal of
//! at least 80 columns, for entering results. The same engine, event file and
//! lock as the window.

#[path = "../osm-cli/lang.rs"]
mod lang;
mod screen;
#[path = "../../../../../app/src-tauri/src/store.rs"]
#[allow(dead_code)]
mod store;
mod terminal;

use std::io::Write as _;
use std::process::ExitCode;

use lang::Lang;
use op_core::Tournament;
use screen::{Act, Screen};
use store::Store;

const NARROWEST: usize = 80;

fn draw(lines: &[String]) {
    let mut out = std::io::stdout();
    let _ = write!(out, "\x1b[H\x1b[2J{}", lines.join("\r\n"));
    let _ = out.flush();
}

fn run(args: &[String]) -> Result<(), String> {
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let lang = Lang::of(option("--lang").map_or("en", String::as_str)).ok_or("--lang")?;
    let path = args.first().filter(|a| !a.starts_with("--")).ok_or("osm-tui FILE [--event N] [--lang CODE]")?;
    let path = std::path::PathBuf::from(path);
    if !path.is_file() {
        return Err(lang.say("noFile", &[&path.to_string_lossy()]));
    }
    if terminal::size().0 < NARROWEST {
        return Err(lang.say("tooNarrow", &[]));
    }
    let store = Store::open(path).map_err(|e| e.to_string())?;
    let index = option("--event").and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.saturating_sub(1));
    let read = || store.read(index, Tournament::clone);
    let mut event = read()?;
    let mut screen = Screen::new(&event);
    if store.read_only() {
        screen.message = lang.say("alreadyOpen", &[]);
    }
    let _raw = terminal::Raw::on();
    let mut input = std::io::stdin().lock();
    loop {
        let (columns, rows) = terminal::size();
        if columns < NARROWEST {
            draw(&[lang.say("tooNarrow", &[])]);
        } else {
            draw(&screen.frame(&event, &lang, columns, rows));
        }
        let Some(key) = terminal::key(&mut input) else { return Ok(()) };
        let done = match screen.press(key, &event, &lang) {
            None => continue,
            Some(Act::Result { round, board, result }) => store.edit(index, |t| t.set_result(round, board, result)).map(|_| false),
            Some(Act::Pair) => store
                .edit(index, |t| {
                    t.pair_with(None, &[], "")?;
                    t.note_versions();
                    Ok(())
                })
                .map(|_| true),
        };
        match done {
            Ok(paired) => {
                event = read()?;
                if paired {
                    screen = Screen::new(&event);
                }
            }
            Err(code) => screen.message = code,
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}
