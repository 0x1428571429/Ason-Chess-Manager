//! S11 section 4: the players of several events in one new event. Games are not
//! merged, as in Swiss-Manager.

use serde::Serialize;

use super::{copy, people};
use crate::{Error, Player, Tournament};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub event: usize,
    pub event_name: String,
    pub player: Player,
}

#[derive(Debug, Serialize)]
pub struct Merging {
    /// Everyone there would be with one of each duplicate kept.
    pub players: usize,
    /// Those who seem to be one person, for the arbiter to decide.
    pub duplicates: Vec<Vec<Candidate>>,
}

/// The same FIDE ID, or the same name and year of birth.
fn same(a: &Player, b: &Player) -> bool {
    (a.fide_id.is_some() && a.fide_id == b.fide_id) || people::same_name_and_year(a, b)
}

fn clusters(all: &[Tournament], indexes: &[usize]) -> Result<Vec<Vec<Candidate>>, Error> {
    let mut found: Vec<Vec<Candidate>> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for &index in indexes {
        let t = all.get(index).filter(|_| seen.insert(index)).ok_or(Error::NoSuchEntry)?;
        for player in &t.players {
            let one = Candidate { event: index, event_name: t.name.clone(), player: player.clone() };
            match found.iter_mut().find(|c| c.iter().any(|c| same(&c.player, player))) {
                Some(cluster) => cluster.push(one),
                None => found.push(vec![one]),
            }
        }
    }
    if seen.len() < 2 {
        return Err(Error::NoSuchEntry);
    }
    Ok(found)
}

pub fn preview(all: &[Tournament], indexes: &[usize]) -> Result<Merging, Error> {
    let found = clusters(all, indexes)?;
    Ok(Merging { players: found.len(), duplicates: found.into_iter().filter(|c| c.len() > 1).collect() })
}

/// `picks` answers the duplicates in the preview's order: the one to keep, or
/// nothing to keep them all as different people.
pub fn merge(all: &mut Vec<Tournament>, indexes: &[usize], name: &str, picks: &[Option<usize>]) -> Result<(), Error> {
    if name.trim().is_empty() {
        return Err(Error::EmptyName);
    }
    let found = clusters(all, indexes)?;
    if found.iter().filter(|c| c.len() > 1).count() != picks.len() {
        return Err(Error::Undecided);
    }
    let mut picks = picks.iter();
    let mut players = Vec::new();
    for cluster in found {
        let kept = if cluster.len() > 1 { *picks.next().ok_or(Error::Undecided)? } else { Some(0) };
        match kept {
            Some(i) => players.push(copy::fresh_entry(&cluster.get(i).ok_or(Error::NoSuchEntry)?.player)),
            None => players.extend(cluster.iter().map(|c| copy::fresh_entry(&c.player))),
        }
    }
    let mut made = copy::settings(&all[indexes[0]], Default::default());
    made.name = name.trim().to_owned();
    made.add_players(players.into_iter().map(|p| Player { manual_order: None, ..p }).collect())?;
    all.push(made);
    Ok(())
}
