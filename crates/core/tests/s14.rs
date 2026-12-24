//! S14: undo and versions, snapshots, the archive and `.osm` files.

use op_core::shelf::{compare, Call, Shelf, Why};
use op_core::{Error, GameResult, Player, System, Tournament};
use serde_json::{json, Value};

struct Desk {
    shelf: Shelf,
    all: Vec<Tournament>,
}

impl Desk {
    fn new(players: u32) -> Desk {
        let mut t = Tournament::new("Harbour Open", System::Swiss, 9);
        t.add_players((0..players).map(|i| Player::named(&format!("Player {i:04}"), Some(2400 - i % 1400))).collect()).unwrap();
        let mut desk = Desk { shelf: Shelf::new(), all: vec![t] };
        desk.shelf.number(&mut desk.all);
        desk
    }

    fn change(&mut self, change: impl FnOnce(&mut Tournament)) {
        self.shelf.history.stamp.at += 1000;
        let before = self.all.clone();
        change(&mut self.all[0]);
        Shelf::guard(&before, &self.all).unwrap();
        self.shelf.changed(before, &self.all);
    }

    fn pair(&mut self) {
        self.change(|t| t.pair_next_round().unwrap());
    }

    fn enter(&mut self, round: usize, board: usize, result: GameResult) {
        self.change(|t| t.set_result(round, board, Some(result)).unwrap());
    }

    fn finish(&mut self, round: usize) {
        for board in 0..self.all[0].rounds[round].boards.len() {
            if self.all[0].rounds[round].boards[board].result.is_none() {
                self.enter(round, board, GameResult::WhiteWins);
            }
        }
    }

    fn call(&mut self, call: Call) -> Result<Value, Error> {
        self.shelf.history.stamp.at += 1000;
        self.shelf.run(call, &mut self.all)
    }

    fn head(&self) -> u64 {
        self.shelf.history.head()
    }

    fn undo(&mut self) -> bool {
        self.shelf.undo(&mut self.all)
    }

    fn steps(&mut self) -> Vec<Value> {
        self.call(Call::History { index: 0 }).unwrap()["steps"].as_array().unwrap().clone()
    }

    /// The copy the platform would read back.
    fn blob(&mut self, why: Why) -> (String, String) {
        let id = self.shelf.snapshots.iter().rev().find(|m| m.why == why).unwrap().id.clone();
        let out = self.shelf.take_out();
        let data = out.blobs.iter().find(|(of, _)| *of == id).unwrap().1.clone();
        self.shelf.put_back(out);
        (id, data)
    }
}

/// Phones and tablets aside, what an event file holds.
fn text(t: &Tournament) -> String {
    serde_json::to_string(t).unwrap()
}

#[test]
fn t02_a_snapshot_is_taken_before_pairing() {
    let mut desk = Desk::new(8);
    let was = text(&desk.all[0]);
    desk.pair();
    let meta = desk.shelf.snapshots.last().unwrap();
    assert_eq!((meta.why, meta.round, meta.players), (Why::BeforePairing, 1, 8));
    assert_eq!(desk.blob(Why::BeforePairing).1, was);
}

#[test]
fn t03_restoring_keeps_the_state_it_replaces() {
    let mut desk = Desk::new(8);
    desk.pair();
    let (id, data) = desk.blob(Why::BeforePairing);
    desk.enter(0, 0, GameResult::Draw);
    let now = text(&desk.all[0]);
    desk.call(Call::Restore { index: 0, id, data }).unwrap();
    assert!(desk.all[0].rounds.is_empty());
    assert_eq!(desk.blob(Why::BeforeRestore).1, now);
}

#[test]
fn t04_two_snapshots_differ_in_the_three_games_entered() {
    let mut desk = Desk::new(12);
    for round in 0..5 {
        desk.pair();
        desk.finish(round);
    }
    let a: Tournament = serde_json::from_str(&desk.blob(Why::ResultsDone).1).unwrap();
    desk.pair();
    let entered = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins];
    for (board, result) in entered.into_iter().enumerate() {
        desk.enter(5, board, result);
    }
    desk.change(|_| {});
    desk.call(Call::Snapshot { index: Some(0) }).unwrap();
    let b: Tournament = serde_json::from_str(&desk.blob(Why::Manual).1).unwrap();
    let found = compare::compare(&a, &b).differences;
    let told: Vec<_> = found.iter().map(|d| (d.group, d.round, d.board, d.ours.as_str(), d.theirs.clone())).collect();
    let word = |r: GameResult| serde_json::to_value(r).unwrap().as_str().unwrap().to_owned();
    let wanted: Vec<_> = entered.iter().enumerate().map(|(i, &r)| ("results", 6, i + 1, "", word(r))).collect();
    assert_eq!(told, wanted);
}

#[test]
fn t_c_26_an_older_file_is_copied_first_and_a_newer_one_only_read() {
    let mut t = Tournament::new("Old Open", System::Swiss, 5);
    t.add_players(vec![Player::named("Ana Test", None), Player::named("Bo Test", None)]).unwrap();
    let mut old: Value = serde_json::to_value(&t).unwrap();
    old.as_object_mut().unwrap().remove("id");
    let old = old.to_string();
    let mut all = vec![Tournament::from_json(&old).unwrap()];
    let mut shelf = Shelf::new();
    assert!(shelf.upgrade(&mut all));
    assert_eq!(all[0].players.len(), 2);
    assert!(!all[0].id.is_empty());
    assert_eq!(shelf.snapshots[0].why, Why::BeforeUpgrade);
    assert!(!shelf.upgrade(&mut all), "once is enough");

    all[0].format = op_core::shelf::FORMAT + 1;
    let before = all.clone();
    let mut after = all.clone();
    after[0].rename("Changed").unwrap();
    assert_eq!(Shelf::guard(&before, &after), Err(Error::NewerFormat));
    assert_eq!(shelf.run(Call::Restore { index: 0, id: String::new(), data: String::new() }, &mut all), Err(Error::NewerFormat));
}

#[test]
fn t_c_38_ten_thousand_steps_all_come_back() {
    let mut desk = Desk::new(8);
    desk.pair();
    desk.shelf = Shelf::new();
    let start = text(&desk.all[0]);
    let results = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins];
    for i in 0..10_000 {
        desk.enter(0, i % 4, results[i % 3]);
    }
    let mut undone = 0;
    while desk.undo() {
        undone += 1;
    }
    assert_eq!(undone, 10_000);
    assert_eq!(text(&desk.all[0]), start);
}

/// Three rounds' worth of steps, and the event after each.
fn played(steps: usize) -> (Desk, Vec<(u64, String)>) {
    let mut desk = Desk::new(10);
    let mut states = vec![(0, text(&desk.all[0]))];
    let mut round = 0;
    desk.pair();
    states.push((desk.head(), text(&desk.all[0])));
    let mut board = 0;
    while states.len() <= steps {
        if board == desk.all[0].rounds[round].boards.len() {
            desk.pair();
            (round, board) = (round + 1, 0);
        } else {
            desk.enter(round, board, GameResult::Draw);
            board += 1;
        }
        states.push((desk.head(), text(&desk.all[0])));
    }
    (desk, states)
}

#[test]
fn t_c_39_back_to_before_a_step_is_one_line_and_one_undo() {
    let (mut desk, states) = played(12);
    let now = text(&desk.all[0]);
    let rows = desk.steps().len();
    desk.call(Call::GoTo { index: 0, seq: states[5].0, before: true }).unwrap();
    assert_eq!(text(&desk.all[0]), states[4].1);
    assert_eq!(desk.steps().len(), rows + 1);
    assert_eq!(desk.steps()[0]["items"][0]["kind"], "returned");
    assert!(desk.undo());
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
fn t_c_40_steps_taken_back_stay_and_can_be_gone_to() {
    let (mut desk, states) = played(12);
    let now = text(&desk.all[0]);
    for _ in 0..5 {
        assert!(desk.undo());
    }
    desk.change(|t| t.rename("Harbour Open 2").unwrap());
    let steps = desk.steps();
    let undone: Vec<u64> = steps.iter().filter(|s| s["undone"] == true).map(|s| s["seq"].as_u64().unwrap()).collect();
    assert_eq!(undone.len(), 5);
    assert_eq!(undone[0], states[12].0);
    desk.call(Call::GoTo { index: 0, seq: states[12].0, before: false }).unwrap();
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
#[ignore = "performance: run with --ignored"]
fn t_c_41_a_big_event_stays_quick() {
    use std::time::{Duration, Instant};
    let mut desk = Desk::new(2000);
    for round in 0..9 {
        desk.pair();
        desk.finish(round);
    }
    let out = desk.shelf.take_out();
    let journal: usize = out.lines.iter().map(|l| l.len() + 1).sum();
    assert!(journal <= 20 << 20, "journal is {journal} bytes");
    let timed = |name: &str, limit: u64, started: Instant| {
        let took = started.elapsed();
        println!("{name}: {took:?}");
        assert!(took <= Duration::from_millis(limit), "{name} took {took:?}");
    };
    let clock = Instant::now();
    let rows = desk.steps();
    timed("list", 300, clock);
    assert!(rows.len() > 8000);
    let clock = Instant::now();
    assert!(desk.undo());
    timed("undo", 50, clock);
    let first = desk.shelf.history.head();
    let oldest = desk.steps().last().unwrap()["seq"].as_u64().unwrap();
    assert!(first > oldest);
    let clock = Instant::now();
    desk.shelf.history.go_to(&mut desk.all, 0, oldest, true);
    timed("back to before step 1", 1000, clock);
    assert!(desk.all[0].rounds.is_empty());
    let clock = Instant::now();
    let mut again = Shelf::new();
    again.load(&out.lines, &out.copies, &desk.all);
    timed("reading the journal at start", 200, clock);
}

#[test]
fn t_c_44_restoring_a_snapshot_is_a_step() {
    let mut desk = Desk::new(8);
    desk.pair();
    let (id, data) = desk.blob(Why::BeforePairing);
    desk.enter(0, 0, GameResult::Draw);
    let now = text(&desk.all[0]);
    let at_snapshot = desk.shelf.snapshots.iter().find(|m| m.id == id).unwrap().seq;
    assert_eq!(at_snapshot, 0, "taken before the first step");
    desk.call(Call::Restore { index: 0, id, data }).unwrap();
    assert_eq!(desk.steps()[0]["items"][0]["kind"], "restored");
    assert!(desk.undo());
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
fn t_c_45_a_file_brings_its_steps_along() {
    let mut desk = Desk::new(8);
    desk.pair();
    desk.enter(0, 0, GameResult::Draw);
    desk.enter(0, 1, GameResult::WhiteWins);
    let bytes: Vec<u8> = serde_json::from_value(desk.call(Call::Export { index: 0, contacts: false }).unwrap()).unwrap();
    let mut there = Desk { shelf: Shelf::new(), all: Vec::new() };
    there.call(Call::Import { bytes, over: false }).unwrap();
    assert_eq!(there.all[0], desk.all[0]);
    assert!(there.undo());
    assert_eq!(there.all[0].rounds[0].boards[1].result, None);
    assert!(there.undo());
    assert_eq!(there.all[0].rounds[0].boards[0].result, None);
    assert!(there.undo());
    assert!(there.all[0].rounds.is_empty());
}

#[test]
fn t_c_47_a_preview_shows_the_past_and_changes_nothing() {
    let (mut desk, states) = played(12);
    let now = text(&desk.all[0]);
    let shown = desk.call(Call::Preview { index: 0, seq: states[7].0, before: false }).unwrap();
    let then: Tournament = serde_json::from_str(&states[7].1).unwrap();
    assert_eq!(shown["view"], serde_json::to_value(&op_core::views(std::slice::from_ref(&then))[0]).unwrap());
    assert!(!shown["differences"].as_array().unwrap().is_empty());
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
fn t_c_48_one_step_alone_is_taken_back() {
    let mut desk = Desk::new(8);
    desk.pair();
    desk.enter(0, 0, GameResult::WhiteWins);
    desk.enter(0, 1, GameResult::Draw);
    let middle = desk.head();
    desk.enter(0, 2, GameResult::BlackWins);
    let now = text(&desk.all[0]);
    desk.call(Call::Revert { index: 0, seq: middle }).unwrap();
    let boards = &desk.all[0].rounds[0].boards;
    assert_eq!((boards[0].result, boards[1].result, boards[2].result), (Some(GameResult::WhiteWins), None, Some(GameResult::BlackWins)));
    assert!(desk.undo());
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
fn t_c_49_a_result_already_paired_on_warns_and_is_noted() {
    let mut desk = Desk::new(8);
    desk.pair();
    desk.enter(0, 0, GameResult::WhiteWins);
    let result = desk.head();
    desk.finish(0);
    desk.pair();
    let pairing = desk.head();
    let second = desk.all[0].rounds[1].clone();
    let warned = desk.call(Call::Warnings { index: 0, seq: result }).unwrap();
    assert_eq!(warned, json!([{ "kind": "paired", "round": 2 }]));

    desk.call(Call::Revert { index: 0, seq: result }).unwrap();
    assert_eq!(desk.all[0].rounds[1], second);
    assert_eq!(desk.all[0].rounds[0].boards[0].result, None);
    assert_eq!(desk.all[0].exceptions.len(), 1);
    assert_eq!(desk.all[0].exceptions[0].round, 2);

    // The other way out: back to before the round was paired.
    assert!(desk.undo());
    let restore = desk.shelf.history.state_at(&desk.all, 0, pairing, true).unwrap();
    desk.call(Call::GoTo { index: 0, seq: pairing, before: true }).unwrap();
    assert_eq!(desk.all[0], restore);
    assert_eq!(desk.all[0].rounds.len(), 1);
}

#[test]
fn t_r2_06_back_to_before_round_five_and_forward_again() {
    let mut desk = Desk::new(12);
    let mut fifth = (0, Vec::new());
    for round in 0..6 {
        let standings = desk.all[0].standings();
        desk.pair();
        if round == 4 {
            fifth = (desk.head(), serde_json::to_value(standings).unwrap().as_array().unwrap().clone());
        }
        desk.finish(round);
    }
    let now = text(&desk.all[0]);
    desk.call(Call::GoTo { index: 0, seq: fifth.0, before: true }).unwrap();
    assert_eq!(desk.all[0].rounds.len(), 4);
    assert_eq!(serde_json::to_value(desk.all[0].standings()).unwrap(), Value::Array(fifth.1));
    assert!(desk.undo());
    assert_eq!(text(&desk.all[0]), now);
}

#[test]
fn s14_n03_going_back_a_round_keeps_a_copy() {
    let mut desk = Desk::new(12);
    let mut sixth = 0;
    for round in 0..6 {
        desk.pair();
        if round == 5 {
            sixth = desk.head();
        }
        desk.finish(round);
    }
    let copies = desk.shelf.snapshots.len();
    desk.call(Call::GoTo { index: 0, seq: sixth, before: true }).unwrap();
    assert_eq!(desk.all[0].rounds.len(), 5);
    assert_eq!(desk.shelf.snapshots.len(), copies + 1);
    assert_eq!(desk.shelf.snapshots.last().unwrap().why, Why::BeforeRestore);
}

#[test]
fn s14_n01_restoring_gives_the_snapshot_and_one_more() {
    let mut desk = Desk::new(8);
    desk.pair();
    desk.call(Call::Snapshot { index: Some(0) }).unwrap();
    let (id, data) = desk.blob(Why::Manual);
    desk.enter(0, 0, GameResult::Draw);
    let copies = desk.shelf.snapshots.len();
    desk.call(Call::Restore { index: 0, id, data: data.clone() }).unwrap();
    assert_eq!(text(&desk.all[0]), data);
    assert_eq!(desk.shelf.snapshots.len(), copies + 1);
    assert_eq!(desk.shelf.snapshots.last().unwrap().why, Why::BeforeRestore);
}

#[test]
fn t06_a_file_read_back_is_the_same_event() {
    let mut desk = Desk::new(9);
    desk.pair();
    desk.finish(0);
    let bytes: Vec<u8> = serde_json::from_value(desk.call(Call::Export { index: 0, contacts: true }).unwrap()).unwrap();
    // Any zip reader opens it.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned()).collect();
    assert_eq!(names, ["manifest.json", "tournament.json", "log.jsonl"]);
    let mut there = Desk { shelf: Shelf::new(), all: Vec::new() };
    there.call(Call::Import { bytes, over: false }).unwrap();
    assert_eq!(text(&there.all[0]), text(&desk.all[0]));
}

fn file_text(bytes: &[u8]) -> String {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    for i in 0..zip.len() {
        zip.by_index(i).unwrap().read_to_string(&mut out).unwrap();
    }
    out
}

#[test]
fn t_f14_a_file_holds_no_contacts_unless_asked() {
    let mut desk = Desk::new(4);
    desk.change(|t| {
        t.players[0].contact = "ana@example.test +000 0000".into();
        t.players[0].answers.insert("shirt".into(), "secret-answer".into());
    });
    for (contacts, there) in [(false, false), (true, true)] {
        let bytes: Vec<u8> = serde_json::from_value(desk.call(Call::Export { index: 0, contacts }).unwrap()).unwrap();
        let all = file_text(&bytes);
        assert_eq!(all.contains("ana@example.test"), there, "contacts: {contacts}");
        assert_eq!(all.contains("secret-answer"), there, "contacts: {contacts}");
    }
}

/// The same event worked on in two places.
fn two_copies() -> (Desk, Vec<u8>) {
    let mut desk = Desk::new(8);
    desk.pair();
    let bytes: Vec<u8> = serde_json::from_value(desk.call(Call::Export { index: 0, contacts: true }).unwrap()).unwrap();
    let mut there = Desk { shelf: Shelf::new(), all: Vec::new() };
    there.call(Call::Import { bytes, over: false }).unwrap();
    there.change(|t| {
        t.players[2].rating = Some(1835);
        t.add_players(vec![Player::named("Wen Newcomer", Some(1500))]).unwrap();
    });
    there.change(|t| t.set_result(0, 1, Some(GameResult::Draw)).unwrap());
    there.change(|t| t.rounds_planned = 7);
    desk.enter(0, 0, GameResult::WhiteWins);
    let theirs: Vec<u8> = serde_json::from_value(there.call(Call::Export { index: 0, contacts: true }).unwrap()).unwrap();
    (desk, theirs)
}

#[test]
fn t_c_150_two_copies_compare_and_merge() {
    let (mut desk, theirs) = two_copies();
    let report = desk.call(Call::Compare { index: 0, bytes: theirs.clone() }).unwrap();
    assert_eq!(report["sameEvent"], true);
    assert_eq!(report["pairing"], Value::Null);
    let keys: Vec<_> = report["differences"].as_array().unwrap().iter().map(|d| d["key"].as_str().unwrap().to_owned()).collect();
    assert_eq!(keys, ["player:3:rating", "new:Wen Newcomer", "result:1:0", "result:1:1", "setting:rounds"]);
    let picks = vec!["player:3:rating".to_owned(), "new:Wen Newcomer".to_owned(), "result:1:1".to_owned()];
    let merge = |desk: &mut Desk| {
        desk.call(Call::Merge { index: 0, bytes: theirs.clone(), picks: picks.clone() }).unwrap();
        desk.all[0].clone()
    };
    let merged = merge(&mut desk);
    assert_eq!((merged.players.len(), merged.players[2].rating, merged.rounds_planned), (9, Some(1835), 9));
    assert_eq!(merged.rounds[0].boards[0].result, Some(GameResult::WhiteWins));
    assert_eq!(merged.rounds[0].boards[1].result, Some(GameResult::Draw));
    assert!(desk.undo());
    assert_eq!(merge(&mut desk), merged);
}

#[test]
fn s14_e14_different_pairings_are_not_merged() {
    let (mut desk, theirs) = two_copies();
    desk.change(|t| {
        let board = &mut t.rounds[0].boards[0];
        std::mem::swap(&mut board.white, &mut board.black);
    });
    let was = text(&desk.all[0]);
    let report = desk.call(Call::Compare { index: 0, bytes: theirs.clone() }).unwrap();
    assert_eq!(report["pairing"], 1);
    assert_eq!(desk.call(Call::Merge { index: 0, bytes: theirs, picks: vec!["result:1:1".into()] }), Err(Error::Illegal));
    assert_eq!(text(&desk.all[0]), was);
}

#[test]
fn t_c_151_a_merge_undoes_and_the_data_reads_back() {
    let (mut desk, theirs) = two_copies();
    let was = text(&desk.all[0]);
    let copies = desk.shelf.snapshots.len();
    desk.call(Call::Merge { index: 0, bytes: theirs, picks: vec!["result:1:1".into()] }).unwrap();
    assert_eq!(desk.shelf.snapshots.len(), copies + 1);
    assert_eq!(desk.shelf.snapshots.last().unwrap().why, Why::BeforeMerge);
    assert!(desk.undo());
    assert_eq!(text(&desk.all[0]), was);
    // The JSON data package comes back as it was.
    let mut there = Desk { shelf: Shelf::new(), all: Vec::new() };
    there.call(Call::Import { bytes: was.clone().into_bytes(), over: false }).unwrap();
    assert_eq!(text(&there.all[0]), was);
}
