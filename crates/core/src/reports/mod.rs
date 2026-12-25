//! The lists an arbiter prints and hands out (spec S13). Every list is first a
//! plain table of headings and cells; the printed page, the web page, the
//! spreadsheet, the text file and the CSV are all made from that one table.
//! Words come from the caller, so this module speaks no language of its own.

mod files;
pub(crate) use files::zip;
mod html;
pub(crate) mod lists;
mod prizes;

pub(crate) use files::scoring;
pub(crate) use lists::{age_in, birth_year};
pub use lists::{age_group, columns, groups, notes, written, Reference, MISSING_COLUMNS};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Tournament;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum List {
    StartingList,
    Alphabetical,
    Pairings,
    AlphaPairings,
    Results,
    Standings,
    CrossTable,
    PlayerCards,
    Federations,
    Clubs,
    ClubStandings,
    Statistics,
    Scoresheets,
    TableTents,
    SignIn,
    Certificates,
    ResultSlips,
    PairingCheck,
    GameCards,
    PrizeList,
    PrizeAudit,
    ResultCheck,
    MissingResults,
    RoundStatus,
}

pub const LISTS: [List; 24] = [
    List::StartingList, List::Alphabetical, List::Pairings, List::AlphaPairings, List::Results, List::Standings,
    List::CrossTable, List::PlayerCards, List::Federations, List::Clubs, List::ClubStandings, List::Statistics,
    List::Scoresheets, List::TableTents, List::SignIn, List::Certificates, List::ResultSlips, List::PairingCheck,
    List::GameCards, List::PrizeList, List::PrizeAudit, List::ResultCheck, List::MissingResults, List::RoundStatus,
];

/// How the paper looks: what a print template keeps.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    /// "A4", "A5", "A3" or "Letter"; empty is the list's own.
    pub paper: String,
    /// "portrait", "landscape" or empty for the list's own, turned if it must.
    pub orientation: String,
    /// In millimetres.
    pub margin: f64,
    pub serif: bool,
    /// Font size in points.
    pub size: f64,
    pub header: bool,
    pub footer: bool,
    /// Own header and footer lines; {name} {round} {date} {city} are filled in.
    pub header_text: String,
    pub footer_text: String,
    pub signature: bool,
    pub page_numbers: bool,
    pub generated_by: bool,
    /// Pictures as data: addresses.
    pub logo_left: String,
    pub logo_right: String,
    /// 0 is as many as fit.
    pub rows_per_page: u32,
    pub group_per_page: bool,
    /// Logos keep their colours; everything else is black and grey.
    pub color: bool,
    /// A wider left edge, for binding.
    pub binding: bool,
    /// Both sides of the leaf: mirrored edges, each report on a new leaf.
    pub duplex: bool,
    /// Big type and the few columns a wall needs.
    pub poster: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            paper: String::new(), orientation: String::new(), margin: 15.0, serif: false, size: 8.5,
            header: true, footer: true, header_text: String::new(), footer_text: String::new(),
            signature: true, page_numbers: true, generated_by: true,
            logo_left: String::new(), logo_right: String::new(), rows_per_page: 0, group_per_page: false,
            color: false, binding: false, duplex: false, poster: false,
        }
    }
}

/// One list to make.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub list: List,
    /// For pairings the round, for rankings the last round counted; 0 is the
    /// latest.
    #[serde(default)]
    pub round: u32,
    /// Column keys in order; empty is the usual set.
    #[serde(default)]
    pub columns: Vec<String>,
    /// Only these players: "sex:F", "age:U10", "federation:ARM", "club:…".
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub layout: Layout,
}

impl Item {
    pub fn new(list: List) -> Self {
        Item { list, round: 0, columns: Vec::new(), group: String::new(), layout: Layout::default() }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Request {
    pub items: Vec<Item>,
    pub labels: BTreeMap<String, String>,
    /// Player numbers in the name order of the reader's language.
    pub order: Vec<u32>,
    /// Today, "2026-12-24", and the time printed in the footer.
    pub date: String,
    pub time: String,
    /// The time's zone, "UTC+4", and the program's version.
    pub zone: String,
    pub version: String,
    pub rtl: bool,
    pub copies: u32,
    /// A QR code as SVG, for headers that carry {qr}.
    pub qr: String,
    /// A CSV file ends with the notes.
    pub comments: bool,
    /// A CSV for programs: fixed English column names (S34 §5.2).
    pub machine: bool,
    /// How names are written (S33 1.2): "local", "latin", "both", or as entered.
    pub names: String,
    /// The sign between a number and its fraction; "." when empty.
    pub decimal: String,
    /// The preview draws only the first pages; 0 draws all.
    pub max_pages: u32,
}

impl Request {
    pub fn of(list: List) -> Self {
        Request { items: vec![Item::new(list)], comments: true, ..Request::default() }
    }

    /// The caller's words for a key, or the key's last part.
    pub(crate) fn word(&self, key: &str) -> String {
        self.labels.get(key).cloned().unwrap_or_else(|| key.rsplit('.').next().unwrap_or(key).to_owned())
    }

    pub(crate) fn fill(&self, key: &str, values: &[(&str, String)]) -> String {
        values.iter().fold(self.word(key), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Cell {
    Number(f64),
    Text(String),
}

impl Cell {
    pub fn show(&self) -> String {
        match self {
            Cell::Text(text) => text.clone(),
            Cell::Number(n) if n.fract() == 0.0 => format!("{n:.0}"),
            Cell::Number(n) => format!("{n:.2}").trim_end_matches('0').to_owned(),
        }
    }
    pub(crate) fn text(text: impl Into<String>) -> Cell {
        Cell::Text(text.into())
    }
    pub(crate) fn number(n: impl Into<f64>) -> Cell {
        Cell::Number(n.into() + 0.0)
    }
    pub(crate) fn optional(n: Option<u32>) -> Cell {
        n.map_or(Cell::Text(String::new()), Cell::number)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub key: String,
    pub label: String,
    pub numeric: bool,
}

/// A run of rows under one heading: a federation, a club, a player.
#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub title: String,
    pub start: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Table {
    pub list: List,
    pub title: String,
    pub subtitle: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
    pub groups: Vec<Group>,
    /// Rows where a block starts that stays on one page: a team match.
    #[serde(skip)]
    pub blocks: Vec<usize>,
    /// Lines under the list: how level players were separated.
    pub notes: Vec<String>,
    /// Why there is nothing to print.
    pub empty: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Html,
    Text,
    Csv,
    Xlsx,
    /// Not a file: which columns each list has, as JSON.
    Catalog,
    /// Not a file: the tables themselves as JSON, for a screen.
    Json,
}

#[derive(Debug, Clone, Serialize)]
pub struct Output {
    pub extension: &'static str,
    /// The file, unless it is a spreadsheet.
    pub text: String,
    pub bytes: Vec<u8>,
    /// Pages of the printed form.
    pub pages: u32,
    pub empty: Option<String>,
    /// Names the printed form has no letters for; no page is made then.
    pub unprintable: Vec<Unprintable>,
}

/// A name no font can show, and the line of its list, from 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unprintable {
    pub name: String,
    pub row: u32,
}

/// Private-use and non-characters: no font that comes with a program has them.
fn no_glyph(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}' | '\u{fdd0}'..='\u{fdef}') || c as u32 & 0xfffe == 0xfffe
}

fn unprintable(tables: &[Table]) -> Vec<Unprintable> {
    let mut found: Vec<Unprintable> = Vec::new();
    for table in tables {
        for (row, cells) in table.rows.iter().enumerate() {
            for (cell, column) in cells.iter().zip(&table.columns) {
                let named = matches!(column.key.as_str(), "name" | "white" | "black" | "opponent");
                if let Cell::Text(text) = cell {
                    if named && text.chars().any(no_glyph) && !found.iter().any(|u| u.name == *text) {
                        found.push(Unprintable { name: text.clone(), row: row as u32 + 1 });
                    }
                }
            }
        }
    }
    found
}

impl Tournament {
    pub fn report_table(&self, request: &Request, item: &Item) -> Table {
        match request.names.as_str() {
            "" => lists::table(self, request, item),
            style => lists::table(&self.with_names(style), request, item),
        }
    }

    pub fn report(&self, request: &Request, format: Format) -> Output {
        if !request.names.is_empty() {
            return self.with_names(&request.names).report(&Request { names: String::new(), ..request.clone() }, format);
        }
        let tables: Vec<Table> = request.items.iter().map(|item| self.report_table(request, item)).collect();
        let empty = tables.iter().all(|t| t.empty.is_some()).then(|| tables.first().and_then(|t| t.empty.clone())).flatten();
        let mut out = Output { extension: "html", text: String::new(), bytes: Vec::new(), pages: 0, empty, unprintable: Vec::new() };
        match format {
            Format::Html => {
                out.unprintable = unprintable(&tables);
                if out.unprintable.is_empty() {
                    (out.text, out.pages) = html::document(self, request, &tables);
                }
            }
            Format::Text => (out.text, out.extension) = (files::text(&tables), "txt"),
            Format::Csv => (out.text, out.extension) = (files::csv(&tables, request.comments, request.machine), "csv"),
            Format::Xlsx => (out.bytes, out.extension) = (files::xlsx(self, request, &tables), "xlsx"),
            Format::Catalog => (out.text, out.extension) = (catalog(self, request).to_string(), "json"),
            Format::Json => (out.text, out.extension) = (serde_json::json!(tables).to_string(), "json"),
        }
        out
    }
}

/// Every list with all its columns and the usual ones, what is not kept yet,
/// and the categories this event has.
pub fn catalog(t: &Tournament, request: &Request) -> serde_json::Value {
    let lists: Vec<_> = LISTS.iter().map(|&list| {
        let (all, usual) = columns(list);
        serde_json::json!({ "list": list, "all": all, "usual": usual })
    }).collect();
    serde_json::json!({ "lists": lists, "missing": MISSING_COLUMNS, "groups": groups(t, request) })
}

/// Printed width in ems, roughly: CJK and kana are square, the rest about half.
pub(crate) fn wide(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}' | '\u{20000}'..='\u{3fffd}')
}
