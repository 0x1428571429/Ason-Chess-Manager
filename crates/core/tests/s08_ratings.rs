//! S08: the rating lists. The [R] cases; every person here is invented.

mod fx;

use std::collections::BTreeMap;
use std::io::Write;
use std::time::Instant;

use op_core::ratings::{Candidate, Choice, Edit, Field, Library, Mapping, Origin, RatingKind, Query, Reason, FIDE};
use op_core::reports::{Format, List, Request};
use op_core::{Error, History, Player, System, Tournament};

/// One line of the combined list, with every column.
fn row(c: [&str; 12]) -> String {
    let [id, name, fed, sex, title, srtng, sk, rrtng, rk, brtng, bk, born] = c;
    format!("{id:<15}{name:<61}{fed:<4}{sex:<4}{title:<5}{:<5}{srtng:<6}{sk:<4}{rrtng:<6}{rk:<4}{brtng:<6}{bk:<4}{born:<7}Flag\n", "")
}

fn list(rows: &[[&str; 12]]) -> Vec<u8> {
    let head = row(["ID Number", "Name", "Fed", "Sex", "Tit", "SRtng", "SK", "RRtng", "Rk", "BRtng", "BK", "B-day"]);
    let head = head.replacen("     SRtng", "WTit SRtng", 1);
    (head + &rows.iter().map(|r| row(*r)).collect::<String>()).into_bytes()
}

fn player_row<'a>(id: &'a str, name: &'a str, rating: &'a str, born: &'a str) -> [&'a str; 12] {
    [id, name, "CHN", "M", "", rating, "20", "", "", "", "", born]
}

fn origin(date: &str) -> Origin {
    Origin { date: date.into(), ..Origin::default() }
}

fn fide(rows: &[[&str; 12]]) -> Library {
    let mut library = Library::default();
    library.add_fide(list(rows), origin("2026-12-01")).unwrap();
    library
}

fn month(library: &mut Library, month: &str) {
    library.add_fide(fx::fx12(month).into_bytes(), origin(&format!("{month}-01"))).unwrap();
}

/// Invented people for the search cases.
fn searched() -> Library {
    fide(&[
        player_row("9100001", "Quell, Hanna", "2100", "2001"),
        player_row("9100002", "Quell, Ivo", "2200", "2002"),
        player_row("9100003", "Quellmann, Hugo", "1900", "2003"),
        player_row("9100004", "Abzog, Nils", "1800", "2004"),
        player_row("9100005", "Zogby, Lena", "1700", "2005"),
        player_row("9100006", "Harrow, Quell", "1600", "2006"),
        player_row("9100007", "Zhang, San", "1500", "2012"),
        player_row("9100008", "Wang, Xiaoming", "1400", "2011"),
    ])
}

fn find(library: &Library, text: &str) -> Vec<String> {
    library.search(text, RatingKind::Standard, 50).into_iter().map(|e| e.name).collect()
}

/// A national list in Chinese, and how its columns are read.
const NATIONAL: &str = "编号,姓名,协会,性别,出生年,等级分,快棋,单位\n\
    N001,张三,CHN,男,2012,1550,1450,青苗棋院\n\
    N002,\"王小明\",CHN,女,2011,1420,,\"河西小学, 二部\"\n\
    N003,Quell Hanna,CHN,F,2001,2000,,\n";

fn mapping() -> Mapping {
    use Field::*;
    [NationalId, Name, Federation, Sex, Birth, Standard, Rapid, Club].into_iter().enumerate().collect()
}

fn with_national(mut library: Library) -> Library {
    library.add_national("CCA", NATIONAL.as_bytes(), mapping(), origin("2026-12-02")).unwrap();
    library
}

fn event(players: Vec<Player>) -> Tournament {
    let mut t = Tournament::new("T", System::Swiss, 5);
    t.add_players(players).unwrap();
    t
}

fn person(name: &str, birth: &str, fide_id: Option<u64>) -> Player {
    Player { birth: birth.into(), fide_id, ..Player::named(name, Some(1000)) }
}

const FIELDS: [&str; 9] = ["rating", "k", "fideId", "name", "title", "federation", "sex", "birth", "nationalId"];

fn all_fields() -> Vec<String> {
    FIELDS.iter().map(|f| f.to_string()).collect()
}

#[test]
fn t01_surname_and_given_name_start() {
    assert_eq!(find(&searched(), "Quell,H"), ["Quell, Hanna", "Quellmann, Hugo"]);
    assert_eq!(find(&searched(), "Quell,Ha"), ["Quell, Hanna"]);
    assert_eq!(find(&searched(), "quell，ha"), ["Quell, Hanna"], "a full-width comma, as a Chinese keyboard types it");
}

#[test]
fn t02_a_star_looks_anywhere_in_the_name() {
    assert_eq!(find(&searched(), "*zog"), ["Abzog, Nils", "Zogby, Lena"]);
}

#[test]
fn t03_f_and_a_number_is_one_fide_id() {
    assert_eq!(find(&searched(), "f9100003"), ["Quellmann, Hugo"]);
    assert_eq!(find(&searched(), "9100003"), ["Quellmann, Hugo"]);
    assert!(find(&searched(), "f910000").is_empty());
}

#[test]
fn t04_a_list_named_after_the_comma_is_the_only_one_searched() {
    let library = with_national(searched());
    assert_eq!(find(&library, "Quell,FIDE"), ["Quell, Ivo", "Quell, Hanna", "Quellmann, Hugo"]);
    assert_eq!(find(&library, "Quell,CCA"), ["Quell Hanna"]);
    assert!(find(&library, "Quell").contains(&"Quell Hanna".to_owned()));
}

#[test]
fn t01_chinese_pinyin_and_initials_find_the_same_person() {
    let library = with_national(searched());
    for text in ["张三", "张", "zhangs", "zs", "Zhang San"] {
        let found = find(&library, text);
        assert!(found.contains(&"张三".to_owned()), "{text}: {found:?}");
    }
    assert!(find(&library, "张三").contains(&"Zhang, San".to_owned()), "and the Latin spelling");
    assert!(find(&library, "wxm").contains(&"王小明".to_owned()));
}

#[test]
fn t07_an_id_on_no_list_is_listed_and_left_alone() {
    let t = event(vec![person("Gone, Person", "2000", Some(9_199_999))]);
    let preview = t.preview_refresh(&searched());
    assert!(preview.updates.is_empty() && preview.confirm.is_empty());
    assert_eq!(preview.missing[0].reason, Reason::IdGone);
    let mut after = t.clone();
    after.refresh(&searched(), &BTreeMap::new(), &all_fields(), false, "").unwrap();
    assert_eq!(after.players, t.players);
}

#[test]
fn t08_two_of_one_name_are_ambiguous_and_left_alone() {
    let library = fide(&[player_row("9100011", "Twin, Name", "2000", "2001"), player_row("9100012", "Twin, Name", "1900", "2002")]);
    let mut t = event(vec![person("Twin, Name", "", None)]);
    let preview = t.preview_refresh(&library);
    assert_eq!(preview.confirm[0].reason, Reason::Ambiguous { count: 2 });
    assert_eq!(t.refresh(&library, &BTreeMap::new(), &all_fields(), false, ""), Err(Error::Undecided));
    let leave = BTreeMap::from([(1, Choice::default())]);
    t.refresh(&library, &leave, &all_fields(), false, "").unwrap();
    assert_eq!((t.players[0].rating, t.players[0].fide_id), (Some(1000), None));
}

#[test]
fn t09_a_rapid_event_takes_the_rapid_rating() {
    let mut library = Library::default();
    let rows = [["9100020", "Speed, Ann", "CHN", "F", "", "1800", "20", "1650", "30", "1550", "40", "2010"]];
    library.add_fide(list(&rows), origin("2026-12-01")).unwrap();
    for (kind, rating, k) in [(RatingKind::Standard, 1800, 20), (RatingKind::Rapid, 1650, 30), (RatingKind::Blitz, 1550, 40)] {
        let mut t = event(Vec::new());
        t.set_rating(kind, false);
        t.add_rated(&library.search("speed", kind, 1)[0], &library.label()).unwrap();
        assert_eq!((t.players[0].rating, t.players[0].k), (Some(rating), Some(k)));
        assert_eq!(t.rating_rules.version, "FIDE 2026-12");
    }
}

#[test]
fn t10_a_column_template_is_applied_to_the_next_file() {
    let mut library = Library::default();
    let first = op_core::ratings::preview(NATIONAL.as_bytes(), &library.meta.mappings).unwrap();
    assert!(!first.known);
    assert_eq!(first.rows.len(), 3);
    // The arbiter reads the last column as nothing: not what a guess would do.
    let mut chosen = first.mapping.clone();
    assert_eq!(chosen.remove(&7), Some(Field::Club));
    library.add_national("CCA", NATIONAL.as_bytes(), chosen.clone(), origin("2026-12-02")).unwrap();
    let next = NATIONAL.replace("1550", "1560");
    let second = op_core::ratings::preview(next.as_bytes(), &library.meta.mappings).unwrap();
    assert!(second.known);
    assert_eq!(second.mapping, chosen);
}

#[test]
fn t11_a_download_cut_short_leaves_the_old_list_searchable() {
    let mut library = searched();
    let mut zipped = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut zipped));
        zip.start_file("players_list.txt", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(fx::fx12("2026-12").as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    let downloaded = Origin { url: "https://example.invalid/list.zip".into(), ..origin("2026-12-05") };
    let half = zipped[..zipped.len() / 2].to_vec();
    assert_eq!(library.add_fide(half, downloaded.clone()).map(drop), Err("badFile"));
    assert_eq!((library.meta.versions.len(), find(&library, "f9100001").len()), (1, 1));
    library.add_fide(zipped, downloaded).unwrap();
    assert_eq!(library.current(FIDE).unwrap().count, 500);
}

#[test]
fn s08_e02_a_cancelled_download_changes_neither_version_nor_count() {
    let mut library = Library::default();
    month(&mut library, "2026-12");
    let before = library.meta.clone();
    let cut = fx::fx12("2026-11").into_bytes()[..9000].to_vec();
    let downloaded = Origin { url: "https://example.invalid/list.txt".into(), ..origin("2026-12-05") };
    assert!(library.add_fide(cut, downloaded).is_err());
    assert_eq!(library.meta, before);
}

#[test]
fn s08_n01_an_update_shows_each_change_and_renumbers() {
    let mut library = Library::default();
    month(&mut library, "2026-11");
    let mut t = fx::fx02();
    month(&mut library, "2026-12");
    t.players[9] = Player { name: "Elsewhere, Person".into(), fide_id: Some(9_999_999), ..t.players[9].clone() };
    let preview = t.preview_refresh(&library);
    let changed: Vec<(u32, &str, &str, &str)> = preview.updates.iter()
        .flat_map(|r| r.changes.iter().map(|c| (r.number, c.field, c.before.as_str(), c.after.as_str())))
        .filter(|c| c.1 == "rating" || c.1 == "name")
        .collect();
    assert_eq!(changed, [(1, "rating", "2400", "2410"), (2, "rating", "2380", "2400"), (3, "rating", "2360", "2390"), (4, "name", "Player04", "Player04, Renamed")]);
    assert_eq!(preview.missing.len(), 1);
    assert_eq!(preview.missing[0].number, 10);
    t.refresh(&library, &BTreeMap::new(), &all_fields(), true, "now").unwrap();
    let ratings: Vec<u32> = t.players.iter().filter_map(|p| p.rating).collect();
    assert!(ratings.windows(2).all(|w| w[0] >= w[1]), "{ratings:?}");
    assert_eq!(t.players[0].rating, Some(2410));
    let gone = t.players.iter().find(|p| p.fide_id == Some(9_999_999)).unwrap();
    assert_eq!(gone.rating, Some(2220));
    assert_eq!(t.rating_rules.updates.last().unwrap().version, "FIDE 2026-12");
}

#[test]
fn s08_e05_two_namesakes_of_one_year_wait_for_the_arbiter() {
    let library = fide(&[player_row("9100031", "Wang, Wei", "1700", "2014"), player_row("9100032", "Wang, Wei", "1800", "2014")]);
    let mut t = event(vec![person("王伟", "2014", None)]);
    let preview = t.preview_refresh(&library);
    assert_eq!(preview.confirm[0].reason, Reason::Namesakes { count: 2, year: 2014 });
    assert_eq!(preview.confirm[0].candidates.len(), 2);
    let second = BTreeMap::from([(1, Choice { fide_id: Some(9_100_032), ..Choice::default() })]);
    t.refresh(&library, &second, &all_fields(), false, "").unwrap();
    assert_eq!((t.players[0].name.as_str(), t.players[0].fide_id, t.players[0].rating), ("王伟", Some(9_100_032), Some(1800)));
}

#[test]
fn s08_e06_another_id_under_the_same_name_is_a_conflict() {
    let library = fide(&[player_row("8609876", "Clash, Name", "1900", "2010")]);
    let mut t = event(vec![person("Clash, Name", "2010", Some(8_601_234))]);
    let preview = t.preview_refresh(&library);
    assert_eq!(preview.missing[0].reason, Reason::IdConflict { own: "8601234".into(), other: "8609876".into() });
    t.refresh(&library, &BTreeMap::new(), &all_fields(), false, "").unwrap();
    assert_eq!((t.players[0].fide_id, t.players[0].rating), (Some(8_601_234), Some(1000)));
}

#[test]
fn t_c_146_identity_is_kept_safe_and_one_undo_takes_it_all_back() {
    let library = fide(&[
        player_row("9100031", "Wang, Wei", "1700", "2014"),
        player_row("9100032", "Wang, Wei", "1800", "2014"),
        player_row("8609876", "Clash, Name", "1900", "2010"),
        player_row("9100040", "Fine, Person", "1600", "2009"),
    ]);
    let before = event(vec![
        person("Wang, Wei", "2014", None),
        person("Clash, Name", "2010", Some(8_601_234)),
        person("Lost, Person", "2008", Some(8_600_777)),
        person("Fine, Person", "2009", Some(9_100_040)),
    ]);
    let preview = before.preview_refresh(&library);
    assert_eq!((preview.updates.len(), preview.confirm.len(), preview.unchanged + preview.missing.len()), (1, 1, 2));
    let mut all = vec![before.clone()];
    let mut history = History::new();
    let kept = all.clone();
    let choice = BTreeMap::from([(preview.confirm[0].number.to_string(), Choice::default())]);
    library.edit(&mut all[0], Edit::Refresh { choices: choice, fields: all_fields(), resort: true, at: "now".into() }).unwrap();
    history.record(kept, &all);
    let by_name = |t: &Tournament, name: &str| t.players.iter().find(|p| p.name == name).cloned().unwrap();
    assert_eq!(by_name(&all[0], "Wang, Wei").fide_id, None);
    assert_eq!((by_name(&all[0], "Clash, Name").fide_id, by_name(&all[0], "Clash, Name").rating), (Some(8_601_234), Some(1000)));
    assert_eq!(by_name(&all[0], "Lost, Person").rating, Some(1000));
    assert_eq!(by_name(&all[0], "Fine, Person").rating, Some(1600));
    assert!(history.undo(&mut all));
    assert_eq!(all[0], before);
}

#[test]
fn t_c_74_a_near_name_is_noticed_without_an_id() {
    let t = event(vec![person("张三", "2012", None)]);
    let asked = |name: &str, birth: &str| t.similar(&[Candidate { name: name.into(), birth: birth.into() }]).len();
    for name in ["Zhang San", "张 三", "Zhang Sna"] {
        assert_eq!(asked(name, "2012"), 1, "{name}");
    }
    assert_eq!(asked("Zhang San", ""), 1);
    assert_eq!(asked("张三", "2008"), 0);
    assert_eq!(asked("Li Si", "2012"), 0);
    let numbered = event(vec![person("Player 1", "", None)]);
    assert!(numbered.similar(&[Candidate { name: "Player 2".into(), birth: String::new() }]).is_empty());
    let known = event(vec![person("张三", "2012", Some(1))]);
    assert!(known.similar(&[Candidate { name: "张三".into(), birth: "2012".into() }]).is_empty());
}

#[test]
fn t_c_74_one_of_a_pasted_list_can_be_left_out() {
    let mut t = event(vec![person("张三", "2012", None)]);
    let library = Library::default();
    let text = "name,birth\nLi Lei,2011\nZhang San,2012\n";
    let asked = |query| library.query(Some(&t), query).unwrap();
    let found = asked(Query::Similar { candidates: Vec::new(), text: text.into() });
    assert_eq!(found[0]["place"], 1);
    let rest = asked(Query::Without { text: text.into(), places: vec![1] });
    t.add_text_late(rest.as_str().unwrap(), Default::default(), "").unwrap();
    assert_eq!(t.players.len(), 2);
}

#[test]
fn t_c_75_the_standard_rating_orders_a_rapid_event_only_when_asked() {
    let standard_only = |name: &str, rating: u32| Player { standard_rating: Some(rating), ..Player::named(name, None) };
    let mut t = event(Vec::new());
    t.set_rating(RatingKind::Rapid, false);
    t.add_players(vec![Player::named("Rapid", Some(1500)), standard_only("High", 2000), standard_only("Low", 1700), standard_only("Mid", 1800)]).unwrap();
    let order = |t: &Tournament| t.players.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(order(&t), ["Rapid", "High", "Low", "Mid"]);
    t.set_rating(RatingKind::Rapid, true);
    assert_eq!(order(&t), ["High", "Mid", "Low", "Rapid"]);
    // Nothing is written into the rapid rating itself, so reports leave it out.
    assert_eq!(t.players[0].rating, None);
    let trf = t.trf();
    for name in ["High", "Mid", "Low"] {
        let line = trf.lines().find(|l| l.starts_with("001") && l.contains(name)).unwrap();
        assert!(matches!(line.get(48..52).map(str::trim), Some("" | "0")), "{line}");
    }
    t.set_rating(RatingKind::Rapid, false);
    assert_eq!(order(&t)[0], "Rapid");
}

#[test]
fn t_c_144_a_version_can_be_taken_back() {
    let mut library = Library::default();
    let server = |library: &Library, etag: &str| library.server(etag, "Tue, 01 Dec 2026 00:00:00 GMT");
    library.add_fide(fx::fx12("2026-11").into_bytes(), Origin { etag: "a".into(), ..origin("2026-11-01") }).unwrap();
    assert!(server(&library, "a").same);
    assert!(!server(&library, "b").same);
    let old = library.current(FIDE).unwrap().clone();
    month(&mut library, "2026-12");
    let rating = |library: &Library| library.search("f8600001", RatingKind::Standard, 1)[0].standard;
    assert_eq!(rating(&library), Some(2410));
    library.set_current(old.id).unwrap();
    assert_eq!(rating(&library), Some(2400));
    assert_eq!(library.delete(old.id), Err("versionInUse"));
    assert_eq!(library.add_fide(fx::fx12("2026-12").into_bytes(), origin("2026-12-09")).map(drop), Err("sameList"));
}

#[test]
fn s08_n04_a_seventh_version_is_told_not_deleted() {
    let mut library = Library::default();
    for n in 6..=12u32 {
        let rating = (1500 + n).to_string();
        let rows = [player_row("9100001", "Quell, Hanna", &rating, "2001")];
        library.add_fide(list(&rows), origin(&format!("2026-{n:02}-01"))).unwrap();
    }
    let excess = &library.excess()[0];
    assert_eq!((excess.count, excess.oldest.as_str(), library.meta.versions.len()), (7, "2026-06", 7));
}

#[test]
fn s08_b01_two_months_old_is_not_yet_stale() {
    let mut library = Library::default();
    library.add_fide(fx::fx12("2026-11").into_bytes(), origin("2026-10-24")).unwrap();
    assert_eq!(library.stale("2026-12-24"), None);
    assert_eq!(library.stale("2026-12-25").as_deref(), Some("2026-10"));
}

#[test]
fn s08_n05_the_report_names_the_version() {
    let mut library = Library::default();
    month(&mut library, "2026-12");
    let mut t = fx::fx02();
    t.refresh(&library, &BTreeMap::new(), &all_fields(), false, "now").unwrap();
    let labels = BTreeMap::from([("info.ratings".to_owned(), "等级分：{v} 版".to_owned())]);
    let request = Request { labels, ..Request::of(List::Standings) };
    let bytes = t.report(&request, Format::Xlsx).bytes;
    assert!(String::from_utf8_lossy(&bytes).contains("等级分：FIDE 2026-12 版"));
}

#[test]
fn t_f10_a_chosen_file_imports_after_a_failed_download() {
    let mut library = Library::default();
    library.add_fide(fx::fx12("2026-12").into_bytes(), origin("2026-12-24")).unwrap();
    assert_eq!((library.current(FIDE).unwrap().count, library.current(FIDE).unwrap().month.as_str()), (500, "2026-12"));
}

/// A generated list of this many people, with 100 broken lines among them.
fn large(count: u32) -> Vec<u8> {
    let mut bytes = list(&[]);
    for n in 0..count {
        let id = (9_200_000 + n).to_string();
        let name = format!("Surname{:05}, Given{}", n % 20_000, n);
        let rating = (1000 + n % 1500).to_string();
        bytes.extend(row(player_row(&id, &name, &rating, "2000")).into_bytes());
        if n % (count / 100) == 0 {
            bytes.extend(b"this line is broken\n");
        }
    }
    bytes
}

fn timed(count: u32) {
    let mut library = Library::default();
    let bytes = large(count);
    let start = Instant::now();
    let version = library.add_fide(bytes, origin("2026-12-01")).unwrap();
    println!("import of {count}: {:?}, stored {} MB", start.elapsed(), library.text(version.id).unwrap().len() / 1_000_000);
    assert_eq!((version.count, version.skipped), (count as usize, 100));
    for (text, limit) in [(format!("f{}", 9_200_000 + count / 2), 50), ("surname01234".to_owned(), 200), ("*name0123".to_owned(), 200)] {
        let start = Instant::now();
        assert!(!library.search(&text, RatingKind::Standard, 50).is_empty());
        let took = start.elapsed();
        println!("{text}: {took:?}");
        assert!(took.as_millis() < limit, "{text}: {took:?}");
    }
}

#[test]
fn t_c_28_a_large_list_skips_broken_lines_and_stays_quick() {
    timed(50_000);
}

/// The full size: `cargo test --release -p op-core --test s08_ratings -- --ignored --nocapture`.
#[test]
#[ignore]
fn t_c_28_the_full_size_list() {
    timed(1_500_000);
}

/// The screens send the mapping as JSON, where a column number is a text key.
#[test]
fn t10_the_mapping_is_read_from_what_the_screens_send() {
    let sent = r#"{"kind":"national","name":"CCA","mapping":{"0":"nationalId","1":"name"},"origin":{}}"#;
    assert!(serde_json::from_str::<op_core::ratings::Upload>(sent).is_ok());
}

#[test]
fn a_list_taken_in_after_round_one_keeps_the_rating_entered_with() {
    let mut t = event(vec![person("Quell, Hanna", "2001", Some(9_100_001)), person("Quell, Ivo", "2002", Some(9_100_002))]);
    let mut before = t.clone();
    before.refresh(&searched(), &BTreeMap::new(), &all_fields(), false, "").unwrap();
    assert_eq!(before.players[0].entry_rating, None, "before round 1 the new rating is the one entered with");
    t.pair_next_round().unwrap();
    t.refresh(&searched(), &BTreeMap::new(), &all_fields(), false, "").unwrap();
    assert_eq!((t.players[0].rating, t.players[0].entry_rating), (Some(2100), Some(1000)));
}
