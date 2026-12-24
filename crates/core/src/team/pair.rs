//! Pairing teams: the Swiss engine with teams as the players, or the Berger
//! tables.

use op_pairing::{ByeKind, Color, Constraints, Outcome, Points, Round as Played};

use crate::{engine, pairing::berger_round, Error, GameResult, Round, System, Tournament};

use super::{Lineup, Match};

impl Tournament {
    /// Mean rating of the top players of the order, unrated counting as 0.
    pub(crate) fn team_rating(&self, team: u32) -> u32 {
        let Some(event) = &self.teams else { return 0 };
        let top = if event.rules.rating_top == 0 { event.rules.boards } else { event.rules.rating_top } as usize;
        let Some(entry) = event.teams.get(team as usize - 1) else { return 0 };
        let ratings: Vec<u32> = entry.members.iter().take(top).map(|&n| self.players[n as usize - 1].rating.unwrap_or(0)).collect();
        let count = ratings.len() as u32;
        if count == 0 { 0 } else { (ratings.iter().sum::<u32>() + count / 2) / count }
    }

    /// Before round 1 teams are numbered by rating, then name.
    fn number_teams(&mut self) {
        let Some(event) = &self.teams else { return };
        let mut order: Vec<u32> = (1..=event.teams.len() as u32).collect();
        order.sort_by_cached_key(|&n| (std::cmp::Reverse(self.team_rating(n)), event.teams[n as usize - 1].name.clone()));
        let event = self.teams.as_mut().expect("checked");
        let old = event.teams.clone();
        event.teams = order.iter().map(|&n| old[n as usize - 1].clone()).collect();
        for lineup in &mut event.lineups {
            lineup.team = order.iter().position(|&n| n == lineup.team).map_or(lineup.team, |i| i as u32 + 1);
        }
        event.lineups.sort_by_key(|l| (l.round, l.team));
    }

    /// Rounds in which every team can still be given a new opponent.
    pub(crate) fn most_team_rounds(&self) -> u32 {
        let teams = self.teams.as_deref().map_or(0, |e| e.teams.len() as u32);
        (teams + teams % 2).saturating_sub(1)
    }

    /// Each team's finished rounds as the engine reads them, by match result.
    pub(crate) fn team_histories(&self) -> Vec<Vec<Played>> {
        let Some(event) = &self.teams else { return Vec::new() };
        let mut histories = vec![Vec::new(); event.teams.len()];
        for round in 1..=event.matches.len() as u32 {
            for entry in &event.matches[round as usize - 1] {
                let score = self.match_score(round, entry);
                let Some(black) = entry.black else {
                    let mp = score.mp[0];
                    let points = event.rules.match_points;
                    let kind = if mp >= points.win { ByeKind::Pairing } else if mp >= points.draw { ByeKind::PairingDraw } else { ByeKind::PairingLoss };
                    histories[entry.white as usize - 1].push(Played::Bye(kind));
                    continue;
                };
                for (side, team, other, color) in [(0, entry.white, black, Color::White), (1, black, entry.white, Color::Black)] {
                    let outcome = match score.gp[side].cmp(&score.gp[1 - side]) {
                        std::cmp::Ordering::Greater => Outcome::Win,
                        std::cmp::Ordering::Less => Outcome::Loss,
                        std::cmp::Ordering::Equal if entry.forfeit.is_some() => Outcome::Loss,
                        std::cmp::Ordering::Equal => Outcome::Draw,
                    };
                    histories[team as usize - 1].push(Played::Game { opponent: other, color, outcome, forfeit: entry.forfeit.is_some() });
                }
            }
            histories.iter_mut().filter(|h| h.len() < round as usize).for_each(|h| h.push(Played::Bye(ByeKind::Zero)));
        }
        histories
    }

    pub(crate) fn pair_team_round(&mut self) -> Result<(), Error> {
        self.ready_to_pair()?;
        let count = self.teams.as_deref().map_or(0, |e| e.teams.len() as u32);
        if count < 2 {
            return Err(Error::TooFewTeams);
        }
        if self.system == System::RoundRobin {
            self.rounds_planned = self.most_team_rounds() * self.cycles.max(1);
        }
        if self.rounds.len() as u32 >= self.rounds_planned {
            return Err(Error::AllRoundsPaired);
        }
        if self.rounds.is_empty() {
            self.number_teams();
        }
        let round = self.rounds.len() as u32 + 1;
        let event = self.team_event()?;
        let out: Vec<u32> = (1..=count).filter(|&n| event.teams[n as usize - 1].withdrawn_from_round.is_some_and(|r| r <= round)).collect();
        let points = event.rules.match_points;
        let halves = |n: u32| n * 2;
        let mut matches: Vec<Match> = match self.system {
            System::Swiss => {
                if count - (out.len() as u32) < 2 {
                    return Err(Error::TooFewTeams);
                }
                let constraints = Constraints {
                    absent: out.iter().map(|&n| (n, ByeKind::Zero)).collect(),
                    points: Points { win: halves(points.win), draw: halves(points.draw), loss: halves(points.loss), forfeit_win: halves(points.win), forfeit_loss: halves(points.loss) },
                    ..Constraints::default()
                };
                let first = if self.black_first { Color::Black } else { Color::White };
                let pairs = engine::pair_next(&self.team_histories(), &constraints, self.rounds_planned, first).map_err(|error| match error {
                    op_pairing::Error::NoValidPairing(_) => Error::NoValidPairing,
                    op_pairing::Error::Engine(_) => Error::Engine,
                })?;
                pairs.into_iter().map(|p| Match { white: p.white, black: p.black, ..Match::default() }).collect()
            }
            System::RoundRobin => {
                let cycle = count - 1 + count % 2;
                let (turn, step) = ((round - 1) / cycle, (round - 1) % cycle);
                berger_round(count, step)
                    .into_iter()
                    .map(|(a, b)| match b {
                        Some(b) if turn % 2 == 1 => Match { white: b, black: Some(a), ..Match::default() },
                        b => Match { white: a, black: b, ..Match::default() },
                    })
                    .collect()
            }
        };
        // The bye sits below the last table.
        matches.sort_by_key(|m| m.black.is_none());
        // What a team has not handed in is filled in now and kept.
        let filled: Vec<Lineup> = (1..=count)
            .filter(|&team| self.submitted(round, team).is_none())
            .map(|team| Lineup { round, team, boards: self.lineup_for(round, team).0, submitted: false })
            .collect();
        let event = self.team_event_mut()?;
        event.lineups.extend(filled);
        event.lineups.sort_by_key(|l| (l.round, l.team));
        event.matches.truncate(round as usize - 1);
        event.matches.push(matches.clone());
        self.rounds.push(Round::default());
        self.seat_round(round);
        // A team that has left, or has nobody to send, forfeits the match.
        for (table, entry) in (1..).zip(&matches) {
            let Some(black) = entry.black else { continue };
            let gone = |team: u32| out.contains(&team) || self.lineup_for(round, team).0.is_empty();
            let absent = match (gone(entry.white), gone(black)) {
                (true, true) => super::Absent::Both,
                (true, false) => super::Absent::White,
                (false, true) => super::Absent::Black,
                (false, false) => continue,
            };
            self.forfeit_match(round, table, Some(absent))?;
        }
        Ok(())
    }

    /// The results the games of a forfeited match get.
    pub(crate) fn forfeit_match(&mut self, round: u32, table: u32, absent: Option<super::Absent>) -> Result<(), Error> {
        use super::Absent;
        let entry = self.match_mut(round, table)?;
        if entry.black.is_none() {
            return Err(Error::NoSuchEntry);
        }
        let was = entry.forfeit;
        entry.forfeit = absent;
        let entry = entry.clone();
        if was.is_none() && absent.is_none() {
            return Ok(());
        }
        let seats = self.seats(round, &entry);
        let boards = &mut self.rounds.get_mut(round as usize - 1).ok_or(Error::NoSuchEntry)?.boards;
        for (i, seat) in seats.into_iter().enumerate() {
            let [Some(a), Some(b)] = seat else { continue };
            let white = if i % 2 == 0 { a } else { b };
            let Some(board) = boards.iter_mut().find(|x| x.white == white) else { continue };
            // White on this board belongs to the `white` team on odd boards only.
            let white_gone = |team_white: bool| (i % 2 == 0) == team_white;
            board.result = absent.map(|gone| match gone {
                Absent::Both => GameResult::DoubleForfeit,
                Absent::White if white_gone(true) => GameResult::BlackForfeitWin,
                Absent::White => GameResult::WhiteForfeitWin,
                Absent::Black if white_gone(false) => GameResult::BlackForfeitWin,
                Absent::Black => GameResult::WhiteForfeitWin,
            });
            board.verified = None;
        }
        Ok(())
    }
}
