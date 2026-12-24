//! Going anywhere in the steps: seeing an event as it was after one of them,
//! taking it back there, or taking back one step alone.

use serde::Serialize;

use super::{apply, key, play, Change, Delta, History, Item, Seg};
use crate::{Exception, Tournament};

/// What stands in the way of taking back one step alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Warning {
    /// Someone changed the same thing later.
    LaterChanged { seq: u64, at: u64, who: String, now: Item, was: Item },
    /// This round was paired on what the step did; `round` from 1.
    Paired { round: u32 },
    /// A pairing whose games have results cannot be taken back by itself.
    Entered { round: u32, results: usize },
}

impl History {
    /// The event as it was after step `seq`, or before it.
    pub fn state_at(&self, all: &[Tournament], index: usize, seq: u64, before: bool) -> Option<Tournament> {
        let now = all.get(index)?;
        let step = self.step(seq)?;
        let id = key(now).to_owned();
        let target = self.path(if before { step.parent } else { seq });
        let held = self.path(self.head);
        let common = held.iter().zip(&target).take_while(|(a, b)| a == b).count();
        let mut one = vec![now.clone()];
        let mut value = serde_json::to_value(now).ok()?;
        // Whole events come and go only at the ends of the way; in between it is
        // one value that changes, which is what keeps a long way short.
        let mut walk = |seq: &u64, forward: bool| {
            for delta in &self.step(*seq).map(|s| &s.deltas).into_iter().flatten().collect::<Vec<_>>() {
                if let Delta::Changed { id: of, changes } = delta {
                    if *of == id {
                        apply(&mut value, changes, forward);
                    }
                }
            }
        };
        held[common..].iter().rev().for_each(|s| walk(s, false));
        target[common..].iter().for_each(|s| walk(s, true));
        one[0] = serde_json::from_value(value).ok()?;
        one.pop()
    }

    /// How many steps of this event going there takes back, and the rounds
    /// whose pairing is among them.
    pub fn withdrawn(&self, all: &[Tournament], index: usize, seq: u64, before: bool) -> (usize, Vec<u32>) {
        let (Some(now), Some(step)) = (all.get(index), self.step(seq)) else { return (0, Vec::new()) };
        let id = key(now);
        let kept: std::collections::HashSet<u64> = self.path(if before { step.parent } else { seq }).into_iter().collect();
        let gone: Vec<_> = self
            .path(self.head)
            .into_iter()
            .filter(|s| !kept.contains(s))
            .filter_map(|s| self.step(s))
            .filter(|s| s.touches(id))
            .collect();
        let rounds = gone
            .iter()
            .flat_map(|s| s.items_of(id))
            .filter_map(|item| match item {
                Item::Paired { round, .. } => Some(*round),
                _ => None,
            })
            .collect();
        (gone.len(), rounds)
    }

    /// Takes one event to where it was after (or before) a step. It is a step
    /// of its own: one undo brings everything back.
    pub fn go_to(&mut self, all: &mut Vec<Tournament>, index: usize, seq: u64, before: bool) -> bool {
        let Some(target) = self.state_at(all, index, seq, before) else { return false };
        let (steps, _) = self.withdrawn(all, index, seq, before);
        let was = all.clone();
        all[index] = target;
        self.record_as(was, all, Some(Item::Returned { seq, before, steps })).is_some()
    }

    /// What taking back step `seq` alone would run into.
    pub fn warnings(&self, all: &[Tournament], index: usize, seq: u64) -> Vec<Warning> {
        let (Some(now), Some(step)) = (all.get(index), self.step(seq)) else { return Vec::new() };
        let id = key(now);
        let changes: Vec<&Change> = changes_of(&step.deltas, id).collect();
        let mut out = Vec::new();
        for item in step.items_of(id) {
            match item {
                Item::Paired { round, .. } => {
                    let results = now.rounds.get(*round as usize - 1).map_or(0, |r| r.boards.iter().filter(|b| b.result.is_some()).count());
                    if results > 0 {
                        out.push(Warning::Entered { round: *round, results });
                    } else if now.rounds.len() as u32 > *round {
                        out.push(Warning::Paired { round: *round + 1 });
                    }
                }
                Item::Result { .. } | Item::Entry { .. } | Item::Withdrawal { .. } | Item::Player { .. } => {
                    let of = item.round();
                    if of > 0 && now.rounds.len() as u32 > of {
                        out.push(Warning::Paired { round: of + 1 });
                    }
                }
                _ => {}
            }
        }
        let path = self.path(self.head);
        let after = path.iter().skip_while(|&&s| s != seq).skip(1);
        let later = after.filter_map(|&s| self.step(s)).filter(|s| changes_of(&s.deltas, id).any(|c| changes.iter().any(|mine| mine.overlaps(c)))).last();
        if let Some(later) = later {
            let was = step.items_of(id).next().cloned().unwrap_or(Item::Other);
            let same = |a: &Item| match (a, &was) {
                (Item::Result { round, board, .. }, Item::Result { round: r, board: b, .. }) => round == r && board == b,
                _ => true,
            };
            let item = later.items_of(id).find(|i| same(i)).cloned().unwrap_or(Item::Other);
            out.push(Warning::LaterChanged { seq: later.seq, at: later.stamp.at, who: later.stamp.who.clone(), now: item, was });
        }
        out
    }

    /// Takes back one step and leaves the ones after it; the step must be in
    /// force. A round already paired on it is noted as departing from the rules.
    pub fn revert(&mut self, all: &mut Vec<Tournament>, index: usize, seq: u64) -> bool {
        let warnings = self.warnings(all, index, seq);
        if warnings.iter().any(|w| matches!(w, Warning::Entered { .. })) || !self.path(self.head).contains(&seq) {
            return false;
        }
        let (Some(id), Some(step)) = (all.get(index).map(|t| key(t).to_owned()), self.step(seq)) else { return false };
        let inner: Vec<Item> = step.items_of(&id).cloned().collect();
        let mine: Vec<Delta> = step.deltas.iter().filter(|d| d.id() == id && matches!(d, Delta::Changed { .. })).cloned().collect();
        if mine.is_empty() {
            return false;
        }
        let was = all.clone();
        play(all, &mine, false);
        if !all[index].consistent() {
            *all = was;
            return false;
        }
        for warning in &warnings {
            if let Warning::Paired { round } = warning {
                let player = players_of(&mine).unwrap_or_else(|| {
                    inner.iter().find_map(|i| match i {
                        Item::Result { round, board, .. } => all[index].rounds.get(*round)?.boards.get(*board).map(|b| b.white),
                        Item::Entry { number, .. } | Item::Player { number, .. } => Some(*number),
                        _ => None,
                    }).unwrap_or(0)
                });
                all[index].exceptions.push(Exception { player, round: *round, rule: crate::Error::LaterRounds });
            }
        }
        self.record_as(was, all, Some(Item::Reverted { inner })).is_some()
    }
}

fn changes_of<'a>(deltas: &'a [Delta], id: &'a str) -> impl Iterator<Item = &'a Change> {
    deltas
        .iter()
        .filter_map(move |d| match d {
            Delta::Changed { id: of, changes } if of == id => Some(changes),
            _ => None,
        })
        .flatten()
}

/// The first player a change names by place.
fn players_of(deltas: &[Delta]) -> Option<u32> {
    deltas.iter().find_map(|d| match d {
        Delta::Changed { changes, .. } => changes.iter().find_map(|c| match c.path() {
            [Seg::Key(list), Seg::Index(i), ..] if list == "players" => Some(*i as u32 + 1),
            _ => None,
        }),
        _ => None,
    })
}
