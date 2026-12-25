//! S19: the terminal screen, run as a program with its keys piped in.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use op_core::{GameResult, System, Tournament};
use serde_json::Value;

fn event_file(name: &str, players: u64) -> PathBuf {
    let mut t = Tournament::new("Club Open", System::Swiss, 3);
    let list: String = (1..=players).map(|i| format!("Player {i:02}, {}\n", 2400 - i)).collect();
    t.add_text(&list).unwrap();
    t.pair_next_round().unwrap();
    let folder = std::env::temp_dir().join(format!("osm-tui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("e.json");
    std::fs::write(&path, serde_json::to_vec_pretty(&[t]).unwrap()).unwrap();
    path
}

fn run(path: &PathBuf, columns: u32, keys: &str, lang: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_osm-tui"))
        .arg(path)
        .args(["--lang", lang])
        .env("COLUMNS", columns.to_string())
        .env("LINES", "14")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A refused terminal leaves before it reads anything.
    let _ = child.stdin.take().unwrap().write_all(keys.as_bytes());
    child.wait_with_output().unwrap()
}

fn last_frame(out: &Output) -> Vec<String> {
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    text.rsplit("\x1b[H\x1b[2J").next().unwrap().split("\r\n").map(|l| l.trim_end().to_owned()).collect()
}

fn bytes(key: &str) -> &str {
    match key {
        "ArrowUp" => "\x1b[A",
        "Delete" => "\x1b[3~",
        other => other,
    }
}

#[test]
fn s19_b01_eighty_columns_open_the_screen_and_seventy_nine_do_not() {
    let path = event_file("b01", 16);
    let wide = run(&path, 80, "q", "zh");
    assert!(wide.status.success(), "{}", String::from_utf8_lossy(&wide.stderr));
    let frame = last_frame(&wide);
    assert!(frame[1].contains('台') && frame[1].contains("白方") && frame[1].contains("黑方"), "{frame:?}");
    assert!(!String::from_utf8_lossy(&wide.stdout).contains("终端太窄"));

    let narrow = run(&path, 79, "q", "zh");
    assert!(!narrow.status.success());
    assert!(String::from_utf8_lossy(&narrow.stderr).contains("终端太窄，至少需要 80 列"));
    assert!(narrow.stdout.is_empty());
}

#[test]
fn t_c_155_the_result_keys_do_what_they_do_in_the_window() {
    let shared: Value = serde_json::from_str(include_str!("data/s19-keys.json")).unwrap();
    let path = event_file("c155", shared["players"].as_u64().unwrap());
    let keys: String = shared["keys"].as_array().unwrap().iter().map(|k| bytes(k.as_str().unwrap())).collect();
    let out = run(&path, 80, &keys, "en");
    assert!(out.status.success());

    let events: Vec<Tournament> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let results: Vec<Option<GameResult>> = events[0].rounds[0].boards.iter().map(|b| b.result).collect();
    let expected: Vec<Option<GameResult>> = serde_json::from_value(shared["results"].clone()).unwrap();
    assert_eq!(results, expected);
    let frame = last_frame(&out);
    let focused: Vec<&String> = frame.iter().filter(|l| l.starts_with('>')).collect();
    assert_eq!(focused.len(), 1);
    assert_eq!(focused[0][1..].split_whitespace().next(), Some(shared["focus"].to_string().as_str()));
    assert_eq!(frame.join("\n"), SNAPSHOT.trim_end_matches('\n'), "\n{}", frame.join("\n"));
}

#[test]
fn t_c_155_the_focus_stops_at_the_last_game() {
    let path = event_file("c155-end", 16);
    assert!(run(&path, 80, "000000000012", "en").status.success());
    let events: Vec<Tournament> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let results: Vec<Option<GameResult>> = events[0].rounds[0].boards.iter().map(|b| b.result).collect();
    assert_eq!(results, [None, None, None, None, None, None, None, Some(GameResult::Draw)]);
}

#[test]
fn t_c_155_a_second_window_on_the_file_cannot_write() {
    let path = event_file("c155-lock", 16);
    let mut first = Command::new(env!("CARGO_BIN_EXE_osm-tui"))
        .arg(&path)
        .env("COLUMNS", "80")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Its first screen says the file is its own by now.
    std::io::Read::read_exact(first.stdout.as_mut().unwrap(), &mut [0; 16]).unwrap();
    let before = std::fs::read(&path).unwrap();
    let second = run(&path, 80, "1", "en");
    assert!(second.status.success());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    first.stdin.take().unwrap().write_all(b"q").unwrap();
    assert!(first.wait_with_output().unwrap().status.success());
}

const SNAPSHOT: &str = include_str!("data/s19-tui-screen.txt");
