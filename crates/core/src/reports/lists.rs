//! What each list says.

use super::{Cell, Column, Group, Item, List, Request, Table};
use crate::{ByeType, Code, GameResult, Player, Round, Score, Standing, System, TieBreakSpec, Tournament};

/// Columns that need data the program does not keep yet. They are offered
/// nowhere; a template that names one is told so.
pub const MISSING_COLUMNS: [&str; 4] = ["nationalTitle", "nationalRating", "grade", "ratingChange"];

const PLAYER: [&str; 10] = ["number", "title", "name", "rating", "federation", "club", "fideId", "birth", "sex", "ageGroup"];

/// Every column a list can show, and those it shows unless told otherwise.
pub fn columns(list: List) -> (Vec<&'static str>, Vec<&'static str>) {
    let player = |extra: &[&'static str]| [&PLAYER[..], extra].concat();
    match list {
        List::StartingList | List::Alphabetical => (player(&[]), vec!["number", "title", "name", "rating", "federation", "club"]),
        List::SignIn => (player(&["signature"]), vec!["number", "title", "name", "federation", "club", "signature"]),
        List::Federations | List::Clubs => (player(&[]), vec!["number", "title", "name", "rating", "federation", "club"]),
        List::Pairings => (
            vec!["board", "whiteNumber", "whiteTitle", "white", "whiteRating", "whitePoints", "result", "blackPoints", "blackTitle", "black", "blackRating", "blackNumber"],
            vec!["board", "whiteNumber", "white", "whiteRating", "whitePoints", "result", "blackPoints", "black", "blackRating", "blackNumber"],
        ),
        List::Results => (
            vec!["board", "whiteNumber", "white", "result", "black", "blackNumber"],
            vec!["board", "white", "result", "black"],
        ),
        List::AlphaPairings => (vec!["name", "board", "colour", "opponent", "number"], vec!["name", "board", "colour", "opponent"]),
        List::Standings => (
            vec!["rank", "number", "title", "name", "federation", "rating", "points", "ties", "club", "sex", "ageGroup", "bonus", "opponentAverage", "performance"],
            vec!["rank", "number", "title", "name", "federation", "rating", "points", "ties"],
        ),
        List::CrossTable => (
            vec!["rank", "number", "title", "name", "federation", "rating", "rounds", "points", "ties", "club", "sex", "ageGroup", "bonus", "opponentAverage", "performance"],
            vec!["rank", "number", "name", "rating", "rounds", "points", "ties"],
        ),
        List::PlayerCards => (
            vec!["round", "board", "colour", "opponentNumber", "opponent", "opponentRating", "result", "opponentPoints", "total"],
            vec!["round", "board", "colour", "opponentNumber", "opponent", "opponentRating", "result", "opponentPoints", "total"],
        ),
        List::ClubStandings => (vec!["rank", "club", "players", "points"], vec!["rank", "club", "players", "points"]),
        List::ResultCheck => (vec!["board", "white", "black", "result"], vec!["board", "white", "black", "result"]),
        List::MissingResults => (vec!["board", "whiteNumber", "white", "black", "blackNumber"], vec!["board", "whiteNumber", "white", "black", "blackNumber"]),
        List::RoundStatus => (player(&["state", "note"]), vec!["number", "name", "state", "note"]),
        List::Statistics => (vec!["item", "value"], vec!["item", "value"]),
        List::Scoresheets | List::TableTents | List::GameCards => (
            vec!["board", "whiteNumber", "white", "whiteRating", "black", "blackRating", "blackNumber"],
            vec!["board", "whiteNumber", "white", "whiteRating", "black", "blackRating", "blackNumber"],
        ),
        List::Certificates => (vec!["rank", "title", "name", "points", "federation", "club"], vec!["rank", "title", "name", "points", "federation", "club"]),
        List::ResultSlips => (
            vec!["number", "name", "board", "colour", "opponent", "points", "rank"],
            vec!["number", "name", "board", "colour", "opponent", "points", "rank"],
        ),
        List::PrizeList => (
            player(&["rank", "points", "prize", "amount", "note", "derivation"]),
            vec!["rank", "name", "points", "prize", "amount", "note"],
        ),
        List::PrizeAudit => {
            let all = vec!["prize", "rule", "amount", "name", "tiedWith", "received", "unawarded"];
            (all.clone(), all)
        }
        List::PairingCheck => {
            let all = vec!["board", "white", "black", "whitePoints", "blackPoints", "whiteColours", "blackColours", "whiteDifference", "blackDifference", "whiteFloats", "blackFloats", "rematch"];
            (all.clone(), all)
        }
    }
}

fn numeric(key: &str) -> bool {
    matches!(key, "number" | "rating" | "fideId" | "board" | "whiteNumber" | "blackNumber" | "whiteRating" | "blackRating" | "whitePoints" | "blackPoints"
        | "rank" | "points" | "bonus" | "opponentAverage" | "performance" | "players" | "opponentNumber" | "opponentRating" | "round" | "total"
        | "opponentPoints" | "whiteDifference" | "blackDifference" | "amount" | "received")
}

/// The year of birth, however the date was typed or imported: the first four
/// digits in a row, or the head of a `yyyymmdd`.
pub(crate) fn birth_year(birth: &str) -> Option<i32> {
    birth.split(|c: char| !c.is_ascii_digit()).find(|run| matches!(run.len(), 4 | 8))?.get(..4)?.parse().ok()
}

/// The age FIDE counts in `year`: by the year of birth alone, so that U12 in
/// 2027 is everyone born in 2015 or later. Every age rule goes through this.
pub(crate) fn age_in(birth: &str, year: i32) -> Option<i32> {
    birth_year(birth).map(|born| year - born)
}

/// The age group by the year of the tournament, as youth and senior events count.
pub fn age_group(birth: &str, year: i32) -> String {
    let Some(age) = age_in(birth, year) else { return String::new() };
    match age {
        age @ 0..=20 => format!("U{}", (age.max(7) + 1) / 2 * 2),
        65.. => "S65".into(),
        50.. => "S50".into(),
        _ => String::new(),
    }
}

/// The year ages are counted in: the tournament's, else the day of printing.
pub(crate) fn year_of(t: &Tournament, r: &Request) -> i32 {
    t.info.start_date.get(..4).or_else(|| r.date.get(..4)).and_then(|y| y.parse().ok()).unwrap_or(0)
}

/// Every category the event's players fall into, as `Item::group` names them.
pub fn groups(t: &Tournament, r: &Request) -> Vec<String> {
    let year = year_of(t, r);
    let of = |kind: &str, value: &dyn Fn(&Player) -> String| {
        let mut all: Vec<String> = t.players.iter().map(value).filter(|v| !v.is_empty()).map(|v| format!("{kind}:{v}")).collect();
        all.sort();
        all.dedup();
        all
    };
    [
        of("sex", &|p| p.sex.to_lowercase()),
        of("age", &|p| age_group(&p.birth, year)),
        of("federation", &|p| p.federation.clone()),
        of("club", &|p| p.club.clone()),
    ]
    .concat()
}

/// A result as it is written on a report.
pub fn written(result: GameResult) -> &'static str {
    use GameResult::*;
    match result {
        WhiteWins => "1 - 0",
        Draw => "½ - ½",
        BlackWins => "0 - 1",
        WhiteForfeitWin => "+ - -",
        BlackForfeitWin => "- - +",
        DoubleForfeit => "- - -",
        WhiteWinUnrated => "1 - 0 ⁿ",
        DrawUnrated => "½ - ½ ⁿ",
        BlackWinUnrated => "0 - 1 ⁿ",
        HalfZero => "½ - 0",
        ZeroHalf => "0 - ½",
        ZeroZero => "0 - 0",
        Adjourned => "…",
    }
}

/// One side of a result, as in a cross table.
pub(crate) fn side(result: GameResult, white: bool) -> &'static str {
    let text = written(result);
    if result == GameResult::Adjourned {
        return text;
    }
    let text = text.trim_end_matches(" ⁿ");
    let half = |s: &'static str| match s {
        "1" => "1",
        "0" => "0",
        "½" => "½",
        "+" => "+",
        _ => "-",
    };
    // "+ - -" and its like: the outer signs are the players'.
    let mut parts = text.split(' ');
    let first = parts.next().unwrap_or("");
    let last = parts.next_back().unwrap_or("");
    half(if white { first } else { last })
}

pub(super) struct Context<'a> {
    pub(super) t: &'a Tournament,
    pub(super) r: &'a Request,
    pub(super) item: &'a Item,
    pub(super) year: i32,
    /// The round asked for, the latest when none was.
    pub(super) round: u32,
}

impl Context<'_> {
    pub(super) fn player(&self, number: u32) -> &Player {
        &self.t.players[number as usize - 1]
    }

    fn shown(&self, number: u32) -> bool {
        let p = self.player(number);
        let Some((kind, value)) = self.item.group.split_once(':') else { return true };
        match kind {
            "sex" => p.sex.eq_ignore_ascii_case(value),
            "federation" => p.federation == value,
            "club" => p.club == value,
            "player" => value.parse() == Ok(number),
            "age" => age_group(&p.birth, self.year) == value,
            _ => true,
        }
    }

    /// A column every list about players understands.
    pub(super) fn player_cell(&self, key: &str, number: u32) -> Option<Cell> {
        let p = self.player(number);
        Some(match key {
            "number" => Cell::number(number),
            "title" => Cell::text(&p.title),
            "name" => Cell::text(&p.name),
            "rating" => Cell::optional(p.rating),
            "federation" => Cell::text(&p.federation),
            "club" => Cell::text(&p.club),
            "fideId" => p.fide_id.map_or(Cell::text(""), |id| Cell::Number(id as f64)),
            "birth" => Cell::text(&p.birth),
            "sex" => Cell::text(&p.sex),
            "ageGroup" => Cell::text(age_group(&p.birth, self.year)),
            "bonus" => p.playoff_points.map_or(Cell::text(""), Cell::number),
            "signature" => Cell::text(""),
            _ => return None,
        })
    }

    fn by_name(&self) -> Vec<u32> {
        let count = self.t.players.len() as u32;
        let mut order: Vec<u32> = self.r.order.iter().copied().filter(|&n| n >= 1 && n <= count).collect();
        let mut rest: Vec<u32> = (1..=count).filter(|n| !order.contains(n)).collect();
        rest.sort_by_key(|&n| self.player(n).name.to_lowercase());
        order.extend(rest);
        order
    }

    fn paired(&self) -> Option<&Round> {
        (self.round as usize).checked_sub(1).and_then(|i| self.t.rounds.get(i))
    }

    /// Points by player number after `rounds` rounds.
    fn points_after(&self, rounds: u32) -> Vec<Option<f64>> {
        let mut points = vec![None; self.t.players.len()];
        if rounds > 0 {
            for row in self.t.standings_after(rounds) {
                points[row.number as usize - 1] = Some(row.points);
            }
        }
        points
    }

    fn ties(&self) -> Vec<TieBreakSpec> {
        self.t.tie_break_list()
    }

    fn column(&self, key: &str) -> Column {
        Column { key: key.to_owned(), label: self.r.word(&format!("col.{key}")), numeric: numeric(key) }
    }

    /// The columns asked for that this list has, else its usual ones.
    fn keys(&self) -> Vec<String> {
        let (all, usual) = columns(self.item.list);
        // A card has its places for everything: nothing to choose.
        if matches!(self.item.list, List::Scoresheets | List::TableTents | List::GameCards | List::ResultSlips | List::Certificates) {
            return all.iter().map(|c| (*c).to_owned()).collect();
        }
        let chosen: Vec<String> = self.item.columns.iter().filter(|c| all.contains(&c.as_str())).cloned().collect();
        if chosen.is_empty() { usual.iter().map(|c| (*c).to_owned()).collect() } else { chosen }
    }

    fn table(&self) -> Table {
        Table {
            list: self.item.list, title: self.r.word(&format!("list.{}", key_of(self.item.list))), subtitle: String::new(),
            columns: self.keys().iter().map(|k| self.column(k)).collect(), rows: Vec::new(), groups: Vec::new(),
            notes: Vec::new(), empty: None,
        }
    }

    pub(super) fn nothing(&self, mut table: Table, why: &str) -> Table {
        table.empty = Some(self.r.fill(why, &[("n", self.round.max(1).to_string())]));
        table
    }
}

fn key_of(list: List) -> String {
    serde_json::to_value(list).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

pub(super) fn table(t: &Tournament, r: &Request, item: &Item) -> Table {
    let year = year_of(t, r);
    let round = if item.round > 0 { item.round } else { latest(t, item.list) };
    let c = Context { t, r, item, year, round };
    let mut table = c.table();
    match item.list {
        List::StartingList | List::Alphabetical | List::SignIn => {
            let numbers = if item.list == List::Alphabetical { c.by_name() } else { (1..=t.players.len() as u32).collect() };
            table.rows = numbers.into_iter().filter(|&n| c.shown(n)).map(|n| player_row(&c, &table.columns, n)).collect();
        }
        List::Federations | List::Clubs => {
            let of = |n: u32| if item.list == List::Federations { c.player(n).federation.clone() } else { c.player(n).club.clone() };
            let mut numbers: Vec<u32> = (1..=t.players.len() as u32).filter(|&n| !of(n).is_empty() && c.shown(n)).collect();
            numbers.sort_by_key(|&n| (of(n), n));
            for (i, &n) in numbers.iter().enumerate() {
                if i == 0 || of(numbers[i - 1]) != of(n) {
                    table.groups.push(Group { title: of(n), start: i });
                }
                table.rows.push(player_row(&c, &table.columns, n));
            }
        }
        List::Pairings | List::Results | List::Scoresheets | List::TableTents | List::GameCards | List::ResultCheck
        | List::MissingResults => return games(&c, table),
        List::AlphaPairings => return by_name(&c, table),
        List::RoundStatus => return sitting_out(&c, table),
        List::Standings => return standings(&c, table),
        List::CrossTable => return cross(&c, table),
        List::PlayerCards => player_cards(&c, &mut table),
        List::ClubStandings => club_standings(&c, &mut table),
        List::Statistics => statistics(&c, &mut table),
        List::Certificates => {
            table.rows = ranking(&c).iter().map(|(rank, row)| {
                table.columns.iter().map(|col| match col.key.as_str() {
                    "rank" => Cell::number(*rank),
                    "points" => Cell::number(row.points),
                    key => c.player_cell(key, row.number).unwrap_or(Cell::text("")),
                }).collect()
            }).collect();
        }
        List::ResultSlips => return slips(&c, table),
        List::PairingCheck => return check(&c, table),
        List::PrizeList => return super::prizes::list(&c, table),
        List::PrizeAudit => return super::prizes::audit(&c, table),
    }
    if table.rows.is_empty() {
        return c.nothing(table, "empty.players");
    }
    table
}

/// Pairing lists show the latest round; rankings the last one with every result.
fn latest(t: &Tournament, list: List) -> u32 {
    let ranked = matches!(list, List::Standings | List::CrossTable | List::Certificates | List::ClubStandings | List::PlayerCards | List::Statistics | List::PrizeList | List::PrizeAudit);
    let finished = t.rounds.iter().filter(|r| r.boards.iter().all(|b| b.result.is_some())).count();
    (if ranked && finished > 0 { finished } else { t.rounds.len() }) as u32
}

fn player_row(c: &Context, columns: &[Column], number: u32) -> Vec<Cell> {
    columns.iter().map(|col| c.player_cell(&col.key, number).unwrap_or(Cell::text(""))).collect()
}

fn round_title(c: &Context) -> String {
    c.r.fill("round", &[("n", c.round.to_string())])
}

fn bye_word(c: &Context, kind: ByeType) -> String {
    c.r.word(match kind {
        ByeType::Pairing => "bye.pairing",
        ByeType::Full => "bye.full",
        ByeType::Half => "bye.half",
        ByeType::Zero => "bye.zero",
    })
}

/// The lists with one line per game.
fn games(c: &Context, mut table: Table) -> Table {
    let Some(round) = c.paired() else { return c.nothing(table, "empty.pairings") };
    table.subtitle = round_title(c);
    let points = c.points_after(c.round - 1);
    let list = table.list;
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
fn sitting_out(c: &Context, mut table: Table) -> Table {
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
fn by_name(c: &Context, mut table: Table) -> Table {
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

/// The ranking after the round asked for, ranked anew within a group.
fn ranking(c: &Context) -> Vec<(u32, Standing)> {
    let rows = c.t.standings_after(c.round);
    let whole = c.item.group.is_empty();
    let mut kept: Vec<(u32, Standing)> = Vec::new();
    let mut last: Option<(u32, u32)> = None;
    for row in rows.into_iter().filter(|row| c.shown(row.number)) {
        let rank = if whole {
            row.rank
        } else {
            // Players who shared a place overall share one in the group.
            match last {
                Some((overall, within)) if overall == row.rank => within,
                _ => kept.len() as u32 + 1,
            }
        };
        last = Some((row.rank, rank));
        kept.push((rank, row));
    }
    kept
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
fn with_ties(c: &Context, table: &mut Table) {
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

fn ranked_cell(c: &Context, key: &str, rank: u32, row: &Standing, rated: &[(Option<f64>, Option<f64>)]) -> Cell {
    let optional = |n: Option<f64>| n.map_or(Cell::text("—"), Cell::number);
    match key {
        "rank" => Cell::number(rank),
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
fn by_hand(c: &Context, notes: &mut Vec<String>) {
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

fn standings(c: &Context, mut table: Table) -> Table {
    with_ties(c, &mut table);
    table.subtitle = if c.round == 0 { String::new() } else { c.r.fill("afterRound", &[("n", c.round.to_string())]) };
    let rated = if table.columns.iter().any(|col| col.key == "performance" || col.key == "opponentAverage") { performances(c.t, c.round) } else { Vec::new() };
    for (rank, row) in ranking(c) {
        table.rows.push(table.columns.iter().map(|col| ranked_cell(c, &col.key, rank, &row, &rated)).collect());
    }
    table.notes = notes(c.t, c.r);
    by_hand(c, &mut table.notes);
    if table.rows.is_empty() {
        return c.nothing(table, "empty.players");
    }
    table
}

/// Swiss: a line per player, a column per round. Round robin: everyone against
/// everyone, in starting order.
fn cross(c: &Context, mut table: Table) -> Table {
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

fn player_cards(c: &Context, table: &mut Table) {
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

/// Clubs by the points of all their players.
fn club_standings(c: &Context, table: &mut Table) {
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

fn statistics(c: &Context, table: &mut Table) {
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

/// A strip for each player: where to sit this round and how they stand.
fn slips(c: &Context, mut table: Table) -> Table {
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
fn check(c: &Context, mut table: Table) -> Table {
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
