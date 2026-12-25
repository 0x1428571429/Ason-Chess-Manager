//! Age groups and categories (S09): who is in which, and how a category ranks.
//! Ages come from `reports::age_in` and nowhere else.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::reports::{age_group, age_in, birth_year, Reference};
use crate::standings::Standing;
use crate::{Player, Tournament};

/// The birth date the settings show as an example of the rule in force.
pub const EXAMPLE_BIRTH: &str = "2014-09-15";

/// The age groups offered in one go; `true` is a junior limit, `false` a senior start.
const AGE_GROUPS: [(&str, i32, bool); 9] = [
    ("U8", 8, true), ("U10", 10, true), ("U12", 12, true), ("U14", 14, true), ("U16", 16, true),
    ("U18", 18, true), ("U20", 20, true), ("S50", 50, false), ("S65", 65, false),
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Categories {
    /// `yyyy-mm-dd`; empty is 1 January of the year the event starts in.
    pub reference_date: String,
    /// Types are only what was typed for a player, never worked out.
    pub manual_types: bool,
    /// In the order they are printed.
    pub list: Vec<Category>,
    /// The organizer's own list of player grades to pick from (S33 2); none is
    /// built in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub level_list: Vec<String>,
}

impl Categories {
    pub fn is_default(&self) -> bool {
        *self == Categories::default()
    }
}

/// Every condition given must hold; an empty one asks nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Category {
    pub id: u32,
    pub name: String,
    pub age_from: Option<i32>,
    pub age_to: Option<i32>,
    /// The rating the player entered the event with.
    pub rating_from: Option<u32>,
    pub rating_to: Option<u32>,
    /// "m", "f" or empty.
    pub sex: String,
    pub types: Vec<String>,
    pub groups: Vec<String>,
    pub federations: Vec<String>,
    pub clubs: Vec<String>,
    /// Player grades (级位) and school years (S33).
    pub levels: Vec<String>,
    pub grades: Vec<String>,
    pub unrated_only: bool,
}

/// A player in a category's ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Placed {
    pub number: u32,
    /// Counted anew within the category.
    pub rank: u32,
    pub overall: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryView {
    pub reference_date: String,
    /// One list a category, in ranking order.
    pub members: Vec<Vec<Placed>>,
    /// Each player's type, typed or worked out, in starting order.
    pub types: Vec<String>,
    /// Players no age can be counted for.
    pub missing_birth: Vec<u32>,
    pub example_birth: &'static str,
    pub example_group: String,
    /// What one-click generation would add.
    pub generated: Vec<Category>,
    /// One category a school year among the players (S33, youth events).
    pub by_grade: Vec<Category>,
}

/// The kept rows ranked anew; those who shared a place overall still share one.
pub(crate) fn ranked_within(rows: Vec<Standing>, keep: impl Fn(u32) -> bool) -> Vec<(u32, Standing)> {
    let mut kept: Vec<(u32, Standing)> = Vec::new();
    let mut last: Option<(u32, u32)> = None;
    for row in rows.into_iter().filter(|row| keep(row.number)) {
        let rank = match last {
            Some((overall, within)) if overall == row.rank => within,
            _ => kept.len() as u32 + 1,
        };
        last = Some((row.rank, rank));
        kept.push((rank, row));
    }
    kept
}

impl Tournament {
    /// The day ages are counted on. `year` is used when neither a date was set
    /// nor the event has a start date.
    pub fn reference(&self, year: i32) -> Reference {
        Reference::parse(&self.categories.reference_date)
            .unwrap_or_else(|| self.info.start_date.get(..4).and_then(|y| y.parse().ok()).unwrap_or(year).into())
    }

    /// The type as typed, else the age group, unless that is switched off.
    pub fn player_type(&self, p: &Player, on: Reference) -> String {
        match () {
            () if !p.player_type.is_empty() => p.player_type.clone(),
            () if self.categories.manual_types => String::new(),
            () => age_group(&p.birth, on),
        }
    }

    pub fn in_category(&self, c: &Category, p: &Player, on: Reference) -> bool {
        let among = |wanted: &[String], have: &str| wanted.is_empty() || wanted.iter().any(|w| w.eq_ignore_ascii_case(have));
        if c.age_from.is_some() || c.age_to.is_some() {
            let Some(age) = age_in(&p.birth, on) else { return false };
            if c.age_from.is_some_and(|from| age < from) || c.age_to.is_some_and(|to| age > to) {
                return false;
            }
        }
        let rating = p.entry_rating.or(p.rating).filter(|&r| r > 0);
        if c.unrated_only && rating.is_some() {
            return false;
        }
        if c.rating_from.is_some() || c.rating_to.is_some() {
            let Some(rating) = rating else { return false };
            if c.rating_from.is_some_and(|from| rating < from) || c.rating_to.is_some_and(|to| rating > to) {
                return false;
            }
        }
        (c.sex.is_empty() || p.sex.to_ascii_lowercase().starts_with(&c.sex.to_ascii_lowercase()))
            && (c.types.is_empty() || among(&c.types, &self.player_type(p, on)))
            && among(&c.groups, &p.group)
            && among(&c.levels, p.level.trim())
            && among(&c.grades, p.grade.trim())
            && among(&c.federations, &p.federation)
            && among(&c.clubs, &p.club)
    }

    /// Keeps the settings, numbering the categories that are new.
    pub fn set_categories(&mut self, mut wanted: Categories) {
        if Reference::parse(&wanted.reference_date).is_none() {
            wanted.reference_date.clear();
        }
        let mut used = BTreeSet::new();
        let mut next = wanted.list.iter().map(|c| c.id).max().unwrap_or(0);
        for c in &mut wanted.list {
            if c.id == 0 || !used.insert(c.id) {
                next += 1;
                c.id = next;
                used.insert(next);
            }
        }
        self.categories = wanted;
    }

    /// One category's ranking after `rounds`.
    pub fn category_ranking(&self, c: &Category, rounds: u32, year: i32) -> Vec<Placed> {
        let on = self.reference(year);
        ranked_within(self.standings_after(rounds), |n| self.in_category(c, &self.players[n as usize - 1], on))
            .into_iter()
            .map(|(rank, row)| Placed { number: row.number, rank, overall: row.rank })
            .collect()
    }

    /// Everything the screens show about categories. `draft` is what is being
    /// edited, so that counts can be seen before it is saved.
    pub fn category_view(&self, draft: Option<Categories>, rounds: u32, year: i32) -> CategoryView {
        let mut t = std::borrow::Cow::Borrowed(self);
        if let Some(draft) = draft {
            t.to_mut().categories = draft;
        }
        let on = t.reference(year);
        let generated = AGE_GROUPS
            .iter()
            .map(|&(name, age, junior)| Category {
                name: name.to_owned(),
                age_to: junior.then_some(age),
                age_from: (!junior).then_some(age),
                ..Category::default()
            })
            .collect();
        CategoryView {
            reference_date: on.to_string(),
            members: t.categories.list.iter().map(|c| t.category_ranking(c, rounds, year)).collect(),
            types: t.players.iter().map(|p| t.player_type(p, on)).collect(),
            missing_birth: (1..).zip(&t.players).filter(|(_, p)| birth_year(&p.birth).is_none()).map(|(n, _)| n).collect(),
            example_birth: EXAMPLE_BIRTH,
            example_group: age_group(EXAMPLE_BIRTH, on),
            generated,
            by_grade: t.players.iter().map(|p| p.grade.trim()).filter(|g| !g.is_empty()).collect::<BTreeSet<_>>().into_iter()
                .map(|g| Category { name: g.to_owned(), grades: vec![g.to_owned()], ..Category::default() })
                .collect(),
        }
    }
}
