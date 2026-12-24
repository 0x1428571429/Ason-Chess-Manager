//! Large events are played in groups, each paired and ranked on its own. A
//! group is a tournament like any other.

use crate::adjust::Desk;
use crate::{Error, Player, Tournament};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitBy {
    /// `size` groups of about equal strength bands: A the strongest.
    Rating,
    /// Age groups, `size` birth years each.
    Birth,
}

/// The first four digits in a row, which is how every form of date writes a year.
fn year(birth: &str) -> Option<u32> {
    birth.split(|c: char| !c.is_ascii_digit()).find(|run| run.len() == 4)?.parse().ok()
}

/// Replaces the tournament at `index` with its groups, before the first round.
/// Settings, form, fees and check-ins go with them.
pub fn split(all: &mut Vec<Tournament>, index: usize, by: SplitBy, size: u32) -> Result<(), Error> {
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
    let size = size as usize;
    let groups: Vec<(String, Vec<Player>)> = match by {
        SplitBy::Rating => {
            if !(2..=26).contains(&size) || t.players.len() < size * 2 {
                return Err(Error::CannotSplit);
            }
            // The starting list is already in order of strength.
            let (each, more) = (t.players.len() / size, t.players.len() % size);
            let mut rest = t.players.as_slice();
            (0..size)
                .map(|i| {
                    let (group, left) = rest.split_at(each + usize::from(i < more));
                    rest = left;
                    (char::from(b'A' + i as u8).to_string(), group.to_vec())
                })
                .collect()
        }
        SplitBy::Birth => {
            let oldest = t.players.iter().filter_map(|p| year(&p.birth)).min().ok_or(Error::CannotSplit)?;
            let span = size.max(1) as u32;
            let mut ages: BTreeMap<u32, Vec<Player>> = BTreeMap::new();
            for player in &t.players {
                // Unknown years come last, as a group the arbiter can sort out.
                let from = year(&player.birth).map_or(u32::MAX, |y| y - (y - oldest) % span);
                ages.entry(from).or_default().push(player.clone());
            }
            ages.into_iter()
                .map(|(from, group)| {
                    let name = match from {
                        u32::MAX => "?".to_owned(),
                        _ if span == 1 => from.to_string(),
                        _ => format!("{from}–{}", from + span - 1),
                    };
                    (name, group)
                })
                .collect()
        }
    };
    if groups.len() < 2 || groups.iter().any(|(_, players)| players.len() < 2) {
        return Err(Error::CannotSplit);
    }
    // Forbidden pairs and boards set by hand name starting numbers, which the groups do not keep.
    let desk = Desk { forbidden: Vec::new(), presets: Default::default(), ..t.desk.clone() };
    let settings = Tournament { players: Vec::new(), desk, ..t.clone() };
    let mut made = Vec::with_capacity(groups.len());
    for (name, players) in groups {
        let mut group = settings.clone();
        group.name = format!("{} · {name}", settings.name);
        group.add_players(players)?;
        made.push(group);
    }
    all.splice(index..=index, made);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::System;

    fn event(births: &[&str]) -> Vec<Tournament> {
        let mut t = Tournament::new("Open", System::Swiss, 5);
        t.add_players(
            births
                .iter()
                .enumerate()
                .map(|(i, birth)| Player { name: format!("P{i}"), rating: Some(2000 - i as u32), birth: (*birth).into(), paid: true, ..Player::default() })
                .collect(),
        )
        .unwrap();
        vec![Tournament::new("Before", System::Swiss, 1), t, Tournament::new("After", System::Swiss, 1)]
    }

    #[test]
    fn rating_bands_keep_their_place_in_the_list_and_their_marks() {
        let mut all = event(&[""; 7]);
        split(&mut all, 1, SplitBy::Rating, 3).unwrap();
        let names: Vec<_> = all.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Before", "Open · A", "Open · B", "Open · C", "After"]);
        assert_eq!(all[1..4].iter().map(|t| t.players.len()).collect::<Vec<_>>(), [3, 2, 2]);
        assert_eq!(all[2].players[0].rating, Some(1997));
        assert!(all[3].players.iter().all(|p| p.paid));
        assert_eq!(all[3].rounds_planned, 5);
    }

    #[test]
    fn age_groups_by_birth_year() {
        let mut all = event(&["2014", "2015-03-01", "01.05.2016", "2017", "", "?"]);
        split(&mut all, 1, SplitBy::Birth, 2).unwrap();
        let names: Vec<_> = all[1..4].iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Open · 2014–2015", "Open · 2016–2017", "Open · ?"]);
    }

    #[test]
    fn what_cannot_be_split_stays_as_it_was() {
        let mut all = event(&["2014", "2016", "2017"]);
        assert_eq!(split(&mut all, 1, SplitBy::Rating, 2), Err(Error::CannotSplit));
        assert_eq!(split(&mut all, 1, SplitBy::Birth, 2), Err(Error::CannotSplit));
        all[1].pair_next_round().unwrap();
        assert_eq!(split(&mut all, 1, SplitBy::Rating, 2), Err(Error::AlreadyStarted));
        assert_eq!(all.len(), 3);
    }
}
