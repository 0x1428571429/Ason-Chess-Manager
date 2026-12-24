//! Carrying out one of the arbiter's changes, on a round or on what is preset
//! for the next.

use super::{seat_at, table_count, Action, Op, Preset};
use crate::{Board, Bye, ByeType, Error, Round, Source, System, Tournament};

impl Tournament {
    /// White for whoever had it less often, else the other colour than last.
    fn colours_for(&self, round: u32, a: u32, b: u32) -> (u32, u32) {
        let colours = self.colours_before(round);
        let balance = |n: u32| colours[n as usize - 1].iter().map(|&w| if w { 1 } else { -1 }).sum::<i32>();
        let last = |n: u32| colours[n as usize - 1].last().copied();
        let (x, y) = (balance(a), balance(b));
        // The colour limits (C.04.1) come before the suggestion of article 8.
        let barred = |n: u32, white: bool| {
            let had = &colours[n as usize - 1];
            (balance(n) + if white { 1 } else { -1 }).abs() > 2
                || had.len() >= 2 && had[had.len() - 2..].iter().all(|&w| w == white)
        };
        let a_first = u8::from(barred(a, true)) + u8::from(barred(b, false));
        let b_first = u8::from(barred(b, true)) + u8::from(barred(a, false));
        let b_white = if a_first != b_first {
            b_first < a_first
        } else if x != y {
            y < x
        } else {
            match (last(a), last(b)) {
                (Some(true), other) => other != Some(true),
                (None, Some(false)) => true,
                _ => false,
            }
        };
        if b_white { (b, a) } else { (a, b) }
    }

    /// Carries out `op` on a copy of round `round`, without asking anything.
    pub(super) fn apply(&mut self, round: u32, op: &Op) -> Result<(Action, Vec<u32>, u32), Error> {
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        if self.system != System::Swiss && !matches!(op, Op::Flip { .. } | Op::Move { .. } | Op::Number { .. }) {
            return Err(Error::SwissOnly);
        }
        if round == self.rounds.len() as u32 + 1 {
            return self.apply_preset(round, op);
        }
        if round == 0 || round != self.rounds.len() as u32 {
            return Err(Error::LaterRounds);
        }
        let waiting = self.waiting(round);
        let index = round as usize - 1;
        let mut this = self.rounds[index].clone();
        let played = |this: &Round, numbers: &[u32]| {
            this.boards.iter().any(|b| b.result.is_some() && numbers.iter().any(|&n| n == b.white || n == b.black))
        };
        let table = |this: &Round, n: u32| this.boards.iter().position(|b| b.white == n || b.black == n).map_or(0, |i| this.board_number(i));
        let tables = |this: &Round| (0..this.boards.len()).map(|i| (this.board_number(i), this.boards[i].clone())).collect::<Vec<_>>();
        // A late entry's place-holder bye goes once they have a game.
        let unwait = |this: &mut Round, n: u32| this.byes.retain(|b| b.player != n || !matches!(b.source, Source::LateEntry | Source::Pairing) && b.kind != ByeType::Pairing);
        let done = match *op {
            Op::Swap { a, b } => {
                let seated = |n: u32| this.boards.iter().any(|x| x.white == n || x.black == n) || this.byes.iter().any(|x| x.player == n && x.kind == ByeType::Pairing);
                let known = |n: u32| seated(n) || waiting.contains(&n);
                if a == b || !known(a) || !known(b) || (!seated(a) && !seated(b)) {
                    return Err(Error::NoSuchEntry);
                }
                if played(&this, &[a, b]) {
                    return Err(Error::HasResult);
                }
                let at = Some(table(&this, a)).filter(|&n| n > 0).unwrap_or_else(|| table(&this, b));
                for n in [a, b] {
                    if waiting.contains(&n) {
                        this.byes.retain(|x| x.player != n);
                    }
                }
                let swap = |n: &mut u32| {
                    let hit = *n == a || *n == b;
                    if hit {
                        *n = a + b - *n;
                    }
                    hit
                };
                for board in &mut this.boards {
                    let white = swap(&mut board.white);
                    let black = swap(&mut board.black);
                    board.manual |= white || black;
                }
                for bye in &mut this.byes {
                    swap(&mut bye.player);
                }
                (Action::Swap, vec![a, b], at)
            }
            Op::Flip { board } => {
                let at = this.board_number(board);
                let b = this.boards.get_mut(board).ok_or(Error::NoSuchEntry)?;
                if b.result.is_some() {
                    return Err(Error::HasResult);
                }
                std::mem::swap(&mut b.white, &mut b.black);
                b.manual = true;
                let players = vec![b.white, b.black];
                (Action::Flip, players, at)
            }
            Op::Unpair { board } => {
                let at = this.board_number(board);
                let b = this.boards.get(board).ok_or(Error::NoSuchEntry)?.clone();
                if b.result.is_some() {
                    return Err(Error::HasResult);
                }
                this.boards.remove(board);
                this.vacated.push(at);
                if let Some(p) = self.desk.presets.get_mut(&round) {
                    p.boards.retain(|&(w, k)| (w, k) != (b.white, b.black));
                }
                (Action::Unpair, vec![b.white, b.black], at)
            }
            Op::Pair { a, b } => {
                let lone = |n: u32| waiting.contains(&n) || this.byes.iter().any(|x| x.player == n && x.kind == ByeType::Pairing);
                if a == b || !lone(a) || !lone(b) {
                    return Err(Error::NoSuchEntry);
                }
                let (white, black) = self.colours_for(round, a, b);
                for n in [a, b] {
                    unwait(&mut this, n);
                }
                let at = table_count(&this) + 1;
                this.vacated.retain(|&v| v < at);
                this.boards.push(Board { white, black, result: None, manual: true, verified: None });
                (Action::Pair, vec![a, b], at)
            }
            Op::Bye { player } => {
                if !waiting.contains(&player) {
                    return Err(Error::NoSuchEntry);
                }
                this.byes.retain(|b| b.player != player);
                this.byes.push(Bye { player, kind: ByeType::Pairing, source: Source::Arbiter, note: String::new() });
                (Action::Bye, vec![player], 0)
            }
            Op::PairWaiting => {
                if waiting.len() < 2 {
                    return Err(Error::TooFewPlayers);
                }
                let mut players = Vec::new();
                for two in waiting.chunks_exact(2) {
                    let (white, black) = self.colours_for(round, two[0], two[1]);
                    for &n in two {
                        unwait(&mut this, n);
                    }
                    let at = table_count(&this) + 1;
                    this.vacated.retain(|&v| v < at);
                    this.boards.push(Board { white, black, result: None, manual: true, verified: None });
                    players.extend(two);
                }
                (Action::Pair, players, 0)
            }
            Op::Move { board, down } => {
                let other = if down { board + 1 } else { board.checked_sub(1).ok_or(Error::NoSuchEntry)? };
                if board >= this.boards.len() || other >= this.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                let at = this.board_number(board);
                this.boards.swap(board, other);
                let b = this.boards[other].clone();
                (Action::MoveBoard, vec![b.white, b.black], at)
            }
            Op::Number { board, number } => {
                if board >= this.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                if number == 0 || number > table_count(&this) {
                    return Err(Error::BadTable);
                }
                let at = this.board_number(board);
                let mut all = tables(&this);
                if let Some(other) = all.iter().position(|t| t.0 == number) {
                    all[other].0 = at;
                }
                all[board].0 = number;
                let b = all[board].1.clone();
                seat_at(&mut this, all);
                (Action::SetBoard, vec![b.white, b.black], at)
            }
            Op::Resort => {
                self.order_tables(&mut this);
                (Action::Resort, Vec::new(), 0)
            }
        };
        // A late entry who now has a game came in with this round.
        for board in &this.boards {
            for n in [board.white, board.black] {
                let player = &mut self.players[n as usize - 1];
                player.entered_at_round = player.entered_at_round.min(round);
            }
        }
        self.rounds[index] = this;
        Ok(done)
    }

    /// The same, on the round still to be paired.
    fn apply_preset(&mut self, round: u32, op: &Op) -> Result<(Action, Vec<u32>, u32), Error> {
        if round > self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        self.ready_to_pair()?;
        let waiting = self.waiting(round);
        let mut preset = self.desk.presets.get(&round).cloned().unwrap_or_default();
        let done = match *op {
            Op::Pair { a, b } => {
                if a == b || !waiting.contains(&a) || !waiting.contains(&b) {
                    return Err(Error::NoSuchEntry);
                }
                preset.boards.push(self.colours_for(round, a, b));
                (Action::Pair, vec![a, b], preset.boards.len() as u32)
            }
            Op::Bye { player } => {
                if !waiting.contains(&player) {
                    return Err(Error::NoSuchEntry);
                }
                preset.byes.push(player);
                (Action::Bye, vec![player], 0)
            }
            Op::Flip { board } => {
                let b = preset.boards.get_mut(board).ok_or(Error::NoSuchEntry)?;
                *b = (b.1, b.0);
                (Action::Flip, vec![b.0, b.1], board as u32 + 1)
            }
            Op::Unpair { board } => {
                if board >= preset.boards.len() {
                    return Err(Error::NoSuchEntry);
                }
                let (w, b) = preset.boards.remove(board);
                (Action::Unpair, vec![w, b], board as u32 + 1)
            }
            Op::Swap { a, b } => {
                let known = |n: u32| waiting.contains(&n) || preset.has(n);
                if a == b || !known(a) || !known(b) {
                    return Err(Error::NoSuchEntry);
                }
                let swap = |n: &mut u32| {
                    if *n == a || *n == b {
                        *n = a + b - *n;
                    }
                };
                for board in &mut preset.boards {
                    swap(&mut board.0);
                    swap(&mut board.1);
                }
                preset.byes.iter_mut().for_each(swap);
                (Action::Swap, vec![a, b], 0)
            }
            _ => return Err(Error::NoSuchEntry),
        };
        if preset == Preset::default() {
            self.desk.presets.remove(&round);
        } else {
            self.desk.presets.insert(round, preset);
        }
        Ok(done)
    }
}
