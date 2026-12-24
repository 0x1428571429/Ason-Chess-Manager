//! Undo and redo, shared by the desktop app and the web demo. Kept in memory:
//! closing the program forgets it.

use serde::Serialize;

use crate::{publication, ByeType, GameResult, Tournament};

/// One thing a step did to an event, for the list of steps.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    /// A game's result; `round` and `board` count from 0.
    Result { round: usize, board: usize, was: Option<GameResult>, now: Option<GameResult> },
    /// Whether a player sits a round out; `round` counts from 1.
    Entry { number: u32, round: u32, was: Option<ByeType>, now: Option<ByeType> },
    /// A player withdrawn from this round on, or back in the event.
    Withdrawal { number: u32, from: Option<u32> },
    /// Players brought up to date from a rating list.
    Ratings { version: String, players: usize },
    Other,
}

/// What one step did, and whether it has been taken back.
#[derive(Debug, PartialEq, Serialize)]
pub struct Listed {
    pub undone: bool,
    pub items: Vec<Item>,
}

fn items(old: &Tournament, new: &Tournament) -> Vec<Item> {
    let mut found = Vec::new();
    if let Some(update) = new.rating_rules.updates.get(old.rating_rules.updates.len()) {
        return vec![Item::Ratings { version: update.version.clone(), players: update.players }];
    }
    if old.rounds.len() == new.rounds.len() {
        for (round, (a, b)) in old.rounds.iter().zip(&new.rounds).enumerate() {
            for (board, (a, b)) in a.boards.iter().zip(&b.boards).enumerate() {
                if (a.white, a.black) == (b.white, b.black) && a.result != b.result {
                    found.push(Item::Result { round, board, was: a.result, now: b.result });
                }
            }
        }
    }
    if found.is_empty() && old.players.len() == new.players.len() && old.rounds.len() == new.rounds.len() {
        for number in 1..=new.players.len() as u32 {
            let from = |t: &Tournament| t.players[number as usize - 1].withdrawn_from_round;
            if from(old) != from(new) {
                found.push(Item::Withdrawal { number, from: from(new) });
                continue;
            }
            for round in 1..=new.rounds_planned.max(new.rounds.len() as u32) {
                let (was, now) = (old.entry(number, round).map(|e| e.kind), new.entry(number, round).map(|e| e.kind));
                if was != now {
                    found.push(Item::Entry { number, round, was, now });
                }
            }
        }
    }
    if found.is_empty() {
        found.push(Item::Other);
    }
    found
}

const LIMIT: usize = 30;

enum Step {
    /// One tournament as it was, at its place in the list.
    One(usize, Box<Tournament>),
    /// The whole list, when tournaments were added or removed.
    All(Vec<Tournament>),
}

impl Step {
    /// Puts the list back and returns the step that would undo that.
    fn apply(self, all: &mut Vec<Tournament>) -> Step {
        match self {
            Step::One(index, mut old) => {
                keep_checks(&mut old, &all[index]);
                publication::keep(&mut old, &all[index]);
                Step::One(index, Box::new(std::mem::replace(&mut all[index], *old)))
            }
            Step::All(mut old) => {
                let names: Vec<usize> = old.iter().map(|t| old.iter().filter(|o| o.name == t.name).count()).collect();
                for (t, names) in old.iter_mut().zip(names) {
                    if let Some(now) = publication::find(t, names, all) {
                        publication::keep(t, now);
                    }
                }
                for t in &mut old {
                    if let Some(now) = all.iter().find(|now| now.name == t.name) {
                        keep_checks(t, now);
                    }
                }
                Step::All(std::mem::replace(all, old))
            }
        }
    }
}

/// Checks against the score sheets are not steps, so a step does not take them
/// back from a game it leaves as it was.
fn keep_checks(old: &mut Tournament, now: &Tournament) {
    for (old, now) in old.rounds.iter_mut().zip(&now.rounds) {
        // By who plays, not by place: a game can leave a round and move the rest.
        for old in &mut old.boards {
            let game = (old.white, old.black, old.result);
            if let Some(now) = now.boards.iter().find(|now| (now.white, now.black, now.result) == game) {
                old.verified = now.verified;
            }
        }
    }
}

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl History {
    pub const fn new() -> Self {
        History { undo: Vec::new(), redo: Vec::new() }
    }

    /// Notes a change that has been made; a change of nothing is not a step.
    pub fn record(&mut self, before: Vec<Tournament>, after: &[Tournament]) {
        let step = if before.len() == after.len() {
            let mut changed: Vec<usize> = (0..after.len()).filter(|&i| before[i] != after[i]).collect();
            match changed.len() {
                0 => return,
                1 => {
                    let index = changed.remove(0);
                    let mut before = before;
                    Step::One(index, Box::new(before.swap_remove(index)))
                }
                _ => Step::All(before),
            }
        } else {
            Step::All(before)
        };
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        self.redo.push(step.apply(all));
        true
    }

    pub fn redo(&mut self, all: &mut Vec<Tournament>) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        self.undo.push(step.apply(all));
        true
    }

    /// Registrations that arrived from phones are not the arbiter's to undo:
    /// they are added to every earlier and later state of their tournament.
    pub fn arrived(&mut self, name: &str, registrations: &[crate::Player]) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            let kept = match step {
                Step::One(_, t) => std::slice::from_mut(&mut **t),
                Step::All(all) => all.as_mut_slice(),
            };
            if let Some(t) = kept.iter_mut().find(|t| t.name == name) {
                t.registrations.extend_from_slice(registrations);
            }
        }
    }

    /// The steps that touched one event, the latest first: those taken back,
    /// then those in force.
    pub fn list(&self, all: &[Tournament], index: usize) -> Vec<Listed> {
        let Some(now) = all.get(index) else { return Vec::new() };
        let held = |step: &Step| match step {
            Step::One(at, t) => (*at == index).then(|| (**t).clone()),
            Step::All(list) => list.iter().find(|t| t.name == now.name).cloned(),
        };
        let mut taken = Vec::new();
        let mut at = now.clone();
        for step in self.redo.iter().rev() {
            let Some(next) = held(step) else { continue };
            if next != at {
                taken.push(Listed { undone: true, items: items(&at, &next) });
            }
            at = next;
        }
        taken.reverse();
        let mut at = now.clone();
        for step in self.undo.iter().rev() {
            let Some(before) = held(step) else { continue };
            if before != at {
                taken.push(Listed { undone: false, items: items(&before, &at) });
            }
            at = before;
        }
        taken
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Player, System};

    fn change(history: &mut History, all: &mut Vec<Tournament>, apply: impl FnOnce(&mut Vec<Tournament>)) {
        let before = all.clone();
        apply(all);
        history.record(before, all);
    }

    #[test]
    fn steps_go_back_and_forth_and_a_new_change_ends_redo() {
        let (mut history, mut all) = (History::new(), vec![Tournament::new("A", System::Swiss, 3)]);
        change(&mut history, &mut all, |all| all[0].add_text("Ann").unwrap());
        change(&mut history, &mut all, |all| all.push(Tournament::new("B", System::Swiss, 3)));
        change(&mut history, &mut all, |all| {
            all.remove(0);
        });
        assert!(history.undo(&mut all));
        assert_eq!(all.len(), 2);
        assert!(history.undo(&mut all) && history.undo(&mut all));
        assert!(all.len() == 1 && all[0].players.is_empty());
        assert!(!history.undo(&mut all));
        assert!(history.redo(&mut all));
        assert_eq!(all[0].players.len(), 1);
        change(&mut history, &mut all, |all| all[0].add_text("Bo").unwrap());
        assert!(!history.redo(&mut all));
        change(&mut history, &mut all, |_| {});
        assert!(history.undo(&mut all));
        assert_eq!(all[0].players.len(), 1);
    }

    #[test]
    fn undo_keeps_what_arrived_from_phones() {
        let (mut history, mut all) = (History::new(), vec![Tournament::new("A", System::Swiss, 3)]);
        change(&mut history, &mut all, |all| all[0].add_text("Ann").unwrap());
        all[0].registrations.push(Player::named("Cy", None));
        history.arrived("A", &all[0].registrations.clone());
        assert!(history.undo(&mut all));
        assert!(all[0].players.is_empty());
        assert_eq!(all[0].registrations.len(), 1);
    }

    #[test]
    fn s02_tf2_undo_keeps_the_checks_on_games_that_had_moved() {
        let mut t = Tournament::new("T", System::Swiss, 9);
        t.add_players((0..11).map(|i| Player::named(&format!("P{i:02}"), Some(2200 - i * 20))).collect()).unwrap();
        t.pair_next_round().unwrap();
        let first = t.rounds[0].boards[0].white;
        let mut all = vec![t];
        let mut history = History::new();
        change(&mut history, &mut all, |all| {
            all[0].leave_paired_round(first, crate::ByeType::Zero, true, crate::Repair::Board, false).unwrap();
        });
        // Entered and checked after the board had gone.
        for board in 0..all[0].rounds[0].boards.len() {
            all[0].set_result(0, board, Some(crate::GameResult::Draw)).unwrap();
            all[0].verify_result(0, board, true).unwrap();
        }
        let checked = all[0].rounds[0].boards.clone();
        let mut back = all[0].clone();
        back.rounds[0].boards.insert(0, crate::Board { white: first, black: 11, result: None, manual: false, verified: None });
        for board in &mut back.rounds[0].boards {
            board.verified = None;
        }
        keep_checks(&mut back, &all[0]);
        assert_eq!(back.rounds[0].boards[1..], checked[..]);
    }
}
