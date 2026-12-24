//! What is wrong with a board or a round: the marks and who is still waiting.

use std::collections::{BTreeMap, BTreeSet};

use super::{Arrangement, Mark};
use crate::{Board, ByeType, GameResult, Source, System, Tournament};

impl Tournament {
    /// The colours each had in the games played before `round`.
    pub(super) fn colours_before(&self, round: u32) -> Vec<Vec<bool>> {
        let mut colours = vec![Vec::new(); self.players.len()];
        for board in self.rounds.iter().take(round as usize - 1).flat_map(|r| &r.boards) {
            if board.result.is_some_and(GameResult::forfeit) {
                continue;
            }
            colours[board.white as usize - 1].push(true);
            colours[board.black as usize - 1].push(false);
        }
        colours
    }

    pub(super) fn had_bye(&self, round: u32, number: u32) -> bool {
        self.rounds.iter().take(round as usize - 1).any(|r| {
            r.byes.iter().any(|b| b.player == number && b.kind == ByeType::Pairing)
                || r.boards.iter().any(|g| {
                    (g.white == number && g.result == Some(GameResult::WhiteForfeitWin))
                        || (g.black == number && g.result == Some(GameResult::BlackForfeitWin))
                })
        })
    }

    pub fn arrangement(&self) -> Arrangement {
        let paired = self.rounds.len() as u32;
        let next = paired + 1;
        let more = next <= self.rounds_planned;
        Arrangement {
            marks: self.board_marks(paired),
            waiting: self.waiting(paired),
            next_waiting: if more { self.waiting(next) } else { Vec::new() },
            clubs_over: self.protect_club && self.system == System::Swiss && more && !self.clubs_apart(next),
        }
    }

    /// The marks of every board of a paired round, in the order of the list.
    pub fn board_marks(&self, round: u32) -> Vec<Vec<Mark>> {
        let Some(this) = (round as usize).checked_sub(1).and_then(|i| self.rounds.get(i)) else { return Vec::new() };
        let marker = self.marker(round);
        this.boards.iter().map(|b| marker.marks(b)).collect()
    }

    pub(super) fn marker(&self, round: u32) -> Marker<'_> {
        let mut met = BTreeMap::new();
        for (r, earlier) in (1..round).zip(&self.rounds) {
            for g in earlier.boards.iter().filter(|g| !g.result.is_some_and(GameResult::forfeit)) {
                met.insert((g.white.min(g.black), g.white.max(g.black)), r);
            }
        }
        let mut forbidden = BTreeSet::new();
        for group in self.kept_apart(round) {
            for (i, &a) in group.iter().enumerate() {
                for &b in &group[i + 1..] {
                    forbidden.insert((a.min(b), a.max(b)));
                }
            }
        }
        let engine = self.desk.engine.get(&round).map(|e| e.iter().copied().collect());
        Marker { t: self, round, met, forbidden, colours: self.colours_before(round), engine }
    }

    /// Who is to play `round` and has neither a game nor a bye. In the round
    /// being played a late entry still waits for one.
    pub fn waiting(&self, round: u32) -> Vec<u32> {
        if self.system != System::Swiss || round == 0 {
            return Vec::new();
        }
        let numbers = 1..=self.players.len() as u32;
        match self.rounds.get(round as usize - 1) {
            Some(this) => {
                let seated: BTreeSet<u32> = this.boards.iter().flat_map(|b| [b.white, b.black])
                    .chain(this.byes.iter().filter(|b| b.source != Source::LateEntry || round < self.paired()).map(|b| b.player))
                    .collect();
                numbers.filter(|n| !seated.contains(n)).collect()
            }
            None => {
                let preset = self.desk.presets.get(&round);
                numbers.filter(|&n| !preset.is_some_and(|p| p.has(n)) && self.absence(n).is_none()).collect()
            }
        }
    }
}

/// What the marks of one round are read from, gathered once.
pub(super) struct Marker<'a> {
    t: &'a Tournament,
    round: u32,
    met: BTreeMap<(u32, u32), u32>,
    forbidden: BTreeSet<(u32, u32)>,
    colours: Vec<Vec<bool>>,
    pub(super) engine: Option<BTreeSet<(u32, u32)>>,
}

impl Marker<'_> {
    pub(super) fn marks(&self, board: &Board) -> Vec<Mark> {
        let (white, black) = (board.white, board.black);
        let key = (white.min(black), white.max(black));
        let off = self.engine.as_ref().filter(|e| !e.contains(&(white, black)));
        let mut marks = Vec::new();
        if let Some(&round) = self.met.get(&key) {
            marks.push(Mark::Met { a: white, b: black, round });
        }
        // The engine may break the colour limits for the leaders at the end
        // (C.04.3); what it paired is not marked.
        if off.is_some() || self.engine.is_none() && board.manual {
            for (player, as_white) in [(white, true), (black, false)] {
                let had = &self.colours[player as usize - 1];
                let balance: i32 = had.iter().map(|&w| if w { 1 } else { -1 }).sum::<i32>() + if as_white { 1 } else { -1 };
                let run = had.len() >= 2 && had[had.len() - 2..].iter().all(|&w| w == as_white);
                if run || balance.abs() > 2 {
                    marks.push(Mark::Colour { player, white: as_white, run });
                }
            }
        }
        if self.forbidden.contains(&key) {
            marks.push(Mark::Forbidden { a: white, b: black });
        }
        if let Some(engine) = off {
            let of = |n: u32| engine.iter().find(|p| p.0 == n || p.1 == n).copied();
            if let Some((white, black)) = of(white).or_else(|| of(black)) {
                marks.push(Mark::Engine { white, black });
            }
        }
        let club = &self.t.players[white as usize - 1].club;
        if self.t.clubs_apart(self.round) && !club.is_empty() && *club == self.t.players[black as usize - 1].club {
            marks.push(Mark::Club { club: club.clone() });
        }
        if board.manual {
            marks.push(Mark::Manual);
        }
        marks
    }
}
