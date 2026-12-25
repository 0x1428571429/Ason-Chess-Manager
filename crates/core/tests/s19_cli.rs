//! S19: the command line, run as a program.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use op_core::{GameResult, System, Tournament};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("osm-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_osm-cli")).current_dir(&self.0).args(args).output().unwrap()
    }

    /// Runs a command that has to succeed, and gives what it printed.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    }

    fn exit(&self, args: &[&str]) -> (i32, String) {
        let out = self.run(args);
        (out.status.code().unwrap(), String::from_utf8_lossy(&out.stderr).into_owned())
    }

    fn event(&self, file: &str) -> Tournament {
        let text = std::fs::read_to_string(self.0.join(file)).unwrap();
        serde_json::from_str::<Vec<Tournament>>(&text).unwrap().remove(0)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn s19_e01_a_missing_trf_file_is_named() {
    let folder = Folder::new("e01");
    for args in [["check", "--in", "no-such-file.trf"].as_slice(), &["pair", "--in", "no-such-file.trf", "--round", "2"]] {
        let (code, error) = folder.exit(args);
        // R85 has no line of its own for a missing input: a wrong argument.
        assert_eq!(code, 1, "{error}");
        assert!(error.contains("no-such-file.trf"), "{error}");
    }
}

#[test]
fn exit_codes_follow_the_table() {
    let folder = Folder::new("codes");
    assert_eq!(folder.exit(&[]).0, 1);
    assert_eq!(folder.exit(&["frobnicate", "x.json"]).0, 1);
    assert_eq!(folder.exit(&["info", "x.json"]).0, 1);
    folder.ok(&["new", "e.json", "--name", "Codes", "--rounds", "3"]);
    // Refused by the rules: nobody to pair.
    assert_eq!(folder.exit(&["pair", "e.json"]).0, 2);
    // A check that does not pass.
    folder.ok(&["generate", "--players", "8", "--rounds", "2", "--seed", "4", "--out", "g.json"]);
    let mut event = folder.event("g.json");
    let again = event.rounds[0].clone();
    event.rounds[1] = again;
    std::fs::write(folder.path().join("bad.json"), serde_json::to_string(&[event]).unwrap()).unwrap();
    assert_eq!(folder.run(&["check", "--in", "bad.json"]).status.code(), Some(2));
}

const PAIRINGS: &str = "Round 1
   1  Player 1, T                            Player 4, T
   2  Player 5, T                            Player 2, T
   3  Player 3, T                            Player 6, T
";

#[test]
fn what_the_commands_print_stays_the_same() {
    let folder = Folder::new("golden");
    assert_eq!(folder.ok(&["new", "e.json", "--name", "Club Open", "--rounds", "3"]), "written: e.json\n");
    let list: String = (1..=6).map(|i| format!("\"Player {i}, T\",{}\n", 2000 - i * 10)).collect();
    std::fs::write(folder.path().join("list.csv"), format!("name,rating\n{list}")).unwrap();
    assert_eq!(folder.ok(&["players", "import", "e.json", "--in", "list.csv"]), "done\n");
    assert_eq!(folder.ok(&["pair", "e.json"]), PAIRINGS);
    for (board, result) in [("1", "1-0"), ("2", "="), ("3", "0-1")] {
        assert_eq!(folder.ok(&["result", "set", "e.json", result, "--board", board]), "done\n");
    }
    assert_eq!(folder.ok(&["info", "e.json"]), "Club Open\n6 players, 1 of 3 rounds paired\n");
    assert_eq!(folder.ok(&["info", "e.json", "--lang", "zh"]), "Club Open\n6 名棋手，已编排 1 / 3 轮\n");
    assert_eq!(folder.ok(&["tiebreaks", "e.json", "--set", "BH:C1,SB"]), "BH:C1, SB\n");
    let standings = folder.ok(&["standings", "e.json"]);
    let first: Vec<&str> = standings.lines().next().unwrap().split_whitespace().collect();
    assert_eq!(first, ["1", "1", "Player", "1,", "T", "1.0", "0", "0"], "{standings}");
    assert_eq!(folder.ok(&["check", "--in", "e.json"]).lines().next(), Some("Round 1  ✓ same"));
    assert_eq!(folder.ok(&["undo", "e.json"]), "done\n");
    assert_eq!(folder.ok(&["redo", "e.json"]), "done\n");
}

fn name_list(count: u32) -> String {
    let rows: String = (1..=count).map(|i| format!("\"Player {i:02}, T\",{}\n", 2400 - i * 13)).collect();
    format!("name,rating\n{rows}")
}

fn result_for(board: usize, round: usize) -> (&'static str, GameResult) {
    [("1-0", GameResult::WhiteWins), ("0-1", GameResult::BlackWins), ("=", GameResult::Draw)][(board + round) % 3]
}

/// The whole of a 40 player, 7 round event from the command line, against the
/// same steps made on the core as the window makes them.
#[test]
fn t_c_154_an_event_run_from_the_command_line_is_the_same_event() {
    let folder = Folder::new("flow");
    let list = name_list(40);
    std::fs::write(folder.path().join("list.csv"), &list).unwrap();
    folder.ok(&["new", "e.json", "--name", "Forty", "--rounds", "7"]);
    folder.ok(&["players", "import", "e.json", "--in", "list.csv"]);
    let mut same = Tournament::new("Forty", System::Swiss, 7);
    same.add_text(&list).unwrap();
    for round in 0..7 {
        folder.ok(&["pair", "e.json"]);
        same.pair_with(None, &[], "").unwrap();
        for board in 0..same.rounds[round].boards.len() {
            let (text, result) = result_for(board, round);
            let table = same.rounds[round].board_number(board).to_string();
            folder.ok(&["result", "set", "e.json", text, "--board", &table]);
            same.set_result(round, board, Some(result)).unwrap();
        }
    }
    let ran = folder.event("e.json");
    assert_eq!(ran.players, same.players);
    assert_eq!(ran.rounds, same.rounds);
    assert_eq!(ran.standings(), same.standings());
    assert!(folder.ok(&["standings", "e.json"]).lines().count() == 40);
    folder.ok(&["report", "e.json", "--federation", "fide", "--out", "report.trf"]);
    assert!(std::fs::read_to_string(folder.path().join("report.trf")).unwrap().contains("001    1"));

    folder.ok(&["export-trf", "e.json", "--out", "a.trf"]);
    folder.ok(&["import-trf", "from-trf.json", "--in", "a.trf"]);
    assert_eq!(folder.event("from-trf.json").rounds.len(), 7);
    folder.ok(&["export-state", "e.json", "--out", "s.osm"]);
    folder.ok(&["import-state", "from-state.json", "--in", "s.osm"]);
    assert_eq!(folder.event("from-state.json").rounds, ran.rounds);
    folder.ok(&["diff-state", "e.json", "--in", "s.osm"]);

    // Twice the same bytes, and the event file is left as it was.
    let before = std::fs::read(folder.path().join("e.json")).unwrap();
    let log = std::fs::read(folder.path().join("journal.jsonl")).unwrap();
    folder.ok(&["pairing-input", "e.json", "--round", "3", "--out", "one.zip"]);
    folder.ok(&["pairing-input", "e.json", "--round", "3", "--out", "two.zip"]);
    let one = std::fs::read(folder.path().join("one.zip")).unwrap();
    assert_eq!(one, std::fs::read(folder.path().join("two.zip")).unwrap());
    assert_eq!(before, std::fs::read(folder.path().join("e.json")).unwrap());
    assert_eq!(log, std::fs::read(folder.path().join("journal.jsonl")).unwrap());
}

#[test]
fn pairing_and_checking_work_on_trf_alone() {
    let folder = Folder::new("trf");
    folder.ok(&["generate", "--players", "20", "--rounds", "3", "--seed", "42", "--out", "t.trf"]);
    folder.ok(&["check", "--in", "t.trf"]);
    folder.ok(&["pair", "--in", "t.trf", "--round", "3", "--out", "r3.trf"]);
    let made = Tournament::from_trf(&std::fs::read_to_string(folder.path().join("r3.trf")).unwrap()).unwrap();
    assert_eq!(made.rounds.len(), 3);
}

#[test]
fn t_c_154_every_remaining_command_has_its_golden_output() {
    let folder = Folder::new("golden-rest");
    std::fs::write(folder.path().join("list.csv"), name_list(6)).unwrap();
    folder.ok(&["new", "e.json", "--name", "Club Open", "--rounds", "3"]);
    folder.ok(&["players", "import", "e.json", "--in", "list.csv"]);
    folder.ok(&["pair", "e.json"]);
    folder.ok(&["export-state", "e.json", "--out", "s.osm"]);

    let mut seen = Vec::new();
    for args in [
        &["merge-state", "e.json", "--in", "s.osm"][..],
        &["export-sm-xml", "e.json", "--out", "x.xml"],
        &["chess-results", "export-xml", "e.json", "--out", "y.xml"],
        &["export-trf", "e.json", "--out", "a.trf"],
        &["validate-pgn", "--in", "g.pgn", "e.json"],
        &["import-pgn", "e.json", "--in", "g.pgn"],
        &["adjust-pgn", "e.json", "--in", "g.pgn", "--out", "adj"],
        &["fuzz", "--count", "3", "--players", "8..8", "--rounds", "3..3", "--failures", "failed"],
        &["stress", "--players", "8", "--rounds", "3", "--seed", "1", "--failures", "failed"],
    ] {
        std::fs::write(folder.path().join("g.pgn"), "[Event \"Club Open\"]\n[Round \"1\"]\n[White \"Player 1\"]\n[Black \"Player 4\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0\n").unwrap();
        let out = folder.run(args);
        seen.push(format!("$ {}\n{} {}{}", args.join(" "), out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
    }
    assert_eq!(seen.join(""), GOLDEN);
}

/// What `t_c_154_every_remaining_command_has_its_golden_output` prints.
const GOLDEN: &str = r#"$ merge-state e.json --in s.osm
0 done
$ export-sm-xml e.json --out x.xml
0 written: x.xml
$ chess-results export-xml e.json --out y.xml
0 written: y.xml
$ export-trf e.json --out a.trf
0 written: a.trf
$ validate-pgn --in g.pgn e.json
0 [
  {
    "at": null,
    "black": "Player 4",
    "import": false,
    "moves": 2,
    "paired": null,
    "problems": [
      {
        "kind": "noGame"
      }
    ],
    "result": "1-0",
    "table": null,
    "white": "Player 1"
  }
]
$ import-pgn e.json --in g.pgn
0 [
  {
    "at": null,
    "black": "Player 4",
    "import": false,
    "moves": 2,
    "paired": null,
    "problems": [
      {
        "kind": "noGame"
      }
    ],
    "result": "1-0",
    "table": null,
    "white": "Player 1"
  }
]
$ adjust-pgn e.json --in g.pgn --out adj
0 written: adj
$ fuzz --count 3 --players 8..8 --rounds 3..3 --failures failed
0 events 3, rounds 9, largest colour difference 1, three colours running 0, seat problems 0, rounds unlike bbp 0
$ stress --players 8 --rounds 3 --seed 1 --failures failed
0 events 1, rounds 3, largest colour difference 1, three colours running 0, seat problems 0, rounds unlike bbp 0
"#;
