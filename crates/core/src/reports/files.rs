//! The same tables as files other programs read.

use super::{lists, wide, Cell, Request, Table};
use crate::exchange::csv_line;
use crate::Tournament;

fn heading(table: &Table) -> String {
    [table.title.as_str(), &table.subtitle].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// Columns lined up for a fixed-width font, where CJK takes two places.
pub(super) fn text(tables: &[Table]) -> String {
    let span = |s: &str| s.chars().map(|c| if wide(c) { 2 } else { 1 }).sum::<usize>();
    let mut out = String::new();
    for table in tables {
        out += &format!("{}\r\n", heading(table));
        if let Some(why) = &table.empty {
            out += &format!("{why}\r\n\r\n");
            continue;
        }
        let widths: Vec<usize> = table.columns.iter().enumerate()
            .map(|(i, col)| table.rows.iter().map(|row| span(&row[i].show())).fold(span(&col.label), usize::max))
            .collect();
        let mut line = |values: Vec<(String, bool)>| {
            let mut made = String::new();
            for ((value, right), width) in values.into_iter().zip(&widths) {
                let pad = " ".repeat(width.saturating_sub(span(&value)));
                if right {
                    made += &(pad + &value);
                } else {
                    made += &(value + &pad);
                }
                made += "  ";
            }
            out += made.trim_end();
            out += "\r\n";
        };
        line(table.columns.iter().map(|c| (c.label.clone(), c.numeric)).collect());
        let mut groups = table.groups.iter().peekable();
        for (i, row) in table.rows.iter().enumerate() {
            while let Some(group) = groups.next_if(|g| g.start <= i) {
                line(vec![(String::new(), false)]);
                line(vec![(format!("[{}]", group.title), false)]);
            }
            line(row.iter().zip(&table.columns).map(|(cell, col)| (cell.show(), col.numeric)).collect());
        }
        for note in &table.notes {
            out += &format!("{note}\r\n");
        }
        out += "\r\n";
    }
    out
}

/// The names S34 §5.2 gives the same things in the published JSON; a column it
/// has no name for keeps its own key, and the tie-breaks are tb1, tb2, …
fn machine_name(key: &str) -> String {
    match key {
        "number" => "startNo",
        "federation" => "fed",
        "rating" => "ratingFide",
        "nationalRating" => "ratingNational",
        "birth" => "birthYear",
        key => return key.strip_prefix("tie").and_then(|n| n.parse::<u32>().ok()).map_or_else(|| key.to_owned(), |n| format!("tb{}", n + 1)),
    }.to_owned()
}

pub(super) fn csv(tables: &[Table], comments: bool, machine: bool) -> String {
    let mut out = String::from("\u{feff}");
    for (n, table) in tables.iter().enumerate() {
        if n > 0 {
            out += "\r\n";
        }
        let grouped = !table.groups.is_empty();
        let mut head: Vec<String> = table.columns.iter().map(|c| if machine { machine_name(&c.key) } else { c.label.clone() }).collect();
        if grouped {
            head.insert(0, if machine { "group".to_owned() } else { String::new() });
        }
        csv_line(&mut out, &head);
        let mut groups = table.groups.iter().peekable();
        let mut group = String::new();
        for (i, row) in table.rows.iter().enumerate() {
            while let Some(next) = groups.next_if(|g| g.start <= i) {
                group.clone_from(&next.title);
            }
            let mut fields: Vec<String> = row.iter().zip(&table.columns).map(|(cell, col)| {
                let text = cell.show();
                // S34 publishes the year alone.
                if machine && col.key == "birth" { text.chars().take(4).collect() } else { text }
            }).collect();
            if grouped {
                fields.insert(0, group.clone());
            }
            csv_line(&mut out, &fields);
        }
        // How the tie-breaks were counted closes the list (S13-N02).
        if comments && !machine {
            for note in &table.notes {
                csv_line(&mut out, &[note.replace(['\r', '\n'], " ")]);
            }
        }
    }
    out
}

fn xml(text: &str) -> String {
    text.chars().filter(|&c| c >= ' ' || c == '\t' || c == '\n').collect::<String>()
        .replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// "A", "B", … "Z", "AA".
fn column_name(mut i: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// The cell formats of styles.xml, in its order.
const BOLD: usize = 1;
const WHOLE: usize = 2;
const TENTHS: usize = 3;
const HUNDREDTHS: usize = 4;
const DATE: usize = 5;
/// Added to a format whose text is too long for its column.
const WRAPPED: usize = 6;

fn styles() -> String {
    // General, header, "0", "0.0", "0.00", date; then the same six wrapping.
    let formats = [(0, 0, 0), (0, 1, 1), (1, 0, 0), (164, 0, 0), (2, 0, 0), (165, 0, 0)];
    let cells: String = [false, true].iter().flat_map(|&wrap| formats.iter().map(move |&(number, font, border)| {
        let align = if wrap { "<alignment wrapText=\"1\" vertical=\"top\"/>" } else { "" };
        format!("<xf numFmtId=\"{number}\" fontId=\"{font}\" fillId=\"0\" borderId=\"{border}\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\" applyBorder=\"1\" applyAlignment=\"1\">{align}</xf>")
    })).collect();
    format!(
        "{DECLARATION}<styleSheet xmlns=\"{MAIN}\">\
         <numFmts count=\"2\"><numFmt numFmtId=\"164\" formatCode=\"0.0\"/><numFmt numFmtId=\"165\" formatCode=\"yyyy-mm-dd\"/></numFmts>\
         <fonts count=\"2\"><font><sz val=\"10\"/><name val=\"Noto Sans\"/></font><font><b/><sz val=\"10\"/><name val=\"Noto Sans\"/></font></fonts>\
         <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
         <borders count=\"2\"><border/><border><left/><right/><top/><bottom style=\"thin\"/></border></borders>\
         <cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"12\">{cells}</cellXfs></styleSheet>"
    )
}

/// The spreadsheet's number for a day written "2026-12-24".
fn serial(date: &str) -> Option<i64> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || date.len() != 10 || !(1900..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from the civil calendar, counted from 1899-12-30.
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 693_899)
}

fn number_format(key: &str) -> usize {
    match key {
        "points" | "whitePoints" | "blackPoints" | "total" | "bonus" => TENTHS,
        key if key.starts_with("tie") => HUNDREDTHS,
        "value" => 0,
        _ => WHOLE,
    }
}

struct Sheet {
    name: String,
    /// Each cell with its format.
    rows: Vec<Vec<(Cell, usize)>>,
    /// Columns that stay when the sheet scrolls sideways, and the last row the
    /// filter takes; a sheet of facts has neither.
    data: Option<(usize, usize)>,
}

fn list_sheet(table: &Table) -> Sheet {
    let mut rows: Vec<Vec<(Cell, usize)>> = vec![table.columns.iter().map(|c| (Cell::text(&c.label), BOLD)).collect()];
    let mut groups = table.groups.iter().peekable();
    for (i, row) in table.rows.iter().enumerate() {
        while let Some(group) = groups.next_if(|g| g.start <= i) {
            rows.push(vec![(Cell::text(&group.title), 0)]);
        }
        rows.push(row.iter().zip(&table.columns).map(|(cell, col)| match cell {
            Cell::Number(_) => (cell.clone(), number_format(&col.key)),
            Cell::Text(text) => match serial(text).filter(|_| col.key == "birth") {
                Some(day) => (Cell::Number(day as f64), DATE),
                None => (cell.clone(), 0),
            },
        }).collect());
    }
    let last = rows.len();
    if let Some(why) = &table.empty {
        rows.push(vec![(Cell::text(why), 0)]);
    }
    rows.extend(table.notes.iter().map(|n| vec![(Cell::text(n), 0)]));
    let frozen = table.columns.iter().position(|c| c.key == "name").map_or(0, |i| i + 1);
    Sheet { name: table.title.clone(), rows, data: Some((frozen, last)) }
}

/// What a win, a draw and a loss are worth: "1-½-0".
pub(crate) fn scoring(t: &Tournament) -> String {
    let half = |n: u8| match (n / 2, n % 2) {
        (whole, 0) => whole.to_string(),
        (0, _) => "½".to_owned(),
        (whole, _) => format!("{whole}½"),
    };
    format!("{}-{}-{}", half(t.scoring.win), half(t.scoring.draw), half(t.scoring.loss))
}

/// The event itself, ahead of its lists.
fn info_sheet(t: &Tournament, r: &Request) -> Sheet {
    let day = |date: &str| serial(date).map_or_else(|| (Cell::text(date), 0), |n| (Cell::Number(n as f64), DATE));
    let text = |value: String| (Cell::text(value), 0);
    let planned = t.rounds_planned.max(t.rounds.len() as u32);
    let facts: [(&str, Vec<(Cell, usize)>); 10] = [
        ("info.name", vec![text(t.name.clone())]),
        ("info.place", vec![text(t.info.city.clone())]),
        ("info.dates", vec![day(&t.info.start_date), day(&t.info.end_date)]),
        ("info.organizer", vec![text(t.info.organizer.clone())]),
        ("info.arbiter", vec![text(t.info.arbiter.clone())]),
        ("info.rounds", vec![(Cell::number(planned), WHOLE)]),
        ("info.scoring", vec![text(scoring(t))]),
        ("info.tieBreaks", vec![text(lists::tie_names(t, r).join(&r.word("note.separator")))]),
        ("info.software", vec![text(format!("Ason Chess Manager {}", r.version).trim().to_owned())]),
        ("info.time", vec![text(format!("{} {} {}", r.date, r.time, r.zone).trim().to_owned())]),
    ];
    let mut rows: Vec<Vec<(Cell, usize)>> = facts.into_iter().map(|(label, values)| {
        let mut row = vec![(Cell::text(r.word(label)), BOLD)];
        row.extend(values);
        row
    }).collect();
    // Which list the ratings came from (S08 R77).
    if !t.rating_rules.version.is_empty() {
        rows.push(vec![text(r.word("info.ratings").replace("{v}", &t.rating_rules.version))]);
    }
    Sheet { name: r.word("info.sheet"), rows, data: None }
}

/// Names a workbook accepts: at most 31 characters, none twice.
fn sheet_names(sheets: &mut [Sheet]) {
    let mut taken: Vec<String> = Vec::new();
    for sheet in sheets {
        let clean: String = sheet.name.chars().filter(|c| !"[]:*?/\\".contains(*c)).collect();
        let clean = if clean.is_empty() { "List".to_owned() } else { clean };
        let mut name: String = clean.chars().take(31).collect();
        let mut n = 2;
        while taken.iter().any(|other| other.to_lowercase() == name.to_lowercase()) {
            let tail = format!(" ({n})");
            name = clean.chars().take(31 - tail.len()).collect::<String>() + &tail;
            n += 1;
        }
        taken.push(name.clone());
        sheet.name = name;
    }
}

fn worksheet(sheet: &Sheet, r: &Request, paper: &str) -> String {
    let columns = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
    // Notes under a list run on to the right; they do not widen a column.
    let measured = sheet.data.map_or(sheet.rows.len(), |(_, last)| last);
    let longest: Vec<usize> = (0..columns).map(|c| {
        sheet.rows[..measured].iter().filter_map(|row| row.get(c)).map(|(cell, style)| {
            if *style == DATE { 10 } else { cell.show().chars().count() }
        }).max().unwrap_or(0)
    }).collect();
    let widths: Vec<f64> = longest.iter().map(|&n| (n as f64 * 1.1 + 2.0).clamp(6.0, 50.0)).collect();
    let mut data = String::new();
    for (r, row) in sheet.rows.iter().enumerate() {
        data += &format!("<row r=\"{}\">", r + 1);
        for (c, (cell, style)) in row.iter().enumerate() {
            let at = format!("{}{}", column_name(c), r + 1);
            let style = style + if r < measured && longest[c] > 50 { WRAPPED } else { 0 };
            match cell {
                Cell::Number(n) => data += &format!("<c r=\"{at}\" s=\"{style}\"><v>{n}</v></c>"),
                Cell::Text(text) if !text.is_empty() => data += &format!("<c r=\"{at}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml(text)),
                Cell::Text(_) => {}
            }
        }
        data += "</row>";
    }
    let view = match sheet.data {
        None => String::new(),
        Some((frozen, _)) => {
            let at = format!("{}2", column_name(frozen));
            let (split, pane) = if frozen > 0 { (format!(" xSplit=\"{frozen}\""), "bottomRight") } else { (String::new(), "bottomLeft") };
            format!("<sheetViews><sheetView workbookViewId=\"0\"><pane{split} ySplit=\"1\" topLeftCell=\"{at}\" activePane=\"{pane}\" state=\"frozen\"/></sheetView></sheetViews>")
        }
    };
    let cols: String = widths.iter().enumerate().map(|(i, w)| format!("<col min=\"{n}\" max=\"{n}\" width=\"{w:.1}\" customWidth=\"1\"/>", n = i + 1)).collect();
    let cols = if cols.is_empty() { cols } else { format!("<cols>{cols}</cols>") };
    let filter = sheet.data.filter(|_| columns > 0).map_or(String::new(), |(_, last)| {
        format!("<autoFilter ref=\"A1:{}{last}\"/>", column_name(columns - 1))
    });
    let size = match paper {
        "Letter" => 1,
        "A3" => 8,
        "A5" => 11,
        _ => 9,
    };
    let footer = r.fill("footer.page", &[("n", "&P".into()), ("m", "&N".into())]);
    format!(
        "{DECLARATION}<worksheet xmlns=\"{MAIN}\"><sheetPr><pageSetUpPr fitToPage=\"1\"/></sheetPr>{view}{cols}<sheetData>{data}</sheetData>{filter}\
         <pageSetup paperSize=\"{size}\" fitToWidth=\"1\" fitToHeight=\"0\"/><headerFooter><oddFooter>&amp;C{}</oddFooter></headerFooter></worksheet>",
        xml(&footer),
    )
}

/// A workbook: the event, then one sheet per list.
pub(super) fn xlsx(t: &Tournament, r: &Request, tables: &[Table]) -> Vec<u8> {
    let mut sheets = vec![info_sheet(t, r)];
    sheets.extend(tables.iter().map(list_sheet));
    sheet_names(&mut sheets);
    let paper = r.items.first().map_or("", |item| item.layout.paper.as_str());
    let types = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let relations = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let header = DECLARATION;
    let count = sheets.len();
    // The first row of every list is printed on each of its pages.
    let titles: String = sheets.iter().enumerate().filter(|(_, s)| s.data.is_some()).map(|(i, s)| {
        format!("<definedName name=\"_xlnm.Print_Titles\" localSheetId=\"{i}\">{}!$1:$1</definedName>", xml(&format!("'{}'", s.name.replace('\'', "''"))))
    }).collect();
    let mut files: Vec<(String, String)> = vec![
        ("[Content_Types].xml".into(), format!(
            "{header}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
             <Override PartName=\"/xl/workbook.xml\" ContentType=\"{types}.sheet.main+xml\"/>\
             <Override PartName=\"/xl/styles.xml\" ContentType=\"{types}.styles+xml\"/>{}</Types>",
            (1..=count).map(|i| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"{types}.worksheet+xml\"/>")).collect::<String>())),
        ("_rels/.rels".into(), format!(
            "{header}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"{relations}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml".into(), format!(
            "{header}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{relations}\"><sheets>{}</sheets><definedNames>{titles}</definedNames></workbook>",
            sheets.iter().enumerate().map(|(i, s)| format!("<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>", xml(&s.name), n = i + 1)).collect::<String>())),
        ("xl/_rels/workbook.xml.rels".into(), format!(
            "{header}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}\
             <Relationship Id=\"rId{}\" Type=\"{relations}/styles\" Target=\"styles.xml\"/></Relationships>",
            (1..=count).map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"{relations}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")).collect::<String>(), count + 1)),
        ("xl/styles.xml".into(), styles()),
    ];
    files.extend(sheets.iter().enumerate().map(|(i, s)| (format!("xl/worksheets/sheet{}.xml", i + 1), worksheet(s, r, paper))));
    zip(&files)
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        *entry = (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 });
    }
    !data.iter().fold(!0u32, |c, &b| table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8))
}

/// A zip archive with its files stored as they are.
pub(crate) fn zip(files: &[(String, String)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = Vec::new();
    for (name, content) in files {
        let offset = out.len() as u32;
        let data = content.as_bytes();
        // Version, UTF-8 names, stored, 1980-01-01, checksum and sizes.
        let mut common = Vec::new();
        for v in [20u16, 0x0800, 0, 0, 0x0021] {
            common.extend(v.to_le_bytes());
        }
        for v in [crc32(data), data.len() as u32, data.len() as u32] {
            common.extend(v.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend(0u16.to_le_bytes());
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(data);
        index.extend(0x0201_4b50u32.to_le_bytes());
        index.extend(20u16.to_le_bytes());
        index.extend(&common);
        index.extend([0u8; 10]);
        index.extend(offset.to_le_bytes());
        index.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    let size = index.len() as u32;
    out.extend(index);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0u8; 2]);
    out
}
