//! Standings and tie-breaks after FIDE Handbook C.07 (applied from 1 March
//! 2026). Article numbers refer to that text.

mod placing;
pub(crate) mod rating_tables;
mod scoring;
mod table;
mod tiebreak;
mod values;

use serde::Serialize;

use crate::{System, Tournament};
pub(crate) use rating_tables::rating_difference;
use placing::drawn_last_round;
use table::Table;

pub use scoring::{Lots, Ranking, Scoring};
pub use tiebreak::{Code, Modifier, TieBreakSpec};

/// How many tie-breaks a tournament may list.
pub const MAX_TIE_BREAKS: usize = 10;

#[derive(Debug, PartialEq, Serialize)]
pub struct Standing {
    pub rank: u32,
    pub number: u32,
    pub points: f64,
    /// One value per tie-break, in the order of `tie_break_list`.
    pub values: Vec<f64>,
    /// Level with a neighbour and no lot drawn for it.
    pub tied: bool,
}

/// How one round went into a tie-break.
#[derive(Debug, PartialEq, Serialize)]
pub struct Detail {
    pub round: u32,
    /// The opponent on the board; none for a bye.
    pub opponent: Option<u32>,
    /// The number that round offers: an opponent's score or rating, or points.
    pub base: f64,
    /// What it adds to the tie-break.
    pub value: f64,
    /// Left out by the modifier.
    pub cut: bool,
    /// The article that stood a dummy in for the opponent, or adjusted a score.
    pub rule: Option<&'static str>,
}

impl Tournament {
    /// What each player took from each finished round, in starting order.
    pub fn round_points(&self) -> Vec<Vec<f64>> {
        self.scored_histories().iter().map(|h| h.iter().map(|r| self.scoring.points(r)).collect()).collect()
    }

    /// The list as chosen, or the defaults of the system.
    pub fn chosen_tie_breaks(&self) -> Vec<TieBreakSpec> {
        use Code::*;
        match (&self.tie_breaks[..], self.system) {
            ([], _) if self.ranking.no_tie_breaks => Vec::new(),
            ([], System::Swiss) => vec![
                TieBreakSpec::with(BH, Modifier::C1),
                TieBreakSpec::new(BH),
                TieBreakSpec::new(SB),
                TieBreakSpec::new(WIN),
            ],
            ([], System::RoundRobin) => {
                vec![TieBreakSpec::new(DE), TieBreakSpec::new(SB), TieBreakSpec::new(WIN)]
            }
            (chosen, _) => chosen.to_vec(),
        }
    }

    /// Whether this one is left out because someone has no rating.
    fn unusable(&self, spec: &TieBreakSpec) -> bool {
        (spec.code.rated() && self.ranking.unrated.is_none() && self.players.iter().any(|p| p.rating.is_none()))
            || (spec.code.swiss_only() && self.system == System::RoundRobin)
            || spec.code.team()
    }

    /// The tie-breaks the standings are worked out with.
    pub fn tie_break_list(&self) -> Vec<TieBreakSpec> {
        self.chosen_tie_breaks().into_iter().filter(|s| !self.unusable(s)).collect()
    }

    /// Chosen, but not applied.
    pub fn dropped_tie_breaks(&self) -> Vec<TieBreakSpec> {
        self.chosen_tie_breaks().into_iter().filter(|s| self.unusable(s)).collect()
    }

    /// Keeps the list within its rules: ten at most and none twice.
    pub fn set_tie_breaks(&mut self, list: Vec<TieBreakSpec>) {
        let mut kept: Vec<TieBreakSpec> = Vec::new();
        for spec in list.into_iter().map(TieBreakSpec::normal) {
            if !kept.contains(&spec) && kept.len() < MAX_TIE_BREAKS {
                kept.push(spec);
            }
        }
        self.tie_breaks = kept;
    }

    pub fn standings(&self) -> Vec<Standing> {
        Table::new(self).standings()
    }

    /// The standings as they stood when round `rounds` had been played: nothing
    /// entered since counts, neither for a player nor for an opponent.
    pub fn standings_after(&self, rounds: u32) -> Vec<Standing> {
        if rounds as usize >= self.rounds.len() {
            return self.standings();
        }
        Table::new(&self.as_after(rounds)).standings()
    }

    fn as_after(&self, rounds: u32) -> Tournament {
        let mut then = self.clone();
        then.rounds.truncate(rounds as usize);
        for player in &mut then.players {
            if player.withdrawn_from_round.is_some_and(|from| from > rounds + 1) {
                player.withdrawn_from_round = None;
            }
        }
        then
    }

    /// Whether a player had not entered yet after `rounds` rounds.
    fn not_yet_in(&self, i: usize) -> bool {
        self.players[i].entered_at_round > self.rounds.len() as u32 + 1
    }

    /// The figures behind one number in the standings, round by round.
    pub fn explain(&self, number: u32, index: usize, rounds: u32) -> Vec<Detail> {
        let then;
        let tournament = if (rounds as usize) < self.rounds.len() {
            then = self.as_after(rounds);
            &then
        } else {
            self
        };
        let Some(spec) = tournament.tie_break_list().get(index).copied() else { return Vec::new() };
        let i = number as usize - 1;
        if i >= tournament.players.len() {
            return Vec::new();
        }
        match drawn_last_round(tournament).filter(|_| spec.code == Code::FB) {
            Some(drawn) => Table::new(&drawn).details(i, TieBreakSpec::with(Code::BH, spec.modifier)),
            None => Table::new(tournament).details(i, spec),
        }
    }

    /// Draws an order for every group the tie-breaks left level.
    pub fn draw_lots(&mut self, at: u64, seed: u64) {
        self.lots = None;
        let table = self.standings();
        let mut groups: Vec<Vec<u32>> = Vec::new();
        let mut i = 0;
        let order = self.tie_break_list();
        let matches = self.ranked_first();
        let mp = |number: u32| matches.get(number as usize - 1).copied();
        while i < table.len() {
            let mut j = i + 1;
            while j < table.len()
                && table[j].tied
                && table[j].points == table[i].points
                && mp(table[j].number) == mp(table[i].number)
                && table[j].values[..order.len()] == table[i].values[..]
            {
                j += 1;
            }
            if j - i > 1 {
                groups.push(table[i..j].iter().map(|s| s.number).collect());
            }
            i = j;
        }
        // xorshift64*: enough to draw lots, and the same on every platform.
        let mut state = seed | 1;
        let mut next = |below: usize| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as usize % below
        };
        for group in &mut groups {
            for k in (1..group.len()).rev() {
                group.swap(k, next(k + 1));
            }
        }
        self.lots = Some(Lots { at, round: self.finished_rounds(), groups });
    }

    fn finished_rounds(&self) -> u32 {
        self.rounds.iter().take_while(|r| r.boards.iter().all(|b| b.result.is_some())).count() as u32
    }

    pub fn undo_lots(&mut self) {
        self.lots = None;
    }
}
