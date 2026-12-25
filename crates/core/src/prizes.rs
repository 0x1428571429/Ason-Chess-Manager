//! Prize money and prizes (spec S12): who gets what from the final ranking.
//! Money is counted in hundredths, so that nothing is lost to fractions.

use crate::reports::{age_in, Reference};
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{standings::Standing, Player, Tournament};

/// How players level on points share the money of their places.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitMode {
    /// Each place as the tie-breaks left it.
    #[default]
    NoSplit,
    /// The money of the places the group takes, in equal parts.
    SplitEqual,
    /// Hort: part by place, the rest in equal parts.
    Hort,
}

/// Which prize a player keeps of several.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictRule {
    /// The one worth more; level, the overall one.
    #[default]
    HigherValue,
    MainFirst,
    CategoryFirst,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrizeTable {
    /// ISO code.
    pub currency: String,
    pub split_mode: SplitMode,
    /// Hort: the part of a player's own place kept, 0 to 1.
    pub hort_share: f64,
    pub one_prize_per_player: bool,
    pub conflict_rule: ConflictRule,
    /// Shares are rounded down to a multiple of this: 10, 1 or 0.01.
    pub round_to: f64,
    pub prizes: Vec<Prize>,
}

impl Default for PrizeTable {
    fn default() -> Self {
        PrizeTable {
            currency: "CNY".into(), split_mode: SplitMode::NoSplit, hort_share: 0.5, one_prize_per_player: true,
            conflict_rule: ConflictRule::HigherValue, round_to: 1.0, prizes: Vec::new(),
        }
    }
}

impl PrizeTable {
    pub fn is_default(&self) -> bool {
        *self == PrizeTable::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Prize {
    pub id: u32,
    /// "overall", or conditions joined by "+": "age:U12", "sex:f",
    /// "below:1800", "federation:ARM", "club:Harbour".
    pub category: String,
    /// 1, 2, 3…
    pub place: u32,
    /// May be 0, for a trophy alone.
    pub amount: f64,
    pub label: String,
    /// A trophy or the like: not money, never shared.
    pub non_cash: bool,
}

pub const OVERALL: &str = "overall";

fn cents(amount: f64) -> i64 {
    if amount.is_finite() { (amount.clamp(0.0, 1e12) * 100.0).round() as i64 } else { 0 }
}

fn age_limit(value: &str) -> Option<(bool, i32)> {
    let limit = value.get(1..)?.parse().ok()?;
    match value.get(..1)? {
        "U" => Some((true, limit)),
        "S" => Some((false, limit)),
        _ => None,
    }
}

/// Whether a player belongs to a category in the year ages are counted in. A
/// U12 prize is for everyone whose age by FIDE's count is twelve or less, and
/// not only for those no younger category holds.
pub fn eligible(category: &str, p: &Player, on: impl Into<Reference>) -> bool {
    let on = on.into();
    if category == OVERALL || category.is_empty() {
        return true;
    }
    category.split('+').all(|condition| {
        let Some((kind, value)) = condition.split_once(':') else { return false };
        match kind {
            "sex" => p.sex.eq_ignore_ascii_case(value),
            "federation" => p.federation == value,
            "club" => p.club == value,
            "grade" => p.grade.trim() == value,
            "level" => p.level.trim() == value,
            "below" => value.parse::<u32>().is_ok_and(|limit| p.rating.is_some_and(|r| r < limit)),
            "age" => match (age_in(&p.birth, on), age_limit(value)) {
                (Some(age), Some((true, under))) => age <= under,
                (Some(age), Some((false, from))) => age >= from,
                _ => false,
            },
            _ => false,
        }
    })
}

/// A group level on points and what its places brought.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Share {
    /// The places of the category the group takes.
    pub from: u32,
    pub to: u32,
    /// The money of each of those places that has any.
    pub parts: Vec<i64>,
    pub pool: i64,
    /// Hort: what the own place gives, before rounding.
    pub own: i64,
    /// Hort: the equal part of the rest, before rounding.
    pub equal: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Award {
    pub player: u32,
    pub category: String,
    /// The player's place in the category.
    pub place: u32,
    pub amount: i64,
    /// Trophies and other names of the prizes of this place.
    pub labels: Vec<String>,
    pub share: Option<Share>,
}

/// A prize given up for a better one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Passed {
    pub player: u32,
    pub category: String,
    pub place: u32,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Vacant {
    pub category: String,
    pub place: u32,
    pub amount: i64,
    pub labels: Vec<String>,
}

/// Level on points with a winner, and given nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unawarded {
    pub player: u32,
    pub winner: u32,
    pub category: String,
    /// The first tie-break that differs; none when a lot or the arbiter's
    /// order separated them.
    pub tie: Option<usize>,
}

/// A player who takes no prize and stood high enough for one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Excluded {
    pub player: u32,
    pub category: String,
    pub place: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Allocation {
    pub awards: Vec<Award>,
    pub passed: Vec<Passed>,
    pub vacant: Vec<Vacant>,
    pub unawarded: Vec<Unawarded>,
    pub excluded: Vec<Excluded>,
    /// Left over by rounding.
    pub remainder: i64,
    /// Kept out of an age prize for want of a year of birth.
    pub missing_birth: u32,
    /// All the money in the table.
    pub total: i64,
}

/// What one (category, place) holds.
#[derive(Default)]
struct Slot {
    cash: i64,
    labels: Vec<String>,
    trophy: bool,
}

/// The money of one place of one category.
pub(crate) fn place_cash(table: &PrizeTable, category: &str, place: u32) -> i64 {
    slots(table, category).get(&place).map_or(0, |s| s.cash)
}

/// Categories in the order the table names them, the overall one first.
pub fn categories(table: &PrizeTable) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    if table.prizes.iter().any(|p| is_overall(&p.category)) {
        all.push(OVERALL.into());
    }
    for prize in &table.prizes {
        if !is_overall(&prize.category) && !all.contains(&prize.category) {
            all.push(prize.category.clone());
        }
    }
    all
}

fn is_overall(category: &str) -> bool {
    category == OVERALL || category.is_empty()
}

fn slots(table: &PrizeTable, category: &str) -> BTreeMap<u32, Slot> {
    let mut slots: BTreeMap<u32, Slot> = BTreeMap::new();
    let same = |p: &&Prize| p.place > 0 && (p.category == category || (is_overall(&p.category) && category == OVERALL));
    for prize in table.prizes.iter().filter(same) {
        let slot = slots.entry(prize.place).or_default();
        if prize.non_cash {
            slot.trophy = true;
        } else {
            slot.cash += cents(prize.amount);
        }
        if !prize.label.trim().is_empty() {
            slot.labels.push(prize.label.trim().to_owned());
        }
    }
    slots
}

/// One category's money, shared out among `list`, best first.
fn money(table: &PrizeTable, category: &str, slots: &BTreeMap<u32, Slot>, list: &[&Standing]) -> (Vec<Award>, i64) {
    let unit = cents(table.round_to).max(1);
    let down = |amount: i128| (amount / i128::from(unit) * i128::from(unit)) as i64;
    let cash = |place: u32| slots.get(&place).map_or(0, |s| s.cash);
    let award = |player: u32, place: u32, amount: i64, share: Option<Share>| Award {
        player, category: category.to_owned(), place, amount, share,
        labels: slots.get(&place).filter(|s| !s.trophy).map(|s| s.labels.clone()).unwrap_or_default(),
    };
    let mut awards = Vec::new();
    let mut remainder = 0;
    let mut from = 0;
    while from < list.len() {
        let mut to = from + 1;
        if table.split_mode != SplitMode::NoSplit {
            while to < list.len() && list[to].points == list[from].points {
                to += 1;
            }
        }
        let parts: Vec<i64> = (from as u32 + 1..=to as u32).map(cash).filter(|&c| c > 0).collect();
        let pool: i64 = parts.iter().sum();
        if pool > 0 {
            let count = (to - from) as i128;
            let mut given = 0;
            for (i, row) in list[from..to].iter().enumerate() {
                let place = (from + i) as u32 + 1;
                let (amount, share) = if count == 1 {
                    (pool, None)
                } else {
                    // In ten thousandths, so that Hort's part stays exact.
                    let h = match table.split_mode {
                        SplitMode::Hort => (table.hort_share.clamp(0.0, 1.0) * 10_000.0).round() as i128,
                        _ => 0,
                    };
                    let own = h * i128::from(cash(place));
                    let equal = (10_000 - h) * i128::from(pool);
                    let amount = down((own * count + equal) / (10_000 * count));
                    let share = Share {
                        from: from as u32 + 1, to: to as u32, parts: parts.clone(), pool,
                        own: (own / 10_000) as i64, equal: (equal / (10_000 * count)) as i64,
                    };
                    (amount, Some(share))
                };
                given += amount;
                awards.push(award(row.number, place, amount, share));
            }
            remainder += pool - given;
        }
        from = to;
    }
    (awards, remainder)
}

/// How much a player would rather keep this award; the greater the rather.
fn preference(rule: ConflictRule, award: &Award, order: &[String]) -> (i64, i64, i64) {
    let main = i64::from(award.category == OVERALL);
    let early = -(order.iter().position(|c| *c == award.category).unwrap_or(order.len()) as i64);
    match rule {
        ConflictRule::HigherValue => (award.amount, main, early),
        ConflictRule::MainFirst => (main, award.amount, early),
        ConflictRule::CategoryFirst => (1 - main, award.amount, early),
    }
}

/// Shares the table out: `ranking` is best first, `year` is the one ages are
/// counted in.
pub fn allocate(table: &PrizeTable, ranking: &[Standing], players: &[Player], on: impl Into<Reference>) -> Allocation {
    let year: Reference = on.into();
    let order = categories(table);
    let all_slots: Vec<BTreeMap<u32, Slot>> = order.iter().map(|c| slots(table, c)).collect();
    let player = |row: &Standing| &players[row.number as usize - 1];
    let listed = |category: &str, blocked: &BTreeSet<(u32, String)>| -> Vec<&Standing> {
        ranking.iter()
            .filter(|row| !player(row).no_prize && eligible(category, player(row), year) && !blocked.contains(&(row.number, category.to_owned())))
            .collect()
    };
    let mut blocked: BTreeSet<(u32, String)> = BTreeSet::new();
    let mut passed: Vec<Passed> = Vec::new();
    let (awards, remainder) = loop {
        let mut awards = Vec::new();
        let mut remainder = 0;
        for (category, slots) in order.iter().zip(&all_slots) {
            let (mine, left) = money(table, category, slots, &listed(category, &blocked));
            awards.extend(mine);
            remainder += left;
        }
        if !table.one_prize_per_player {
            break (awards, remainder);
        }
        let mut held: BTreeMap<u32, Vec<&Award>> = BTreeMap::new();
        for award in &awards {
            held.entry(award.player).or_default().push(award);
        }
        // The player surest of what they keep gives up the rest first.
        let surest = held.values_mut().filter(|mine| mine.len() > 1).map(|mine| {
            mine.sort_by_key(|a| std::cmp::Reverse(preference(table.conflict_rule, a, &order)));
            (preference(table.conflict_rule, mine[0], &order), mine)
        }).max_by_key(|(key, mine)| (*key, std::cmp::Reverse(mine[0].player)));
        let Some((_, mine)) = surest else { break (awards, remainder) };
        for award in &mine[1..] {
            blocked.insert((award.player, award.category.clone()));
            passed.push(Passed { player: award.player, category: award.category.clone(), place: award.place, amount: award.amount });
        }
    };

    let mut out = Allocation { awards, passed, remainder, total: all_slots.iter().flat_map(|s| s.values()).map(|s| s.cash).sum(), ..Default::default() };
    for (category, slots) in order.iter().zip(&all_slots) {
        let cash_list = listed(category, &blocked);
        // Trophies go by the tie-breaks, whatever money anyone took.
        let trophy_list = listed(category, &BTreeSet::new());
        for (&place, slot) in slots {
            let i = place as usize - 1;
            if slot.trophy {
                match trophy_list.get(i) {
                    Some(row) => {
                        let number = row.number;
                        match out.awards.iter_mut().find(|a| a.player == number && a.category == *category) {
                            Some(award) => award.labels = slot.labels.clone(),
                            None => out.awards.push(Award { player: number, category: category.clone(), place, amount: 0, labels: slot.labels.clone(), share: None }),
                        }
                    }
                    None if slot.cash == 0 => out.vacant.push(Vacant { category: category.clone(), place, amount: 0, labels: slot.labels.clone() }),
                    None => {}
                }
            }
            if slot.cash > 0 && i >= cash_list.len() {
                out.vacant.push(Vacant { category: category.clone(), place, amount: slot.cash, labels: slot.labels.clone() });
            }
        }
        // Set aside, and high enough for one of these prizes.
        let last = slots.keys().next_back().copied().unwrap_or(0) as usize;
        let natural = ranking.iter().filter(|row| eligible(category, player(row), year));
        for (i, row) in natural.take(last).enumerate() {
            if player(row).no_prize && !out.excluded.iter().any(|e| e.player == row.number) {
                out.excluded.push(Excluded { player: row.number, category: category.clone(), place: i as u32 + 1 });
            }
        }
    }
    out.unawarded = unawarded(&out.awards, &order, ranking, players, year);
    if order.iter().any(|c| c.split('+').any(|part| part.starts_with("age:"))) {
        out.missing_birth = players.iter().filter(|p| !p.no_prize && age_in(&p.birth, year).is_none()).count() as u32;
    }
    out
}

fn unawarded(awards: &[Award], order: &[String], ranking: &[Standing], players: &[Player], year: Reference) -> Vec<Unawarded> {
    let has: BTreeSet<u32> = awards.iter().map(|a| a.player).collect();
    let mut out: Vec<Unawarded> = Vec::new();
    for category in order {
        for (i, row) in ranking.iter().enumerate() {
            let p = &players[row.number as usize - 1];
            if has.contains(&row.number) || p.no_prize || !eligible(category, p, year) || out.iter().any(|u| u.player == row.number) {
                continue;
            }
            // The lowest winner of this category ahead of them on the same points.
            let winner = ranking[..i].iter().rev()
                .find(|w| w.points == row.points && awards.iter().any(|a| a.player == w.number && a.category == *category));
            if let Some(winner) = winner {
                let tie = row.values.iter().zip(&winner.values).position(|(a, b)| a != b);
                out.push(Unawarded { player: row.number, winner: winner.number, category: category.clone(), tie });
            }
        }
    }
    out
}

impl Tournament {
    /// The prizes on the standings after `rounds` rounds.
    pub fn prize_allocation(&self, rounds: u32, year: i32) -> Allocation {
        allocate(&self.prize_table, &self.standings_after(rounds), &self.players, self.reference(year))
    }

    /// The table as set, and by starting number who takes no prize.
    pub fn set_prizes(&mut self, table: PrizeTable, excluded: &[u32]) {
        self.prize_table = table;
        for (i, player) in self.players.iter_mut().enumerate() {
            player.no_prize = excluded.contains(&(i as u32 + 1));
        }
    }
}
