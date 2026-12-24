//! The printed page. The pages are cut here rather than by the browser, so the
//! preview, the printer, the PDF and the saved web page are the same pages.

use super::{wide, Cell, Item, List, Request, Table};
use crate::Tournament;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A generous guess at how wide a text prints, in ems.
fn ems(text: &str) -> f64 {
    text.chars().map(|c| match c {
        c if wide(c) => 1.0,
        ' ' | '.' | ',' | '\'' | 'i' | 'l' | 'j' | 'I' | '|' => 0.32,
        'M' | 'W' | 'm' | 'w' => 0.9,
        c if c.is_uppercase() => 0.7,
        _ => 0.58,
    }).sum()
}

const MM_PER_PT: f64 = 0.352_778;
const FONTS: &str = r#""Source Han Sans SC","Noto Sans CJK SC","Noto Sans SC","PingFang SC","Hiragino Sans GB","Microsoft YaHei",system-ui,sans-serif"#;
const SERIF: &str = r#""Source Han Serif SC","Noto Serif CJK SC","Noto Serif SC","Songti SC",SimSun,"Times New Roman",serif"#;

/// The paper one list is printed on.
#[derive(Clone, Copy, PartialEq)]
struct Sheet {
    width: f64,
    height: f64,
}

fn cards(list: List) -> bool {
    matches!(list, List::Scoresheets | List::TableTents | List::Certificates | List::GameCards | List::ResultSlips)
}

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

fn line_height(table: &Table) -> f64 {
    // A signature needs room, and so does a result written by hand.
    if matches!(table.list, List::SignIn | List::ResultCheck) { 2.6 } else { 1.7 }
}

fn columns_of(list: List) -> usize {
    if list == List::AlphaPairings { 2 } else { 1 }
}

/// The width of each column in ems, padding included.
fn widths(table: &Table) -> Vec<f64> {
    table.columns.iter().enumerate().map(|(i, col)| {
        let least = match col.key.as_str() {
            "signature" => 12.0,
            "result" => 3.6,
            _ => 1.0,
        };
        let longest = table.rows.iter().map(|row| ems(&row[i].show())).fold(ems(&col.label) * 1.08, f64::max);
        longest.max(least) + 0.9
    }).collect()
}

/// Paper, type size and whether it was turned: every column has to fit.
fn fit(table: &Table, item: &Item) -> (Sheet, f64) {
    let layout = &item.layout;
    let (short, long) = paper(&layout.paper);
    let mut size = layout.size.clamp(6.0, 24.0);
    let turned = Sheet { width: long, height: short };
    let upright = Sheet { width: short, height: long };
    let mut sheet = match layout.orientation.as_str() {
        "portrait" => upright,
        "landscape" => turned,
        _ if lies(table.list, &layout.paper) => turned,
        _ => upright,
    };
    if cards(table.list) || table.empty.is_some() {
        return (sheet, size);
    }
    let many = columns_of(table.list) as f64;
    let needed: f64 = widths(table).iter().sum::<f64>() * many + (many - 1.0) * 2.0;
    let room = |sheet: Sheet| sheet.width - 2.0 * layout.margin;
    if layout.orientation.is_empty() && needed * size * MM_PER_PT > room(sheet) {
        sheet = turned;
    }
    if needed * size * MM_PER_PT > room(sheet) {
        size = (room(sheet) / (needed * MM_PER_PT) * 10.0).floor() / 10.0;
    }
    (sheet, size.max(3.0))
}

enum Line<'a> {
    Group(&'a str),
    Row(usize),
}

/// The list as lines, cut into the columns of the pages.
fn cut<'a>(table: &'a Table, item: &Item, per_column: usize) -> Vec<Vec<Line<'a>>> {
    let mut columns: Vec<Vec<Line>> = vec![Vec::new()];
    let mut groups = table.groups.iter().peekable();
    for row in 0..table.rows.len() {
        while let Some(group) = groups.next_if(|g| g.start <= row) {
            let current = columns.last().map_or(0, Vec::len);
            // A heading never ends a page on its own.
            if current > 0 && (item.layout.group_per_page || current + 1 >= per_column) {
                columns.push(Vec::new());
            }
            columns.last_mut().expect("there is one").push(Line::Group(&group.title));
        }
        if columns.last().map_or(0, Vec::len) >= per_column {
            columns.push(Vec::new());
        }
        columns.last_mut().expect("there is one").push(Line::Row(row));
    }
    carry(&mut columns, columns_of(table.list));
    columns
}

/// The last page holds at least this many rows.
const LEAST: usize = 3;

/// Takes rows from the page before for a last page with too few.
fn carry(columns: &mut [Vec<Line>], per_page: usize) {
    let last_page = (columns.len() - 1) / per_page * per_page;
    if last_page == 0 {
        return;
    }
    let rows = |lines: &[Line]| lines.iter().filter(|l| matches!(l, Line::Row(_))).count();
    let mut have: usize = columns[last_page..].iter().map(|c| rows(c)).sum();
    while have < LEAST && rows(&columns[last_page - 1]) > LEAST && matches!(columns[last_page - 1].last(), Some(Line::Row(_))) {
        let line = columns[last_page - 1].pop().expect("it has rows");
        columns[last_page].insert(0, line);
        have += 1;
    }
}

fn picture(address: &str) -> String {
    if address.starts_with("data:image/") {
        format!("<img alt=\"\" src=\"{}\">", escape(address))
    } else {
        String::new()
    }
}

/// An organizer's own header or footer line.
fn own_line(text: &str, t: &Tournament, r: &Request, table: &Table) -> String {
    let round = table.subtitle.clone();
    let mut line = escape(text);
    for (name, value) in [("{name}", t.name.as_str()), ("{round}", &round), ("{date}", &r.date), ("{city}", &t.info.city)] {
        line = line.replace(name, &escape(value));
    }
    line.replace("{qr}", &r.qr)
}

fn head(t: &Tournament, r: &Request, table: &Table, item: &Item, first: bool) -> String {
    let layout = &item.layout;
    if !layout.header {
        return String::new();
    }
    let dates = [t.info.start_date.as_str(), if t.info.end_date != t.info.start_date { &t.info.end_date } else { "" }]
        .iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" – ");
    let about = [table.title.as_str(), &table.subtitle, &dates, &t.info.city].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
    let tag = if first { "h1" } else { "div" };
    let own = if layout.header_text.is_empty() { String::new() } else { format!("<div class=\"own\">{}</div>", own_line(&layout.header_text, t, r, table)) };
    format!(
        "<header>{}<div class=\"titles\"><{tag} class=\"name\">{}</{tag}><div class=\"about\">{}</div>{own}</div>{}</header>",
        picture(&layout.logo_left), escape(&t.name), escape(&about), picture(&layout.logo_right),
    )
}

fn foot(t: &Tournament, r: &Request, table: &Table, item: &Item, page: usize, pages: usize) -> String {
    let layout = &item.layout;
    let mut out = String::new();
    if page == pages {
        for note in &table.notes {
            out += &format!("<div class=\"note\">{}</div>", escape(note));
        }
    }
    if !layout.footer {
        return format!("<footer>{out}</footer>");
    }
    if !layout.footer_text.is_empty() {
        out += &format!("<div class=\"own\">{}</div>", own_line(&layout.footer_text, t, r, table));
    }
    if layout.signature && page == pages {
        let lines: String = ["footer.arbiter", "footer.organizer", "footer.date"].iter().map(|key| format!("<div>{}<span></span></div>", escape(&r.word(key)))).collect();
        out += &format!("<div class=\"sign\">{lines}</div>");
    }
    // Left the program and the moment, middle the arbiter, right the page.
    let program = if layout.generated_by { format!("Ason Chess Manager {}", r.version).trim().to_owned() + " · " } else { String::new() };
    let meta = [
        format!("{program}{} {} {} {}", r.word("footer.made"), r.date, r.time, r.zone).trim().to_owned(),
        t.info.arbiter.clone(),
        if layout.page_numbers { r.fill("footer.page", &[("n", page.to_string()), ("m", pages.to_string())]) } else { String::new() },
    ];
    format!("<footer>{out}<div class=\"meta\">{}</div></footer>", meta.iter().map(|m| format!("<span>{}</span>", escape(m))).collect::<String>())
}

fn grid(table: &Table, lines: &[Line]) -> String {
    let mut out = String::from("<table><thead><tr>");
    for col in &table.columns {
        out += &format!("<th data-key=\"{}\"{}>{}</th>", escape(&col.key), if col.numeric { " class=\"n\"" } else { "" }, escape(&col.label));
    }
    out += "</tr></thead><tbody>";
    for line in lines {
        match line {
            Line::Group(title) => out += &format!("<tr class=\"group\"><td colspan=\"{}\">{}</td></tr>", table.columns.len(), escape(title)),
            Line::Row(i) => {
                out += "<tr>";
                for (cell, col) in table.rows[*i].iter().zip(&table.columns) {
                    let class = if col.numeric || matches!(cell, Cell::Number(_)) { " class=\"n\"" } else { "" };
                    out += &format!("<td{class}>{}</td>", escape(&cell.show()));
                }
                out += "</tr>";
            }
        }
    }
    out + "</tbody></table>"
}

/// The bodies of a tabular list's pages.
fn table_pages(table: &Table, item: &Item, sheet: Sheet, size: f64) -> Vec<String> {
    let layout = &item.layout;
    let pt = |n: f64| n * size * MM_PER_PT;
    let mut used = 2.0 * layout.margin;
    if layout.header {
        used += pt(1.9 + 1.4) + 3.0 + if layout.header_text.is_empty() { 0.0 } else { pt(1.4) };
        if !layout.logo_left.is_empty() || !layout.logo_right.is_empty() {
            used += (12.0 - pt(3.3)).max(0.0);
        }
    }
    let room = sheet.width - 2.0 * layout.margin;
    used += table.notes.iter().map(|n| pt(1.3) * (ems(n) * size * MM_PER_PT / room).ceil()).sum::<f64>();
    if layout.footer {
        used += pt(1.4) + 2.0;
        if layout.signature {
            used += pt(2.6);
        }
        if !layout.footer_text.is_empty() {
            used += pt(1.4);
        }
    }
    // The column headings and one spare line, so that nothing is ever clipped.
    let fits = ((sheet.height - used) / pt(line_height(table))).floor() as usize;
    let mut per_column = fits.saturating_sub(2).max(1);
    if layout.rows_per_page > 0 {
        per_column = per_column.min(layout.rows_per_page as usize);
    }
    cut(table, item, per_column)
        .chunks(columns_of(table.list))
        .map(|columns| {
            let inner: String = columns.iter().map(|lines| grid(table, lines)).collect();
            format!("<div class=\"columns c{}\">{inner}</div>", columns_of(table.list))
        })
        .collect()
}

/// The bodies of the pages that are cut up, folded or handed over.
fn card_pages(t: &Tournament, r: &Request, table: &Table, item: &Item, sheet: Sheet) -> Vec<String> {
    let at = |row: &[Cell], key: &str| table.columns.iter().position(|c| c.key == key).map_or(String::new(), |i| escape(&row[i].show()));
    let w = |key: &str| escape(&r.word(key));
    let round = escape(&table.subtitle);
    let event = escape(&t.name);
    let one: Box<dyn Fn(&[Cell]) -> String> = match table.list {
        List::GameCards => Box::new(|row| format!(
            "<article class=\"game-card\"><header><b>{event} · {round}</b><b>{} {}</b></header>\
             <div class=\"side\"><span>{}</span><strong>{}. {}</strong><i></i></div>\
             <div class=\"side\"><span>{}</span><strong>{}. {}</strong><i></i></div>\
             <p>1 - 0 &emsp; ½ - ½ &emsp; 0 - 1</p><footer><span>{} ({})</span><span>{} ({})</span></footer></article>",
            w("col.board"), at(row, "board"),
            w("white"), at(row, "whiteNumber"), at(row, "white"),
            w("black"), at(row, "blackNumber"), at(row, "black"),
            w("card.signature"), w("white"), w("card.signature"), w("black"),
        )),
        List::ResultSlips => Box::new(|row| {
            let board = at(row, "board");
            let seat = if board.is_empty() { String::new() } else { format!("{} {board} · {} · ", w("col.board"), at(row, "colour")) };
            format!(
                "<article class=\"slip-card\"><div><b>{}. {}</b><span>{event} · {round}</span></div>\
                 <div><strong>{seat}{}</strong><span>{} {} · {} {}</span></div></article>",
                at(row, "number"), at(row, "name"), at(row, "opponent"), w("col.points"), at(row, "points"), w("col.rank"), at(row, "rank"),
            )
        }),
        List::Scoresheets => {
            let moves = |from: u32| {
                let rows: String = (from..from + 30).map(|n| format!("<tr><td>{n}</td><td></td><td></td></tr>")).collect();
                format!("<table class=\"moves\"><thead><tr><th></th><th>{}</th><th>{}</th></tr></thead><tbody>{rows}</tbody></table>", w("white"), w("black"))
            };
            let grid = format!("<div class=\"moves-pair\">{}{}</div>", moves(1), moves(31));
            Box::new(move |row| format!(
                "<article class=\"scoresheet\"><header><b>{event}</b><span>{round} · {} {}</span></header>\
                 <div class=\"side\"><span>{}</span><strong>{}. {}</strong><em>{}</em></div>\
                 <div class=\"side\"><span>{}</span><strong>{}. {}</strong><em>{}</em></div>{grid}\
                 <footer><span>{}</span><span>{} ({})</span><span>{} ({})</span></footer></article>",
                w("col.board"), at(row, "board"),
                w("white"), at(row, "whiteNumber"), at(row, "white"), at(row, "whiteRating"),
                w("black"), at(row, "blackNumber"), at(row, "black"), at(row, "blackRating"),
                w("col.result"), w("card.signature"), w("white"), w("card.signature"), w("black"),
            ))
        }
        List::TableTents => Box::new(|row| {
            let half = format!(
                "<div class=\"half\"><b>{}</b><div><p><i class=\"white\"></i>{}</p><p><i class=\"black\"></i>{}</p></div></div>",
                at(row, "board"), at(row, "white"), at(row, "black"),
            );
            // Folded along the middle, so that both sides of the table read it.
            format!("<article class=\"tent\">{}{half}</article>", half.replace("class=\"half\"", "class=\"half over\""))
        }),
        List::Certificates => Box::new(|row| {
            let body = escape(&r.word("cert.body"))
                .replace("{name}", &format!("</p><p class=\"who\">{}</p><p>", format!("{} {}", at(row, "title"), at(row, "name")).trim()))
                .replace("{event}", &event)
                .replace("{rank}", &at(row, "rank"))
                .replace("{points}", &at(row, "points"));
            format!(
                "<article class=\"certificate\"><h2>{}</h2><p>{body}</p><footer><span>{}: {}</span><span>{}</span></footer></article>",
                w("cert.title"), w("footer.arbiter"), escape(&t.info.arbiter),
                escape(if t.info.end_date.is_empty() { &r.date } else { &t.info.end_date }),
            )
        }),
        _ => Box::new(|_| String::new()),
    };
    let per_page = match table.list {
        List::GameCards => 8,
        List::ResultSlips => 10,
        List::Scoresheets if sheet.width > sheet.height => 2,
        _ => 1,
    };
    let per_page = match item.layout.rows_per_page {
        0 => per_page,
        n => per_page.min(n as usize),
    };
    table.rows
        .chunks(per_page)
        .map(|rows| format!("<div class=\"cards per{per_page}\">{}</div>", rows.iter().map(|row| one(row)).collect::<String>()))
        .collect()
}

const LOOK: &str = "\
.osm-report{color:#000;background:#fff;line-height:1.3}\
.osm-report *{box-sizing:border-box;margin:0;padding:0}\
.osm-report .page{display:flex;flex-direction:column;overflow:hidden;break-after:page;background:#fff}\
.osm-report .page:last-child{break-after:auto}\
.osm-report .page>header{display:flex;align-items:center;gap:3mm;margin-bottom:3mm;text-align:center}\
.osm-report .page>header img{max-height:12mm;max-width:30mm}\
.osm-report .titles{flex:1;min-width:0}\
.osm-report .name{font-size:1.5em;font-weight:700}\
.osm-report .about,.osm-report .own{font-size:1em}\
.osm-report .own svg{width:16mm;height:16mm;vertical-align:middle}\
.osm-report table{width:100%;border-collapse:collapse;font-size:1em}\
.osm-report th,.osm-report td{border:0;border-bottom:.2mm solid #999;padding:0 .4em;text-align:start;white-space:nowrap;height:var(--line);font-size:1em;line-height:1.2}\
.osm-report th{border-bottom:.4mm solid #000;font-weight:700}\
.osm-report td.n,.osm-report th.n{text-align:end;font-variant-numeric:tabular-nums}\
.osm-report tr.group td{font-weight:700;border-bottom:.3mm solid #000}\
.osm-report .columns{display:flex;gap:2em;align-items:flex-start}\
.osm-report .columns>table{flex:1;min-width:0}\
.osm-report .columns.c2>table:only-child{flex:0 0 calc(50% - 1em)}\
.osm-report .empty{margin:auto;font-size:1.4em;color:#555}\
.osm-report .page>footer{margin-top:auto;padding-top:1mm}\
.osm-report .note{font-size:.9em}\
.osm-report .sign{display:flex;margin-top:1em}\
.osm-report .sign div{flex:1;white-space:nowrap}\
.osm-report .sign span{display:inline-block;width:45mm;max-width:75%;border-bottom:.3mm solid #000;margin-inline-start:2mm}\
.osm-report .meta{display:flex;justify-content:space-between;gap:4mm;font-size:.85em;color:#555;margin-top:1mm}\
.osm-report .cards{flex:1;min-height:0;display:grid;gap:4mm}\
.osm-report .cards.per1{grid-template:100%/100%}\
.osm-report .cards.per2{grid-template:100%/1fr 1fr}\
.osm-report .cards.per8{grid-template-columns:1fr 1fr;grid-template-rows:repeat(4,1fr)}\
.osm-report .cards.per10{grid-template-rows:repeat(10,1fr)}\
.osm-report .cards article{min-height:0;overflow:hidden;display:flex;flex-direction:column;justify-content:space-between}\
.osm-report .game-card{border:.3mm dashed #777;padding:3mm}\
.osm-report .game-card header,.osm-report .game-card footer,.osm-report .scoresheet header,.osm-report .scoresheet footer,.osm-report .certificate footer{display:flex;justify-content:space-between;gap:3mm}\
.osm-report .game-card footer span{flex:1;border-top:.3mm solid #000;font-size:.85em}\
.osm-report .side{display:flex;gap:2mm;align-items:baseline}\
.osm-report .side span{width:3.5em;flex:none}\
.osm-report .side strong{flex:1;font-size:1.15em}\
.osm-report .side i{width:14mm;height:6mm;border:.3mm solid #000;flex:none}\
.osm-report .game-card p{text-align:center;font-size:1.2em}\
.osm-report .slip-card{border-bottom:.3mm dashed #777;justify-content:center!important;gap:1mm}\
.osm-report .slip-card div{display:flex;justify-content:space-between;gap:4mm}\
.osm-report .slip-card b{font-size:1.3em}\
.osm-report .moves-pair{display:flex;gap:3mm;flex:1;min-height:0;margin:2mm 0}\
.osm-report .moves-pair table{height:100%;font-size:.75em}\
.osm-report .moves th,.osm-report .moves td{border:.2mm solid #555;height:auto;line-height:1}\
.osm-report .moves td:first-child,.osm-report .moves th:first-child{width:2.6em;text-align:center}\
.osm-report .scoresheet footer span{flex:1;border-top:.3mm solid #000;font-size:.85em;padding-top:4mm}\
.osm-report .tent .half{height:50%;display:flex;align-items:center;justify-content:center;gap:14mm}\
.osm-report .tent .over{transform:rotate(180deg);border-top:.3mm dashed #999}\
.osm-report .tent b{font-size:72pt}\
.osm-report .tent p{font-size:30pt;font-weight:700}\
.osm-report .tent i{display:inline-block;width:.6em;height:.6em;border:.5mm solid #000;margin-inline-end:.4em}\
.osm-report .tent i.black{background:#000;print-color-adjust:exact;-webkit-print-color-adjust:exact}\
.osm-report .certificate{border:1.2mm double #555;padding:14mm;text-align:center;justify-content:space-around!important}\
.osm-report .certificate h2{font-size:36pt;letter-spacing:.1em}\
.osm-report .certificate p{font-size:18pt}\
.osm-report .certificate p.who{font-size:30pt;font-weight:700}";

/// The whole document and how many pages one copy of it has.
pub(super) fn document(t: &Tournament, r: &Request, tables: &[Table]) -> (String, u32) {
    let mut pages: Vec<String> = Vec::new();
    let mut sheets: Vec<Sheet> = Vec::new();
    let mut total = 0;
    for (table, item) in tables.iter().zip(&r.items) {
        let (sheet, size) = fit(table, item);
        let kind = sheets.iter().position(|s| *s == sheet).unwrap_or_else(|| {
            sheets.push(sheet);
            sheets.len() - 1
        });
        let bodies = match &table.empty {
            Some(why) => vec![format!("<p class=\"empty\">{}</p>", escape(why))],
            None if cards(table.list) => card_pages(t, r, table, item, sheet),
            None => table_pages(table, item, sheet, size),
        };
        let count = bodies.len();
        total += count as u32;
        let list = serde_json::to_value(table.list).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        for (i, body) in bodies.into_iter().enumerate() {
            if r.max_pages > 0 && pages.len() >= r.max_pages as usize {
                break;
            }
            // Cards carry the event's name themselves.
            let plain = cards(table.list) && table.empty.is_none();
            let (top, bottom) = if plain { Default::default() } else { (head(t, r, table, item, i == 0), foot(t, r, table, item, i + 1, count)) };
            // A hair shorter than the paper, or a printer adds a blank sheet.
            pages.push(format!(
                "<section class=\"page s{kind}\" data-list=\"{list}\" data-orientation=\"{}\" style=\"width:{}mm;height:{}mm;padding:{}mm;font-size:{size}pt;font-family:{};--line:{}em\">{top}{body}{bottom}</section>",
                if sheet.width > sheet.height { "landscape" } else { "portrait" },
                sheet.width, sheet.height - 0.4, item.layout.margin,
                escape(if item.layout.serif { SERIF } else { FONTS }), line_height(table),
            ));
        }
    }
    let mut at_page: String = sheets.first().map_or(String::new(), |s| format!("@page{{size:{}mm {}mm;margin:0}}", s.width, s.height));
    for (i, s) in sheets.iter().enumerate() {
        at_page += &format!("@page s{i}{{size:{}mm {}mm;margin:0}}.osm-report .s{i}{{page:s{i}}}", s.width, s.height);
    }
    let body = pages.concat().repeat(r.copies.clamp(1, 50) as usize);
    let document = format!(
        "<!doctype html><html dir=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style id=\"pages\">html,body{{margin:0;padding:0}}{at_page}</style><style id=\"look\">{LOOK}</style></head>\
         <body><div class=\"osm-report\">{body}</div></body></html>",
        if r.rtl { "rtl" } else { "ltr" }, escape(&t.name),
    );
    (document, total)
}
