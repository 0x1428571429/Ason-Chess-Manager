//! S11: templates, copies, groups, merging and importing. The [R] cases; every
//! person here is invented.

mod fx;

use std::collections::BTreeMap;
use std::io::Write;
use std::time::Instant;

use op_core::organize::copy::{self, Parts};
use op_core::organize::import::{self, Choice, Code, Options, Status};
use op_core::organize::split::{self, SplitBy, SplitPlan};
use op_core::organize::{decode, merge};
use op_core::ratings::{Library, Origin};
use op_core::{Error, Player, System, TieBreakSpec, Tournament};

fn plan(by: SplitBy) -> SplitPlan {
    SplitPlan { by, chosen: BTreeMap::new() }
}

fn sizes(cut: &split::Cut) -> Vec<usize> {
    cut.parts.iter().map(|p| p.players.len()).collect()
}

fn csv(lines: &[String]) -> Vec<u8> {
    lines.join("\r\n").into_bytes()
}

fn settings_json(t: &Tournament) -> serde_json::Value {
    serde_json::to_value(copy::settings(t, Parts::default())).unwrap()
}

/// An event with something in each kind of setting.
fn configured() -> Tournament {
    let mut t = fx::fx02();
    t.info.arbiter = "Arbiter Test".into();
    t.info.time_control = "15+10".into();
    t.info.start_date = "2026-05-01".into();
    t.protect_club = true;
    t.tie_breaks = vec![serde_json::from_str::<TieBreakSpec>(r#"{"code":"BH"}"#).unwrap()];
    t.form.fee = "50".into();
    t.form.deadline = "2026-04-30".into();
    t.desk.forbidden = vec![[1, 2]];
    t
}

#[test]
fn t01_a_template_gives_the_same_settings() {
    let t = configured();
    let file = serde_json::to_string(&copy::settings(&t, Parts::default())).unwrap();
    let mut all = Vec::new();
    copy::create(&mut all, "Next one", &serde_json::from_str(&file).unwrap()).unwrap();
    assert_eq!(settings_json(&all[0]), settings_json(&t));
    assert_eq!(all[0].info.time_control, "15+10");
    assert!(all[0].players.is_empty() && all[0].info.start_date.is_empty() && all[0].form.deadline.is_empty());
}

#[test]
fn t02_a_copy_leaves_the_results_behind() {
    let mut t = fx::fx02_at(2);
    t.id = "published".into();
    t.players[0].paid = true;
    let mut all = vec![t];
    copy::copy(&mut all, 0, "FX-02（副本）", true, false).unwrap();
    let made = &all[1];
    assert_eq!((made.name.as_str(), made.players.len(), made.rounds.len()), ("FX-02（副本）", 40, 0));
    assert!(made.id.is_empty() && !made.players[0].paid && made.players[0].withdrawn_from_round.is_none());
    copy::copy(&mut all, 0, "no players", false, false).unwrap();
    assert!(all[2].players.is_empty());
    copy::copy(&mut all, 0, "everything", true, true).unwrap();
    assert_eq!(all[3].rounds.len(), 2);
    assert!(all[3].id.is_empty());
}

#[test]
fn t03_the_line_itself_goes_to_group_a() {
    let t = fx::fx02();
    let cut = split::preview(&t, &plan(SplitBy::Rating { bounds: vec![2000] })).unwrap();
    let at_2000 = t.players.iter().position(|p| p.rating == Some(2000)).unwrap() as u32 + 1;
    assert!(cut.parts[0].players.contains(&at_2000));
    assert_eq!(cut.parts[0].lowest, Some(2000));
    assert_eq!(cut.parts[1].highest, Some(1980));
}

#[test]
fn s11_b02_each_line_takes_its_own_rating_upward() {
    let mut t = fx::fx02();
    t.players[39].rating = Some(1600);
    let cut = split::preview(&t, &plan(SplitBy::Rating { bounds: vec![2000, 1600] })).unwrap();
    let group_of = |rating| {
        let number = t.players.iter().position(|p| p.rating == Some(rating)).unwrap() as u32 + 1;
        cut.parts.iter().position(|part| part.players.contains(&number)).unwrap()
    };
    assert_eq!((group_of(2000), group_of(1600)), (0, 1));
}

#[test]
fn split_makes_events_and_may_keep_the_original() {
    let mut all = vec![configured()];
    all[0].id = "published".into();
    let names = ["A group".to_owned(), "B group".to_owned()];
    split::split(&mut all, 0, &plan(SplitBy::Rating { bounds: vec![2000] }), &names, true).unwrap();
    assert_eq!(all.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["FX-02", "A group", "B group"]);
    assert!(all[1].id.is_empty() && all[2].desk.forbidden.is_empty());
    assert_eq!(all[2].players[0].rating, Some(1980));
    assert_eq!(all[2].info.time_control, "15+10");
    split::split(&mut all, 0, &plan(SplitBy::Rating { bounds: vec![2000] }), &names, false).unwrap();
    assert_eq!(all[0].name, "A group");
    assert_eq!(all.len(), 4);
    all[0].pair_next_round().unwrap();
    let again = split::split(&mut all, 0, &plan(SplitBy::Rating { bounds: vec![2200] }), &names, true);
    assert_eq!(again, Err(Error::AlreadyStarted));
}

#[test]
fn t_c_78_nobody_is_left_out_of_an_age_split() {
    let players = (0..100).map(|i| Player { birth: if i < 97 { (2008 + i % 6).to_string() } else { String::new() }, ..Player::named(&format!("P{i:03}"), Some(2000 - i)) });
    let mut t = Tournament::new("Youth", System::Swiss, 7);
    t.add_players(players.collect()).unwrap();
    let mut wanted = plan(SplitBy::Birth { years: 2 });
    let cut = split::preview(&t, &wanted).unwrap();
    assert_eq!((cut.unassigned.len(), cut.parts.len()), (3, 3));
    let mut all = vec![t];
    assert_eq!(split::split(&mut all, 0, &wanted, &[], true), Err(Error::Undecided));
    assert_eq!(all.len(), 1);
    wanted.chosen = cut.unassigned.iter().map(|&n| (n, 1)).collect();
    split::split(&mut all, 0, &wanted, &[], true).unwrap();
    assert_eq!(all[1..].iter().map(|t| t.players.len()).sum::<usize>(), 100);
    assert_eq!(all[1].name, "Youth · 2008–2009");
}

#[test]
fn groups_and_sex_split_by_what_is_written() {
    let mut t = fx::fx02();
    t.players.iter_mut().take(4).for_each(|p| p.group = "B".into());
    let cut = split::preview(&t, &plan(SplitBy::Group)).unwrap();
    assert_eq!((sizes(&cut), cut.unassigned.len()), (vec![4], 36));
    let cut = split::preview(&t, &plan(SplitBy::Sex)).unwrap();
    assert_eq!(cut.parts.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["F", "M"]);
}

/// 34 players, `mates` of them from one club, the top ones every fourth seed.
fn club_event(mates: usize) -> Tournament {
    let players = (0..34u32).map(|i| Player { club: if (i as usize) < mates { "甲俱乐部".into() } else { String::new() }, ..Player::named(&format!("P{i:02}"), Some(2400 - 20 * i)) });
    let mut t = Tournament::new("Club", System::Swiss, 7);
    t.add_players(players.collect()).unwrap();
    t
}

fn of_club(t: &Tournament, cut: &split::Cut) -> Vec<usize> {
    cut.parts.iter().map(|part| part.players.iter().filter(|&&n| t.players[n as usize - 1].club == "甲俱乐部").count()).collect()
}

#[test]
fn t_c_143_snake_groups_and_club_mates_apart() {
    let t = club_event(0);
    let cut = split::preview(&t, &plan(SplitBy::Snake { groups: 4, apart: false })).unwrap();
    assert_eq!(sizes(&cut), [9, 9, 8, 8]);
    let order = [0, 1, 2, 3, 3, 2, 1, 0];
    for i in 0..34u32 {
        assert!(cut.parts[order[i as usize % 8]].players.contains(&(i + 1)), "seed {}", i + 1);
    }

    let t = club_event(12);
    let cut = split::preview(&t, &plan(SplitBy::Snake { groups: 4, apart: true })).unwrap();
    assert_eq!(cut.crowded, Some((4, 3)));
    assert_eq!(of_club(&t, &cut), [3, 3, 3, 3]);

    // Seven mates on seeds that the snake puts together.
    let mut t = club_event(0);
    for i in [0, 7, 8, 15, 16, 23, 24] {
        t.players[i].club = "甲俱乐部".into();
    }
    let plain = split::preview(&t, &plan(SplitBy::Snake { groups: 4, apart: false })).unwrap();
    assert_eq!(of_club(&t, &plain)[0], 7);
    let cut = split::preview(&t, &plan(SplitBy::Snake { groups: 4, apart: true })).unwrap();
    assert_eq!(cut.crowded, None);
    assert!(of_club(&t, &cut).iter().all(|&n| n <= 2), "{:?}", of_club(&t, &cut));
    assert_eq!(sizes(&cut), [9, 9, 8, 8]);
    let spread = |cut: &split::Cut| {
        let means: Vec<u32> = cut.parts.iter().map(|p| p.average.unwrap()).collect();
        means.iter().max().unwrap() - means.iter().min().unwrap()
    };
    // Groups of nine and eight are already further apart than 30: no worse.
    assert!(spread(&cut) <= spread(&plain).max(30), "{} {}", spread(&cut), spread(&plain));
}

fn entered(name: &str, players: Vec<Player>) -> Tournament {
    let mut t = Tournament::new(name, System::Swiss, 5);
    t.add_players(players).unwrap();
    t
}

fn person(name: &str, fide: u64, birth: &str) -> Player {
    Player { fide_id: (fide > 0).then_some(fide), birth: birth.into(), ..Player::named(name, Some(1800)) }
}

#[test]
fn t05_the_same_fide_id_is_one_person() {
    let mut all = vec![
        entered("One", vec![person("Ana Test", 8_600_001, "2010"), person("Bo Test", 0, "2011")]),
        entered("Two", vec![person("Ana T.", 8_600_001, "2010"), person("Bo Test", 0, "2011"), person("Bo Test", 0, "1980")]),
    ];
    let found = merge::preview(&all, &[0, 1]).unwrap();
    assert_eq!((found.players, found.duplicates.len()), (3, 2));
    assert_eq!(merge::merge(&mut all, &[0, 1], "Both", &[Some(1)]), Err(Error::Undecided));
    merge::merge(&mut all, &[0, 1], "Both", &[Some(1), Some(0)]).unwrap();
    let names: Vec<&str> = all[2].players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Ana T.", "Bo Test", "Bo Test"]);
    assert!(all[2].rounds.is_empty());
    assert!(merge::preview(&all, &[0]).is_err());
}

#[test]
fn t06_an_elo_column_is_the_rating() {
    let t = Tournament::new("Open", System::Swiss, 5);
    let found = import::preview(&t, b"Name,Elo,FIDE ID\nAna Test,1850,8600001\n", &Options::default(), None).unwrap();
    assert_eq!(serde_json::to_value(&found.mapping).unwrap(), serde_json::json!(["name", "rating", "fideId"]));
    let german = import::preview(&t, "Nachname;Elo;Verein\nMüller;1700;Test\n".as_bytes(), &Options::default(), None).unwrap();
    assert_eq!(serde_json::to_value(&german.mapping).unwrap(), serde_json::json!(["name", "rating", "club"]));
}

#[test]
fn t07_a_row_without_a_name_is_an_error() {
    let t = Tournament::new("Open", System::Swiss, 5);
    let found = import::preview(&t, b"name,rating\n,1500\nBo Test,abc\n", &Options::default(), None).unwrap();
    assert_eq!(found.lines[0].status, Status::Error);
    assert_eq!(found.lines[0].problems[0].code, Code::EmptyName);
    // A rating that is no number is left empty, with a warning.
    assert_eq!((found.lines[1].status, found.lines[1].problems[0].code, found.lines[1].taken), (Status::New, Code::BadRating, true));
}

#[test]
fn s11_e04_the_bad_row_is_named_and_the_rest_go_in() {
    let mut t = Tournament::new("Open", System::Swiss, 5);
    let file = b"name,rating\nA Test,1\nB Test,2\nC Test,3\n,4\nE Test,5\n";
    let found = import::preview(&t, file, &Options::default(), None).unwrap();
    let errors: Vec<u32> = found.lines.iter().filter(|l| l.status == Status::Error).map(|l| l.row).collect();
    assert_eq!(errors, [5]);
    import::apply(&mut t, file, &Options::default(), None).unwrap();
    assert_eq!(t.players.len(), found.lines.len() - 1);
}

#[test]
fn t08_gbk_chinese_reads_as_written() {
    let (bytes, _, lost) = encoding_rs::GB18030.encode("姓名,单位,性别\r\n张三,一中,男\r\n李四,实验学校,女\r\n");
    assert!(!lost && std::str::from_utf8(&bytes).is_err());
    let mut t = Tournament::new("Open", System::Swiss, 5);
    import::apply(&mut t, &bytes, &Options::default(), None).unwrap();
    let mut got: Vec<(&str, &str)> = t.players.iter().map(|p| (p.name.as_str(), p.club.as_str())).collect();
    got.sort();
    assert_eq!(got, [("张三", "一中"), ("李四", "实验学校")]);
    // Western files that are not UTF-8 either stay what they were.
    assert_eq!(decode(b"name\nM\xfcller, J\xfcrgen\n"), "name\nMüller, Jürgen\n");
}

#[test]
fn t09_two_thousand_rows_within_two_seconds() {
    let mut t = Tournament::new("Big", System::Swiss, 9);
    let mut lines = vec!["name,rating,fide id".to_owned()];
    lines.extend((0..2000).map(|i| format!("Player {i:04},{},{}", 2400 - i % 900, 8_600_000 + i)));
    let start = Instant::now();
    import::apply(&mut t, &csv(&lines), &Options::default(), None).unwrap();
    assert_eq!(t.players.len(), 2000);
    assert!(start.elapsed().as_secs_f64() <= 2.0, "{:?}", start.elapsed());
}

#[test]
fn t_c_34_sixty_players_and_no_one_twice() {
    let mut t = entered("Open", (1..=50).map(|i| person(&format!("Old {i:02}"), 8_600_000 + i, "2010")).collect());
    let mut lines = vec!["name,rating,fide id".to_owned()];
    lines.extend((1..=20).map(|i| format!("Old {i:02},1900,{}", 8_600_000 + i)));
    lines.extend((1..=10).map(|i| format!("New {i:02},1500,{}", 8_700_000 + i)));
    lines.extend([",1500,".to_owned(), "Bad Id,1500,x1".to_owned(), "New 01,1500,8700001".to_owned()]);
    let found = import::preview(&t, &csv(&lines), &Options::default(), None).unwrap();
    assert_eq!((found.new, found.updated, found.skipped), (10, 20, 3));
    let errors: Vec<(u32, Code)> = found.lines.iter().filter(|l| l.status == Status::Error).map(|l| (l.row, l.problems[0].code)).collect();
    assert_eq!(errors, [(32, Code::EmptyName), (33, Code::BadFideId), (34, Code::Repeated)]);
    import::apply(&mut t, &csv(&lines), &Options::default(), None).unwrap();
    assert_eq!(t.players.len(), 60);
    assert_eq!(t.players.iter().filter(|p| p.rating == Some(1900)).count(), 20);
}

#[test]
fn birth_out_of_range_is_left_empty() {
    let t = Tournament::new("Open", System::Swiss, 5);
    let options = Options { year: Some(2026), ..Options::default() };
    let found = import::preview(&t, b"name,born\nA,1899\nB,2027\nC,2010-05-01\n", &options, None).unwrap();
    let warned: Vec<bool> = found.lines.iter().map(|l| l.problems.iter().any(|p| p.code == Code::BadBirth)).collect();
    assert_eq!(warned, [true, true, false]);
}

#[test]
fn another_persons_fide_id_is_not_imported_unless_asked() {
    let head = format!("{:<15}{:<61}{:<4}{:<4}{:<5}{:<5}{:<6}{:<4}{:<6}{:<4}{:<6}{:<4}{:<7}Flag\n", "ID Number", "Name", "Fed", "Sex", "Tit", "WTit", "SRtng", "SK", "RRtng", "Rk", "BRtng", "BK", "B-day");
    let row = format!("{:<15}{:<61}{:<4}{:<4}{:<5}{:<5}{:<6}{:<4}{:<6}{:<4}{:<6}{:<4}{:<7}\n", "8600001", "Wang, Test", "CHN", "M", "", "", "2000", "20", "", "", "", "", "2010");
    let mut library = Library::default();
    library.add_fide((head + &row).into_bytes(), Origin { date: "2026-12-01".into(), ..Origin::default() }).unwrap();
    let t = Tournament::new("Open", System::Swiss, 5);
    let file = b"name,fide id\nOther Person,8600001\n";
    let found = import::preview(&t, file, &Options::default(), Some(&library)).unwrap();
    assert_eq!((found.lines[0].row, found.lines[0].problems[0].code, found.lines[0].taken), (2, Code::OtherPerson, false));
    let asked = Options { choices: [(2, Choice::Add)].into(), ..Options::default() };
    assert_eq!(import::preview(&t, file, &asked, Some(&library)).unwrap().new, 1);
    // Ticked, the list fills the gaps, found by the FIDE ID or by the name.
    let filling = Options { fill: true, ..Options::default() };
    for file in [&b"name,fide id\nWang Test,8600001\n"[..], b"name\nWang Test\n"] {
        let mut filled = t.clone();
        import::apply(&mut filled, file, &filling, Some(&library)).unwrap();
        assert_eq!((filled.players[0].rating, filled.players[0].fide_id, filled.players[0].birth.as_str()), (Some(2000), Some(8_600_001), "2010"));
    }
}

#[test]
fn s11_e03_the_same_uid_under_another_name_is_asked_about() {
    let mut t = entered("Open", vec![Player { uid: "12345".into(), ..Player::named("张三", None) }]);
    let file = "uid,name\n12345,张叁\n".as_bytes();
    let found = import::preview(&t, file, &Options::default(), None).unwrap();
    assert_eq!((found.lines[0].status, found.lines[0].old_name.as_str()), (Status::Confirm, "张三"));
    import::apply(&mut t, file, &Options::default(), None).unwrap();
    assert_eq!((t.players.len(), t.players[0].name.as_str()), (1, "张三"));
    let take = Options { choices: [(2, Choice::TakeNew)].into(), ..Options::default() };
    import::apply(&mut t, file, &take, None).unwrap();
    assert_eq!((t.players.len(), t.players[0].name.as_str()), (1, "张叁"));
}

#[test]
fn a_uid_is_kept_but_never_published() {
    let mut t = Tournament::new("Open", System::Swiss, 5);
    let xml = br#"<?xml version="1.0"?><players><player uid="778899" name="Ana &amp; Test" rating="1500"/><player><uid>778900</uid><name>Bo Test</name></player></players>"#;
    import::apply(&mut t, xml, &Options::default(), None).unwrap();
    let mut uids: Vec<&str> = t.players.iter().map(|p| p.uid.as_str()).collect();
    uids.sort();
    assert_eq!(uids, ["778899", "778900"]);
    assert!(t.players.iter().any(|p| p.name == "Ana & Test"));
    t.pair_next_round().unwrap();
    for out in [t.players_csv(), t.standings_csv()] {
        assert!(!out.contains("77889") && !out.contains("778900"), "{out}");
    }
}

/// A workbook as Excel writes one: deflated, with shared and inline strings.
fn workbook() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let files = [
        ("xl/workbook.xml", r#"<workbook><sheets><sheet name="S" sheetId="1" r:id="rId2"/></sheets></workbook>"#),
        ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId2" Target="worksheets/list.xml"/></Relationships>"#),
        ("xl/sharedStrings.xml", "<sst><si><t>姓名</t></si><si><t>等级分</t></si><si><r><t>张</t></r><r><t>三</t></r><rPh><t>zhang</t></rPh></si><si><t>出生年</t></si></sst>"),
        ("xl/worksheets/list.xml", r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="D1" t="s"><v>3</v></c></row><row r="3"><c r="A3" t="s"><v>2</v></c><c r="B3"><v>1.85E3</v></c><c r="C3" s="2"/><c r="D3" s="1"><v>40179</v></c></row></sheetData></worksheet>"#),
    ];
    for (name, content) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn an_excel_workbook_reads_and_an_old_one_is_said_to_be_old() {
    let mut t = Tournament::new("Open", System::Swiss, 5);
    let found = import::preview(&t, &workbook(), &Options::default(), None).unwrap();
    assert_eq!(found.lines[0].row, 3);
    import::apply(&mut t, &workbook(), &Options::default(), None).unwrap();
    assert_eq!((t.players[0].name.as_str(), t.players[0].rating, t.players[0].birth.as_str()), ("张三", Some(1850), "2010-01-01"));
    let old = [0xD0, 0xCF, 0x11, 0xE0, 0, 0];
    assert_eq!(import::preview(&t, &old, &Options::default(), None).unwrap_err(), Error::OldExcel);
    assert_eq!(import::preview(&t, b"PK\x03\x04broken", &Options::default(), None).unwrap_err(), Error::BadFile);
}

#[test]
fn a_registration_file_is_queued_not_entered() {
    let mut t = Tournament::new("Open", System::Swiss, 5);
    import::apply(&mut t, b"form,name,rating,birth,sex,federation,contact\nopen-pairing,Ana Test,1500,2010,f,CHN,a@example.com\n", &Options::default(), None).unwrap();
    assert_eq!((t.players.len(), t.registrations.len()), (0, 1));
}

/// What the window sends: numbers used as keys arrive as text.
#[test]
fn t_c_78_a_call_with_choices_by_number_is_read() {
    use op_core::organize::Call;
    for call in [
        r#"{"call":"splitPreview","index":0,"plan":{"by":"birth","years":2,"chosen":{"3":1}}}"#,
        r#"{"call":"importPreview","index":0,"bytes":[],"options":{"mapping":null,"fill":false,"year":2026,"choices":{"2":"update"}}}"#,
    ] {
        serde_json::from_str::<Call>(call).unwrap_or_else(|e| panic!("{e}: {call}"));
    }
}
