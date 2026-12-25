//! The same checks, asked for by the screens and by publication.

use serde::Serialize;

use crate::office::quality::{Context, Finding, Level, Peer, PUBLISH};
use crate::online::snapshot::Snapshot;
use crate::online::{Client, CLIENT};
use crate::ratings::Library;
use crate::{Player, Tournament};

impl Client {
    /// What is online under the event's number, and the account's other events.
    fn seen(&mut self, t: &Tournament, account: &str) -> (Option<Snapshot>, Vec<(String, Snapshot)>) {
        let online = &t.office.online;
        let number = if online.bound == t.id { online.number.clone() } else { String::new() };
        if account.trim().is_empty() {
            return (None, Vec::new());
        }
        let offline = self.offline;
        let numbers: Vec<String> = self.service().owned(account).0.into_iter().map(|e| e.number).collect();
        let events = &self.service().events;
        let at = |n: &String| events.get(n).and_then(|e| e.snapshot.clone());
        let own = at(&number);
        // Away from the network the others cannot be asked for; what was sent from here is known.
        let others = if offline { Vec::new() } else { numbers.iter().filter(|&n| *n != number).filter_map(|n| Some((n.clone(), at(n)?))).collect() };
        // Under the same title S17 stops it itself, and offers to take the number over.
        let title = t.public_title().trim().to_owned();
        let others: Vec<(String, Snapshot)> = others.into_iter().filter(|(_, o)| o.info.title.trim() != title).collect();
        (own, others)
    }

    /// The findings that keep the publish button closed, whoever presses it.
    pub(crate) fn musts(&mut self, t: &Tournament, account: &str) -> Vec<Finding> {
        let (own, others) = self.seen(t, account);
        let mut found = t.quality(&Context { own, others, ..Context::default() });
        // P02 and P12 keep the refusals of S17, which offer the way out.
        found.retain(|f| f.level == Level::Must && f.when.contains(&PUBLISH) && f.id != "p12");
        found
    }
}

/// Everything about the event at `index` of the open file.
pub fn findings(all: &[Tournament], index: usize, today: &str, account: &str, lists: Option<&Library>) -> Vec<Finding> {
    let Some(t) = all.get(index) else { return Vec::new() };
    let peers = all.iter().filter(|t| t.trashed.is_none()).map(|t| Peer { name: t.name.clone(), occasion: t.group.clone(), section: t.office.quality.section.clone() }).collect();
    let (own, others) = CLIENT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(Client::default).seen(t, account);
    t.quality(&Context { today: today.to_owned(), peers, lists, own, others })
}

/// What the bell lists: what is open, and what was waved through.
#[derive(Debug, Serialize)]
pub struct Hub {
    pub open: Vec<Finding>,
    pub ignored: Vec<Finding>,
}

pub fn hub(all: &[Tournament], index: usize, today: &str, account: &str, lists: Option<&Library>) -> Hub {
    let mut open = findings(all, index, today, account, lists);
    // One said twice, as advice at entry and as a must at publication, is listed once.
    let musts: Vec<_> = open.iter().filter(|f| f.level == Level::Must).map(|f| (f.id, f.players.clone())).collect();
    open.retain(|f| f.level != Level::Should || !musts.contains(&(f.id, f.players.clone())));
    let Some(t) = all.get(index).filter(|t| !t.office.quality.ignored.is_empty()) else { return Hub { open, ignored: Vec::new() } };
    let mut copy = all.to_vec();
    copy[index].office.quality.ignored.clear();
    let mut ignored = findings(&copy, index, today, account, lists);
    for f in &mut ignored {
        f.keys.retain(|k| t.office.quality.ignored.contains(k));
    }
    ignored.retain(|f| !f.keys.is_empty());
    Hub { open, ignored }
}

/// What may not be saved at all: names that are not players, impossible ratings.
pub fn draft(mut players: Vec<Player>, text: &str) -> Vec<Finding> {
    players.extend(crate::exchange::parse_players(text));
    let t = Tournament { players, ..Tournament::default() };
    let mut found = t.quality(&Context::default());
    found.retain(|f| matches!(f.id, "p23" | "p24" | "p29"));
    found
}
