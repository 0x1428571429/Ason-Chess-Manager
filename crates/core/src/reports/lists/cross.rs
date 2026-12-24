//! The cross table and the player cards: a player's games round by round.

use super::context::{bye_word, Context};
use super::ranked::{by_hand, notes, performances, ranked_cell, ranking, with_ties};
use super::side;

use crate::reports::{Cell, Column, Group, Table};
use crate::{ByeType, GameResult, Round, Score, System};

/// Swiss: a line per player, a column per round. Round robin: everyone against
/// everyone, in starting order.
pub(super) fn cross(c: &Context, mut table: Table) -> Table {
    if c.round == 0 {
        return c.nothing(table, "empty.pairings");
    }
    let robin = c.t.system == System::RoundRobin;
    with_ties(c, &mut table);
    table.subtitle = c.r.fill("afterRound", &[("n", c.round.to_string())]);
    let rows = ranking(c);
    let numbers: Vec<u32> = if robin {
        (1..=c.t.players.len() as u32).filter(|&n| c.shown(n)).collect()
    } else {
        rows.iter().map(|(_, row)| row.number).collect()
    };
    // By rank, opponents are named by their line in this table.
    let mut line = vec![0u32; c.t.players.len()];
    for (i, &n) in numbers.iter().enumerate() {
        line[n as usize - 1] = if robin { n } else { i as u32 + 1 };
    }
    let columns = std::mem::take(&mut table.columns);
    for col in columns {
        if col.key == "rounds" {
            let count = if robin { c.t.players.len() as u32 } else { c.round };
            for n in 1..=count {
                let label = n.to_string();
                table.columns.push(Column { key: format!("round{n}"), label, numeric: false });
            }
        } else {
            table.columns.push(col);
        }
    }
    let rated = if table.columns.iter().any(|col| col.key == "performance" || col.key == "opponentAverage") { performances(c.t, c.round) } else { Vec::new() };
    let games = &c.t.rounds[..(c.round as usize).min(c.t.rounds.len())];
    let robin_cell = |number: u32, other: u32| -> String {
        if number == other {
            return "×".into();
        }
        games.iter().flat_map(|r| &r.boards).filter_map(|b| {
            let white = b.white == number && b.black == other;
            (white || (b.black == number && b.white == other)).then(|| b.result.map_or("·", |r| side(r, white)).to_owned())
        }).collect::<Vec<_>>().join(" ")
    };
    let swiss_cell = |number: u32, round: &Round| -> String {
        for b in &round.boards {
            let white = b.white == number;
            if white || b.black == number {
                let other = if white { b.black } else { b.white };
                // As chess-results writes it, in every language: `12w1`, and a
                // forfeit alone.
                let score = match b.result {
                    None => "",
                    Some(GameResult::Adjourned) => "*",
                    Some(r) => side(r, white),
                };
                if score == "+" || score == "-" {
                    return score.into();
                }
                // An opponent outside the group asked for keeps a number.
                let name = match line[other as usize - 1] {
                    0 => format!("#{other}"),
                    n => n.to_string(),
                };
                return format!("{name}{}{score}", if white { "w" } else { "b" });
            }
        }
        round.byes.iter().find(|b| b.player == number).map_or(String::new(), |bye| match bye.kind {
            ByeType::Pairing => match c.t.bye_rules.pab_points {
                Score::Win => "-1",
                Score::Draw => "-½",
                Score::Loss => "-0",
            },
            ByeType::Full => "f1",
            ByeType::Half => "h½",
            ByeType::Zero => "z0",
        }.into())
    };
    for (i, &number) in numbers.iter().enumerate() {
        let row = rows.iter().find(|(_, row)| row.number == number);
        table.rows.push(table.columns.iter().map(|col| {
            if let Some(n) = col.key.strip_prefix("round").and_then(|n| n.parse::<u32>().ok()) {
                return Cell::text(if robin { robin_cell(number, n) } else { games.get(n as usize - 1).map_or(String::new(), |r| swiss_cell(number, r)) });
            }
            match (col.key.as_str(), row) {
                // The line's own number, which the cells refer to.
                ("rank", _) if !robin => Cell::number(i as u32 + 1),
                (key, Some((rank, row))) => ranked_cell(c, key, *rank, row, &rated),
                (key, None) => c.player_cell(key, number).unwrap_or(Cell::text("—")),
            }
        }).collect());
    }
    table.notes = notes(c.t, c.r);
    by_hand(c, &mut table.notes);
    if table.rows.is_empty() {
        return c.nothing(table, "empty.players");
    }
    table
}

pub(super) fn player_cards(c: &Context, table: &mut Table) {
    let after = c.points_after(c.round);
    let strength = performances(c.t, c.round);
    let points = &c.t.round_points();
    for number in (1..=c.t.players.len() as u32).filter(|&n| c.shown(n)) {
        let p = c.player(number);
        let about = [p.title.clone(), p.name.clone()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let more: Vec<String> = [p.rating.map(|r| r.to_string()), Some(p.federation.clone()), Some(p.club.clone())]
            .into_iter().flatten().filter(|s| !s.is_empty()).collect();
        let (average, performance) = strength[number as usize - 1];
        let summary: String = [("col.opponentAverage", average), ("col.performance", performance)].into_iter()
            .filter_map(|(key, value)| value.map(|v| format!(" · {} {}", c.r.word(key), v.round()))).collect();
        table.groups.push(Group { title: format!("{number}. {about}{}{}{summary}", if more.is_empty() { "" } else { " · " }, more.join(" · ")), start: table.rows.len() });
        let mut total = 0.0;
        for (i, round) in c.t.rounds.iter().take(c.round as usize).enumerate() {
            let game = round.boards.iter().enumerate().find(|(_, b)| b.white == number || b.black == number);
            total += points.get(number as usize - 1).and_then(|p| p.get(i)).copied().unwrap_or(0.0);
            let bye = round.byes.iter().find(|b| b.player == number);
            table.rows.push(table.columns.iter().map(|col| {
                let other = game.map(|(_, b)| if b.white == number { b.black } else { b.white });
                match col.key.as_str() {
                    "round" => Cell::number(i as u32 + 1),
                    "board" => game.map_or(Cell::text(""), |(b, _)| Cell::number(round.board_number(b))),
                    "colour" => Cell::text(game.map_or(String::new(), |(_, b)| c.r.word(if b.white == number { "white" } else { "black" }))),
                    "opponentNumber" => other.map_or(Cell::text(""), Cell::number),
                    "opponent" => Cell::text(other.map_or_else(|| bye.map_or(String::new(), |b| bye_word(c, b.kind)), |o| c.player(o).name.clone())),
                    "opponentRating" => Cell::optional(other.and_then(|o| c.player(o).rating)),
                    "result" => Cell::text(game.and_then(|(_, b)| b.result.map(|r| side(r, b.white == number))).unwrap_or("")),
                    "opponentPoints" => other.and_then(|o| after[o as usize - 1]).map_or(Cell::text(""), Cell::number),
                    "total" => Cell::number(total),
                    _ => Cell::text(""),
                }
            }).collect());
        }
    }
}
