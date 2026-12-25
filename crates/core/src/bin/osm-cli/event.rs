//! Running an event: every change goes through the store the window uses, so it
//! is journalled, snapshotted and can be undone there as here.

use std::fmt::Write as _;

use op_core::{ByeType, GameResult, Info, Player, System, TieBreakSpec, Tournament};
use serde_json::{json, Value};

use crate::store::Store;
use crate::{Args, Done, Failure, Outcome};

/// The store of `path`; refused while the window holds it open (S14).
pub fn open(args: &Args, path: std::path::PathBuf) -> Result<Store, Failure> {
    let store = Store::open(path).map_err(|e| args.fail(2, "refused", &e.to_string()))?;
    Ok(store)
}

/// Which event of the file is meant: `--event N`, or the only one.
pub fn chosen(args: &Args, events: &[Tournament]) -> Result<usize, Failure> {
    let index = match args.number::<usize>("--event")? {
        Some(n) => n.checked_sub(1),
        None if events.len() == 1 => Some(0),
        None => return Err(args.fail(1, "needsOption", "--event")),
    };
    index.filter(|&i| i < events.len()).ok_or_else(|| args.fail(1, "badNumber", "--event"))
}

fn result_of(text: &str) -> Option<Option<GameResult>> {
    use GameResult::*;
    Some(match text {
        "1-0" => Some(WhiteWins),
        "0-1" => Some(BlackWins),
        "1/2" | "=" => Some(Draw),
        "+-" => Some(WhiteForfeitWin),
        "-+" => Some(BlackForfeitWin),
        "--" => Some(DoubleForfeit),
        "none" => None,
        _ => return None,
    })
}

pub fn result_text(result: Option<GameResult>) -> &'static str {
    use GameResult::*;
    match result {
        None => "",
        Some(WhiteWins | WhiteWinUnrated) => "1-0",
        Some(BlackWins | BlackWinUnrated) => "0-1",
        Some(Draw | DrawUnrated) => "½-½",
        Some(WhiteForfeitWin) => "+-",
        Some(BlackForfeitWin) => "-+",
        Some(DoubleForfeit) => "--",
        Some(HalfZero) => "½-0",
        Some(ZeroHalf) => "0-½",
        Some(ZeroZero) => "0-0",
        Some(Adjourned) => "*",
    }
}

fn details(args: &Args, player: &mut Player) -> Result<(), Failure> {
    for (name, field) in [
        ("--name", &mut player.name),
        ("--federation", &mut player.federation),
        ("--title", &mut player.title),
        ("--birth", &mut player.birth),
        ("--sex", &mut player.sex),
        ("--club", &mut player.club),
    ] {
        if let Some(value) = args.get(name) {
            value.clone_into(field);
        }
    }
    if let Some(rating) = args.number("--rating")? {
        player.rating = Some(rating);
    }
    if let Some(id) = args.number("--fide-id")? {
        player.fide_id = Some(id);
    }
    Ok(())
}

fn player_table(t: &Tournament) -> (String, Value) {
    let mut text = String::new();
    for (number, p) in (1..).zip(&t.players) {
        let rating = p.rating.map(|r| r.to_string()).unwrap_or_default();
        let _ = writeln!(text, "{number:>4}  {:<32} {rating:>4}  {}", p.name, p.federation);
    }
    let rows: Vec<Value> = (1..).zip(&t.players).map(|(n, p)| json!({ "number": n, "name": p.name, "rating": p.rating, "federation": p.federation })).collect();
    (text.trim_end().to_owned(), json!(rows))
}

fn pairing_table(args: &Args, t: &Tournament) -> (String, Value) {
    let Some(round) = t.rounds.last() else { return (String::new(), json!({})) };
    let name = |n: u32| t.players[n as usize - 1].name.as_str();
    let mut text = args.lang.say("round", &[&t.rounds.len().to_string()]);
    let mut boards = Vec::new();
    for (index, b) in round.boards.iter().enumerate() {
        let table = round.board_number(index);
        let _ = write!(text, "\n{table:>4}  {:<32} {:^5} {}", name(b.white), result_text(b.result), name(b.black));
        boards.push(json!({ "board": table, "white": b.white, "black": b.black, "result": result_text(b.result) }));
    }
    for bye in &round.byes {
        let word = args.lang.say(if bye.kind == ByeType::Pairing { "bye" } else { "absent" }, &[]);
        let _ = write!(text, "\n      {:<32} {word}", name(bye.player));
    }
    let byes: Vec<u32> = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| b.player).collect();
    (text, json!({ "round": t.rounds.len(), "boards": boards, "byes": byes }))
}

fn standings(t: &Tournament) -> (String, Value) {
    let mut text = String::new();
    let mut rows = Vec::new();
    for s in t.standings() {
        let name = t.players.get((s.number as usize).wrapping_sub(1)).map_or("", |p| p.name.as_str());
        let values: Vec<String> = s.values.iter().map(f64::to_string).collect();
        let _ = writeln!(text, "{:>4}  {:>4}  {name:<32} {:>5.1}  {}", s.rank, s.number, s.points, values.join("  "));
        rows.push(serde_json::to_value(&s).unwrap_or_default());
    }
    (text.trim_end().to_owned(), json!(rows))
}

fn set(args: &Args, t: &mut Tournament) -> Result<(), op_core::Error> {
    let mut info: Info = t.info.clone();
    for (name, field) in [
        ("--organizer", &mut info.organizer),
        ("--arbiter", &mut info.arbiter),
        ("--arbiter-id", &mut info.arbiter_fide_id),
        ("--city", &mut info.city),
        ("--federation", &mut info.federation),
        ("--start-date", &mut info.start_date),
        ("--end-date", &mut info.end_date),
        ("--time-control", &mut info.time_control),
    ] {
        if let Some(value) = args.get(name) {
            value.clone_into(field);
        }
    }
    let rounds = args.get("--rounds").and_then(|r| r.parse().ok()).unwrap_or(t.rounds_planned);
    let accelerated = t.accelerated || args.has("--accelerated");
    t.set_options(info, rounds, t.cycles, t.protect_club, accelerated, t.tie_breaks.clone(), t.rate_special)?;
    if let Some(name) = args.get("--name") {
        name.clone_into(&mut t.name);
    }
    Ok(())
}

/// "BH:C1,BH,SB": codes as the program names them, a modifier after a colon.
fn tie_breaks(args: &Args, list: &str) -> Result<Vec<TieBreakSpec>, Failure> {
    list.split(',')
        .map(|item| {
            let (code, modifier) = item.trim().split_once(':').unwrap_or((item.trim(), "NONE"));
            serde_json::from_value(json!({ "code": code, "modifier": modifier })).map_err(|_| args.fail(1, "badValue", item))
        })
        .collect()
}

fn shown(spec: &TieBreakSpec) -> String {
    let word = |v: Value| v.as_str().unwrap_or_default().to_owned();
    let code = word(serde_json::to_value(spec.code).unwrap_or_default());
    match word(serde_json::to_value(spec.modifier).unwrap_or_default()) {
        none if none == "NONE" => code,
        modifier => format!("{code}:{modifier}"),
    }
}

pub fn run(args: &Args, command: &str) -> Outcome {
    // `players list FILE`, `result set FILE`; the others are `command FILE`.
    let (verb, at) = match command {
        "players" | "result" => (args.word(1).unwrap_or_default(), 2),
        _ => ("", 1),
    };
    if command == "new" {
        let path = std::path::PathBuf::from(args.word(1).ok_or_else(|| args.fail(1, "needsOption", "FILE"))?);
        let name = args.need("--name")?.to_owned();
        let system = match args.get("--system") {
            None | Some("swiss") => System::Swiss,
            Some("round-robin") => System::RoundRobin,
            Some(other) => return Err(args.fail(1, "badValue", other)),
        };
        let rounds = args.number("--rounds")?.unwrap_or(9);
        let shown = path.to_string_lossy().into_owned();
        let store = open(args, path)?;
        store
            .change(|all| {
                if name.trim().is_empty() {
                    return Err(op_core::Error::EmptyName);
                }
                all.push(Tournament::new(&name, system, rounds));
                Ok(())
            })
            .map_err(|e| args.code(&e))?;
        return Ok(Done::new(args.lang.say("written", &[&shown]), json!({ "written": shown })));
    }
    if !["info", "set", "players", "pair", "result", "standings", "tiebreaks", "undo", "redo"].contains(&command) {
        return Err(args.fail(1, "unknown", command));
    }
    let store = open(args, args.file(at)?)?;
    let events = store.events().map_err(|e| args.code(&e))?;
    if matches!(command, "undo" | "redo") {
        store.step(command == "redo").map_err(|e| args.code(&e))?;
        return Ok(Done::new(args.lang.say("done", &[]), json!({ "ok": true })));
    }
    let index = chosen(args, &events)?;
    let t = &events[index];
    let change = |apply: &dyn Fn(&mut Tournament) -> Result<(), op_core::Error>| -> Result<Tournament, Failure> {
        store.edit(index, |t| apply(t)).map_err(|e| args.code(&e))?;
        store.read(index, Tournament::clone).map_err(|e| args.code(&e))
    };
    let done = || Done::new(args.lang.say("done", &[]), json!({ "ok": true }));
    match (command, verb) {
        ("info", _) => {
            let json = json!({
                "name": t.name, "players": t.players.len(), "roundsPlanned": t.rounds_planned, "roundsPaired": t.rounds.len(),
                "system": t.system, "city": t.info.city, "arbiter": t.info.arbiter, "test": t.test,
            });
            let numbers = [t.players.len().to_string(), t.rounds.len().to_string(), t.rounds_planned.to_string()];
            let text = format!("{}\n{}", t.name, args.lang.say("counts", &[&numbers[0], &numbers[1], &numbers[2]]));
            Ok(Done::new(text, json))
        }
        ("set", _) => {
            change(&|t| set(args, t))?;
            Ok(done())
        }
        ("players", "list") => {
            let (text, json) = player_table(t);
            Ok(Done::new(text, json))
        }
        ("players", "add") => {
            let mut player = Player::default();
            details(args, &mut player)?;
            change(&|t| t.add_player(player.clone()))?;
            Ok(done())
        }
        ("players", "edit") => {
            let number: u32 = args.needed("--number")?;
            let mut player = (number as usize).checked_sub(1).and_then(|i| t.players.get(i)).cloned().ok_or_else(|| args.fail(1, "badNumber", "--number"))?;
            details(args, &mut player)?;
            change(&|t| t.update_player(number, player.clone()))?;
            Ok(done())
        }
        ("players", "remove") => {
            let number = args.needed("--number")?;
            change(&|t| t.remove_player(number))?;
            Ok(done())
        }
        ("players", "import") => {
            let list = args.text(args.need("--in")?)?;
            change(&|t| t.add_text(&list))?;
            Ok(done())
        }
        ("players", "export") => args.write(t.players_csv().as_bytes()),
        ("pair", _) => {
            let next = t.rounds.len() as u32 + 1;
            if args.number::<u32>("--round")?.is_some_and(|r| r != next) {
                return Err(args.fail(1, "nextRound", &next.to_string()));
            }
            let t = change(&|t| {
                t.pair_with(None, &[], "")?;
                t.note_versions();
                Ok(())
            })?;
            let (text, json) = pairing_table(args, &t);
            Ok(Done::new(text, json))
        }
        ("result", "set") => {
            let round = args.number::<usize>("--round")?.unwrap_or(t.rounds.len());
            let table: u32 = args.needed("--board")?;
            let given = args.word(3).ok_or_else(|| args.fail(1, "needsOption", "1-0"))?;
            let result = result_of(given).ok_or_else(|| args.fail(1, "badValue", given))?;
            let paired = round.checked_sub(1).and_then(|r| t.rounds.get(r)).ok_or_else(|| args.fail(1, "badNumber", "--round"))?;
            let board = (0..paired.boards.len()).find(|&i| paired.board_number(i) == table).ok_or_else(|| args.fail(1, "badNumber", "--board"))?;
            change(&|t| t.set_result(round - 1, board, result))?;
            Ok(done())
        }
        ("standings", _) => {
            let (text, json) = standings(t);
            Ok(Done::new(text, json))
        }
        ("tiebreaks", _) => {
            let t = match args.get("--set") {
                Some(list) => {
                    let list = tie_breaks(args, list)?;
                    change(&|t| {
                        t.set_tie_breaks(list.clone());
                        Ok(())
                    })?
                }
                None => t.clone(),
            };
            let codes: Vec<String> = t.tie_break_list().iter().map(shown).collect();
            Ok(Done::new(codes.join(", "), json!(codes)))
        }
        _ => Err(args.fail(1, "unknown", verb)),
    }
}
