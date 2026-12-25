//! S11 section 3: cutting the list into groups before round 1. A group is a
//! tournament like any other.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::adjust::Desk;
use crate::reports::birth_year;
use crate::{Error, Player, Tournament};

/// The average ratings of two groups stay this close when club mates are moved.
const AVERAGE_GAP: f64 = 30.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "by", rename_all = "camelCase")]
pub enum SplitBy {
    /// Falling lines: A is at or above the first, the last group under the last.
    Rating { bounds: Vec<u32> },
    /// `years` birth years to a group, counted from the oldest.
    Birth { years: u32 },
    Group,
    Sex,
    /// School year, a group each (S33).
    Grade,
    /// Player grades (级位) in bands, each "2-3", "5" or "12-定级" (S33).
    Level { bands: Vec<String> },
    /// R88: by seed to A, B, C, C, B, A, A, …
    Snake {
        groups: u32,
        #[serde(default, rename = "apartClubs")]
        apart: bool,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct SplitPlan {
    #[serde(flatten)]
    pub by: SplitBy,
    /// The group, from 0, chosen by hand, by starting number.
    #[serde(deserialize_with = "super::numbered", default)]
    pub chosen: BTreeMap<u32, u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Part {
    /// "A", a span of years, a group's name; the dialog builds the event name on it.
    pub label: String,
    /// Starting numbers, in seed order.
    pub players: Vec<u32>,
    /// Over those with a rating.
    pub average: Option<u32>,
    pub highest: Option<u32>,
    pub lowest: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Cut {
    pub parts: Vec<Part>,
    /// R05: those no group takes. The event is not split while any are left.
    pub unassigned: Vec<u32>,
    /// How many groups still have how many players of one club.
    pub crowded: Option<(u32, u32)>,
}

fn letter(i: usize) -> String {
    char::from(b'A' + i as u8).to_string()
}

/// A grade as a number, the strongest smallest: "3级" is 3, and "定级" (not
/// yet graded) comes after every number.
fn level(text: &str) -> Option<u32> {
    let text = text.trim().trim_end_matches('组').trim_end_matches('级').trim();
    if text == "定" || text == "定级" { Some(u32::MAX) } else { text.parse().ok() }
}

type Placement = (Vec<String>, Vec<Option<usize>>);

fn by_level(players: &[Player], bands: &[String]) -> Result<Placement, Error> {
    let limits = bands
        .iter()
        .map(|band| {
            let (from, to) = band.split_once(['-', '–', '~', '～', '至']).unwrap_or((band, band));
            let (from, to) = (level(from).ok_or(Error::CannotSplit)?, level(to).ok_or(Error::CannotSplit)?);
            Ok((from.min(to), from.max(to)))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let labels = bands.iter().map(|b| b.trim().to_owned()).collect();
    let place = players
        .iter()
        .map(|p| level(&p.level).and_then(|n| limits.iter().position(|&(from, to)| (from..=to).contains(&n))))
        .collect();
    Ok((labels, place))
}

/// What each group would hold.
pub fn preview(t: &Tournament, plan: &SplitPlan) -> Result<Cut, Error> {
    let players = &t.players;
    let mut crowded = None;
    let (labels, mut place): (Vec<String>, Vec<Option<usize>>) = match &plan.by {
        SplitBy::Rating { bounds } => {
            if bounds.is_empty() || bounds.len() > 25 || bounds.windows(2).any(|w| w[0] <= w[1]) {
                return Err(Error::CannotSplit);
            }
            let place = players.iter().map(|p| {
                let rating = p.rating.filter(|&r| r > 0)?;
                Some(bounds.iter().position(|&b| rating >= b).unwrap_or(bounds.len()))
            });
            ((0..=bounds.len()).map(letter).collect(), place.collect())
        }
        SplitBy::Birth { years } => {
            let span = (*years).clamp(1, 100) as i32;
            let born: Vec<Option<i32>> = players.iter().map(|p| birth_year(&p.birth)).collect();
            let oldest = born.iter().flatten().min().copied().unwrap_or(0);
            let from: Vec<Option<i32>> = born.iter().map(|y| y.map(|y| y - (y - oldest) % span)).collect();
            let mut found: Vec<i32> = from.iter().flatten().copied().collect();
            found.sort_unstable();
            found.dedup();
            let labels = found.iter().map(|&y| if span == 1 { y.to_string() } else { format!("{y}–{}", y + span - 1) });
            (labels.collect(), from.iter().map(|y| y.and_then(|y| found.binary_search(&y).ok())).collect())
        }
        SplitBy::Group => by_text(players, |p| p.group.trim().to_owned()),
        SplitBy::Sex => by_text(players, |p| p.sex.trim().to_ascii_uppercase()),
        SplitBy::Grade => by_text(players, |p| p.grade.trim().to_owned()),
        SplitBy::Level { bands } => by_level(players, bands)?,
        SplitBy::Snake { groups, apart } => {
            let n = *groups as usize;
            if !(2..=26).contains(&n) {
                return Err(Error::CannotSplit);
            }
            // The last, short row runs forward, so that the front groups get one more.
            let whole = players.len() - players.len() % n;
            let mut place: Vec<usize> = (0..players.len())
                .map(|i| if i < whole && (i / n) % 2 == 1 { n - 1 - i % n } else { i % n })
                .collect();
            if *apart {
                crowded = keep_apart(players, &mut place, n);
            }
            ((0..n).map(letter).collect(), place.into_iter().map(Some).collect())
        }
    };
    for (&number, &to) in &plan.chosen {
        let at = (number as usize).checked_sub(1).filter(|&i| i < place.len()).ok_or(Error::NoSuchEntry)?;
        if to as usize >= labels.len() {
            return Err(Error::NoSuchEntry);
        }
        place[at] = Some(to as usize);
    }
    let mut parts: Vec<Part> = labels.into_iter().map(|label| Part { label, ..Part::default() }).collect();
    let mut unassigned = Vec::new();
    for (i, group) in place.iter().enumerate() {
        match group {
            Some(g) => parts[*g].players.push(i as u32 + 1),
            None => unassigned.push(i as u32 + 1),
        }
    }
    for part in &mut parts {
        let ratings: Vec<u32> = part.players.iter().filter_map(|&n| players[n as usize - 1].rating.filter(|&r| r > 0)).collect();
        part.highest = ratings.iter().max().copied();
        part.lowest = ratings.iter().min().copied();
        part.average = (!ratings.is_empty()).then(|| (ratings.iter().map(|&r| f64::from(r)).sum::<f64>() / ratings.len() as f64).round() as u32);
    }
    Ok(Cut { parts, unassigned, crowded })
}

fn by_text(players: &[Player], of: impl Fn(&Player) -> String) -> (Vec<String>, Vec<Option<usize>>) {
    let values: Vec<String> = players.iter().map(of).collect();
    let mut found: Vec<String> = values.iter().filter(|v| !v.is_empty()).cloned().collect();
    found.sort();
    found.dedup();
    let place = values.iter().map(|v| found.binary_search(v).ok()).collect();
    (found, place)
}

/// The widest gap between the average ratings of two groups.
fn gap(players: &[Player], place: &[usize], n: usize) -> f64 {
    let mut sums = vec![(0u64, 0u32); n];
    for (player, &g) in players.iter().zip(place) {
        if let Some(r) = player.rating.filter(|&r| r > 0) {
            sums[g] = (sums[g].0 + u64::from(r), sums[g].1 + 1);
        }
    }
    let means: Vec<f64> = sums.iter().filter(|s| s.1 > 0).map(|s| s.0 as f64 / f64::from(s.1)).collect();
    means.iter().copied().fold(f64::MIN, f64::max) - means.iter().copied().fold(f64::MAX, f64::min)
}

/// While a group has more than two of one club, one of them changes places with
/// the nearest seed of another group that can take them. Says what is left over.
fn keep_apart(players: &[Player], place: &mut [usize], n: usize) -> Option<(u32, u32)> {
    let count = |place: &[usize], club: &str, group: usize| players.iter().zip(place).filter(|(p, &g)| g == group && p.club.trim() == club).count();
    let crowded = |place: &[usize]| -> Vec<(usize, String, usize)> {
        let mut seen: BTreeMap<(usize, &str), usize> = BTreeMap::new();
        for (player, &g) in players.iter().zip(place) {
            if !player.club.trim().is_empty() {
                *seen.entry((g, player.club.trim())).or_default() += 1;
            }
        }
        seen.into_iter().filter(|&(_, c)| c > 2).map(|((g, club), c)| (g, club.to_owned(), c)).collect()
    };
    // Uneven groups may be further apart than that before any swap: never worse.
    let limit = gap(players, place, n).max(AVERAGE_GAP);
    // Every swap lowers the sum of squares of the club counts, so it ends.
    'again: loop {
        for (group, club, many) in crowded(place) {
            let members = (0..players.len()).rev().filter(|&i| place[i] == group && players[i].club.trim() == club);
            for i in members.collect::<Vec<_>>() {
                for step in 1..players.len() {
                    for j in [i.checked_sub(step), Some(i + step)].into_iter().flatten().filter(|&j| j < players.len()) {
                        let other = place[j];
                        let theirs = players[j].club.trim();
                        if other == group || theirs == club || count(place, &club, other) + 1 >= many {
                            continue;
                        }
                        if !theirs.is_empty() && count(place, theirs, group) + 1 > 2 {
                            continue;
                        }
                        place.swap(i, j);
                        if gap(players, place, n) <= limit {
                            continue 'again;
                        }
                        place.swap(i, j);
                    }
                }
            }
        }
        break;
    }
    let left = crowded(place);
    let most = left.iter().map(|l| l.2).max()?;
    Some((left.iter().filter(|l| l.2 == most).count() as u32, most as u32))
}

/// Makes the groups of the tournament at `index`, with its settings. `names` go
/// with the parts of the preview. The original is replaced unless kept.
pub fn split(all: &mut Vec<Tournament>, index: usize, plan: &SplitPlan, names: &[String], keep: bool) -> Result<(), Error> {
    let t = all.get(index).ok_or(Error::NoSuchEntry)?;
    if t.cancelled {
        return Err(Error::Cancelled);
    }
    if !t.rounds.is_empty() {
        return Err(Error::AlreadyStarted);
    }
    if !t.registrations.is_empty() {
        return Err(Error::PendingRegistrations);
    }
    let cut = preview(t, plan)?;
    if !cut.unassigned.is_empty() {
        return Err(Error::Undecided);
    }
    let filled = cut.parts.iter().filter(|p| !p.players.is_empty()).count();
    if filled < 2 || cut.parts.iter().any(|p| p.players.len() == 1) {
        return Err(Error::CannotSplit);
    }
    // Forbidden pairs and boards set by hand name starting numbers, which the groups do not keep.
    let desk = Desk { forbidden: Vec::new(), presets: Default::default(), ..t.desk.clone() };
    let mut settings = Tournament { id: String::new(), players: Vec::new(), desk, ..t.clone() };
    // A group of its own has no publication number yet (S34 T-Q-12).
    settings.office.online = Default::default();
    settings.office.quality.corrections.clear();
    let mut made = Vec::with_capacity(filled);
    for (i, part) in cut.parts.iter().enumerate().filter(|(_, p)| !p.players.is_empty()) {
        let mut group = settings.clone();
        // The groups of one event are filed together (S33, all groups at once).
        if group.group.is_empty() {
            group.group = t.name.clone();
        }
        let name = names.get(i).map(|n| n.trim()).filter(|n| !n.is_empty());
        group.name = name.map_or_else(|| format!("{} · {}", t.name, part.label), str::to_owned);
        let players = part.players.iter().map(|&n| Player { manual_order: None, ..t.players[n as usize - 1].clone() });
        group.add_players(players.collect())?;
        made.push(group);
    }
    let end = if keep { index + 1 } else { index };
    all.splice(end..index + 1, made);
    Ok(())
}
