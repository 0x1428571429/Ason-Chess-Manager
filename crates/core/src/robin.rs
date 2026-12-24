//! Round robins (C.05): the Berger timetable, further cycles, the swap of the
//! last two rounds of the first cycle, and the draw of lots (S16).

use crate::numbers::lot;
use crate::pairing::berger_round;
use crate::{Board, Bye, ByeType, Error, GameResult, Round, Source, System, Tournament};

impl Tournament {
    pub fn round_robin_length(&self) -> u32 {
        let players = self.players.len() as u32;
        (players.saturating_sub(1) + players % 2) * self.cycles.max(1)
    }

    /// The two rounds of the first cycle that change places, counted from 1.
    pub fn swapped_rounds(&self) -> Option<(u32, u32)> {
        let entrants = self.teams.as_deref().map_or(self.players.len(), |e| e.teams.len()) as u32;
        let cycle = (entrants + entrants % 2).saturating_sub(1);
        (self.swap_last && self.system == System::RoundRobin && self.cycles >= 2 && cycle >= 3).then(|| (cycle - 1, cycle))
    }

    /// The cycle and the Berger round that round `index`, from 0, plays.
    pub(crate) fn berger_step(&self, entrants: u32, index: u32) -> (u32, u32) {
        let length = entrants - 1 + entrants % 2;
        let (cycle, step) = (index / length, index % length);
        match self.swapped_rounds() {
            Some((a, b)) if cycle == 0 && step + 1 == a => (cycle, b - 1),
            Some((a, b)) if cycle == 0 && step + 1 == b => (cycle, a - 1),
            _ => (cycle, step),
        }
    }

    pub(crate) fn round_robin_round(&self) -> Round {
        let players = self.players.len() as u32;
        let (cycle, step) = self.berger_step(players, self.rounds.len() as u32);
        let mut round = Round::default();
        for (white, black) in berger_round(players, step) {
            let Some(black) = black else {
                round.byes.push(Bye { player: white, kind: ByeType::Pairing, source: Source::Pairing, note: String::new() });
                continue;
            };
            // Every second cycle swaps the colours.
            let (white, black) = if cycle % 2 == 0 { (white, black) } else { (black, white) };
            let gone = |n: u32| self.absence(n).is_some();
            let result = match (gone(white), gone(black)) {
                (false, false) => None,
                (false, true) => Some(GameResult::WhiteForfeitWin),
                (true, false) => Some(GameResult::BlackForfeitWin),
                (true, true) => Some(GameResult::DoubleForfeit),
            };
            round.boards.push(Board { white, black, result, manual: false, verified: None });
        }
        round
    }


    /// Turns the swap of the first cycle's last two rounds on or off. The
    /// timetable is fixed once a round has been paired.
    pub fn set_swap_last(&mut self, on: bool) -> Result<(), Error> {
        if !self.rounds.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        self.swap_last = on;
        Ok(())
    }

    /// Gives each player the number drawn: `numbers[i]` for the player now
    /// numbered `i + 1`, or lots from `seed` when `numbers` is empty.
    pub fn draw_numbers(&mut self, numbers: &[u32], seed: u32) -> Result<(), Error> {
        if !self.rounds.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        let count = self.players.len() as u32;
        let mut order: Vec<u32> = (1..=count).collect();
        if numbers.is_empty() {
            order.sort_by_key(|&n| lot(seed, &self.players[n as usize - 1]));
            self.numbering.seed = seed;
        } else {
            let mut seen: Vec<u32> = numbers.to_vec();
            seen.sort_unstable();
            if seen != order {
                return Err(Error::BadDraw);
            }
            order.sort_by_key(|&n| numbers[n as usize - 1]);
        }
        self.reorder(&order);
        // Drawn numbers stay, whatever the list is later sorted by.
        for (player, at) in self.players.iter_mut().zip(1..) {
            player.manual_order = Some(at);
        }
        Ok(())
    }
}
