//! The printed page. The pages are cut here rather than by the browser, so the
//! preview, the printer, the PDF and the saved web page are the same pages.
//! The look is the layout standard of spec S13 (F1–F5, F12).

mod cards;
mod fit;
mod furniture;
mod pages;

use super::{wide, Layout, List, Request, Table};
use crate::Tournament;

use cards::card_pages;
use fit::{fit, Fit, Sheet};
use furniture::{foot, head};
use pages::{line_height, table_pages};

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
/// The Noto fonts the app brings (S13 F2; `app/src/lib/fonts.ts` declares them),
/// the Latin one at `latin`'s width. A system font only where those are not had.
fn fonts(latin: &str) -> String {
    let rest = ["Arabic", "Hebrew", "Devanagari", "Thai", "Georgian", "Armenian", "Bengali", "Tamil", "CJK 1", "CJK 2", "CJK 3", "CJK 4"];
    let rest: String = rest.iter().map(|script| format!(",\"OP {script}\"")).collect();
    format!("\"OP {latin}\"{rest},\"Noto Sans\",system-ui,sans-serif")
}
const SERIF: &str = r#""Source Han Serif SC","Noto Serif CJK SC","Noto Serif SC","Songti SC",SimSun,"Times New Roman",serif"#;
const LOOK: &str = include_str!("look.css");

fn cards(list: List) -> bool {
    matches!(list, List::Scoresheets | List::TableTents | List::Certificates | List::GameCards | List::ResultSlips)
}

/// Millimetres of white on each side of a sheet.
#[derive(Clone, Copy)]
struct Margins {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

/// The extra an edge that is bound or faces the fold gets.
const GUTTER: f64 = 5.0;

/// The white of the sheet that will be number `page` of the whole print, from 1.
/// Printed on both sides the wide edge is inside: left on the front of a leaf,
/// right on its back.
fn margins(layout: &Layout, page: usize, rtl: bool) -> Margins {
    let m = layout.margin;
    let mut out = Margins { top: m, right: m, bottom: m, left: m };
    if layout.duplex || layout.binding {
        let back = layout.duplex && page % 2 == 0;
        if back != rtl {
            out.right += GUTTER;
        } else {
            out.left += GUTTER;
        }
    }
    out
}

fn name_of(list: List) -> String {
    serde_json::to_value(list).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The whole document and how many pages one copy of it has.
pub(super) fn document(t: &Tournament, r: &Request, tables: &[Table]) -> (String, u32) {
    let mut pages: Vec<String> = Vec::new();
    let mut sheets: Vec<Sheet> = Vec::new();
    // Pages so far, those past the preview's end included.
    let mut total = 0;
    let copies = r.copies.clamp(1, 50) as usize;
    let count_of_items = tables.len().min(r.items.len());
    for (n, (table, item)) in tables.iter().zip(&r.items).enumerate() {
        let layout = &item.layout;
        let fitted = fit(table, item);
        let Fit { sheet, size, tight, narrow, .. } = fitted;
        let kind = sheets.iter().position(|s| *s == sheet).unwrap_or_else(|| {
            sheets.push(sheet);
            sheets.len() - 1
        });
        let bodies: Vec<(String, String)> = match &table.empty {
            Some(why) => vec![(format!("<p class=\"empty\">{}</p>", escape(why)), String::new())],
            None if cards(table.list) => card_pages(t, r, table, item, sheet).into_iter().map(|body| (body, String::new())).collect(),
            None => table_pages(t, r, table, item, &fitted),
        };
        let count = bodies.len();
        // Cards carry the event's name themselves.
        let plain = cards(table.list) && table.empty.is_none();
        let section = |number: usize, top: &str, body: &str, bottom: &str| {
            let m = margins(layout, number, r.rtl);
            // A hair shorter than the paper, or a printer adds a blank sheet.
            format!(
                "<section class=\"page s{kind}{}{}\" data-list=\"{}\" data-orientation=\"{}\" style=\"width:{}mm;height:{}mm;padding:{}mm {}mm {}mm {}mm;font-size:{size}pt;font-family:{};--line:{}em\">{top}{body}{bottom}</section>",
                if layout.poster { " poster" } else { "" }, if tight { " tight" } else { "" }, name_of(table.list),
                if sheet.width > sheet.height { "landscape" } else { "portrait" },
                sheet.width, sheet.height - 0.4, m.top, m.right, m.bottom, m.left,
                escape(&if layout.serif { SERIF.to_owned() } else { fonts(if narrow { "Condensed" } else { "Sans" }) }), line_height(table),
            )
        };
        for (i, (body, part)) in bodies.into_iter().enumerate() {
            total += 1;
            if r.max_pages > 0 && pages.len() >= r.max_pages as usize {
                continue;
            }
            let (top, bottom) = if plain {
                Default::default()
            } else {
                (head(t, r, table, item, i == 0, &part), foot(t, r, table, item, Some((i + 1, count)), total))
            };
            pages.push(section(total, &top, &body, &bottom));
        }
        // Each report starts on the front of a leaf: a page with nothing but its
        // head and foot fills the back.
        if layout.duplex && total % 2 == 1 && (n + 1 < count_of_items || copies > 1) {
            total += 1;
            if r.max_pages == 0 || pages.len() < r.max_pages as usize {
                let (top, bottom) = if plain { Default::default() } else { (head(t, r, table, item, false, ""), foot(t, r, table, item, None, total)) };
                pages.push(section(total, &top, "", &bottom));
            }
        }
    }
    let mut at_page: String = sheets.first().map_or(String::new(), |s| format!("@page{{size:{}mm {}mm;margin:0}}", s.width, s.height));
    for (i, s) in sheets.iter().enumerate() {
        at_page += &format!("@page s{i}{{size:{}mm {}mm;margin:0}}.osm-report .s{i}{{page:s{i}}}", s.width, s.height);
    }
    let colour = r.items.iter().any(|item| item.layout.color);
    let body = pages.concat().repeat(copies);
    let document = format!(
        "<!doctype html><html dir=\"{}\"><head><meta charset=\"utf-8\"><title>{}</title>\
         <style id=\"pages\">html,body{{margin:0;padding:0}}{at_page}</style><style id=\"look\">{LOOK}</style></head>\
         <body><div class=\"osm-report{}\">{body}</div></body></html>",
        if r.rtl { "rtl" } else { "ltr" }, escape(&t.name), if colour { "" } else { " grey" },
    );
    (document, total as u32)
}
