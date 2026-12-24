//! The pages that are cut up, folded or handed over.

use super::fit::Sheet;
use super::escape;
use crate::reports::{Cell, Item, List, Request, Table};
use crate::Tournament;

/// The bodies of the pages that are cut up, folded or handed over.
pub(super) fn card_pages(t: &Tournament, r: &Request, table: &Table, item: &Item, sheet: Sheet) -> Vec<String> {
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

