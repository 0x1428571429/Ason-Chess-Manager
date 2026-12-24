//! Ranked lists: the ranking, its tie-break columns and the notes under it.

use super::context::Context;
use crate::categories::ranked_within;

use crate::reports::{Cell, Column, Group, Request, Table};
use crate::{Code, Standing, System, TieBreakSpec, Tournament};

/// The ranking after the round asked for, ranked anew within a group.
pub(super) fn ranking(c: &Context) -> Vec<(u32, Standing)> {
    let rows = c.t.standings_after(c.round);
    if c.item.group.is_empty() {
        return rows.into_iter().map(|row| (row.rank, row)).collect();
    }
    ranked_within(rows, |number| c.shown(number))
}

/// The average of the opponents' ratings and the performance, worked out by the
/// same code as the tie-breaks of those names.
pub(crate) fn performances(t: &Tournament, rounds: u32) -> Vec<(Option<f64>, Option<f64>)> {
    let mut with = t.clone();
    with.tie_breaks = vec![TieBreakSpec::new(Code::ARO), TieBreakSpec::new(Code::TPR)];
    let dropped = with.dropped_tie_breaks().len() > 0;
    let mut values = vec![(None, None); t.players.len()];
    if !dropped && rounds > 0 {
        for row in with.standings_after(rounds) {
            values[row.number as usize - 1] = (row.values.first().copied(), row.values.get(1).copied());
        }
    }
    values
}

/// Adds the columns of a ranked list: one per tie-break where "ties" stands.
pub(super) fn with_ties(c: &Context, table: &mut Table) {
    let columns = std::mem::take(&mut table.columns);
    for col in columns {
        if col.key == "ties" {
            for (i, spec) in c.ties().iter().enumerate() {
                table.columns.push(Column { key: format!("tie{i}"), label: spec.label(), numeric: true });
            }
        } else {
            table.columns.push(col);
        }
    }
}

pub(super) fn ranked_cell(c: &Context, key: &str, rank: u32, row: &Standing, rated: &[(Option<f64>, Option<f64>)]) -> Cell {
    let optional = |n: Option<f64>| n.map_or(Cell::text("—"), Cell::number);
    match key {
        "rank" => Cell::number(rank),
        "overall" => Cell::number(row.rank),
        "points" => Cell::number(row.points),
        "opponentAverage" => optional(rated.get(row.number as usize - 1).and_then(|r| r.0)),
        "performance" => optional(rated.get(row.number as usize - 1).and_then(|r| r.1)),
        _ => match key.strip_prefix("tie").and_then(|i| i.parse::<usize>().ok()) {
            Some(i) => optional(row.values.get(i).copied()),
            None => c.player_cell(key, row.number).unwrap_or(Cell::text("")),
        },
    }
}

/// The tie-breaks in the reader's words, in the order they apply.
pub fn tie_names(t: &Tournament, r: &Request) -> Vec<String> {
    t.tie_break_list().iter().map(|spec| {
        let mut name = r.word(&format!("tie.{:?}", spec.code));
        if spec.label().contains('-') {
            name.push(' ');
            name.push_str(&r.word(&format!("modifier.{:?}", spec.modifier)));
        }
        if spec.forfeits {
            name.push(' ');
            name.push_str(&r.word("note.forfeitsCount"));
        }
        name
    }).collect()
}

/// How level players were separated, and what an unplayed game counted as.
pub fn notes(t: &Tournament, r: &Request) -> Vec<String> {
    let list = t.tie_break_list();
    if list.is_empty() {
        return Vec::new();
    }
    let names = tie_names(t, r);
    let mut parts = vec![format!("{}{}", r.word("note.tieBreaks"), names.join(r.word("note.separator").as_str()))];
    let buchholz = list.iter().any(|s| matches!(s.code, Code::BH | Code::AOB | Code::FB | Code::SB));
    if t.system == System::Swiss && buchholz {
        parts.push(r.word("note.unplayedSwiss"));
    } else if t.system == System::RoundRobin {
        parts.push(r.word("note.unplayedRoundRobin"));
    }
    if let (Some(rating), true) = (t.ranking.unrated, list.iter().any(|s| s.code.rated())) {
        parts.push(r.fill("note.unrated", &[("n", rating.to_string())]));
    }
    vec![parts.join(r.word("note.joiner").as_str())]
}

/// Says which level players the arbiter put in order (`Code::MANUAL`).
pub(super) fn by_hand(c: &Context, notes: &mut Vec<String>) {
    let Some(at) = c.t.tie_break_list().iter().position(|s| s.code == Code::MANUAL) else { return };
    let rows = ranking(c);
    let given = |s: &Standing| c.t.players[s.number as usize - 1].rank_correction;
    let mut groups: Vec<String> = Vec::new();
    for group in rows.chunk_by(|(_, a), (_, b)| a.points == b.points && a.values[..at] == b.values[..at]) {
        if group.iter().any(|(_, s)| given(s) != given(&group[0].1)) {
            let names: Vec<String> = group.iter().map(|(_, s)| format!("{} {}", s.number, c.t.players[s.number as usize - 1].name)).collect();
            groups.push(names.join(" > "));
        }
    }
    if !groups.is_empty() {
        notes.push(c.r.fill("note.manual", &[("n", groups.join(c.r.word("note.joiner").as_str()))]));
    }
}

pub(super) fn standings(c: &Context, mut table: Table) -> Table {
    with_ties(c, &mut table);
    table.subtitle = if c.round == 0 { String::new() } else { c.r.fill("afterRound", &[("n", c.round.to_string())]) };
    let rated = if table.columns.iter().any(|col| col.key == "performance" || col.key == "opponentAverage") { performances(c.t, c.round) } else { Vec::new() };
    let cells = |table: &Table, rank, row: &Standing| table.columns.iter().map(|col| ranked_cell(c, &col.key, rank, row, &rated)).collect();
    let categories = c.categories();
    if categories.is_empty() {
        for (rank, row) in ranking(c) {
            let row = cells(&table, rank, &row);
            table.rows.push(row);
        }
    } else {
        // Each category under its name, its own places before the overall ones.
        let after_rank = table.columns.iter().position(|col| col.key == "rank").map_or(0, |i| i + 1);
        table.columns.insert(after_rank, c.column("overall"));
        for category in categories {
            let on = c.t.reference(c.year);
            let within = ranked_within(c.t.standings_after(c.round), |n| c.t.in_category(category, c.player(n), on));
            if !within.is_empty() {
                table.groups.push(Group { title: category.name.clone(), start: table.rows.len() });
            }
            for (rank, row) in within {
                let row = cells(&table, rank, &row);
                table.rows.push(row);
            }
        }
    }
    table.notes = notes(c.t, c.r);
    by_hand(c, &mut table.notes);
    if table.rows.is_empty() {
        return c.nothing(table, "empty.players");
    }
    table
}
