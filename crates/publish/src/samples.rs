//! The files in `samples/`, which every reader of the format is tested with.
//! All players are made up. After a change to the format:
//! `UPDATE_SAMPLES=1 cargo test -p op-publish`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use op_core::{ByeType, GameResult, Player, System, Tournament};
use serde_json::Value;

use crate::event::{new_id, valid_id, Error as EventError, Event, Publication};
use crate::list::{Entry, List};
use crate::seal::{open, seal, seal_with, Error, Keys, Reader};

/// TEST KEYS. They are in a public repository and protect nothing.
const TEST_KEYS: Keys = Keys { encryption_id: 1, encryption: [0x11; 32], signing_id: 1, signing: [0x22; 32] };
const SPARE_TEST_KEYS: Keys = Keys { encryption_id: 2, encryption: [0x33; 32], signing_id: 2, signing: [0x44; 32] };
const ID: &str = "samp1e00000000000000000000";

fn reader() -> Reader {
    let public = |k: &Keys| ed25519_dalek::SigningKey::from_bytes(&k.signing).verifying_key().to_bytes();
    Reader {
        encryption: [TEST_KEYS, SPARE_TEST_KEYS].iter().map(|k| (k.encryption_id, k.encryption)).collect(),
        signing: [TEST_KEYS, SPARE_TEST_KEYS].iter().map(|k| (k.signing_id, public(k))).collect(),
    }
}

fn person(name: &str, rating: Option<u32>, fide_id: Option<u64>) -> Player {
    Player {
        fide_id,
        federation: "CHN".into(),
        // None of these may ever be published.
        birth: "2015-03-04".into(),
        sex: "w".into(),
        club: "PRIVATE-club".into(),
        contact: "PRIVATE-contact".into(),
        ..Player::named(name, rating)
    }
}

fn scheduled() -> Tournament {
    let mut t = Tournament::new("示例公开赛", System::Swiss, 3);
    t.info.organizer = "示例棋院".into();
    t.info.arbiter = "PRIVATE-arbiter".into();
    t.info.city = "杭州".into();
    t.info.federation = "CHN".into();
    t.info.start_date = "2026/10/01".into();
    t.info.end_date = "2026-10-02".into();
    t.info.round_dates = "2026-10-01,soon,2026-10-02".into();
    t.info.time_control = "60+30".into();
    let mut first = person("示例甲", Some(2100), Some(99_000_001));
    first.latin_name = "Shili, Jia".into();
    first.title = "FM".into();
    let mut rest: Vec<Player> = "乙丙丁戊己庚"
        .chars()
        .enumerate()
        .map(|(i, c)| person(&format!("示例{c}"), Some(1900 - 100 * i as u32), Some(99_000_002 + i as u64)))
        .collect();
    rest[5].rating = None;
    rest[5].fide_id = None;
    rest.insert(0, first);
    t.add_players(rest).unwrap();
    t
}

fn play(t: &mut Tournament, results: &[GameResult]) {
    t.pair_next_round().unwrap();
    let r = t.rounds.len() - 1;
    for (b, result) in results.iter().enumerate() {
        t.set_result(r, b, Some(*result)).unwrap();
    }
}

fn ongoing() -> Tournament {
    let mut t = scheduled();
    play(&mut t, &[GameResult::WhiteWins, GameResult::Draw, GameResult::BlackForfeitWin]);
    t.rounds[0].byes[0].note = "PRIVATE-note".into();
    play(&mut t, &[GameResult::WhiteWins]);
    t
}

fn finished() -> Tournament {
    use GameResult::*;
    let mut t = scheduled();
    play(&mut t, &[WhiteWins, Draw, BlackForfeitWin]);
    play(&mut t, &[HalfZero, WhiteWins, Draw]);
    play(&mut t, &[Draw, BlackWins, WhiteWins]);
    t
}

fn publication(t: &Tournament, revision: u64) -> Publication {
    Publication {
        id: ID.into(),
        revision,
        updated_at: format!("2026-10-01T0{revision}:00:00Z"),
        // Not the starting numbers: a reader that mixes them up fails.
        player_ids: (0..t.players.len() as u32).map(|i| 101 + i).collect(),
        hidden: BTreeSet::from([103]),
    }
}

fn event(t: &Tournament, revision: u64) -> Event {
    Event::new(t, &publication(t, revision)).unwrap()
}

fn samples() -> Vec<(&'static str, Vec<u8>, Keys)> {
    let mut cancelled = scheduled();
    cancelled.cancelled = true;
    let gone = Event::withdrawn(ID, 5, "2026-10-01T05:00:00Z").unwrap();
    let entries = [event(&ongoing(), 2), gone].iter().filter_map(Entry::new).collect();
    let list = List::new(1, "2026-10-01T02:00:00Z", entries);
    vec![
        ("scheduled", event(&scheduled(), 1).json(), TEST_KEYS),
        ("ongoing", event(&ongoing(), 2).json(), TEST_KEYS),
        ("finished", event(&finished(), 3).json(), SPARE_TEST_KEYS),
        ("cancelled", event(&cancelled, 4).json(), TEST_KEYS),
        ("withdrawn", Event::withdrawn(ID, 5, "2026-10-01T05:00:00Z").unwrap().json(), TEST_KEYS),
        ("list", list.json(), TEST_KEYS),
    ]
}

fn value(e: &Event) -> Value {
    serde_json::from_slice(&e.json()).unwrap()
}

#[test]
fn the_samples_are_up_to_date_and_open() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
    for (n, (name, json, keys)) in samples().into_iter().enumerate() {
        let (plain, sealed) = (folder.join(format!("{name}.json")), folder.join(format!("{name}.asonevent")));
        let made: Value = serde_json::from_slice(&json).unwrap();
        if std::env::var_os("UPDATE_SAMPLES").is_some() {
            std::fs::write(&plain, serde_json::to_string_pretty(&made).unwrap() + "\n").unwrap();
            std::fs::write(&sealed, seal_with(&json, &keys, [n as u8 + 1; 12]).unwrap()).unwrap();
        }
        let expected: Value = serde_json::from_slice(&std::fs::read(&plain).unwrap()).unwrap();
        assert_eq!(made, expected, "{name}");
        let opened = open(&std::fs::read(&sealed).unwrap(), &reader()).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&opened).unwrap(), expected, "{name}");
    }
}

/// Files made on 2026-12-24. They are never written again: whatever the program
/// becomes, it opens them. A new version of the format gets a folder of its own.
#[test]
fn files_from_the_first_day_still_open() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/frozen-v3");
    for name in ["scheduled", "ongoing", "finished", "cancelled", "withdrawn", "list"] {
        let opened = open(&std::fs::read(folder.join(format!("{name}.asonevent"))).unwrap(), &reader()).unwrap();
        let plain = std::fs::read(folder.join(format!("{name}.json"))).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&opened).unwrap(), serde_json::from_slice::<Value>(&plain).unwrap(), "{name}");
    }
}

#[test]
fn nothing_private_is_published() {
    for t in [ongoing(), finished()] {
        let text = String::from_utf8(event(&t, 1).json()).unwrap();
        for private in ["PRIVATE", "2015", "note", "source", "verified", "manual", "示例丙", "99000003", "null", "\"\""] {
            assert!(!text.contains(private), "{private}");
        }
        assert!(text.contains(r#"{"id":103,"number":3,"hidden":true}"#), "{text}");
    }
}

#[test]
fn points_before_a_round_agree_with_the_standings() {
    let t = finished();
    let e = value(&event(&t, 1));
    for (r, round) in e["rounds"].as_array().unwrap().iter().enumerate() {
        for board in round["boards"].as_array().unwrap() {
            for side in ["white", "black"] {
                let number = board[side].as_u64().unwrap() as u32 - 100;
                let points = if r == 0 { 0.0 } else { t.standings_after(r as u32).iter().find(|s| s.number == number).unwrap().points };
                assert_eq!(board[format!("{side}Points")].as_f64().unwrap(), points, "round {} player {number}", r + 1);
            }
        }
    }
}

#[test]
fn an_adjourned_game_counts_as_in_the_standings() {
    let mut t = scheduled();
    play(&mut t, &[GameResult::Adjourned, GameResult::Draw, GameResult::WhiteWins]);
    play(&mut t, &[]);
    let after = t.standings_after(1);
    let e = value(&event(&t, 1));
    for board in e["rounds"][1]["boards"].as_array().unwrap() {
        for side in ["white", "black"] {
            let number = board[side].as_u64().unwrap() as u32 - 100;
            let points = after.iter().find(|s| s.number == number).unwrap().points;
            assert_eq!(board[format!("{side}Points")].as_f64().unwrap(), points, "player {number}");
        }
    }
}

#[test]
fn a_late_entry_has_the_points_the_standings_give() {
    let mut t = scheduled();
    play(&mut t, &[GameResult::WhiteWins, GameResult::Draw, GameResult::WhiteWins]);
    t.add_player(person("示例辛", Some(1000), None)).unwrap();
    play(&mut t, &[]);
    let after = t.standings_after(1);
    let e = value(&event(&t, 1));
    for board in e["rounds"][1]["boards"].as_array().unwrap() {
        let number = board["white"].as_u64().unwrap() as u32 - 100;
        assert_eq!(board["whitePoints"].as_f64().unwrap(), after.iter().find(|s| s.number == number).unwrap().points);
    }
}

#[test]
fn status_follows_the_event() {
    let of = |t: &Tournament| value(&event(t, 1))["status"].as_str().unwrap().to_owned();
    assert_eq!((of(&scheduled()), of(&ongoing()), of(&finished())), ("scheduled".into(), "ongoing".into(), "finished".into()));
    let mut t = finished();
    t.set_result(2, 0, Some(GameResult::Adjourned)).unwrap();
    assert_eq!(of(&t), "ongoing");
}

/// The words in `docs/event-format.md` are the words in the program. A new
/// result has to be added here and there.
#[test]
fn every_result_and_bye_is_documented() {
    use GameResult::*;
    let all = [
        WhiteWins, Draw, BlackWins, WhiteForfeitWin, BlackForfeitWin, DoubleForfeit, WhiteWinUnrated, DrawUnrated,
        BlackWinUnrated, HalfZero, ZeroHalf, ZeroZero, Adjourned,
    ];
    // Does not compile when a result is added without a look at the list.
    let _ = |r: GameResult| match r {
        WhiteWins | Draw | BlackWins | WhiteForfeitWin | BlackForfeitWin | DoubleForfeit | WhiteWinUnrated
        | DrawUnrated | BlackWinUnrated | HalfZero | ZeroHalf | ZeroZero | Adjourned => (),
    };
    let doc = include_str!("../../../docs/event-format.md");
    let mut words: Vec<Value> = all.iter().map(|r| serde_json::json!(r)).collect();
    words.extend([ByeType::Pairing, ByeType::Full, ByeType::Half, ByeType::Zero].iter().map(|b| serde_json::json!(b)));
    use crate::event::Status::*;
    words.extend([Scheduled, Ongoing, Finished, Cancelled, Withdrawn].iter().map(|s| serde_json::json!(s)));
    words.extend([System::Swiss, System::RoundRobin].iter().map(|s| serde_json::json!(s)));
    fn keys(v: &Value, into: &mut Vec<Value>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                into.push(k.clone().into());
                keys(v, into);
            }),
            Value::Array(a) => a.iter().for_each(|v| keys(v, into)),
            _ => {}
        }
    }
    for (_, e, _) in samples() {
        keys(&serde_json::from_slice(&e).unwrap(), &mut words);
    }
    for word in words {
        let word = word.as_str().unwrap();
        let named = doc.contains(&format!("`{word}`")) || doc.contains(&format!("`{word}[]`"));
        assert!(named, "{word} is not in docs/event-format.md");
    }
}

#[test]
fn a_changed_file_is_refused() {
    let file = seal(b"{}", &TEST_KEYS).unwrap();
    assert_eq!(open(&file, &reader()).unwrap(), b"{}");
    for i in 0..file.len() {
        let mut changed = file.clone();
        changed[i] ^= 1;
        assert!(open(&changed, &reader()).is_err(), "byte {i}");
        assert!(open(&file[..i], &reader()).is_err(), "cut at {i}");
    }
    let stranger = Keys { signing: [9; 32], ..TEST_KEYS };
    assert_eq!(open(&seal(b"{}", &stranger).unwrap(), &reader()), Err(Error::BadSignature));
    let retired = Keys { signing_id: 7, ..TEST_KEYS };
    assert_eq!(open(&seal(b"{}", &retired).unwrap(), &reader()), Err(Error::UnknownKey));
    let mut newer = file;
    newer[4] = 2;
    assert_eq!(open(&newer, &reader()), Err(Error::Newer));
}

#[test]
fn ids() {
    let id = new_id().unwrap();
    assert!(valid_id(&id) && id != new_id().unwrap());
    assert!(!valid_id("1234567890123456789") && !valid_id("short") && !valid_id("../../../../etc/passwd"));
    let t = scheduled();
    let mut p = publication(&t, 1);
    p.player_ids[1] = p.player_ids[0];
    assert_eq!(Event::new(&t, &p).unwrap_err(), EventError::PlayerIds);
}

/// `cargo test --release -p op-publish size -- --ignored --nocapture`
#[test]
#[ignore = "prints sizes"]
fn size() {
    for players in [100u32, 200] {
        let mut t = Tournament::new("Size", System::Swiss, 9);
        t.add_players((0..players).map(|i| person(&format!("示例{:x}", i * 7919), Some(2300 - 5 * i), Some(99_000_000 + u64::from(i) * 37))).collect()).unwrap();
        for r in 0..9usize {
            let results: Vec<GameResult> = (0..players as usize / 2)
                .map(|b| [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(b * 7 + r * 5 + b / 3) % 3])
                .collect();
            play(&mut t, &results);
        }
        let ids = (1..=players).collect();
        let e = Event::new(&t, &Publication { player_ids: ids, hidden: BTreeSet::new(), ..publication(&t, 1) }).unwrap();
        println!("{players} players: {} bytes plain, {} sealed", e.json().len(), seal(&e.json(), &TEST_KEYS).unwrap().len());
    }
}
