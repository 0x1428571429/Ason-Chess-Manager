//! Club standings and the statistics of the event.

use super::context::Context;

use crate::reports::{Cell, Table};

/// Clubs by the points of all their players.
pub(super) fn club_standings(c: &Context, table: &mut Table) {
    let mut clubs: Vec<(String, u32, f64)> = Vec::new();
    for row in c.t.standings_after(c.round) {
        let club = &c.player(row.number).club;
        if club.is_empty() || !c.shown(row.number) {
            continue;
        }
        match clubs.iter_mut().find(|(name, ..)| name == club) {
            Some(found) => (found.1, found.2) = (found.1 + 1, found.2 + row.points),
            None => clubs.push((club.clone(), 1, row.points)),
        }
    }
    clubs.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    table.subtitle = if c.round == 0 { String::new() } else { c.r.fill("afterRound", &[("n", c.round.to_string())]) };
    let mut rank = 0;
    for (i, (name, players, points)) in clubs.iter().enumerate() {
        if i == 0 || clubs[i - 1].2 != *points {
            rank = i as u32 + 1;
        }
        table.rows.push(table.columns.iter().map(|col| match col.key.as_str() {
            "rank" => Cell::number(rank),
            "club" => Cell::text(name),
            "players" => Cell::number(*players),
            "points" => Cell::number(*points),
            _ => Cell::text(""),
        }).collect());
    }
}

pub(super) fn statistics(c: &Context, table: &mut Table) {
    let s = c.t.statistics(c.round, &c.r.date);
    let finished = c.t.rounds.iter().any(|r| r.boards.iter().all(|b| b.result.is_some()));
    let mut add = |label: String, value: Cell| {
        table.rows.push(table.columns.iter().map(|col| if col.key == "item" { Cell::text(&label) } else { value.clone() }).collect());
    };
    add(c.r.word("stat.players"), Cell::number(s.players));
    for (key, shares) in [("col.sex", &s.sexes), ("col.federation", &s.federations), ("col.title", &s.titles), ("col.ageGroup", &s.ages)] {
        for share in shares {
            add(format!("{} · {}", c.r.word(key), share.of.to_uppercase()), Cell::number(share.count));
        }
    }
    // Before a round is finished there is only who takes part.
    if !finished {
        return;
    }
    add(c.r.word("stat.rated"), Cell::number(s.rated));
    if let (Some(average), Some(highest)) = (s.average, s.highest) {
        add(c.r.word("stat.averageRating"), Cell::number(average));
        add(c.r.word("stat.highestRating"), Cell::number(highest));
    }
    add(c.r.word("stat.rounds"), Cell::number(s.rounds.len() as u32));
    add(c.r.word("stat.games"), Cell::number(s.games));
    // The share stands with the name, so that the values are all numbers.
    let share = |name: String, n: u32, of: u32| if of == 0 { name } else { format!("{name} · {:.1}%", n as f64 * 100.0 / of as f64) };
    for (key, n) in [("stat.whiteWins", s.white_wins), ("stat.draws", s.draws), ("stat.blackWins", s.black_wins)] {
        add(share(c.r.word(key), n, s.games), Cell::number(n));
    }
    add(c.r.word("stat.forfeits"), Cell::number(s.forfeits));
    for (i, round) in s.rounds.iter().enumerate() {
        let label = format!("{} · {}", c.r.fill("round", &[("n", (i + 1).to_string())]), c.r.word("stat.entered"));
        add(share(label, round.done, round.boards), Cell::number(round.done));
    }
}
