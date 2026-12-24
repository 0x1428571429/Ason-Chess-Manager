//! Who sits at which board, and keeping the paired games in step with it.

use crate::{Board, Bye, ByeType, Error, Source, Tournament};

use super::{Lineup, Match};

/// Where a lineup that was not handed in comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineupSource {
    Submitted,
    /// The round before, carried on and marked as such.
    Previous,
    /// The first players of the board order who can play.
    Order,
}

impl Tournament {
    /// The player can play in `round`: not absent and not left.
    pub(crate) fn can_play(&self, number: u32, round: u32) -> bool {
        self.players.get(number as usize - 1).is_some_and(|p| !p.out_in(round) && !p.requested.contains_key(&round))
    }

    pub(crate) fn submitted(&self, round: u32, team: u32) -> Option<&Lineup> {
        self.teams.as_deref()?.lineups.iter().find(|l| l.round == round && l.team == team)
    }

    /// The lineup `team` has for `round`: what was handed in, else the round
    /// before while all of it can still play, else from the top of the order.
    pub(crate) fn lineup_for(&self, round: u32, team: u32) -> (Vec<u32>, LineupSource) {
        if let Some(lineup) = self.submitted(round, team) {
            let source = if lineup.submitted { LineupSource::Submitted } else if self.carried(lineup) { LineupSource::Previous } else { LineupSource::Order };
            return (lineup.boards.clone(), source);
        }
        let Some(event) = &self.teams else { return (Vec::new(), LineupSource::Order) };
        let Some(entry) = event.teams.get(team as usize - 1) else { return (Vec::new(), LineupSource::Order) };
        let boards = event.rules.boards as usize;
        let free: Vec<u32> = entry.members.iter().copied().filter(|&n| self.can_play(n, round)).collect();
        if let Some(last) = event.lineups.iter().filter(|l| l.team == team && l.round < round).max_by_key(|l| l.round) {
            let full = last.boards.len() == boards.min(free.len());
            if full && last.boards.iter().all(|n| free.contains(n)) {
                return (last.boards.clone(), LineupSource::Previous);
            }
        }
        (free.into_iter().take(boards).collect(), LineupSource::Order)
    }

    fn carried(&self, lineup: &Lineup) -> bool {
        self.teams.as_deref().is_some_and(|e| e.lineups.iter().filter(|l| l.team == lineup.team && l.round < lineup.round).max_by_key(|l| l.round).is_some_and(|l| l.boards == lineup.boards))
    }

    /// The first pair of boards, counted from 0, that stand in the wrong order.
    pub(crate) fn order_conflict(&self, team: u32, boards: &[u32]) -> Option<(usize, usize)> {
        let members = &self.teams.as_deref()?.teams.get(team as usize - 1)?.members;
        let place = |n: u32| members.iter().position(|&m| m == n);
        (0..boards.len()).find_map(|i| (i + 1..boards.len()).find(|&j| place(boards[i]) > place(boards[j])).map(|j| (i, j)))
    }

    pub(crate) fn submit_lineup(&mut self, round: u32, team: u32, boards: Vec<u32>) -> Result<(), Error> {
        let event = self.team_event()?;
        let entry = (team as usize).checked_sub(1).and_then(|i| event.teams.get(i)).ok_or(Error::NoSuchEntry)?;
        let distinct = (1..boards.len()).all(|i| !boards[..i].contains(&boards[i]));
        if boards.len() > event.rules.boards as usize || !distinct || boards.iter().any(|n| !entry.members.contains(n)) {
            return Err(Error::LineupPlayer);
        }
        if event.rules.lineup_locked && self.order_conflict(team, &boards).is_some() {
            return Err(Error::LineupOrder);
        }
        let paired = round as usize <= self.rounds.len();
        if round == 0 || round as usize > self.rounds.len() + 1 {
            return Err(Error::NoSuchEntry);
        }
        let old = self.submitted(round, team).map(|l| l.boards.clone()).unwrap_or_default();
        // Someone newly seated has to be able to play that round.
        if boards.iter().any(|n| !old.contains(n) && !self.can_play(*n, round)) {
            return Err(Error::LineupPlayer);
        }
        if paired {
            // A board with a result keeps both its players.
            let played = |n: u32| self.rounds[round as usize - 1].boards.iter().any(|b| (b.white == n || b.black == n) && b.result.is_some());
            let table = self.table_of(round, team).ok_or(Error::NoSuchEntry)?;
            if self.team_event()?.matches[round as usize - 1][table].forfeit.is_some() {
                return Err(Error::HasResult);
            }
            if (0..old.len().max(boards.len())).any(|i| old.get(i) != boards.get(i) && old.get(i).is_some_and(|&n| played(n))) {
                return Err(Error::HasResult);
            }
        }
        let event = self.team_event_mut()?;
        event.lineups.retain(|l| l.round != round || l.team != team);
        event.lineups.push(Lineup { round, team, boards, submitted: true });
        event.lineups.sort_by_key(|l| (l.round, l.team));
        if paired {
            self.seat_round(round);
        }
        Ok(())
    }

    fn table_of(&self, round: u32, team: u32) -> Option<usize> {
        self.teams.as_deref()?.matches.get(round as usize - 1)?.iter().position(|m| m.white == team || m.black == Some(team))
    }

    /// Hands in, for every team still without one, what it would get anyway.
    pub(crate) fn default_lineups(&mut self, round: u32) -> Result<(), Error> {
        if round as usize != self.rounds.len() + 1 {
            return Err(Error::RoundPaired);
        }
        let teams = self.team_event()?.teams.len() as u32;
        for team in 1..=teams {
            if self.submitted(round, team).is_none() {
                let (boards, _) = self.lineup_for(round, team);
                self.team_event_mut()?.lineups.push(Lineup { round, team, boards, submitted: true });
            }
        }
        self.team_event_mut()?.lineups.sort_by_key(|l| (l.round, l.team));
        Ok(())
    }

    /// The players opposite each other on every board of a match, the first of
    /// each pair from the `white` team.
    pub(crate) fn seats(&self, round: u32, entry: &Match) -> Vec<[Option<u32>; 2]> {
        let Some(event) = &self.teams else { return Vec::new() };
        let Some(black) = entry.black else { return Vec::new() };
        let (white, black) = (self.lineup_for(round, entry.white).0, self.lineup_for(round, black).0);
        (0..event.rules.boards as usize).map(|i| [white.get(i).copied(), black.get(i).copied()]).collect()
    }

    /// Makes the round's games what the lineups say, keeping every game whose
    /// two players still meet. A player without an opponent gets a full point.
    pub(crate) fn seat_round(&mut self, round: u32) {
        let index = round as usize - 1;
        let Some(matches) = self.teams.as_deref().and_then(|e| e.matches.get(index)).cloned() else { return };
        let Some(old) = self.rounds.get(index).cloned() else { return };
        let (mut boards, mut byes) = (Vec::new(), Vec::new());
        for entry in &matches {
            for (i, seat) in self.seats(round, entry).into_iter().enumerate() {
                match seat {
                    [Some(a), Some(b)] => {
                        let (white, black) = if i % 2 == 0 { (a, b) } else { (b, a) };
                        let kept = old.boards.iter().find(|x| (x.white, x.black) == (white, black));
                        boards.push(kept.cloned().unwrap_or(Board { white, black, result: None, manual: false, verified: None }));
                    }
                    [Some(player), None] | [None, Some(player)] => {
                        byes.push(Bye { player, kind: ByeType::Full, source: Source::Pairing, note: String::new() });
                    }
                    [None, None] => {}
                }
            }
        }
        // Everyone without a game has an entry, as in any other round: the
        // report has to say something about every player.
        let mut listed: std::collections::BTreeSet<u32> = boards.iter().flat_map(|b| [b.white, b.black]).chain(byes.iter().map(|b| b.player)).collect();
        for player in 1..=self.players.len() as u32 {
            if listed.insert(player) {
                byes.push(Bye { player, kind: ByeType::Zero, source: Source::Pairing, note: String::new() });
            }
        }
        let round = &mut self.rounds[index];
        (round.boards, round.byes) = (boards, byes);
    }
}
