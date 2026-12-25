//! Paper, type size, and which columns go on a page: what does not fit gets
//! smaller type down to 7 pt, then the paper turns, then the columns are dealt
//! out over several parts (S13 F4). No column is ever left out.

use super::{cards, ems, GUTTER, MM_PER_PT};
use crate::reports::{Item, List, Table};

/// The paper one list is printed on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sheet {
    pub width: f64,
    pub height: f64,
}

pub(super) struct Fit {
    pub sheet: Sheet,
    pub size: f64,
    /// The columns of each part, as places in the table.
    pub blocks: Vec<Vec<usize>>,
    /// For text columns, the width past which a cell is set on two lines.
    pub caps: Vec<Option<f64>>,
    /// Cells with half the space at their sides.
    pub tight: bool,
    /// Set in the narrower face: the cross table, and lists too wide without it.
    pub narrow: bool,
}

/// What the tighter padding takes off a column, in ems.
const TIGHTENED: f64 = 0.4;

/// The smallest type anything is set in.
pub(super) const SMALLEST: f64 = 7.0;
pub(super) const POSTER: f64 = 14.0;

fn paper(name: &str) -> (f64, f64) {
    match name {
        "A3" => (297.0, 420.0),
        "A5" => (148.0, 210.0),
        "Letter" => (215.9, 279.4),
        _ => (210.0, 297.0),
    }
}

/// Whether the list lies on its side before anything is measured.
fn lies(list: List, name: &str) -> bool {
    match list {
        List::CrossTable | List::Certificates | List::TableTents | List::PairingCheck => true,
        // Two A5 sheets side by side.
        List::Scoresheets => name != "A5",
        _ => false,
    }
}

pub(super) fn columns_of(list: List) -> usize {
    if list == List::AlphaPairings { 2 } else { 1 }
}

/// Columns whose long text may take a second line.
fn wraps(key: &str) -> bool {
    matches!(key, "name" | "white" | "black" | "opponent" | "club" | "latinName")
}

/// The least a column of long text is given before it wraps, in ems.
const NARROWEST: f64 = 18.0;

/// The width of each column in ems, padding included, and where it wraps.
fn widths(table: &Table, narrowest: f64) -> (Vec<f64>, Vec<Option<f64>>) {
    table.columns.iter().enumerate().map(|(i, col)| {
        let least = match col.key.as_str() {
            "signature" => 12.0,
            "result" => 3.6,
            _ => 1.0,
        };
        let longest = table.rows.iter().map(|row| ems(&row[i].show())).fold(0.0, f64::max);
        // Six tenths of the longest, so that two lines always hold it.
        let cap = wraps(&col.key).then(|| narrowest.max((longest * 0.6).ceil())).filter(|&cap| longest > cap);
        let width = cap.unwrap_or(longest).max(ems(&col.label) * 1.08).max(least) + 0.8;
        (width, cap)
    }).unzip()
}

/// Rank, number and name are on every part, so that a line can be followed.
fn repeated(key: &str) -> bool {
    matches!(key, "rank" | "number" | "name")
}

/// Deals the columns out into parts no wider than `room` ems.
fn deal(table: &Table, widths: &[f64], room: f64) -> Vec<Vec<usize>> {
    let all: Vec<usize> = (0..table.columns.len()).collect();
    if widths.iter().sum::<f64>() <= room {
        return vec![all];
    }
    let (fixed, rest): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|&i| repeated(&table.columns[i].key));
    let base: f64 = fixed.iter().map(|&i| widths[i]).sum();
    let mut parts: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = base;
    for i in rest {
        let part = parts.last_mut().expect("there is one");
        if !part.is_empty() && used + widths[i] > room {
            parts.push(vec![i]);
            used = base + widths[i];
        } else {
            part.push(i);
            used += widths[i];
        }
    }
    // Columns keep the table's order, the repeated ones among them.
    parts.into_iter().map(|part| {
        let mut columns = [fixed.clone(), part].concat();
        columns.sort_unstable();
        columns
    }).collect()
}

pub(super) fn fit(table: &Table, item: &Item) -> Fit {
    let layout = &item.layout;
    let (short, long) = paper(&layout.paper);
    let turned = Sheet { width: long, height: short };
    let upright = Sheet { width: short, height: long };
    let poster = layout.poster && matches!(table.list, List::Pairings | List::Results | List::Standings);
    let mut size = if poster { POSTER } else { layout.size.clamp(SMALLEST, 24.0) };
    let fixed = poster || !layout.orientation.is_empty();
    let mut sheet = match layout.orientation.as_str() {
        _ if poster => upright,
        "portrait" => upright,
        "landscape" => turned,
        _ if lies(table.list, &layout.paper) => turned,
        _ => upright,
    };
    if cards(table.list) || table.empty.is_some() {
        return Fit { sheet, size, blocks: vec![(0..table.columns.len()).collect()], caps: vec![None; table.columns.len()], tight: false, narrow: false };
    }
    let many = columns_of(table.list) as f64;
    let (mut widths, caps) = widths(table, if poster { 12.0 } else { NARROWEST });
    let needed: f64 = widths.iter().sum::<f64>() * many + (many - 1.0) * 2.0;
    let gutter = if layout.binding || layout.duplex { GUTTER } else { 0.0 };
    let room = |sheet: Sheet| sheet.width - 2.0 * layout.margin - gutter;
    // F4 step 1: the narrower face before anything is made smaller.
    let narrow = table.list == List::CrossTable || needed * size * MM_PER_PT > room(sheet);
    while needed * size * MM_PER_PT > room(sheet) && size > SMALLEST {
        size = (size - 0.5).max(SMALLEST);
    }
    if !fixed && needed * size * MM_PER_PT > room(sheet) {
        sheet = turned;
    }
    // Before columns are dealt out the space beside each cell is halved.
    let tight = needed * size * MM_PER_PT > room(sheet);
    if tight {
        widths.iter_mut().for_each(|width| *width -= TIGHTENED);
    }
    let blocks = if many > 1.0 { vec![(0..table.columns.len()).collect()] } else { deal(table, &widths, room(sheet) / (size * MM_PER_PT)) };
    Fit { sheet, size, blocks, caps, tight, narrow }
}
