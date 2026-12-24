//! Lists, printing and export (spec S13): the [R] cases.

mod fx;

use std::collections::BTreeMap;

use op_core::reports::{Format, Item, List, Request, LISTS};
use op_core::{Code, GameResult, Modifier, Player, System, TieBreakSpec, Tournament};

/// Twelve invented players after three rounds, with a draw and a forfeit.
fn event(system: System) -> Tournament {
    let mut t = Tournament::new("Harbour Open", system, if system == System::Swiss { 5 } else { 11 });
    t.info.arbiter = "Ines Arbiter".into();
    t.info.start_date = "2026-05-02".into();
    let names = ["张明远", "Bela Torok", "Carmen Ruiz", "Dmitri Volkov", "Elif Demir", "王小雨", "Grace Okafor", "Hugo Lind", "Ivana Novak", "Jonas Weber", "Kaito Mori", "Lina Haddad"];
    let players = names.iter().enumerate().map(|(i, name)| Player {
        title: if i == 0 { "FM".into() } else { String::new() },
        federation: ["CHN", "HUN", "ESP"][i % 3].into(),
        club: ["Harbour", "Lighthouse"][i % 2].into(),
        birth: format!("{}", 2016 - i),
        sex: if i % 3 == 0 { "f".into() } else { "m".into() },
        ..Player::named(name, Some(2300 - i as u32 * 50))
    }).collect();
    t.add_players(players).unwrap();
    for round in 0..3 {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(round + board) % 3];
            let result = if round == 1 && board == 0 { GameResult::WhiteForfeitWin } else { result };
            t.set_result(round, board, Some(result)).unwrap();
        }
    }
    // So that the prize lists have something to say.
    t.prize_table.prizes = vec![op_core::prizes::Prize { category: "overall".into(), place: 1, amount: 100.0, ..Default::default() }];
    t
}

fn words() -> BTreeMap<String, String> {
    [
        ("note.tieBreaks", "Tie-breaks: "), ("note.separator", ", "), ("note.joiner", "; "),
        ("note.unplayedSwiss", "unplayed games as in FIDE C.07 article 16.4.1"), ("note.unplayedRoundRobin", "forfeits count against the real opponent"),
        ("note.unrated", "unrated count as {n}"), ("note.forfeitsCount", "(forfeits count)"), ("tie.BH", "Buchholz"), ("modifier.C1", "Cut 1"),
        ("tie.DE", "direct encounter"), ("letter.white", "W"), ("letter.black", "B"), ("tie.SB", "Sonneborn-Berger"), ("tie.WIN", "wins"), ("col.points", "Points"),
    ].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn request(list: List) -> Request {
    Request { labels: words(), date: "2026-05-02".into(), time: "18:00".into(), ..Request::of(list) }
}

/// The files of a zip archive that stores them as they are.
fn unzip(bytes: &[u8]) -> BTreeMap<String, String> {
    let number = |at: usize, len: usize| bytes[at..at + len].iter().rev().fold(0usize, |n, &b| n * 256 + b as usize);
    let mut files = BTreeMap::new();
    let mut at = 0;
    while number(at, 4) == 0x0403_4b50 {
        let (size, name) = (number(at + 18, 4), number(at + 26, 2));
        let start = at + 30 + name;
        files.insert(String::from_utf8(bytes[at + 30..start].to_vec()).unwrap(), String::from_utf8(bytes[start..start + size].to_vec()).unwrap());
        at = start + size;
    }
    assert_eq!(number(at, 4), 0x0201_4b50, "a central directory follows");
    files
}

#[test]
fn s13_t01_every_list_comes_out_in_every_format() {
    for system in [System::Swiss, System::RoundRobin] {
        let complete = event(system);
        // With a game still open and a player gone, for the lists of those.
        let mut open = complete.clone();
        open.rounds[2].boards[0].result = None;
        open.players[0].withdrawn_from_round = Some(3);
        for list in LISTS {
            let t = if matches!(list, List::MissingResults | List::RoundStatus) { &open } else { &complete };
            let request = request(list);
            let table = t.report_table(&request, &request.items[0]);
            assert_eq!(table.empty, None, "{list:?}");
            assert!(!table.rows.is_empty() && table.rows.iter().all(|r| r.len() == table.columns.len()), "{list:?}");
            let html = t.report(&request, Format::Html);
            assert!(html.pages >= 1 && html.text.starts_with("<!doctype html>") && html.text.contains("class=\"page"), "{list:?}");
            // One file that needs nothing from outside.
            assert!(!html.text.contains("<link") && !html.text.contains("<script") && !html.text.contains("http://") && !html.text.contains("https://"), "{list:?}");
            assert!(t.report(&request, Format::Text).text.lines().count() > 2, "{list:?}");
            assert!(t.report(&request, Format::Csv).text.starts_with('\u{feff}'), "{list:?}");
            let files = unzip(&t.report(&request, Format::Xlsx).bytes);
            assert!(files.contains_key("[Content_Types].xml") && files["xl/worksheets/sheet2.xml"].contains("<row r=\"2\""), "{list:?}");
        }
    }
}

#[test]
fn s13_t05_points_in_a_spreadsheet_are_numbers() {
    let t = event(System::Swiss);
    let request = request(List::Standings);
    let table = t.report_table(&request, &request.items[0]);
    let at = table.columns.iter().position(|c| c.key == "points").unwrap();
    let sheet = &unzip(&t.report(&request, Format::Xlsx).bytes)["xl/worksheets/sheet2.xml"];
    let column = (b'A' + at as u8) as char;
    for (i, row) in t.standings().iter().enumerate() {
        assert!(sheet.contains(&format!("<c r=\"{column}{}\" s=\"3\"><v>{}</v></c>", i + 2, row.points)));
    }
}

#[test]
fn t_c_82_every_tie_break_in_csv_and_excel_with_the_unplayed_rule() {
    let mut t = event(System::Swiss);
    t.set_tie_breaks(vec![TieBreakSpec::with(Code::BH, Modifier::C1), TieBreakSpec::new(Code::BH), TieBreakSpec::new(Code::SB), TieBreakSpec::new(Code::WIN)]);
    let request = request(List::Standings);
    let csv = t.report(&request, Format::Csv).text;
    let note = "# Tie-breaks: Buchholz Cut 1, Buchholz, Sonneborn-Berger, wins; unplayed games as in FIDE C.07 article 16.4.1";
    assert_eq!(csv.trim_end().lines().last().map(|l| l.trim_matches('"')), Some(note.trim_start_matches("# ")));
    let lines: Vec<Vec<&str>> = csv.trim_start_matches('\u{feff}').lines().map(|l| l.split(',').collect()).collect();
    let first = lines[0].iter().position(|&h| h == "BH-C1").unwrap();
    assert_eq!(&lines[0][first..], ["BH-C1", "BH", "SB", "WIN"]);
    let sheet = &unzip(&t.report(&request, Format::Xlsx).bytes)["xl/worksheets/sheet2.xml"];
    for head in ["BH-C1", "BH", "SB", "WIN"] {
        assert!(sheet.contains(&format!(">{head}</t>")));
    }
    // The same figures as the window shows.
    for (i, row) in t.standings().iter().enumerate() {
        let shown: Vec<String> = row.values.iter().map(|v| format!("{v}")).collect();
        assert_eq!(&lines[i + 1][first..], shown.as_slice());
        for (j, value) in row.values.iter().enumerate() {
            assert!(sheet.contains(&format!("<c r=\"{}{}\" s=\"4\"><v>{value}</v></c>", (b'A' + (first + j) as u8) as char, i + 2)));
        }
    }
    // Without comments the file starts with the headings.
    let plain = t.report(&Request { comments: false, ..request.clone() }, Format::Csv).text;
    assert!(!plain.contains('#'));
    // The note goes with the settings, and reading the file back ignores it.
    let mut direct = TieBreakSpec::new(Code::DE);
    direct.forfeits = true;
    t.set_tie_breaks(vec![direct]);
    let html = t.report(&request, Format::Html).text;
    assert!(html.contains("Tie-breaks: direct encounter (forfeits count)") && !html.contains("16.4.1"));
    let read = op_core::exchange::parse_players(&csv);
    assert!(read.len() == 12 && read.iter().all(|p| !p.name.contains("Tie-breaks")), "{read:?}");
    assert!(event(System::RoundRobin).report(&request, Format::Csv).text.contains("real opponent"));
}

#[test]
fn t_f13_five_tie_breaks_are_all_printed_turned_if_they_must() {
    let mut t = event(System::Swiss);
    let five = [Code::BH, Code::SB, Code::WIN, Code::BPG, Code::PS].map(TieBreakSpec::new);
    t.set_tie_breaks(five.to_vec());
    let mut ask = request(List::Standings);
    let narrow = t.report(&ask, Format::Html).text;
    for label in ["BH", "SB", "WIN", "BPG", "PS"] {
        assert!(narrow.contains(&format!(">{label}</th>")), "{label}");
    }
    // With every optional column A4 upright is too narrow.
    ask.items[0].columns = ["rank", "number", "title", "name", "federation", "rating", "points", "ties", "club", "sex", "ageGroup", "bonus", "opponentAverage", "performance"].map(String::from).to_vec();
    ask.items[0].layout.size = 11.0;
    let wide = t.report(&ask, Format::Html).text;
    assert!(wide.contains("data-orientation=\"landscape\""));
    assert!(wide.contains(">PS</th>") && !wide.contains("col.performance") && wide.contains(">performance</th>"));
}

#[test]
fn t06_the_cross_table_lies_on_its_side() {
    let t = event(System::Swiss);
    let html = t.report(&request(List::CrossTable), Format::Html).text;
    assert!(html.contains("data-orientation=\"landscape\"") && html.contains(">3</th>"));
    assert!(t.report(&request(List::Standings), Format::Html).text.contains("data-orientation=\"portrait\""));
}

#[test]
fn t07_the_alphabetical_pairings_of_150_are_in_two_columns() {
    let mut t = Tournament::new("Big", System::Swiss, 5);
    t.add_players((1..=150).map(|i| Player::named(&format!("Player {i:03}"), Some(2400 - i))).collect()).unwrap();
    t.pair_next_round().unwrap();
    let out = t.report(&request(List::AlphaPairings), Format::Html);
    // Both columns of a page are used before the next page begins.
    let first = out.text.split("<section").nth(1).unwrap();
    assert!(first.contains("columns c2") && first.matches("<table>").count() == 2);
    let rows = out.text.matches("<tbody>").count();
    assert!(out.pages >= 2 && rows as u32 >= out.pages * 2 - 1);
    assert_eq!(out.text.matches("<tr><td>Player ").count(), 150);
}

#[test]
fn t_c_160_the_reports_say_what_the_event_holds() {
    let t = event(System::Swiss);
    let table = |list, round| {
        let mut ask = request(list);
        ask.items[0] = Item { round, ..Item::new(list) };
        t.report_table(&ask, &ask.items[0])
    };
    let value = |table: &op_core::reports::Table, row: usize, key: &str| table.rows[row][table.columns.iter().position(|c| c.key == key).unwrap()].show();

    // Result slips: everyone's board, colour, opponent, points and place.
    let slips = table(List::ResultSlips, 3);
    assert_eq!(slips.rows.len(), 12);
    let before = t.standings_after(2);
    for (i, board) in t.rounds[2].boards.iter().enumerate() {
        let row = board.white as usize - 1;
        assert_eq!(value(&slips, row, "board"), (i + 1).to_string());
        assert_eq!(value(&slips, row, "opponent"), t.players[board.black as usize - 1].name);
        let standing = before.iter().find(|s| s.number == board.white).unwrap();
        assert_eq!(value(&slips, row, "points"), format!("{}", standing.points));
        assert_eq!(value(&slips, row, "rank"), standing.rank.to_string());
    }

    // The pairing check: colours and their difference as the engine saw them.
    let check = table(List::PairingCheck, 3);
    let mut then = t.clone();
    then.rounds.truncate(2);
    let states = then.checklist();
    for (i, board) in t.rounds[2].boards.iter().enumerate() {
        for (side, number) in [("white", board.white), ("black", board.black)] {
            let colours = value(&check, i, &format!("{side}Colours"));
            let difference: i32 = value(&check, i, &format!("{side}Difference")).parse().unwrap();
            assert_eq!(colours.len(), 2);
            // A round not played at the board has no colour.
            assert!(colours.chars().all(|c| "WB-".contains(c)), "{colours}");
            let played = colours.matches('W').count() as i32 - colours.matches('B').count() as i32;
            assert_eq!(value(&check, i, &format!("{side}Difference")), played.to_string());
            // With two games the engine prefers the colour the difference lacks.
            let preference = states[number as usize - 1].preference;
            if difference > 0 {
                assert_eq!(preference, "black");
            }
            if difference < 0 {
                assert_eq!(preference, "white");
            }
        }
        assert_eq!(value(&check, i, "rematch"), "no");
    }

    // Game cards and certificates.
    let cards = table(List::GameCards, 3);
    assert_eq!(cards.rows.len(), t.rounds[2].boards.len());
    let certificates = table(List::Certificates, 0);
    let ranked = t.standings();
    for (i, row) in ranked.iter().enumerate() {
        assert_eq!(value(&certificates, i, "name"), t.players[row.number as usize - 1].name);
        assert_eq!(value(&certificates, i, "rank"), row.rank.to_string());
        assert_eq!(value(&certificates, i, "points"), format!("{}", row.points));
    }
}

#[test]
fn optional_columns_hold_the_figures_of_the_interface() {
    let mut t = event(System::Swiss);
    t.players[0].playoff_points = Some(1.5);
    let mut ask = request(List::Standings);
    ask.items[0].columns = ["name", "club", "sex", "ageGroup", "bonus", "opponentAverage", "performance"].map(String::from).to_vec();
    let table = t.report_table(&ask, &ask.items[0]);
    let mut chosen = t.clone();
    chosen.set_tie_breaks(vec![TieBreakSpec::new(Code::ARO), TieBreakSpec::new(Code::TPR)]);
    for row in chosen.standings() {
        let name = &t.players[row.number as usize - 1].name;
        let line = table.rows.iter().find(|r| &r[0].show() == name).unwrap();
        assert_eq!(line[5].show(), format!("{}", row.values[0]));
        assert_eq!(line[6].show(), format!("{}", row.values[1]));
    }
    let first = table.rows.iter().find(|r| r[0].show() == "张明远").unwrap();
    assert_eq!(first[1..5].iter().map(|c| c.show()).collect::<Vec<_>>(), ["Harbour", "f", "U10", "1.5"]);
    // A group is ranked on its own.
    let mut women = request(List::Standings);
    women.items[0].group = "sex:F".into();
    let table = t.report_table(&women, &women.items[0]);
    assert_eq!(table.rows.len(), 4);
    assert_eq!(table.rows[0][0].show(), "1");
}

#[test]
fn an_unpaired_round_has_its_message_and_one_page() {
    let t = Tournament::new("Open", System::Swiss, 5);
    let out = t.report(&request(List::Pairings), Format::Html);
    assert_eq!((out.pages, out.empty.as_deref()), (1, Some("pairings")));
}

#[test]
fn templates_change_the_paper() {
    let t = event(System::Swiss);
    let mut ask = request(List::StartingList);
    let layout = &mut ask.items[0].layout;
    (layout.rows_per_page, layout.header_text, layout.logo_left) = (5, "{name} {date}".into(), "data:image/png;base64,AA==".into());
    let out = t.report(&ask, Format::Html);
    assert_eq!(out.pages, 3);
    assert!(out.text.contains("Harbour Open 2026-05-02") && out.text.contains("<img alt=\"\" src=\"data:image/png"));
    // A picture from anywhere else is left out.
    ask.items[0].layout.logo_left = "https://example.com/x.png".into();
    assert!(!t.report(&ask, Format::Html).text.contains("<img"));
    ask.copies = 2;
    assert_eq!(t.report(&ask, Format::Html).text.matches("<section").count(), 6);
    let mut pack = request(List::Pairings);
    pack.items.push(Item::new(List::Standings));
    pack.items.push(Item::new(List::CrossTable));
    assert_eq!(t.report(&pack, Format::Html).pages, 3);
    assert_eq!(unzip(&t.report(&pack, Format::Xlsx).bytes).keys().filter(|k| k.contains("sheets/sheet")).count(), 4);
}

#[test]
fn alphabetical_lists_keep_the_order_the_interface_collates() {
    let t = event(System::Swiss);
    let mut ask = request(List::Alphabetical);
    ask.order = (1..=12).rev().collect();
    let table = t.report_table(&ask, &ask.items[0]);
    let at = table.columns.iter().position(|c| c.key == "name").unwrap();
    let names: Vec<String> = table.rows.iter().map(|r| r[at].show()).collect();
    assert_eq!(names, t.players.iter().rev().map(|p| p.name.clone()).collect::<Vec<_>>());
}

#[test]
fn the_categories_offered_are_the_ones_that_select() {
    let t = event(System::Swiss);
    let all = op_core::reports::groups(&t, &request(List::Standings));
    // Born 2016 in an event of 2026: under ten, not under twelve.
    assert!(all.contains(&"age:U10".to_string()) && all.contains(&"sex:f".to_string()));
    for group in all {
        let mut ask = request(List::Standings);
        ask.items[0].group = group.clone();
        assert!(!t.report_table(&ask, &ask.items[0]).rows.is_empty(), "{group}");
    }
}

/// Youth groups go by the year of the event: born 2014, playing in 2027, is U14.
#[test]
fn born_2014_in_2027_is_under_14() {
    assert_eq!(op_core::reports::age_group("2014-09-15", 2027), "U14");
    assert_eq!(op_core::reports::age_group("2014-09-15", 2026), "U12");
}

/// FX-02 after round 5 with the tie-breaks of S13-N02, and the Chinese words.
fn ranking_of_fx02() -> (Tournament, Request) {
    let mut t = fx::fx02_at(5);
    t.tie_breaks = vec![TieBreakSpec { modifier: Modifier::C1, ..TieBreakSpec::new(Code::BH) }, TieBreakSpec::new(Code::BH), TieBreakSpec::new(Code::DE)];
    let mut ask = request(List::Standings);
    ask.labels.extend([
        ("note.tieBreaks", "破同分："), ("note.separator", "、"), ("note.joiner", "；"),
        ("note.unplayedSwiss", "未赛对局按 FIDE C.07 第 16.4.1 条处理"), ("tie.DE", "直接对局"),
        ("info.sheet", "赛事信息"), ("info.name", "赛事名"), ("info.place", "地点"), ("info.dates", "起止日期"),
        ("info.organizer", "主办方"), ("info.arbiter", "总裁判"), ("info.rounds", "轮数"), ("info.scoring", "计分制"),
        ("info.tieBreaks", "破同分顺序"), ("info.software", "生成软件与版本"), ("info.time", "生成时间"), ("footer.page", "第 {n} 页 / 共 {m} 页"),
    ].map(|(k, v)| (k.to_string(), v.to_string())));
    (ask.version, ask.zone) = ("1.4.2".into(), "UTC+4".into());
    (t, ask)
}

const NOTE: &str = "破同分：Buchholz Cut 1、Buchholz、直接对局；未赛对局按 FIDE C.07 第 16.4.1 条处理";

/// The texts and numbers of one sheet, row by row.
fn cells(sheet: &str) -> Vec<Vec<(String, usize, String)>> {
    let between = |s: &str, from: &str, to: &str| s.split_once(from).and_then(|(_, rest)| rest.split_once(to)).map_or(String::new(), |(v, _)| v.to_owned());
    sheet.split("<row ").skip(1).map(|row| {
        row.split("</row>").next().unwrap().split("<c ").skip(1).map(|c| {
            let value = if c.contains("<is>") { between(c, "preserve\">", "</t>") } else { between(c, "<v>", "</v>") };
            (between(c, "r=\"", "\""), between(c, "s=\"", "\"").parse().unwrap(), value)
        }).collect()
    }).collect()
}

#[test]
fn s13_n02_the_csv_and_the_workbook_end_with_the_tie_break_line() {
    let (t, ask) = ranking_of_fx02();
    let csv = t.report(&ask, Format::Csv).text;
    assert_eq!(csv.trim_end().lines().last().unwrap(), NOTE);
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let rows = cells(&book["xl/worksheets/sheet2.xml"]);
    assert_eq!(rows.last().unwrap()[0].2, NOTE);
}

#[test]
fn s13_n25_the_workbook_opens_with_the_event_and_keeps_the_ranking_heading() {
    let (mut t, ask) = ranking_of_fx02();
    (t.info.city, t.info.organizer, t.info.arbiter) = ("Dubai".into(), "Harbour Club".into(), "Ines Arbiter".into());
    (t.info.start_date, t.info.end_date) = ("2026-12-20".into(), "2026-12-24".into());
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    assert!(book["xl/workbook.xml"].contains("<sheet name=\"赛事信息\" sheetId=\"1\""));
    let facts = cells(&book["xl/worksheets/sheet1.xml"]);
    let labels: Vec<&str> = facts.iter().map(|r| r[0].2.as_str()).collect();
    assert_eq!(labels, ["赛事名", "地点", "起止日期", "主办方", "总裁判", "轮数", "计分制", "破同分顺序", "生成软件与版本", "生成时间"]);
    let value = |row: usize| facts[row][1].2.as_str();
    assert_eq!((value(0), value(1), value(3), value(4)), (t.name.as_str(), "Dubai", "Harbour Club", "Ines Arbiter"));
    // Two date cells: 2026-12-20 is day 46376 of the spreadsheet's calendar.
    assert_eq!((value(2), facts[2][2].2.as_str(), facts[2][1].1), ("46376", "46380", 5));
    assert_eq!((value(6), value(7)), ("1-½-0", "Buchholz Cut 1、Buchholz、直接对局"));
    assert_eq!((value(8), value(9)), ("Ason Chess Manager 1.4.2", "2026-05-02 18:00 UTC+4"));

    let sheet = &book["xl/worksheets/sheet2.xml"];
    let rows = cells(sheet);
    let header: Vec<&str> = rows[0].iter().map(|c| c.0.as_str()).collect();
    assert!(rows[0].iter().all(|c| c.1 == 1), "the header is bold: {header:?}");
    assert!(book["xl/styles.xml"].contains("<font><b/>"));
    // Frozen at E2: rank, number, title and name stay; the header stays.
    assert!(sheet.contains("<pane xSplit=\"4\" ySplit=\"1\" topLeftCell=\"E2\" activePane=\"bottomRight\" state=\"frozen\"/>"), "{sheet}");
    let players = t.players.len();
    let last = (b'A' + rows[0].len() as u8 - 1) as char;
    assert!(sheet.contains(&format!("<autoFilter ref=\"A1:{last}{}\"/>", players + 1)), "{sheet}");
}

#[test]
fn s13_n26_each_column_has_the_kind_and_format_of_its_figures() {
    let (mut t, mut ask) = ranking_of_fx02();
    for p in &mut t.players {
        p.club = format!("00{}", p.fide_id.unwrap() % 100);
        p.birth = "2015-03-09".into();
    }
    ask.items[0].columns = ["rank", "number", "name", "federation", "rating", "fideId", "club", "birth", "points", "ties"].map(str::to_owned).to_vec();
    ask.items[0].list = List::StartingList;
    ask.items[0].columns = ["number", "name", "federation", "rating", "fideId", "club", "birth"].map(str::to_owned).to_vec();
    let start = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let row = cells(&start["xl/worksheets/sheet2.xml"]).swap_remove(1);
    let styles: Vec<usize> = row.iter().map(|c| c.1).collect();
    // "0", text, text, "0", "0", text, date.
    assert_eq!(styles, [2, 0, 0, 2, 2, 0, 5], "{row:?}");
    let xml = &start["xl/worksheets/sheet2.xml"];
    for c in &row {
        let text = [1, 2, 5].contains(&row.iter().position(|x| x == c).unwrap());
        assert_eq!(xml.contains(&format!("<c r=\"{}\" s=\"{}\" t=\"inlineStr\">", c.0, c.1)), text, "{c:?}");
    }
    assert!(row[5].2.starts_with("00"), "leading zeros stay: {row:?}");
    assert_eq!(row[6].2, "42072", "2015-03-09 as a day");

    let (t, ask) = ranking_of_fx02();
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let rows = cells(&book["xl/worksheets/sheet2.xml"]);
    let columns: Vec<&str> = rows[0].iter().map(|c| c.2.as_str()).collect();
    let data = &rows[1];
    // An empty cell is left out of the file, so cells are found by their column.
    let at = |name: &str| {
        let column = (b'A' + columns.iter().position(|c| *c == name).unwrap() as u8) as char;
        data.iter().find(|c| c.0.starts_with(column)).unwrap().1
    };
    assert_eq!(at("Points"), 3, "{columns:?}");
    // Every tie-break column is "0.00" unless the two had no direct game.
    assert!(data.iter().filter(|c| c.1 == 4).count() >= 2, "{data:?}");
    assert_eq!(data[0].1, 2);
    let formats = &book["xl/styles.xml"];
    for wanted in ["formatCode=\"0.0\"", "formatCode=\"yyyy-mm-dd\""] {
        assert!(formats.contains(wanted));
    }
}

#[test]
fn s13_n27_columns_are_wide_enough_and_the_sheet_is_set_up_to_print() {
    let (t, ask) = ranking_of_fx02();
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let sheet = &book["xl/worksheets/sheet2.xml"];
    let rows = cells(sheet);
    let widths: Vec<f64> = sheet.split("<col ").skip(1).filter_map(|c| c.split_once("width=\"")?.1.split_once('"')?.0.parse().ok()).collect();
    assert_eq!(widths.len(), rows[0].len());
    for (i, width) in widths.iter().enumerate() {
        let column = (b'A' + i as u8) as char;
        let longest = rows[..=t.players.len()].iter().flatten().filter(|c| c.0.starts_with(column)).map(|c| c.2.chars().count()).max().unwrap();
        let wanted = (longest as f64 * 1.1 + 2.0).clamp(6.0, 50.0);
        assert!((width - wanted).abs() < 0.06 && *width >= longest.min(50) as f64, "column {column}: {width} for {longest}");
    }
    assert!(!sheet.contains("mergeCell"));
    assert!(book["xl/workbook.xml"].contains("<definedName name=\"_xlnm.Print_Titles\" localSheetId=\"1\">"));
    assert!(book["xl/workbook.xml"].contains("$1:$1</definedName>"));
    assert!(sheet.contains("<pageSetUpPr fitToPage=\"1\"/>") && sheet.contains("fitToWidth=\"1\" fitToHeight=\"0\""));
    assert!(sheet.contains("<oddFooter>&amp;C第 &amp;P 页 / 共 &amp;N 页</oddFooter>"), "{sheet}");
    assert!(book["xl/styles.xml"].contains("<name val=\"Noto Sans\"/>"));
}

#[test]
fn s13_b14_a_very_long_text_wraps_in_a_column_of_fifty() {
    let (mut t, mut ask) = ranking_of_fx02();
    t.players[0].club = "x".repeat(60);
    ask.items[0].list = List::StartingList;
    ask.items[0].columns = ["number", "club"].map(str::to_owned).to_vec();
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let sheet = &book["xl/worksheets/sheet2.xml"];
    assert!(sheet.contains("<col min=\"2\" max=\"2\" width=\"50.0\""), "{sheet}");
    let rows = cells(sheet);
    // Style 6 and up are the wrapping ones.
    assert!(rows[1][1].1 >= 6 && rows[1][0].1 < 6, "{:?}", rows[1]);
    assert!(book["xl/styles.xml"].contains("wrapText=\"1\""));
}

#[test]
fn s13_b15_sheet_names_are_cut_to_31_and_never_twice() {
    let (t, mut ask) = ranking_of_fx02();
    let long = "An exceedingly long sheet name1234X";
    assert_eq!(long.chars().count(), 35);
    ask.labels.insert("list.standings".into(), long.into());
    ask.items.push(ask.items[0].clone());
    let book = unzip(&t.report(&ask, Format::Xlsx).bytes);
    let names: Vec<&str> = book["xl/workbook.xml"].split("<sheet name=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    assert_eq!(names[1], long.chars().take(31).collect::<String>());
    assert!(names[2].ends_with(" (2)") && names[2].chars().count() <= 31, "{names:?}");
}

#[test]
fn s13_n28_the_csv_is_utf8_with_crlf_dots_and_quotes() {
    let (mut t, ask) = ranking_of_fx02();
    t.players[0].name = "Li, Wei".into();
    let out = t.report(&ask, Format::Csv);
    assert!(out.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) || out.text.starts_with('\u{FEFF}'));
    let text = out.text.trim_start_matches('\u{FEFF}');
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    assert!(text.contains("\"Li, Wei\""), "{text}");
    // Half points use a dot, whatever the reader's language.
    assert!(text.contains(".5,") && !text.contains(",5\r"), "{text}");
}

#[test]
fn s13_b12_the_last_page_of_a_list_has_three_rows_at_least() {
    let t = event(System::Swiss);
    let mut ask = request(List::StartingList);
    let fits = |ask: &Request| t.report(ask, Format::Html).pages;
    for per_page in 4..=8u32 {
        ask.items[0].layout.rows_per_page = per_page;
        let html = t.report(&ask, Format::Html).text;
        let last = html.rsplit("<section class=\"page").next().unwrap();
        let rows = last.split("<tbody>").nth(1).unwrap().matches("<tr").count();
        assert!(rows >= 3, "{per_page} rows a page, {} pages: {rows} on the last", fits(&ask));
    }
}

/// S03-B02: what is played later does not move an earlier table.
#[test]
fn s03_b02_the_table_after_round_5_stays_as_it_was_exported() {
    let (mut t, mut ask) = ranking_of_fx02();
    ask.items[0].round = 5;
    let exported = t.report(&ask, Format::Csv).bytes;
    t.pair_next_round().unwrap();
    assert_eq!(t.report(&ask, Format::Csv).bytes, exported);
    for board in 0..10 {
        t.set_result(5, board, Some(GameResult::BlackWins)).unwrap();
    }
    assert_eq!(t.report(&ask, Format::Csv).bytes, exported);
}

#[test]
fn s03_n02_the_note_under_the_ranking_says_who_was_put_in_order_by_hand() {
    let (mut t, mut ask) = ranking_of_fx02();
    ask.labels.insert("tie.MANUAL".into(), "手工名次".into());
    ask.labels.insert("note.manual".into(), "裁判手工指定的先后：{n}".into());
    t.tie_breaks = vec![TieBreakSpec::new(Code::WIN), TieBreakSpec::new(Code::MANUAL)];
    let csv = |t: &Tournament, ask: &Request| t.report(ask, Format::Csv).text;
    // Nobody has a number of their own yet, so nothing was decided.
    assert!(!csv(&t, &ask).contains("手工指定"));
    let rows = t.standings();
    let level = |a: &op_core::Standing, b: &op_core::Standing| a.points == b.points && a.values[0] == b.values[0];
    let group = rows.chunk_by(level).find(|g| g.len() > 1).unwrap();
    let (first, last) = (group[0].number, group[group.len() - 1].number);
    t.players[last as usize - 1].rank_correction = Some(-1);
    let name = |n: u32| format!("{n} {}", t.players[n as usize - 1].name);
    let text = csv(&t, &ask);
    assert!(text.contains(&format!("裁判手工指定的先后：{} > {}", name(last), name(first))), "{text}");
    assert_eq!(text.matches(" > ").count(), group.len() - 1);
}

#[test]
fn before_any_result_a_ranking_says_0_and_not_minus_0() {
    let t = fx::fx08();
    assert!(t.standings().iter().all(|s| s.points.is_sign_positive() && s.values.iter().all(|v| v.is_sign_positive())));
    for list in [List::Standings, List::CrossTable, List::PlayerCards, List::Statistics] {
        let text = t.report(&request(list), Format::Text).text;
        assert!(!text.split_whitespace().any(|w| w == "-0"), "{text}");
    }
}
