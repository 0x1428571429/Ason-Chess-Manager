//! Pairing the rounds: Swiss through the engine, round robin by the Berger
//! tables, or by the arbiter's hand.

use op_pairing::{ByeKind, Color, Constraints, Float, Strength};

use crate::{engine, Board, Bye, ByeType, Check, Error, GameResult, Round, Source, System, Tournament, PAIRING_RULES};

pub(crate) struct EngineInput {
    pub history: Vec<Vec<op_pairing::Round>>,
    pub constraints: Constraints,
    pub planned: u32,
    pub first: Color,
}

impl Tournament {
    fn unfinished(&self) -> bool {
        self.rounds.iter().flat_map(|r| &r.boards).any(|b| b.result.is_none())
    }

    /// Every game needs a result. An adjourned one counts as a draw for the
    /// very next pairing only.
    pub(crate) fn ready_to_pair(&self) -> Result<(), Error> {
        if self.unfinished() {
            return Err(Error::MissingResults);
        }
        let older = &self.rounds[..self.rounds.len().saturating_sub(1)];
        if older.iter().flat_map(|r| &r.boards).any(|b| b.result == Some(GameResult::Adjourned)) {
            return Err(Error::Adjourned);
        }
        Ok(())
    }

    pub fn adjourned(&self) -> bool {
        self.rounds.iter().flat_map(|r| &r.boards).any(|b| b.result == Some(GameResult::Adjourned))
    }

    pub fn pair_next_round(&mut self) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        if self.teams.is_some() {
            return self.pair_team_round();
        }
        if self.knockout.is_some() {
            return self.pair_knockout_round();
        }
        if self.players.len() < 2 {
            return Err(Error::TooFewPlayers);
        }
        if self.system == System::Swiss && self.rounds.last().is_some_and(|r| r.partial) {
            self.pair_rest()?;
            // What the first part recorded is replaced by the whole round.
            let number = self.rounds.len() as u32;
            self.desk.engine.remove(&number);
            self.note_trace();
            return Ok(());
        }
        self.ready_to_pair()?;
        if self.system == System::RoundRobin {
            self.rounds_planned = self.round_robin_length();
        }
        if self.rounds.len() as u32 >= self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        if self.rounds.is_empty() {
            self.accelerated_group = self.desk.group_a.unwrap_or_else(|| self.default_group());
            if self.system == System::Swiss {
                self.pairing_rules = PAIRING_RULES.to_owned();
            }
        }
        let asked: Vec<_> = self.players.iter().map(|p| (p.requested.clone(), p.request_notes.clone())).collect();
        self.bench_unseen();
        let round = match self.system {
            System::RoundRobin => self.round_robin_round(),
            System::Swiss => {
                let round = self.pair_top();
                // Not having checked in is asked again if this round is undone.
                self.players.iter_mut().zip(asked).for_each(|(p, (asked, notes))| (p.requested, p.request_notes) = (asked, notes));
                round?
            }
        };
        self.rounds.push(round);
        self.note_forbidding();
        self.note_trace();
        self.add_second_game();
        Ok(())
    }

    /// The arbiter's own round, used when the engine finds no pairing or the
    /// regulations call for something else. Every player still in the event
    /// sits at exactly one board or has exactly one bye.
    pub fn pair_by_hand(&mut self, boards: &[(u32, u32)], byes: &[(u32, ByeType)]) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        self.ready_to_pair()?;
        if self.knockout.is_some() {
            return Err(Error::SwissOnly);
        }
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        if self.system == System::RoundRobin || self.rounds.len() as u32 >= self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        let mut seats = vec![0u32; self.players.len()];
        for &number in boards.iter().flat_map(|(w, b)| [w, b]).chain(byes.iter().map(|(n, _)| n)) {
            *(number as usize).checked_sub(1).and_then(|i| seats.get_mut(i)).ok_or(Error::BadRound)? += 1;
        }
        let mut round = Round::default();
        for (number, &seated) in (1..).zip(&seats) {
            match (seated, self.absence(number)) {
                (1, _) => {}
                (0, Some(bye)) => round.byes.push(bye),
                _ => return Err(Error::BadRound),
            }
        }
        round.boards = boards.iter().map(|&(white, black)| Board { white, black, result: None, manual: true, verified: None }).collect();
        round.byes.extend(byes.iter().map(|&(player, kind)| {
            let source = if kind == ByeType::Pairing { Source::Pairing } else { Source::Arbiter };
            Bye { player, kind, source, note: String::new() }
        }));
        self.rounds.push(round);
        self.add_second_game();
        Ok(())
    }

    /// Removes the last round so it can be paired again. What was entered for
    /// the players in it, absences and byes, is kept for the next pairing
    /// (S02 R03); games, results and the allocated bye go.
    pub fn delete_last_round(&mut self) {
        // The two games of a match go together.
        if self.two_games && self.rounds.len() % 2 == 0 {
            self.delete_one_round();
        }
        self.delete_one_round();
        let paired = self.rounds.len() as u32;
        if let Some(k) = self.knockout.as_deref_mut() {
            k.stages.retain(|s| s.first < paired);
        }
    }

    fn delete_one_round(&mut self) {
        let round = self.paired();
        let Some(popped) = self.rounds.pop() else { return };
        self.desk.forget_round(round);
        if let Some(event) = self.teams.as_deref_mut() {
            event.matches.truncate(self.rounds.len());
            event.lineups.retain(|l| l.round != round || l.submitted);
        }
        for bye in popped.byes {
            // A withdrawal and a late entry are derived from the player.
            if bye.source != Source::Arbiter || bye.kind == ByeType::Pairing {
                continue;
            }
            let player = &mut self.players[bye.player as usize - 1];
            player.requested.insert(round, bye.kind);
            if !bye.note.is_empty() {
                player.request_notes.insert(round, bye.note);
            }
        }
    }

    /// Pairs the last round once more, as deleting it and pairing would.
    /// Refused while it holds a result, which would be lost.
    pub fn pair_again(&mut self) -> Result<(), Error> {
        if self.rounds.last().is_none_or(|r| r.boards.iter().any(|b| b.result.is_some())) {
            return Err(Error::HasResult);
        }
        let mut next = self.clone();
        next.delete_last_round();
        next.pair_next_round()?;
        *self = next;
        Ok(())
    }

    /// Virtual points in halves for rounds 1 to `through` (C.04.7): the first
    /// half of the rounds is accelerated; the top group gets one point in the
    /// first half of those and half a point in the rest.
    pub(crate) fn acceleration(&self, through: u32) -> Vec<Vec<u32>> {
        if !self.accelerated || self.system != System::Swiss {
            return Vec::new();
        }
        let accelerated = self.rounds_planned.div_ceil(2);
        // A whole virtual point is worth a win, a half one half of that (C.04.7).
        let win = u32::from(self.scoring.win);
        let points: Vec<u32> = (1..=through)
            .map(|r| match self.desk.acceleration_stopped {
                Some(stopped) if r >= stopped => 0,
                _ if r <= accelerated.div_ceil(2) => win,
                _ if r <= accelerated => win / 2,
                _ => 0,
            })
            .collect();
        let group = self.accelerated_group as usize;
        (0..self.players.len()).map(|i| if i < group { points.clone() } else { Vec::new() }).collect()
    }

    /// What the engine is told besides the games played.
    pub(crate) fn constraints(&self, absent: Vec<(u32, ByeKind)>, clubs: bool) -> Constraints {
        let round = self.rounds.len() as u32 + 1;
        Constraints {
            absent,
            forbidden: self.forbidden_groups(round, clubs),
            acceleration: self.acceleration(round),
            points: self.scoring.pairing(),
        }
    }

    /// What the engine was given for the next round and what it answered, for
    /// whoever has to find out why. Players are numbers only.
    pub fn diagnostics(&self) -> String {
        let absent = (1..=self.players.len() as u32).filter_map(|n| self.absence(n)).map(|b| (b.player, self.bye_kind(b.kind))).collect();
        let constraints = self.constraints(absent, true);
        let history = self.histories();
        let first = if self.black_first { Color::Black } else { Color::White };
        let answer = match engine::pair_next(&history, &constraints, self.rounds_planned, first) {
            Ok(pairs) => format!("{} boards", pairs.len()),
            Err(error) => format!("{error:?}").replace(['\r', '\n'], " "),
        };
        format!("{}### engine: {answer}\n", op_pairing::report(&history, &constraints, self.rounds_planned, first))
    }

    /// What the engine is handed to pair the next round without `held`, before
    /// any condition is let go.
    pub(crate) fn engine_input(&self, held: &[u32]) -> EngineInput {
        let numbers = 1..=self.players.len() as u32;
        let mut out: Vec<(u32, ByeKind)> = numbers.filter_map(|n| self.absence(n)).map(|b| (b.player, self.bye_kind(b.kind))).collect();
        out.extend(held.iter().map(|&n| (n, ByeKind::Zero)));
        EngineInput {
            constraints: self.constraints(out, true),
            history: if self.two_games { self.match_histories() } else { self.histories() },
            planned: if self.two_games { self.rounds_planned.div_ceil(2) } else { self.rounds_planned },
            first: if self.black_first { Color::Black } else { Color::White },
        }
    }

    /// The engine's round with `held` players left out, and whether the clubs
    /// had to be let meet to find one.
    pub(crate) fn swiss_round_without(&self, held: &[u32]) -> Result<(Round, bool), Error> {
        let numbers = 1..=self.players.len() as u32;
        let absent: Vec<Bye> = numbers.clone().filter_map(|n| self.absence(n)).collect();
        if held.is_empty() && self.players.len() - absent.len() < 2 {
            return Err(Error::TooFewPlayers);
        }
        let EngineInput { history, mut constraints, planned, first } = self.engine_input(held);
        if constraints.absent.len() == self.players.len() {
            return Ok((Round { byes: absent, ..Round::default() }, false));
        }
        let mut answer = engine::pair_next(&history, &constraints, planned, first);
        let mut dropped = false;
        if matches!(answer, Err(op_pairing::Error::NoValidPairing(_))) && !self.club_groups_in(self.rounds.len() as u32 + 1).is_empty() {
            constraints = self.constraints(constraints.absent, false);
            answer = engine::pair_next(&history, &constraints, planned, first);
            dropped = answer.is_ok();
        }
        let pairs = answer
            .map_err(|error| match error {
                op_pairing::Error::NoValidPairing(_) => Error::NoValidPairing,
                op_pairing::Error::Engine(_) if self.players.len() > engine::MOST_PAIRED => Error::TooManyPlayers,
                op_pairing::Error::Engine(_) => Error::Engine,
            })?;
        let mut round = Round::default();
        for pair in pairs {
            match pair.black {
                Some(black) => round.boards.push(Board { white: pair.white, black, result: None, manual: false, verified: None }),
                None => round.byes.push(Bye { player: pair.white, kind: ByeType::Pairing, source: Source::Pairing, note: String::new() }),
            }
        }
        round.byes.extend(absent);
        Ok((round, dropped))
    }

    /// Colour preferences and floats as the engine saw them when it paired the
    /// round in play, or as it will see them for the next one. In starting order.
    pub fn checklist(&self) -> Vec<Check> {
        let open = |r: &Round| r.boards.iter().any(|b| b.result.is_none());
        let finished = self.rounds.iter().take_while(|r| !open(r)).count();
        let mut before = self.clone();
        before.rounds.truncate(finished);
        op_pairing::player_states(&before.histories(), self.rounds_planned, self.acceleration(self.rounds.len() as u32 + 1), self.scoring.pairing())
            .into_iter()
            .map(|s| Check {
                preference: match s.preference {
                    Some(Color::White) => "white",
                    Some(Color::Black) => "black",
                    None => "",
                },
                strength: match s.strength {
                    Strength::Absolute => "absolute",
                    Strength::Strong => "strong",
                    Strength::Mild => "mild",
                    Strength::None => "",
                },
                floats: s.floats.map(|f| match f {
                    Some(Float::Up) => "up",
                    Some(Float::Down) => "down",
                    None => "",
                }),
            })
            .collect()
    }
}

/// One round of the Berger table as (white, black); `None` is the free round.
pub(crate) fn berger_round(players: u32, round: u32) -> Vec<(u32, Option<u32>)> {
    let size = players + players % 2;
    let cycle = size - 1;
    // The player paired with the fixed last number moves by half a cycle each round.
    let pivot = (round * (size / 2)) % cycle;
    let mut pairs = Vec::with_capacity(size as usize / 2);
    pairs.push(if round % 2 == 0 { (pivot, cycle) } else { (cycle, pivot) });
    for step in 1..size / 2 {
        pairs.push(((pivot + step) % cycle, (pivot + cycle - step) % cycle));
    }
    pairs
        .into_iter()
        .map(|(white, black)| {
            let (white, black) = (white + 1, black + 1);
            if white > players {
                (black, None)
            } else if black > players {
                (white, None)
            } else {
                (white, Some(black))
            }
        })
        .collect()
}
