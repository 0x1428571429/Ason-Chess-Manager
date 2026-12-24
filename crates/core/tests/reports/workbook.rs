//! Lists and export (spec S13): the CSV file and the workbook.

use super::*;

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
