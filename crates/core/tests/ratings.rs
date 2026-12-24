use std::collections::BTreeMap;
use std::io::Cursor;

use op_core::ratings::{Library, Origin, RatingKind};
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

fn library() -> Library {
    let mut library = Library::default();
    let origin = Origin { date: "2026-12-01".into(), ..Origin::default() };
    library.add_fide(list().into_inner().into_bytes(), origin).unwrap();
    library
}

#[test]
fn finds_players_by_name_and_id() {
    let library = library();
    let search = |text: &str, limit: usize| library.search(text, RatingKind::Standard, limit);
    let found = search("sample anna", 10);
    assert_eq!(found.len(), 1);
    let anna = &found[0];
    assert_eq!((anna.fide_id, anna.title.as_str(), anna.federation.as_str()), (Some(100001), "WFM", "UAE"));
    assert_eq!((anna.standard, anna.rapid, anna.blitz, anna.birth.as_str()), (Some(1650), Some(1700), None, "2012"));
    // A rapid or blitz rating that is not there stays empty (S08 R37).
    assert_eq!(anna.rating(RatingKind::Blitz), None);
    assert_eq!(search("100002", 10)[0].name, "Sample, Boris");
    assert_eq!(search("exämple", 10)[0].birth, "");
    assert_eq!(search("sample", 1).len(), 1);
    assert!(search("uae", 10).is_empty(), "only names are searched");
    assert_eq!(search("200002", 1)[0].title, "WGM");
    let mut other = Library::default();
    assert!(other.add_fide(b"name,rating\nA,1\n".to_vec(), Origin::default()).is_err());
}

#[test]
fn updates_players_already_entered() {
    let library = library();
    let mut t = Tournament::new("Test", System::Swiss, 3);
    let anna = Player { fide_id: Some(100001), rating: Some(1500), birth: "2012.03.04".into(), ..Player::named("安娜", None) };
    t.add_players(vec![anna, Player::named("Local", Some(1600))]).unwrap();
    let preview = t.preview_refresh(&library);
    let fields: Vec<&str> = preview.updates[0].changes.iter().map(|c| c.field).collect();
    assert_eq!(fields, ["rating", "title", "federation", "sex"]);
    let all: Vec<String> = fields.iter().map(|f| f.to_string()).collect();
    t.refresh(&library, &BTreeMap::new(), &all, true, "now").unwrap();
    assert_eq!((t.players[0].name.as_str(), t.players[0].rating), ("安娜", Some(1650)), "re-sorted, name kept");
    assert_eq!(t.players[0].birth, "2012.03.04");
    assert!(t.preview_refresh(&library).updates.is_empty());
    let entry = library.search("100001", RatingKind::Standard, 1).remove(0);
    assert_eq!(t.add_rated(&entry, ""), Err(Error::Duplicate));
}

/// Against the real download: `OP_FIDE_LIST=…/players_list_foa.txt cargo test
/// --release -p op-core --test ratings -- --ignored --nocapture`.
#[test]
#[ignore]
fn reads_the_published_list() {
    use std::time::Instant;
    let path = std::env::var("OP_FIDE_LIST").expect("OP_FIDE_LIST");
    let mut library = Library::default();
    let start = Instant::now();
    let version = library.add_fide(std::fs::read(path).unwrap(), Origin::default()).unwrap();
    println!("{} read in {:.1} s, {} skipped", version.count, start.elapsed().as_secs_f64(), version.skipped);
    for text in ["1503014", "wang", "qqzzxx"] {
        let start = Instant::now();
        let n = library.search(text, RatingKind::Standard, 30).len();
        println!("{text}: {n} found in {:?}", start.elapsed());
    }
}
