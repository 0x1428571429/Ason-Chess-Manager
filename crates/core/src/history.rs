//! Undo and redo, shared by the desktop app and the web demo. Kept in memory:
//! closing the program forgets it.

use crate::Tournament;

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
                Step::One(index, Box::new(std::mem::replace(&mut all[index], *old)))
            }
            Step::All(mut old) => {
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
        for (old, now) in old.boards.iter_mut().zip(&now.boards) {
            if (old.white, old.black, old.result) == (now.white, now.black, now.result) {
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
}
