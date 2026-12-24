//! The prize list and the sheet the committee checks it against (spec S12).

use std::collections::BTreeMap;

use super::lists::Context;
use super::{Cell, Table};
use crate::prizes::{categories, place_cash, Allocation, Award, SplitMode, Unawarded, OVERALL};
use crate::standings::Standing;
use crate::Code;

struct Sheet<'c, 'a> {
    c: &'c Context<'a>,
    all: Allocation,
    ranking: Vec<Standing>,
    order: Vec<String>,
}

fn money(cents: i64) -> String {
    Cell::Number(cents as f64 / 100.0).show()
}

fn amount(cents: i64) -> Cell {
    Cell::Number(cents as f64 / 100.0)
}

/// Tie-break values keep a decimal, as Buchholz 29.0 does.
fn value(v: f64) -> String {
    if (v * 10.0 - (v * 10.0).round()).abs() < 1e-9 { format!("{v:.1}") } else { format!("{v:.2}") }
}

impl Sheet<'_, '_> {
    fn word(&self, key: &str) -> String {
        self.c.r.word(key)
    }

    fn fill(&self, key: &str, values: &[(&str, String)]) -> String {
        self.c.r.fill(key, values)
    }

    fn name(&self, number: u32) -> String {
        self.c.player(number).name.clone()
    }

    fn row(&self, number: u32) -> Option<&Standing> {
        self.ranking.iter().find(|row| row.number == number)
    }

    fn rank(&self, number: u32) -> Cell {
        self.row(number).map_or(Cell::text(""), |row| Cell::number(row.rank))
    }

    fn category(&self, category: &str) -> String {
        if category == OVERALL {
            return self.word("prize.overall");
        }
        category.split('+').map(|condition| {
            let (kind, v) = condition.split_once(':').unwrap_or(("", condition));
            match kind {
                "sex" if v.eq_ignore_ascii_case("f") => self.word("prize.female"),
                "sex" if v.eq_ignore_ascii_case("m") => self.word("prize.male"),
                "below" => self.fill("prize.below", &[("n", v.to_owned())]),
                _ => v.to_owned(),
            }
        }).collect::<Vec<_>>().join(" ")
    }

    fn place(&self, category: &str, place: u32) -> String {
        self.fill("prize.place", &[("category", self.category(category)), ("place", place.to_string())])
    }

    /// "Overall 2–4" for a group that shared, and any trophy after it.
    fn prize(&self, award: &Award) -> String {
        let mut text = match &award.share {
            Some(s) => self.fill("prize.places", &[("category", self.category(&award.category)), ("from", s.from.to_string()), ("to", s.to.to_string())]),
            None => self.place(&award.category, award.place),
        };
        for label in &award.labels {
            text = format!("{text} · {label}");
        }
        text
    }

    fn percent(&self) -> u32 {
        (self.c.t.prize_table.hort_share.clamp(0.0, 1.0) * 100.0).round() as u32
    }

    /// "元" for yuan, the code for other money.
    fn unit(&self) -> String {
        match self.c.t.prize_table.currency.as_str() {
            "CNY" => self.word("prize.yuan"),
            code => code.to_owned(),
        }
    }

    fn mode(&self) -> String {
        let mode = match self.c.t.prize_table.split_mode {
            SplitMode::NoSplit => self.word("prize.noSplit"),
            SplitMode::SplitEqual => self.word("prize.splitEqual"),
            SplitMode::Hort => self.fill("prize.hort", &[("n", self.percent().to_string())]),
        };
        self.fill("prize.mode", &[("mode", mode)])
    }

    /// What was given up for this award.
    fn passed(&self, award: &Award) -> Vec<String> {
        self.all.passed.iter().filter(|p| p.player == award.player).map(|p| {
            let key = if p.amount < award.amount { "prize.passedLower" } else { "prize.passed" };
            self.fill(key, &[("category", self.category(&p.category)), ("amount", money(p.amount))])
        }).collect()
    }

    fn note(&self, award: &Award) -> String {
        let mut parts = Vec::new();
        if let Some(s) = &award.share {
            parts.push(match self.c.t.prize_table.split_mode {
                SplitMode::Hort => self.fill("prize.hortNote", &[("own", money(s.own)), ("pool", money(s.equal))]),
                _ => self.fill("prize.splitNote", &[("pool", money(s.pool)), ("n", (s.to - s.from + 1).to_string())]),
            });
        }
        parts.extend(self.passed(award));
        parts.join(&self.word("prize.joiner"))
    }

    /// The whole reckoning, a line a step.
    fn derivation(&self, award: &Award) -> String {
        let mut lines = Vec::new();
        match &award.share {
            None => lines.push(self.fill("prize.deriveRank", &[("prize", self.place(&award.category, award.place)), ("amount", money(award.amount))])),
            Some(s) => {
                let n = (s.to - s.from + 1).to_string();
                let sum = s.parts.iter().map(|&p| money(p)).collect::<Vec<_>>().join(" + ");
                lines.push(self.fill("prize.deriveGroup", &[("prize", self.prize(award)), ("sum", sum), ("pool", money(s.pool)), ("n", n.clone())]));
                if self.c.t.prize_table.split_mode == SplitMode::Hort {
                    let own = place_cash(&self.c.t.prize_table, &award.category, award.place);
                    lines.push(self.fill("prize.deriveOwn", &[("n", self.percent().to_string()), ("amount", money(own)), ("own", money(s.own))]));
                    lines.push(self.fill("prize.deriveRest", &[("n", (100 - self.percent()).to_string()), ("pool", money(s.pool)), ("players", n), ("each", money(s.equal))]));
                }
                lines.push(self.fill("prize.deriveShare", &[("unit", Cell::Number(self.c.t.prize_table.round_to).show()), ("amount", money(award.amount))]));
            }
        }
        lines.extend(self.passed(award));
        lines.join("\n")
    }

    /// Why someone level with a winner has nothing.
    fn unawarded(&self, u: &Unawarded) -> String {
        let (Some(mine), Some(theirs)) = (self.row(u.player), self.row(u.winner)) else { return String::new() };
        let mut words = vec![("name", self.name(u.player)), ("points", Cell::Number(mine.points).show()), ("winner", self.name(u.winner))];
        let ties = self.c.t.tie_break_list();
        let Some((i, spec)) = u.tie.and_then(|i| Some((i, ties.get(i)?))) else { return self.fill("prize.unawardedLevel", &words) };
        // Buchholz by its own name, as the players say it (S12-N02).
        let mut tie = match spec.code {
            Code::BH => self.word("prize.buchholz"),
            code => self.word(&format!("tie.{code:?}")),
        };
        if spec.label().contains('-') {
            tie = format!("{tie} {}", self.word(&format!("modifier.{:?}", spec.modifier)));
        }
        let (a, b) = (mine.values.get(i).copied().unwrap_or(0.0), theirs.values.get(i).copied().unwrap_or(0.0));
        words.extend([("tie", tie), ("value", value(a)), ("other", value(b))]);
        self.fill(if a < b { "prize.unawarded" } else { "prize.unawardedOther" }, &words)
    }

    fn remainder(&self) -> String {
        self.fill("prize.remainder", &[("amount", money(self.all.remainder)), ("currency", self.unit())])
    }
}

/// The allocation and the words around it, or why there is none.
fn open<'c, 'a>(c: &'c Context<'a>, table: &mut Table) -> Option<Sheet<'c, 'a>> {
    let t = c.t;
    let finished = t.rounds.iter().filter(|r| r.boards.iter().all(|b| b.result.is_some())).count();
    if t.prize_table.prizes.is_empty() {
        table.empty = Some(c.r.word("empty.prizes"));
        return None;
    }
    if c.round == 0 || finished == 0 {
        table.empty = Some(c.r.word("empty.finished"));
        return None;
    }
    let sheet = Sheet { all: t.prize_allocation(c.round, c.year), ranking: t.standings_after(c.round), order: categories(&t.prize_table), c };
    let last = t.rounds_planned.max(1);
    let state = if c.round >= last { "prize.final" } else { "prize.provisional" };
    let mut about = vec![sheet.fill(state, &[("n", c.round.to_string())]), sheet.mode()];
    if sheet.all.missing_birth > 0 {
        about.push(sheet.fill("prize.missingBirth", &[("n", sheet.all.missing_birth.to_string())]));
    }
    table.subtitle = about.join(" · ");
    for col in &mut table.columns {
        if col.key == "amount" || col.key == "received" {
            col.label = format!("{} ({})", col.label, t.prize_table.currency);
        }
    }
    Some(sheet)
}

pub(super) fn list(c: &Context, mut table: Table) -> Table {
    let Some(sheet) = open(c, &mut table) else { return table };
    // Best player first, and each one's prizes in the order of the table.
    let position: BTreeMap<u32, usize> = sheet.ranking.iter().enumerate().map(|(i, row)| (row.number, i)).collect();
    let place = |category: &str| sheet.order.iter().position(|o| o == category).unwrap_or(0);
    let mut lines: Vec<(usize, usize, u32, [Cell; 4])> = Vec::new();
    for award in &sheet.all.awards {
        lines.push((position[&award.player], place(&award.category), award.player, [
            Cell::text(sheet.prize(award)), amount(award.amount), Cell::text(sheet.note(award)), Cell::text(sheet.derivation(award)),
        ]));
    }
    for out in &sheet.all.excluded {
        let why = sheet.word("prize.excluded");
        lines.push((position[&out.player], place(&out.category), out.player, [
            Cell::text(sheet.place(&out.category, out.place)), Cell::text(""), Cell::text(why.clone()), Cell::text(why),
        ]));
    }
    lines.sort_by_key(|line| (line.0, line.1));
    let cells = |number: Option<u32>, [prize, money, note, derivation]: [Cell; 4]| -> Vec<Cell> {
        table.columns.iter().map(|col| match col.key.as_str() {
            "prize" => prize.clone(),
            "amount" => money.clone(),
            "note" => note.clone(),
            "derivation" => derivation.clone(),
            "rank" => number.map_or(Cell::text(""), |n| sheet.rank(n)),
            "points" => number.and_then(|n| sheet.row(n)).map_or(Cell::text(""), |row| Cell::number(row.points)),
            "name" => number.map_or_else(|| Cell::text(sheet.word("prize.vacant")), |n| Cell::text(sheet.name(n))),
            key => number.and_then(|n| c.player_cell(key, n)).unwrap_or(Cell::text("")),
        }).collect()
    };
    let mut rows: Vec<Vec<Cell>> = lines.into_iter().map(|(_, _, number, fixed)| cells(Some(number), fixed)).collect();
    rows.extend(sheet.all.vacant.iter().map(|v| cells(None, [
        Cell::text([vec![sheet.place(&v.category, v.place)], v.labels.clone()].concat().join(" · ")),
        amount(v.amount), Cell::text(sheet.word("prize.vacant")), Cell::text(sheet.word("prize.vacant")),
    ])));
    table.rows = rows;
    if sheet.all.remainder != 0 {
        table.notes.push(sheet.remainder());
    }
    table.notes.extend(sheet.all.unawarded.iter().map(|u| sheet.unawarded(u)));
    table
}

/// A line for each place that was taken or stayed empty: the money of the
/// places adds up to the table's, and so does what was received with what
/// stayed empty and what rounding left.
pub(super) fn audit(c: &Context, mut table: Table) -> Table {
    let Some(sheet) = open(c, &mut table) else { return table };
    let prizes = &c.t.prize_table;
    let line = |values: [Cell; 7]| -> Vec<Cell> {
        const KEYS: [&str; 7] = ["prize", "rule", "amount", "name", "tiedWith", "received", "unawarded"];
        table.columns.iter().map(|col| KEYS.iter().position(|k| *k == col.key).map_or(Cell::text(""), |i| values[i].clone())).collect()
    };
    let mut rows = Vec::new();
    for category in &sheet.order {
        let mut mine: Vec<&Award> = sheet.all.awards.iter().filter(|a| a.category == *category).collect();
        mine.sort_by_key(|a| a.place);
        for award in mine {
            let cash = place_cash(prizes, category, award.place);
            let tied = award.share.as_ref().map_or(String::new(), |s| {
                sheet.all.awards.iter()
                    .filter(|a| a.category == *category && a.player != award.player && a.share.as_ref().is_some_and(|o| o.from == s.from))
                    .map(|a| sheet.name(a.player)).collect::<Vec<_>>().join(", ")
            });
            let left = sheet.all.unawarded.iter().filter(|u| u.category == *category && u.winner == award.player).map(|u| sheet.unawarded(u));
            rows.push(line([
                Cell::text([vec![sheet.place(category, award.place)], award.labels.clone()].concat().join(" · ")),
                Cell::text(sheet.mode()),
                if cash > 0 { amount(cash) } else { Cell::text("") },
                Cell::text(sheet.name(award.player)),
                Cell::text(tied),
                amount(award.amount),
                Cell::text(left.collect::<Vec<_>>().join("; ")),
            ]));
        }
        for v in sheet.all.vacant.iter().filter(|v| v.category == *category) {
            rows.push(line([
                Cell::text([vec![sheet.place(category, v.place)], v.labels.clone()].concat().join(" · ")),
                Cell::text(sheet.mode()), amount(v.amount), Cell::text(sheet.word("prize.vacant")),
                Cell::text(""), Cell::text(""), Cell::text(""),
            ]));
        }
    }
    for out in &sheet.all.excluded {
        rows.push(line([
            Cell::text(sheet.place(&out.category, out.place)), Cell::text(sheet.mode()), Cell::text(""),
            Cell::text(sheet.name(out.player)), Cell::text(""), Cell::text(""), Cell::text(sheet.word("prize.excluded")),
        ]));
    }
    table.rows = rows;
    if sheet.all.remainder != 0 {
        table.notes.push(sheet.remainder());
    }
    table
}
