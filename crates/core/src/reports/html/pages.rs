//! The lists as tables, cut into pages.

use super::fit::{columns_of, Fit};
use super::{ems, escape, furniture, MM_PER_PT};
use crate::reports::{Cell, Item, List, Request, Table};
use crate::Tournament;

enum Line<'a> {
    Group(&'a str),
    Row(usize),
}

/// The height of a row in ems.
pub(super) fn line_height(table: &Table) -> f64 {
    // A signature needs room, and so does a result written by hand.
    if matches!(table.list, List::SignIn | List::ResultCheck) { 2.6 } else { 1.55 }
}

/// How many lines high a row is.
fn height(table: &Table, fit: &Fit, row: usize) -> usize {
    let wraps = table.rows[row].iter().zip(&fit.caps).any(|(cell, cap)| cap.is_some_and(|cap| ems(&cell.show()) > cap));
    if wraps { 2 } else { 1 }
}

/// The list as lines, cut into the columns of the pages.
fn cut<'a>(table: &'a Table, item: &Item, fit: &Fit, per_column: usize) -> Vec<Vec<Line<'a>>> {
    let mut columns: Vec<Vec<Line>> = vec![Vec::new()];
    let mut used = 0;
    let mut groups = table.groups.iter().peekable();
    for row in 0..table.rows.len() {
        while let Some(group) = groups.next_if(|g| g.start <= row) {
            // A heading never ends a page on its own.
            if used > 0 && (item.layout.group_per_page || used + 1 >= per_column) {
                columns.push(Vec::new());
                used = 0;
            }
            columns.last_mut().expect("there is one").push(Line::Group(&group.title));
            used += 1;
        }
        let high = height(table, fit, row);
        // A block that fits a column is not split over two.
        if let Some(at) = table.blocks.iter().position(|&start| start == row) {
            let end = table.blocks.get(at + 1).copied().unwrap_or(table.rows.len());
            let whole: usize = (row..end).map(|r| height(table, fit, r)).sum();
            if used > 0 && used + whole > per_column && whole <= per_column {
                columns.push(Vec::new());
                used = 0;
            }
        }
        if used > 0 && used + high > per_column {
            columns.push(Vec::new());
            used = 0;
        }
        columns.last_mut().expect("there is one").push(Line::Row(row));
        used += high;
    }
    carry(&mut columns, columns_of(table.list), &table.blocks);
    columns
}

/// The last page holds at least this many rows.
const LEAST: usize = 3;

/// Takes rows from the page before for a last page with too few.
fn carry(columns: &mut [Vec<Line>], per_page: usize, blocks: &[usize]) {
    let last_page = (columns.len() - 1) / per_page * per_page;
    if last_page == 0 {
        return;
    }
    let rows = |lines: &[Line]| lines.iter().filter(|l| matches!(l, Line::Row(_))).count();
    let mut have: usize = columns[last_page..].iter().map(|c| rows(c)).sum();
    while have < LEAST && rows(&columns[last_page - 1]) > LEAST && matches!(columns[last_page - 1].last(), Some(Line::Row(_))) {
        let line = columns[last_page - 1].pop().expect("it has rows");
        let mut within = matches!(line, Line::Row(row) if !blocks.is_empty() && !blocks.contains(&row));
        columns[last_page].insert(0, line);
        have += 1;
        // The rest of a block comes along.
        while within {
            let line = columns[last_page - 1].pop().expect("its block starts here");
            within = matches!(line, Line::Row(row) if !blocks.contains(&row));
            columns[last_page].insert(0, line);
            have += 1;
        }
    }
}

/// Columns whose figures line up on the decimal point.
fn pointed(key: &str) -> bool {
    matches!(key, "points" | "bonus" | "total" | "whitePoints" | "blackPoints" | "opponentPoints") || key.starts_with("tie")
}

/// How many places after the point each column is written with: as many as its
/// longest needs, at most two.
fn places(table: &Table) -> Vec<usize> {
    table.columns.iter().enumerate().map(|(i, col)| {
        if !pointed(&col.key) {
            return 0;
        }
        table.rows.iter().filter_map(|row| match &row[i] {
            Cell::Number(_) => row[i].show().split_once('.').map(|(_, after)| after.len()),
            Cell::Text(_) => None,
        }).max().unwrap_or(0).min(2)
    }).collect()
}

struct Grid<'a> {
    table: &'a Table,
    fit: &'a Fit,
    places: Vec<usize>,
    /// The sign between a number and its fraction, as the reader writes it.
    mark: &'a str,
}

impl Grid<'_> {
    fn cell(&self, row: usize, column: usize) -> String {
        match &self.table.rows[row][column] {
            Cell::Number(n) if pointed(&self.table.columns[column].key) => {
                format!("{n:.0$}", self.places[column]).replace('.', self.mark)
            }
            cell => cell.show(),
        }
    }

    /// Level players share a place, which only the first of them is given.
    fn shared(&self, row: usize, column: usize) -> bool {
        self.table.list == List::Standings && self.table.columns[column].key == "rank" && row > 0
            && !self.table.groups.iter().any(|g| g.start == row)
            && self.table.rows[row - 1][column] == self.table.rows[row][column]
    }

    fn html(&self, columns: &[usize], lines: &[Line]) -> String {
        let table = self.table;
        let mut out = String::from("<table><thead><tr>");
        for &i in columns {
            let col = &table.columns[i];
            out += &format!("<th data-key=\"{}\"{}>{}</th>", escape(&col.key), if col.numeric { " class=\"n\"" } else { "" }, escape(&col.label));
        }
        out += "</tr></thead><tbody>";
        let mut first = true;
        for line in lines {
            match line {
                Line::Group(title) => out += &format!("<tr class=\"group\"><td colspan=\"{}\">{}</td></tr>", columns.len(), escape(title)),
                Line::Row(row) => {
                    out += "<tr>";
                    for &i in columns {
                        let col = &table.columns[i];
                        let number = col.numeric || matches!(table.rows[*row][i], Cell::Number(_));
                        let class = if col.key == "result" { " class=\"c\"" } else if number { " class=\"n\"" } else { "" };
                        // The place is written again at the top of a page.
                        let text = if !first && self.shared(*row, i) { String::new() } else { self.cell(*row, i) };
                        let cap = self.fit.caps[i].filter(|&cap| ems(&text) > cap);
                        out += &match cap {
                            Some(cap) => format!("<td{class}><span class=\"wrap\" style=\"width:{cap}em\">{}</span></td>", escape(&text)),
                            None => format!("<td{class}>{}</td>", escape(&text)),
                        };
                    }
                    out += "</tr>";
                    first = false;
                }
            }
        }
        out + "</tbody></table>"
    }
}

/// The bodies of a tabular list's pages, each with the name of its part.
pub(super) fn table_pages(t: &Tournament, r: &Request, table: &Table, item: &Item, fit: &Fit) -> Vec<(String, String)> {
    let pt = |n: f64| n * fit.size * MM_PER_PT;
    let used = furniture::height(t, r, table, item, fit.sheet);
    // The column headings and one spare line, so that nothing is ever clipped.
    let fits = ((fit.sheet.height - used) / pt(line_height(table))).floor() as usize;
    let mut per_column = fits.saturating_sub(2).max(1);
    if item.layout.rows_per_page > 0 {
        per_column = per_column.min(item.layout.rows_per_page as usize);
    }
    let mark = if r.decimal.is_empty() { "." } else { &r.decimal };
    let grid = Grid { table, fit, places: places(table), mark };
    let many = columns_of(table.list);
    let pages = cut(table, item, fit, per_column);
    let parts = fit.blocks.len();
    fit.blocks.iter().enumerate().flat_map(|(n, columns)| {
        let part = if parts > 1 { r.fill("part", &[("n", (n + 1).to_string()), ("m", parts.to_string())]) } else { String::new() };
        let grid = &grid;
        pages.chunks(many).map(move |side| {
            let inner: String = side.iter().map(|lines| grid.html(columns, lines)).collect();
            (format!("<div class=\"columns c{many}\">{inner}</div>"), part.clone())
        }).collect::<Vec<_>>()
    }).collect()
}
