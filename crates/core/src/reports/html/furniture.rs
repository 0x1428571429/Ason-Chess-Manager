//! What stands above and below a list: the event, the report's name, the notes,
//! the signatures and the page number (S13 F5).

use super::fit::Sheet;
use super::{cards, ems, escape, MM_PER_PT};
use crate::reports::{scoring, Item, List, Request, Table};
use crate::Tournament;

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

fn joined(parts: &[&str], with: &str) -> String {
    parts.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(with)
}

/// Where, when and by whom.
fn second_line(t: &Tournament) -> String {
    let end = if t.info.end_date != t.info.start_date { t.info.end_date.as_str() } else { "" };
    let dates = joined(&[&t.info.start_date, end], " – ");
    joined(&[&t.info.city, &dates, &t.info.organizer], " · ")
}

/// What a ranking is counted by: rounds, points and how level players part.
fn description(t: &Tournament, r: &Request, table: &Table) -> String {
    if !matches!(table.list, List::Standings | List::CrossTable) || table.empty.is_some() {
        return String::new();
    }
    let planned = t.rounds_planned.max(t.rounds.len() as u32);
    let rounds = format!("{} {planned}", r.word("info.rounds"));
    let points = format!("{} {}", r.word("info.scoring"), scoring(t));
    let ties = table.notes.first().map_or("", String::as_str);
    joined(&[&rounds, &points, ties], " · ")
}

/// Millimetres of the sheet that are not rows.
pub(super) fn height(t: &Tournament, r: &Request, table: &Table, item: &Item, sheet: Sheet) -> f64 {
    let layout = &item.layout;
    let pt = |n: f64| n * MM_PER_PT;
    let room = sheet.width - 2.0 * layout.margin;
    // Lines a paragraph at this size takes.
    let lines = |text: &str, size: f64| (ems(text) * pt(size) / room).ceil().max(1.0);
    let mut used = 2.0 * layout.margin + 1.5;
    if layout.header {
        let mut top = pt(12.0 * 1.2) + pt(7.0 * 1.2);
        if !layout.logo_left.is_empty() || !layout.logo_right.is_empty() {
            top = top.max(12.0);
        }
        used += top + 2.5 + pt(if layout.poster { 24.0 } else { 14.0 } * 1.2) + 2.0;
        let about = description(t, r, table);
        if !about.is_empty() {
            used += pt(8.0 * 1.25) * lines(&about, 8.0);
        }
        if !layout.header_text.is_empty() {
            used += pt(8.0 * 1.25);
        }
        if layout.poster {
            used += pt(24.0 * 1.2);
        }
    }
    used += table.notes.iter().map(|n| pt(8.0 * 1.3) * lines(n, 8.0)).sum::<f64>();
    if layout.footer {
        used += pt(7.0 * 1.2) + 2.0;
        if layout.signature {
            used += pt(8.5 * 2.6);
        }
        if !layout.footer_text.is_empty() {
            used += pt(8.0 * 1.25);
        }
    }
    used
}

pub(super) fn head(t: &Tournament, r: &Request, table: &Table, item: &Item, first: bool, part: &str) -> String {
    let layout = &item.layout;
    if !layout.header {
        return String::new();
    }
    let tag = if first { "h1" } else { "div" };
    let poster = if layout.poster && !table.subtitle.is_empty() {
        format!("<div class=\"round\">{}</div>", escape(&table.subtitle))
    } else {
        String::new()
    };
    let mut title = joined(&[&table.title, &table.subtitle], " · ");
    if !part.is_empty() {
        title = format!("{title} {part}");
    }
    let about = description(t, r, table);
    let about = if about.is_empty() { about } else { format!("<div class=\"about\">{}</div>", escape(&about)) };
    let own = if layout.header_text.is_empty() { String::new() } else { format!("<div class=\"own\">{}</div>", own_line(&layout.header_text, t, r, table)) };
    format!(
        "{poster}<header>{}<div class=\"titles\"><{tag} class=\"name\">{}</{tag}><div class=\"where\">{}</div></div>{}</header>\
         <div class=\"report\"><div class=\"title\">{}</div>{about}{own}</div>",
        picture(&layout.logo_left), escape(&t.name), escape(&second_line(t)), picture(&layout.logo_right), escape(&title),
    )
}

/// The foot of page `page.0` of the report's `page.1`; a blank page has none.
/// `number` is the page's place in the whole print.
pub(super) fn foot(t: &Tournament, r: &Request, table: &Table, item: &Item, page: Option<(usize, usize)>, number: usize) -> String {
    let layout = &item.layout;
    let last = page.is_some_and(|(at, of)| at == of);
    let mut out = String::new();
    if last {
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
    if layout.signature && last && !cards(table.list) {
        let lines: String = ["footer.arbiter", "footer.organizer", "footer.date"].iter().map(|key| format!("<div>{}<span></span></div>", escape(&r.word(key)))).collect();
        out += &format!("<div class=\"sign\">{lines}</div>");
    }
    // Which program and which engine paired which rounds (R27).
    let ranked = matches!(table.list, List::Pairings | List::AlphaPairings | List::Standings | List::CrossTable);
    if ranked && layout.generated_by && t.system == crate::System::Swiss {
        for used in t.versions_used() {
            let rounds = if used.from == used.to { used.from.to_string() } else { format!("{}–{}", used.from, used.to) };
            let line = r.fill("footer.engine", &[("n", used.program), ("m", used.engine), ("k", rounds)]);
            out += &format!("<div class=\"own\">{}</div>", escape(&line));
        }
    }
    // Left the program and the moment, middle the arbiter, right the page.
    let program = if layout.generated_by { format!("Ason Chess Manager {}", r.version).trim().to_owned() + " · " } else { String::new() };
    let mut meta = [
        format!("{program}{} {} {} {}", r.word("footer.made"), r.date, r.time, r.zone).trim().to_owned(),
        t.info.arbiter.clone(),
        match page {
            Some((n, m)) if layout.page_numbers => r.fill("footer.page", &[("n", n.to_string()), ("m", m.to_string())]),
            _ => String::new(),
        },
    ];
    // On the back of a leaf the outer edge is the other one.
    if layout.duplex && number % 2 == 0 {
        meta.reverse();
    }
    format!("<footer>{out}<div class=\"meta\">{}</div></footer>", meta.iter().map(|m| format!("<span>{}</span>", escape(m))).collect::<String>())
}
