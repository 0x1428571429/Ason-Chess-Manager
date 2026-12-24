//! S11 section 5: a picked file as rows of cells: .xlsx, CSV or text in
//! whatever encoding it was saved in, and a chess-results player list in XML.

use crate::exchange::numbered_rows;
use crate::ratings::unzip;
use crate::Error;

/// Each row with its number as the spreadsheet shows it.
pub type Rows = Vec<(u32, Vec<String>)>;

/// No player list is this large; a file that unpacks to more is not read.
const MOST: usize = 64 << 20;
const COLUMNS: usize = 100;

pub fn read(bytes: &[u8]) -> Result<Rows, Error> {
    if bytes.len() > MOST {
        return Err(Error::BadFile);
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err(Error::OldExcel);
    }
    if bytes.starts_with(b"PK") {
        return xlsx(bytes).ok_or(Error::BadFile);
    }
    let text = decode(bytes);
    if text.trim_start().starts_with('<') {
        return super::xml::player_list(&text).ok_or(Error::BadFile);
    }
    Ok(numbered_rows(&text))
}

/// The text of a file: by its byte order mark, else UTF-8, else GB18030 (which
/// holds GBK) where the high bytes come in pairs, else Windows-1252.
pub fn decode(bytes: &[u8]) -> String {
    if let Some((encoding, mark)) = encoding_rs::Encoding::for_bom(bytes) {
        return encoding.decode_without_bom_handling(&bytes[mark..]).0.into_owned();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    let chinese = paired(bytes)
        .then(|| encoding_rs::GB18030.decode_without_bom_handling_and_without_replacement(bytes))
        .flatten();
    chinese.map_or_else(|| encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(), |t| t.into_owned())
}

/// Chinese text has its high bytes two by two; "Müller" has one on its own.
fn paired(bytes: &[u8]) -> bool {
    let (mut pairs, mut alone, mut at) = (0usize, 0usize, 0);
    while at < bytes.len() {
        if bytes[at] < 0x81 {
            at += 1;
        } else if bytes.get(at + 1).is_some_and(|&b| b >= 0x80) {
            pairs += 1;
            at += 2;
        } else {
            alone += 1;
            at += 2;
        }
    }
    pairs > alone
}

/// The text between `<tag …>` and `</tag>`, or nothing for `<tag …/>`, for each
/// such element, with its attributes. Enough for the flat XML of a spreadsheet.
pub(super) fn elements<'a>(xml: &'a str, tag: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    std::iter::from_fn(move || loop {
        let at = rest.find(&open)?;
        rest = &rest[at + open.len()..];
        if !rest.starts_with([' ', '>', '/', '\n', '\r', '\t']) {
            continue;
        }
        let end = rest.find('>')?;
        let attributes = &rest[..end];
        rest = &rest[end + 1..];
        if let Some(attributes) = attributes.strip_suffix('/') {
            return Some((attributes, ""));
        }
        let end = rest.find(&close)?;
        let inner = &rest[..end];
        rest = &rest[end + close.len()..];
        return Some((attributes, inner));
    })
}

pub(super) fn attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attributes;
    while let Some((before, after)) = rest.split_once('=') {
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        if before.split_whitespace().last().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(value);
        }
        rest = next;
    }
    None
}

pub(super) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest.find(';').filter(|&end| end <= 10).map(|end| (&rest[1..end], end));
        let found = entity.and_then(|(name, end)| {
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name.strip_prefix('#').and_then(|n| match n.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok(),
                    None => n.parse().ok(),
                }).and_then(char::from_u32),
            };
            c.map(|c| (c, end))
        });
        match found {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// The words of a string item: its `<t>` runs, without the phonetic ones.
fn words(xml: &str) -> String {
    let mut plain = xml.to_owned();
    while let Some(start) = plain.find("<rPh") {
        let Some(end) = plain[start..].find("</rPh>") else { break };
        plain.replace_range(start..start + end + 6, "");
    }
    elements(&plain, "t").map(|(_, t)| unescape(t)).collect()
}

/// "B7" is in column 1.
fn column_of(reference: &str) -> Option<usize> {
    let letters = reference.bytes().take_while(u8::is_ascii_uppercase);
    let n = letters.fold(0usize, |n, b| n.saturating_mul(26).saturating_add(usize::from(b - b'A') + 1));
    n.checked_sub(1)
}

/// The first worksheet of a workbook.
fn xlsx(bytes: &[u8]) -> Option<Rows> {
    let file = |wanted: &str| unzip::entry(bytes, |name| name == wanted.as_bytes(), MOST).map(|b| String::from_utf8_lossy(&b).into_owned());
    let sheet = first_sheet(&file).and_then(|path| file(&path)).or_else(|| file("xl/worksheets/sheet1.xml"))?;
    let shared: Vec<String> = file("xl/sharedStrings.xml").map_or_else(Vec::new, |xml| elements(&xml, "si").map(|(_, si)| words(si)).collect());
    let mut rows = Rows::new();
    let mut number = 0;
    for (attributes, row) in elements(&sheet, "row") {
        number = attribute(attributes, "r").and_then(|r| r.parse().ok()).unwrap_or(number + 1);
        let mut cells: Vec<String> = Vec::new();
        for (attributes, cell) in elements(row, "c") {
            let at = attribute(attributes, "r").and_then(column_of).unwrap_or(cells.len());
            if at >= COLUMNS {
                continue;
            }
            let value = || elements(cell, "v").next().map(|(_, v)| unescape(v)).unwrap_or_default();
            let text = match attribute(attributes, "t") {
                Some("s") => value().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                Some("inlineStr") => words(cell),
                Some("str" | "b" | "e") => value(),
                _ => plain_number(&value()),
            };
            cells.resize(cells.len().max(at + 1), String::new());
            cells[at] = text.trim().to_owned();
        }
        if cells.iter().any(|c| !c.is_empty()) {
            rows.push((number, cells));
        }
    }
    Some(rows)
}

fn first_sheet(file: &impl Fn(&str) -> Option<String>) -> Option<String> {
    let book = file("xl/workbook.xml")?;
    let id = elements(&book, "sheet").next().and_then(|(a, _)| attribute(a, "r:id").map(str::to_owned))?;
    let links = file("xl/_rels/workbook.xml.rels")?;
    let target = elements(&links, "Relationship").find(|(a, _)| attribute(a, "Id") == Some(&id)).and_then(|(a, _)| attribute(a, "Target").map(str::to_owned))?;
    Some(match target.strip_prefix('/') {
        Some(whole) => whole.to_owned(),
        None => format!("xl/{target}"),
    })
}

/// Excel writes a FIDE ID as "8600001" but may write it as "8.600001E6".
fn plain_number(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{n:.0}"),
        _ => value.to_owned(),
    }
}
