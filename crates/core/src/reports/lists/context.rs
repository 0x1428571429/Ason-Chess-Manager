//! What every list is made with: the event, the request and what is asked for.

use super::age_group;
use super::columns::{columns, numeric};

use crate::categories::Category;
use crate::reports::{Cell, Column, Item, List, Request, Table};
use crate::{ByeType, Player, Round, TieBreakSpec, Tournament};

pub(in crate::reports) struct Context<'a> {
    pub(in crate::reports) t: &'a Tournament,
    pub(in crate::reports) r: &'a Request,
    pub(in crate::reports) item: &'a Item,
    pub(in crate::reports) year: i32,
    /// The round asked for, the latest when none was.
    pub(in crate::reports) round: u32,
}

impl Context<'_> {
    pub(in crate::reports) fn player(&self, number: u32) -> &Player {
        &self.t.players[number as usize - 1]
    }

    /// The categories the list is asked for, "category:1,3", in their own order.
    pub(super) fn categories(&self) -> Vec<&Category> {
        let Some(ids) = self.item.group.strip_prefix("category:") else { return Vec::new() };
        let ids: Vec<u32> = ids.split(',').filter_map(|id| id.parse().ok()).collect();
        self.t.categories.list.iter().filter(|c| ids.contains(&c.id)).collect()
    }

    pub(super) fn shown(&self, number: u32) -> bool {
        let p = self.player(number);
        let Some((kind, value)) = self.item.group.split_once(':') else { return true };
        match kind {
            "sex" => p.sex.eq_ignore_ascii_case(value),
            "federation" => p.federation == value,
            "club" => p.club == value,
            "grade" => p.grade.trim() == value,
            "level" => p.level.trim() == value,
            "player" => value.parse() == Ok(number),
            "age" => age_group(&p.birth, self.t.reference(self.year)) == value,
            "category" => self.categories().iter().any(|c| self.t.in_category(c, p, self.t.reference(self.year))),
            _ => true,
        }
    }

    /// A column every list about players understands.
    pub(in crate::reports) fn player_cell(&self, key: &str, number: u32) -> Option<Cell> {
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
            "ageGroup" => Cell::text(age_group(&p.birth, self.t.reference(self.year))),
            "type" => Cell::text(self.t.player_type(p, self.t.reference(self.year))),
            "group" => Cell::text(&p.group),
            "latinName" => Cell::text(&p.latin_name),
            "nationalRating" => Cell::optional(p.national_rating),
            "nationalId" => Cell::text(&p.national_id),
            "contact" => Cell::text(&p.contact),
            "answers" => Cell::text(p.answers.iter().map(|(q, a)| format!("{q}: {a}")).collect::<Vec<_>>().join("; ")),
            "reference" => Cell::text(&p.reference),
            "bonus" => p.playoff_points.map_or(Cell::text(""), Cell::number),
            "signature" => Cell::text(""),
            _ => return None,
        })
    }

    pub(super) fn by_name(&self) -> Vec<u32> {
        let count = self.t.players.len() as u32;
        let mut order: Vec<u32> = self.r.order.iter().copied().filter(|&n| n >= 1 && n <= count).collect();
        let mut rest: Vec<u32> = (1..=count).filter(|n| !order.contains(n)).collect();
        rest.sort_by_key(|&n| self.player(n).name.to_lowercase());
        order.extend(rest);
        order
    }

    pub(super) fn paired(&self) -> Option<&Round> {
        (self.round as usize).checked_sub(1).and_then(|i| self.t.rounds.get(i))
    }

    /// Points by player number after `rounds` rounds.
    pub(super) fn points_after(&self, rounds: u32) -> Vec<Option<f64>> {
        let mut points = vec![None; self.t.players.len()];
        if rounds > 0 {
            for row in self.t.standings_after(rounds) {
                points[row.number as usize - 1] = Some(row.points);
            }
        }
        points
    }

    pub(super) fn ties(&self) -> Vec<TieBreakSpec> {
        self.t.tie_break_list()
    }

    pub(super) fn column(&self, key: &str) -> Column {
        Column { key: key.to_owned(), label: self.r.word(&format!("col.{key}")), numeric: numeric(key) }
    }

    /// The columns asked for that this list has, else its usual ones.
    pub(super) fn keys(&self) -> Vec<String> {
        let (all, usual) = columns(self.item.list);
        // A wall list holds the few columns that are read standing (S13 F12).
        if self.item.layout.poster {
            match self.item.list {
                List::Pairings => return ["board", "white", "black", "result"].map(str::to_owned).to_vec(),
                List::Results => return ["board", "white", "result", "black"].map(str::to_owned).to_vec(),
                List::Standings => return ["rank", "name", "points"].map(str::to_owned).to_vec(),
                _ => {}
            }
        }
        // A card has its places for everything: nothing to choose.
        if matches!(self.item.list, List::Scoresheets | List::TableTents | List::GameCards | List::ResultSlips | List::Certificates) {
            return all.iter().map(|c| (*c).to_owned()).collect();
        }
        let chosen: Vec<String> = self.item.columns.iter().filter(|c| all.contains(&c.as_str())).cloned().collect();
        if chosen.is_empty() { usual.iter().map(|c| (*c).to_owned()).collect() } else { chosen }
    }

    pub(super) fn table(&self) -> Table {
        Table {
            list: self.item.list, title: self.r.word(&format!("list.{}", key_of(self.item.list))), subtitle: String::new(),
            columns: self.keys().iter().map(|k| self.column(k)).collect(), rows: Vec::new(), groups: Vec::new(), blocks: Vec::new(),
            notes: Vec::new(), empty: None,
        }
    }

    pub(in crate::reports) fn nothing(&self, mut table: Table, why: &str) -> Table {
        table.empty = Some(self.r.fill(why, &[("n", self.round.max(1).to_string())]));
        table
    }
}

fn key_of(list: List) -> String {
    serde_json::to_value(list).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

pub(super) fn player_row(c: &Context, columns: &[Column], number: u32) -> Vec<Cell> {
    columns.iter().map(|col| c.player_cell(&col.key, number).unwrap_or(Cell::text(""))).collect()
}

pub(super) fn round_title(c: &Context) -> String {
    c.r.fill("round", &[("n", c.round.to_string())])
}

pub(super) fn bye_word(c: &Context, kind: ByeType) -> String {
    c.r.word(match kind {
        ByeType::Pairing => "bye.pairing",
        ByeType::Full => "bye.full",
        ByeType::Half => "bye.half",
        ByeType::Zero => "bye.zero",
    })
}
