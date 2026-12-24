//! The same tables as files other programs read.

use super::{wide, Cell, Table};
use crate::exchange::csv_line;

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

pub(super) fn csv(tables: &[Table], comments: bool) -> String {
    let mut out = String::from("\u{feff}");
    for (n, table) in tables.iter().enumerate() {
        if n > 0 {
            out += "\r\n";
        }
        if comments {
            for note in &table.notes {
                out += &format!("# {}\r\n", note.replace(['\r', '\n'], " "));
            }
        }
        let grouped = !table.groups.is_empty();
        let mut head: Vec<String> = table.columns.iter().map(|c| c.label.clone()).collect();
        if grouped {
            head.insert(0, String::new());
        }
        csv_line(&mut out, &head);
        let mut groups = table.groups.iter().peekable();
        let mut group = String::new();
        for (i, row) in table.rows.iter().enumerate() {
            while let Some(next) = groups.next_if(|g| g.start <= i) {
                group.clone_from(&next.title);
            }
            let mut fields: Vec<String> = row.iter().map(Cell::show).collect();
            if grouped {
                fields.insert(0, group.clone());
            }
            csv_line(&mut out, &fields);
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

fn worksheet(table: &Table) -> String {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    rows.push(table.columns.iter().map(|c| Cell::text(&c.label)).collect());
    let mut groups = table.groups.iter().peekable();
    for (i, row) in table.rows.iter().enumerate() {
        while let Some(group) = groups.next_if(|g| g.start <= i) {
            rows.push(vec![Cell::text(&group.title)]);
        }
        rows.push(row.clone());
    }
    if let Some(why) = &table.empty {
        rows.push(vec![Cell::text(why)]);
    }
    rows.extend(table.notes.iter().map(|n| vec![Cell::text(n)]));
    let mut data = String::new();
    for (r, row) in rows.iter().enumerate() {
        data += &format!("<row r=\"{}\">", r + 1);
        for (c, cell) in row.iter().enumerate() {
            let at = format!("{}{}", column_name(c), r + 1);
            match cell {
                Cell::Number(n) => data += &format!("<c r=\"{at}\"><v>{n}</v></c>"),
                Cell::Text(text) if !text.is_empty() => data += &format!("<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml(text)),
                Cell::Text(_) => {}
            }
        }
        data += "</row>";
    }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{data}</sheetData></worksheet>")
}

/// A workbook with one sheet per list.
pub(super) fn xlsx(tables: &[Table]) -> Vec<u8> {
    let mut names: Vec<String> = Vec::new();
    for table in tables {
        let base: String = heading(table).chars().filter(|c| !"[]:*?/\\".contains(*c)).take(28).collect();
        let base = if base.is_empty() { "List".to_owned() } else { base };
        let mut name = base.clone();
        let mut n = 2;
        while names.iter().any(|other| other.eq_ignore_ascii_case(&name)) {
            name = format!("{base} {n}");
            n += 1;
        }
        names.push(name);
    }
    let types = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let relations = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let header = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
    let count = tables.len();
    let mut files: Vec<(String, String)> = vec![
        ("[Content_Types].xml".into(), format!(
            "{header}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
             <Override PartName=\"/xl/workbook.xml\" ContentType=\"{types}.sheet.main+xml\"/>{}</Types>",
            (1..=count).map(|i| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"{types}.worksheet+xml\"/>")).collect::<String>())),
        ("_rels/.rels".into(), format!(
            "{header}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"{relations}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml".into(), format!(
            "{header}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{relations}\"><sheets>{}</sheets></workbook>",
            names.iter().enumerate().map(|(i, name)| format!("<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>", xml(name), n = i + 1)).collect::<String>())),
        ("xl/_rels/workbook.xml.rels".into(), format!(
            "{header}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}</Relationships>",
            (1..=count).map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"{relations}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>")).collect::<String>())),
    ];
    files.extend(tables.iter().enumerate().map(|(i, t)| (format!("xl/worksheets/sheet{}.xml", i + 1), worksheet(t))));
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
fn zip(files: &[(String, String)]) -> Vec<u8> {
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
