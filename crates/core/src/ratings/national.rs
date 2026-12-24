//! National lists: text with a separator, the columns chosen by the arbiter the
//! first time and remembered after (S08 2.2).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Entry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    NationalId,
    FideId,
    Name,
    LatinName,
    Federation,
    Sex,
    Title,
    Standard,
    Rapid,
    Blitz,
    Birth,
    Club,
    K,
}

/// Column (from 0) to field; what is left out is not read.
pub type Mapping = BTreeMap<usize, Field>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub headings: Vec<String>,
    /// The first ten lines.
    pub rows: Vec<Vec<String>>,
    /// The saved template for these headings, else a guess from them.
    pub mapping: Mapping,
    /// Whether the mapping was saved by an earlier import.
    pub known: bool,
}

/// UTF-8, or UTF-16 as a spreadsheet saves "Unicode text".
fn decode(bytes: &[u8]) -> Result<String, &'static str> {
    let wide = |little: bool| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2)
            .map(|b| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) })
            .collect();
        String::from_utf16(&units).map_err(|_| "badFile")
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(true),
        [0xfe, 0xff, ..] => wide(false),
        _ => std::str::from_utf8(bytes).map(|t| t.trim_start_matches('\u{feff}').to_owned()).map_err(|_| "badFile"),
    }
}

/// The lines cut into cells; quotes keep a separator or a line break inside one.
fn rows(text: &str) -> Vec<Vec<String>> {
    let head = text.lines().next().unwrap_or("");
    let separator = ['\t', ';', ',', '|'].into_iter().max_by_key(|c| head.matches(*c).count()).unwrap_or(',');
    let mut rows = Vec::new();
    let (mut row, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => cell.push(chars.next().unwrap_or('"')),
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell).trim().to_owned());
                rows.push(std::mem::take(&mut row));
            }
            c if c == separator && !quoted => row.push(std::mem::take(&mut cell).trim().to_owned()),
            c => cell.push(c),
        }
    }
    row.push(cell.trim().to_owned());
    rows.push(row);
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows
}

fn guess(heading: &str) -> Option<Field> {
    let name: String = heading.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    Some(match name.as_str() {
        "fideid" | "fide" | "fide编号" | "国际编号" => Field::FideId,
        "id" | "nationalid" | "code" | "编号" | "会员号" | "等级证号" => Field::NationalId,
        "name" | "姓名" => Field::Name,
        "pinyin" | "latinname" | "拼音" => Field::LatinName,
        "fed" | "federation" | "协会" => Field::Federation,
        "sex" | "gender" | "性别" => Field::Sex,
        "title" | "称号" => Field::Title,
        "rating" | "standard" | "等级分" | "标准分" | "srtng" => Field::Standard,
        "rapid" | "快棋" | "快棋分" | "rrtng" => Field::Rapid,
        "blitz" | "超快棋" | "超快棋分" | "brtng" => Field::Blitz,
        "birth" | "born" | "birthyear" | "出生年" | "出生日期" => Field::Birth,
        "club" | "俱乐部" | "单位" => Field::Club,
        "k" => Field::K,
        _ => return None,
    })
}

/// What names a template: the headings of the file.
pub(super) fn signature(headings: &[String]) -> String {
    headings.join("\u{1f}").to_lowercase()
}

pub fn preview(bytes: &[u8], saved: &BTreeMap<String, Mapping>) -> Result<Preview, &'static str> {
    let mut all = rows(&decode(bytes)?);
    if all.len() < 2 {
        return Err("badFile");
    }
    let headings = all.remove(0);
    let known = saved.get(&signature(&headings)).cloned();
    let mapping = known.clone().unwrap_or_else(|| {
        let mut used = Vec::new();
        headings.iter().enumerate().filter_map(|(i, h)| {
            let field = guess(h).filter(|f| !used.contains(f))?;
            used.push(field);
            Some((i, field))
        }).collect()
    });
    all.truncate(10);
    Ok(Preview { headings, rows: all, mapping, known: known.is_some() })
}

/// The people of the file, the headings and how many lines were skipped: a line
/// without a name, or with a rating or an ID that is not a number.
pub(super) fn read(bytes: &[u8], mapping: &Mapping) -> Result<(Vec<String>, Vec<Entry>, usize), &'static str> {
    if !mapping.values().any(|f| *f == Field::Name) {
        return Err("noNameColumn");
    }
    let mut all = rows(&decode(bytes)?).into_iter();
    let headings = all.next().ok_or("badFile")?;
    let mut entries = Vec::new();
    let mut skipped = 0;
    for row in all {
        match entry(&row, mapping) {
            Some(e) => entries.push(e),
            None => skipped += 1,
        }
    }
    Ok((headings, entries, skipped))
}

fn entry(row: &[String], mapping: &Mapping) -> Option<Entry> {
    let mut e = Entry::default();
    for (column, field) in mapping {
        let value = row.get(*column).cloned().unwrap_or_default();
        let number = || -> Option<Option<u32>> {
            if value.is_empty() { Some(None) } else { value.parse().ok().map(|n: u32| Some(n).filter(|n| *n > 0)) }
        };
        match field {
            Field::NationalId => e.national_id = value,
            Field::FideId => e.fide_id = if value.is_empty() { None } else { Some(value.parse().ok()?).filter(|n| *n > 0) },
            Field::Name => e.name = value,
            Field::LatinName => e.latin_name = value,
            Field::Federation => e.federation = value.to_uppercase(),
            Field::Sex => e.sex = match value.as_str() { "男" => "M".into(), "女" => "F".into(), v => v.to_uppercase() },
            Field::Title => e.title = value,
            Field::Standard => e.standard = number()?,
            Field::Rapid => e.rapid = number()?,
            Field::Blitz => e.blitz = number()?,
            Field::Birth => e.birth = value,
            Field::Club => e.club = value,
            Field::K => e.k = number()?,
        }
    }
    (!e.name.is_empty()).then_some(e)
}
