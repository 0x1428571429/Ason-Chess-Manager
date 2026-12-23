use std::io::Cursor;

use op_core::ratings::{by_ids, check, search, RatingKind};
use op_core::{Error, Player, System, Tournament};

/// Columns as in FIDE's combined list; the players are made up.
fn list() -> Cursor<String> {
    let row = |id: &str, name: &str, fed: &str, sex: &str, tit: &str, wtit: &str, s: &str, r: &str, b: &str, born: &str| {
        format!("{id:<15}{name:<61}{fed:<4}{sex:<4}{tit:<5}{wtit:<5}{:<15}{:<4}{s:<6}{:<4}{:<3}{r:<6}{:<4}{:<3}{b:<6}{:<4}{:<3}{born:<7}Flag\r\n", "", "", "", "", "", "", "", "")
    };
    let mut text = row("ID Number", "Name", "Fed", "Sex", "Tit", "WTit", "SRtng", "RRtng", "BRtng", "B-day");
    text += &row("100001", "Sample, Anna", "UAE", "F", "", "WFM", "1650", "1700", "0", "2012");
    text += &row("100002", "Sample, Boris", "IND", "M", "FM", "", "2300", "0", "2250", "1999");
    text += &row("200001", "Exämple, Chen", "CHN", "M", "", "", "0", "0", "0", "0000");
    text += &row("200002", "Sample, Dana", "GEO", "F", "FM", "WGM", "2350", "", "", "1990");
    Cursor::new(text)
}

#[test]
fn finds_players_by_name_and_id() {
    let found = search(list(), "sample anna", 10).unwrap();
    assert_eq!(found.len(), 1);
    let anna = &found[0];
    assert_eq!((anna.fide_id, anna.title.as_str(), anna.federation.as_str()), (100001, "WFM", "UAE"));
    assert_eq!((anna.standard, anna.rapid, anna.blitz, anna.birth.as_str()), (Some(1650), Some(1700), None, "2012"));
    assert_eq!(anna.rating(RatingKind::Blitz), Some(1650), "falls back to standard");
    assert_eq!(search(list(), "100002", 10).unwrap()[0].name, "Sample, Boris");
    assert_eq!(search(list(), "exämple", 10).unwrap()[0].birth, "");
    assert_eq!(search(list(), "sample", 1).unwrap().len(), 1);
    assert!(search(list(), "uae", 10).unwrap().is_empty(), "only names are searched");
    assert!(search(Cursor::new("name,rating\nA,1\n"), "a", 1).is_err());
    assert!(check(list()).unwrap());
    assert!(!check(Cursor::new("name,rating\nA,1\n")).unwrap());
    assert_eq!(search(list(), "200002", 1).unwrap()[0].title, "WGM");
}

#[test]
fn updates_players_already_entered() {
    let mut t = Tournament::new("Test", System::Swiss, 3);
    let anna = Player { fide_id: Some(100001), rating: Some(1500), birth: "2012.03.04".into(), ..Player::named("Anna", None) };
    t.add_players(vec![anna, Player::named("Local", Some(1600))]).unwrap();
    let found = by_ids(list(), &t.fide_ids()).unwrap();
    let changes = t.apply_ratings(&found, RatingKind::Standard).unwrap();
    let fields: Vec<&str> = changes.iter().map(|c| c.field).collect();
    assert_eq!(fields, ["rating", "title", "federation", "sex"]);
    assert_eq!((t.players[0].name.as_str(), t.players[0].rating), ("Anna", Some(1650)), "re-sorted, name kept");
    assert_eq!(t.players[0].birth, "2012.03.04");
    assert!(t.apply_ratings(&found, RatingKind::Standard).unwrap().is_empty());
    assert_eq!(t.add_rated(&found[&100001], RatingKind::Standard), Err(Error::Duplicate));
}

/// Against the real download: `OP_FIDE_LIST=…/players_list_foa.txt cargo test
/// --release -p op-core --test ratings -- --ignored --nocapture`.
#[test]
#[ignore]
fn reads_the_published_list() {
    use std::{collections::HashSet, fs::File, io::BufReader, time::Instant};
    let path = std::env::var("OP_FIDE_LIST").expect("OP_FIDE_LIST");
    let open = || BufReader::new(File::open(&path).unwrap());
    assert!(check(open()).unwrap());
    let timed = |label: &str, f: &dyn Fn() -> usize| {
        let start = Instant::now();
        let n = f();
        println!("{label}: {n} found in {:.2} s", start.elapsed().as_secs_f64());
        n
    };
    // Magnus Carlsen, by FIDE ID and by name.
    assert_eq!(timed("by id", &|| search(open(), "1503014", 30).unwrap().len()), 1);
    assert!(timed("by name", &|| search(open(), "carlsen magnus", 30).unwrap().len()) >= 1);
    assert_eq!(timed("no match", &|| search(open(), "qqzzxx", 30).unwrap().len()), 0);
    let ids: HashSet<u64> = search(open(), "wang", 500).unwrap().iter().map(|e| e.fide_id).collect();
    timed("update 500", &|| by_ids(open(), &ids).unwrap().len());
    let one = &search(open(), "1503014", 1).unwrap()[0];
    println!("{one:?}");
}
