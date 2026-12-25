//! P19 to P37: the list of players.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::text::{self, han};
use super::{token, Context, Found, Level, ENTRY, EXPORT, PAIRING, PUBLISH};
use crate::ratings::{Library, FIDE};
use crate::reports::birth_year;
use crate::{Player, Tournament};

const BOTH: &[&str] = &[ENTRY, PUBLISH];

/// Whether someone born then is under eighteen when the event starts.
pub(crate) fn minor(birth: &str, start: &str) -> bool {
    let (Some(born), Some(year)) = (birth_year(birth), birth_year(start)) else { return false };
    match (birth.trim().get(4..10), start.trim().get(4..10)) {
        // "-mm-dd" of both: the eighteenth birthday counts.
        (Some(b), Some(s)) if b.starts_with('-') && s.starts_with('-') => year - born < 18 || (year - born == 18 && b > s),
        _ => year - born < 18,
    }
}

pub(crate) fn consented(p: &Player) -> bool {
    p.signup.as_ref().is_some_and(|s| s.guardian_consent)
}

impl Tournament {
    fn women_prize(&self) -> bool {
        self.categories.list.iter().any(|c| c.sex.eq_ignore_ascii_case("f"))
            || serde_json::to_string(&self.prize_table).is_ok_and(|t| t.contains("sex:f"))
    }

    pub(super) fn player_findings(&self, context: &Context, found: &mut Found) {
        let ignored = &self.office.quality.ignored;
        let numbered = || (1u32..).zip(&self.players);
        // One finding about all those the test picks, but for those waved through.
        let group = |found: &mut Found, id: &'static str, level, when: &[&'static str], extra: Value, picked: Vec<u32>| {
            let key = |n: u32| format!("{id}:{}", token(&self.players[n as usize - 1]));
            let players: Vec<u32> = picked.into_iter().filter(|&n| level != Level::Should || !ignored.contains(&key(n))).collect();
            if !players.is_empty() {
                let keys = players.iter().map(|&n| key(n)).collect();
                found.add(id, level, when, extra, players, keys);
            }
        };
        let pick = |test: &dyn Fn(&Player) -> bool| numbered().filter(|(_, p)| test(p)).map(|(n, _)| n).collect::<Vec<_>>();
        // One finding for each player.
        let each = |found: &mut Found, id, level, when: &[&'static str], test: &dyn Fn(&Player) -> Option<Value>| {
            for (n, p) in numbered() {
                if let Some(params) = test(p) {
                    group(found, id, level, when, params, vec![n]);
                }
            }
        };

        let untidy = pick(&|p| text::tidy_name(&p.name) != p.name);
        group(found, "p19", Level::Note, &[ENTRY], json!({}), untidy);
        each(found, "p20", Level::Should, &[ENTRY], &|p| text::without_withdrawal(&p.name).map(|_| json!({})));
        each(found, "p21", Level::Should, &[ENTRY], &|p| {
            let (_, number) = text::trailing_number(&p.name)?;
            Some(json!({ "number": number }))
        });
        each(found, "p22", Level::Should, BOTH, &|p| text::surname_only(&p.name).then(|| json!({})));
        each(found, "p23", Level::Must, BOTH, &|p| text::is_bye(&p.name).then(|| json!({})));
        each(found, "p24", Level::Must, BOTH, &|p| text::is_divider(&p.name).then(|| json!({})));

        // P25, P26: the same person twice.
        let mut ids: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
        let mut names: BTreeMap<(String, i32), Vec<u32>> = BTreeMap::new();
        for (n, p) in numbered() {
            match p.fide_id.filter(|&id| id > 0) {
                Some(id) => ids.entry(id).or_default().push(n),
                None => {
                    if let Some(born) = birth_year(&p.birth) {
                        names.entry((text::fold(&text::tidy_name(&p.name)), born)).or_default().push(n);
                    }
                }
            }
        }
        for same in ids.into_values().filter(|s| s.len() > 1) {
            found.add("p25", Level::Must, &[ENTRY, PAIRING, PUBLISH], json!({ "other": same[1] }), same, vec![]);
        }
        for ((name, born), same) in names.into_iter().filter(|s| s.1.len() > 1) {
            let key = format!("p26:{name}|{born}|{}", same.len());
            if !ignored.contains(&key) {
                found.add("p26", Level::Should, BOTH, json!({ "other": same[1] }), same, vec![key]);
            }
        }

        if let Some(library) = context.lists {
            self.listed_findings(library, found);
        }

        each(found, "p29", Level::Must, BOTH, &|p| {
            [p.rating, p.national_rating].into_iter().flatten().find(|&r| !text::rating_allowed(r)).map(|r| json!({ "rating": r }))
        });
        each(found, "p31", Level::Note, &[ENTRY], &|p| {
            let to = text::federation(&p.federation);
            (to != p.federation).then(|| json!({ "from": p.federation, "to": to, "replaced": to != p.federation.trim().to_ascii_uppercase() }))
        });
        let stateless = pick(&|p| p.federation.trim().is_empty());
        group(found, "p32", Level::Should, &[PUBLISH, EXPORT], json!({}), stateless);
        let clubless = pick(&|p| text::is_no_club(&p.club));
        if let Some(&first) = clubless.first() {
            let club = self.players[first as usize - 1].club.clone();
            group(found, "p33", Level::Should, &[ENTRY], json!({ "club": club }), clubless);
        }
        if self.categories.list.iter().any(|c| c.age_from.is_some() || c.age_to.is_some()) {
            let unborn = pick(&|p| birth_year(&p.birth).is_none());
            group(found, "p34", Level::Should, &[PAIRING, PUBLISH], json!({}), unborn);
        }
        if self.women_prize() {
            let unsexed = pick(&|p| p.sex.trim().is_empty());
            group(found, "p35", Level::Should, &[PAIRING], json!({}), unsexed);
        }
        if self.office.online.minor_initials {
            let unconfirmed = pick(&|p| minor(&p.birth, &self.info.start_date) && !consented(p));
            group(found, "p36", Level::Should, &[PUBLISH], json!({}), unconfirmed);
        }
        each(found, "p37", Level::Should, &[ENTRY, PUBLISH, EXPORT], &|p| {
            let only_han = p.name.chars().any(han) && !p.name.chars().any(|c| c.is_ascii_alphabetic());
            (only_han && p.latin_name.trim().is_empty()).then(|| json!({}))
        });
    }

    /// P27, P28, P30: what the FIDE list in use says.
    fn listed_findings(&self, library: &Library, found: &mut Found) {
        let Some(month) = library.current(FIDE).map(|v| v.month.clone()) else { return };
        let ignored = &self.office.quality.ignored;
        let mut outdated = Vec::new();
        for (n, p) in (1u32..).zip(&self.players) {
            let Some(id) = p.fide_id.filter(|&id| id > 0) else { continue };
            let Some(entry) = library.find_fide(id) else {
                let key = format!("p27:{id}");
                if !ignored.contains(&key) {
                    found.add("p27", Level::Should, BOTH, json!({ "fideId": id, "month": month }), vec![n], vec![key]);
                }
                continue;
            };
            let same = |name: &str| !name.is_empty() && letters(name) == letters(&p.name);
            if !same(&entry.name) && !same(&entry.latin_name) && !(!p.latin_name.is_empty() && letters(&p.latin_name) == letters(&entry.name)) {
                let key = format!("p28:{id}:{}", p.name);
                if !ignored.contains(&key) {
                    found.add("p28", Level::Should, &[ENTRY], json!({ "fideId": id, "listed": entry.name }), vec![n], vec![key]);
                }
            } else if entry.rating(self.rating_rules.kind).is_some_and(|r| Some(r) != p.rating) {
                outdated.push((n, format!("p30:{id}:{month}")));
            }
        }
        outdated.retain(|o| !ignored.contains(&o.1));
        if !outdated.is_empty() {
            let (players, keys) = outdated.into_iter().unzip();
            found.add("p30", Level::Should, &[PAIRING, PUBLISH], json!({ "month": month }), players, keys);
        }
    }
}

/// A name without case, spaces or punctuation.
fn letters(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
