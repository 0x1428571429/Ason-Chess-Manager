//! The lists about one round: games, who sits out, tables by name, result slips
//! and the pairing check.

use super::context::{bye_word, round_title, Context};
use super::written;

use crate::reports::{Cell, List, Table};
use crate::Standing;

/// The lists with one line per game.
pub(super) fn games(c: &Context, mut table: Table) -> Table {
    let Some(round) = c.paired() else { return c.nothing(table, "empty.pairings") };
    table.subtitle = round_title(c);
    let points = c.points_after(c.round - 1);
    let list = table.list;
    let team = |player: u32| c.t.teams.as_ref().and_then(|e| e.teams.iter().position(|t| t.members.contains(&player)));
    let mut playing = None;
    for (i, board) in round.boards.iter().enumerate() {
        if !c.shown(board.white) && !c.shown(board.black) {
            continue;
        }
        if list == List::MissingResults && board.result.is_some() {
            continue;
        }
        let row = table.columns.iter().map(|col| {
            let side = if col.key.starts_with("black") { board.black } else { board.white };
            let player = c.player(side);
            match col.key.as_str() {
                "board" => Cell::number(round.board_number(i)),
                "white" | "black" => Cell::text(&player.name),
                "whiteNumber" | "blackNumber" => Cell::number(side),
                "whiteTitle" | "blackTitle" => Cell::text(&player.title),
                "whiteRating" | "blackRating" => Cell::optional(player.rating),
                "whitePoints" | "blackPoints" => Cell::number(points[side as usize - 1].unwrap_or(0.0)),
                // A pairing list is for before the game: the result stays blank.
                "result" if list == List::ResultCheck => Cell::text(""),
                "result" => Cell::text(board.result.map_or("", written)),
                _ => Cell::text(""),
            }
        }).collect();
        let sides = (team(board.white), team(board.black));
        let these = (sides.0.min(sides.1), sides.0.max(sides.1));
        if sides.0.is_some() && playing != Some(these) {
            table.blocks.push(table.rows.len());
            playing = Some(these);
        }
        table.rows.push(row);
    }
    // Those who sit out are on the wall too.
    if matches!(list, List::Pairings | List::Results) {
        for bye in round.byes.iter().filter(|b| c.shown(b.player)) {
            let row = table.columns.iter().map(|col| match col.key.as_str() {
                "white" => Cell::text(&c.player(bye.player).name),
                "whiteNumber" => Cell::number(bye.player),
                "whiteTitle" => Cell::text(&c.player(bye.player).title),
                "whiteRating" => Cell::optional(c.player(bye.player).rating),
                "whitePoints" => Cell::number(points[bye.player as usize - 1].unwrap_or(0.0)),
                "black" => Cell::text(bye_word(c, bye.kind)),
                _ => Cell::text(""),
            }).collect();
            table.rows.push(row);
        }
    }
    if table.rows.is_empty() {
        return c.nothing(table, if list == List::MissingResults { "empty.missing" } else { "empty.pairings" });
    }
    table
}

/// Who does not play this round, and why. Before round 1 is paired, who has
/// said so.
pub(super) fn sitting_out(c: &Context, mut table: Table) -> Table {
    let round = c.round.max(1);
    table.subtitle = c.r.fill("round", &[("n", round.to_string())]);
    let paired = c.t.rounds.get(round as usize - 1);
    for number in (1..=c.t.players.len() as u32).filter(|&n| c.shown(n)) {
        let p = c.player(number);
        let bye = paired.and_then(|r| r.byes.iter().find(|b| b.player == number));
        let kind = bye.map(|b| b.kind).or_else(|| if paired.is_none() { p.requested.get(&round).copied() } else { None });
        let state = match kind {
            _ if p.out_in(round) => c.r.word("state.withdrawn"),
            Some(kind) => bye_word(c, kind),
            None => continue,
        };
        table.rows.push(table.columns.iter().map(|col| match col.key.as_str() {
            "state" => Cell::text(&state),
            "note" => Cell::text(bye.map_or("", |b| b.note.as_str())),
            key => c.player_cell(key, number).unwrap_or(Cell::text("")),
        }).collect());
    }
    if table.rows.is_empty() {
        return c.nothing(table, "empty.status");
    }
    table
}

/// Every player of the round once, to find one's table.
pub(super) fn by_name(c: &Context, mut table: Table) -> Table {
    let Some(round) = c.paired() else { return c.nothing(table, "empty.pairings") };
    table.subtitle = round_title(c);
    let mut seats = vec![None; c.t.players.len()];
    for (i, b) in round.boards.iter().enumerate() {
        seats[b.white as usize - 1] = Some((Cell::number(round.board_number(i)), "white", c.player(b.black).name.clone()));
        seats[b.black as usize - 1] = Some((Cell::number(round.board_number(i)), "black", c.player(b.white).name.clone()));
    }
    for bye in &round.byes {
        seats[bye.player as usize - 1] = Some((Cell::text(""), "", bye_word(c, bye.kind)));
    }
    for number in c.by_name() {
        let Some((board, colour, opponent)) = &seats[number as usize - 1] else { continue };
        if !c.shown(number) {
            continue;
        }
        table.rows.push(table.columns.iter().map(|col| match col.key.as_str() {
            "board" => board.clone(),
            "colour" => Cell::text(if colour.is_empty() { String::new() } else { c.r.word(colour) }),
            "opponent" => Cell::text(opponent),
            key => c.player_cell(key, number).unwrap_or(Cell::text("")),
        }).collect());
    }
    table
}

/// A strip for each player: where to sit this round and how they stand.
pub(super) fn slips(c: &Context, mut table: Table) -> Table {
    let Some(round) = c.paired() else { return c.nothing(table, "empty.pairings") };
    table.subtitle = round_title(c);
    let before = c.round - 1;
    let ranked: Vec<Standing> = if before > 0 { c.t.standings_after(before) } else { Vec::new() };
    let mut seats = Vec::new();
    for (i, b) in round.boards.iter().enumerate() {
        seats.push((b.white, Cell::number(round.board_number(i)), c.r.word("white"), c.player(b.black).name.clone()));
        seats.push((b.black, Cell::number(round.board_number(i)), c.r.word("black"), c.player(b.white).name.clone()));
    }
    for bye in &round.byes {
        seats.push((bye.player, Cell::text(""), String::new(), bye_word(c, bye.kind)));
    }
    seats.sort_by_key(|s| s.0);
    for (number, board, colour, opponent) in seats.into_iter().filter(|s| c.shown(s.0)) {
        let standing = ranked.iter().find(|s| s.number == number);
        table.rows.push(table.columns.iter().map(|col| match col.key.as_str() {
            "board" => board.clone(),
            "colour" => Cell::text(&colour),
            "opponent" => Cell::text(&opponent),
            "points" => Cell::number(standing.map_or(0.0, |s| s.points)),
            "rank" => standing.map_or(Cell::text("—"), |s| Cell::number(s.rank)),
            key => c.player_cell(key, number).unwrap_or(Cell::text("")),
        }).collect());
    }
    table
}

/// What the arbiter needs to check a pairing by hand, as the pairing engine saw
/// the players before that round.
pub(super) fn check(c: &Context, mut table: Table) -> Table {
    let Some(round) = c.paired() else { return c.nothing(table, "empty.pairings") };
    table.subtitle = round_title(c);
    let index = c.round as usize - 1;
    let mut before = c.t.clone();
    before.rounds.truncate(index);
    let histories = before.histories();
    let states = before.checklist();
    let points = c.points_after(c.round - 1);
    // Only games played at the board give a colour (C.04.3 article A.6).
    let colours = |number: u32| -> (String, i32) {
        let mut text = String::new();
        let mut difference = 0;
        for past in &histories[number as usize - 1] {
            match past {
                op_pairing::Round::Game { color, forfeit: false, .. } => {
                    let white = *color == op_pairing::Color::White;
                    difference += if white { 1 } else { -1 };
                    text.push_str(&c.r.word(if white { "letter.white" } else { "letter.black" }));
                }
                _ => text.push('-'),
            }
        }
        (text, difference)
    };
    // The last round first.
    let floats = |number: u32| {
        states[number as usize - 1].floats.iter().map(|f| match *f {
            "up" => "↑",
            "down" => "↓",
            _ => "-",
        }).collect::<Vec<_>>().join(" ")
    };
    for (i, b) in round.boards.iter().enumerate() {
        let row = table.columns.iter().map(|col| {
            let number = if col.key.starts_with("black") { b.black } else { b.white };
            match col.key.as_str() {
                "board" => Cell::number(round.board_number(i)),
                "white" | "black" => Cell::text(&c.player(number).name),
                "whitePoints" | "blackPoints" => Cell::number(points[number as usize - 1].unwrap_or(0.0)),
                "whiteColours" | "blackColours" => Cell::text(colours(number).0),
                "whiteDifference" | "blackDifference" => Cell::number(colours(number).1),
                "whiteFloats" | "blackFloats" => Cell::text(floats(number)),
                "rematch" => Cell::text(c.r.word(if c.t.met_before(index, b.white, b.black) { "yes" } else { "no" })),
                _ => Cell::text(""),
            }
        }).collect();
        table.rows.push(row);
    }
    table
}
