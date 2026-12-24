//! Team events (S15): teams with a fixed board order, a lineup for every
//! round, and matches of as many games as there are boards. The games are
//! ordinary boards of the round; a match only says who sits opposite whom, so
//! result entry, ratings, PGN and reports work on them unchanged.

use serde::{Deserialize, Serialize};

use crate::{Bye, ByeType, Error, Player, Source, Tournament};

mod lineup;
mod pair;
mod score;
mod standings;
mod trf;
mod view;

pub use standings::{BoardRow, TeamBreak, TeamRow};
pub use view::TeamView;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Primary {
    /// Match points.
    #[default]
    Mp,
    /// Game points.
    Gp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchPoints {
    pub win: u32,
    pub draw: u32,
    pub loss: u32,
}

impl Default for MatchPoints {
    fn default() -> Self {
        MatchPoints { win: 2, draw: 1, loss: 0 }
    }
}

/// What the organizer chooses. Game points are counted in halves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamRules {
    pub boards: u32,
    /// The team's rating is the mean of this many players from the top; 0 is
    /// as many as there are boards.
    pub rating_top: u32,
    pub match_points: MatchPoints,
    pub primary: Primary,
    /// The score pairing goes by. Game points need an engine that takes them,
    /// so pairing goes by match points either way.
    pub pair_by: Primary,
    /// The team keeps its board order in every lineup.
    pub lineup_locked: bool,
    pub bye_mp: Option<u32>,
    /// Halves; not given is half the boards.
    pub bye_gp: Option<u32>,
    /// What a team gets for an opponent that does not come, in halves; not
    /// given is every board.
    pub forfeit_gp: Option<u32>,
    pub tie_breaks: Vec<TeamBreak>,
    /// Games needed to be ranked on a board; not given is 60% of the rounds.
    pub min_games: Option<u32>,
    /// Board prizes go by performance rating rather than percentage.
    pub boards_by_performance: bool,
}

impl Default for TeamRules {
    fn default() -> Self {
        TeamRules {
            boards: 4,
            rating_top: 0,
            match_points: MatchPoints::default(),
            primary: Primary::Mp,
            pair_by: Primary::Mp,
            lineup_locked: true,
            bye_mp: None,
            bye_gp: None,
            forfeit_gp: None,
            tie_breaks: Vec::new(),
            min_games: None,
            boards_by_performance: false,
        }
    }
}

impl TeamRules {
    pub fn bye_match_points(&self) -> u32 {
        self.bye_mp.unwrap_or(self.match_points.win)
    }
    /// Halves: half a game point a board.
    pub fn bye_game_halves(&self) -> u32 {
        self.bye_gp.unwrap_or(self.boards)
    }
    pub fn forfeit_game_halves(&self) -> u32 {
        self.forfeit_gp.unwrap_or(self.boards * 2)
    }
}

/// Teams are referred to by their number, counted from 1 in pairing order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Team {
    pub name: String,
    pub short_name: String,
    pub federation: String,
    pub club: String,
    /// A player number.
    pub captain: Option<u32>,
    /// Player numbers in board order; those past the boards are reserves.
    pub members: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withdrawn_from_round: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lineup {
    pub round: u32,
    pub team: u32,
    /// Player numbers from board 1; shorter than the boards when short.
    pub boards: Vec<u32>,
    /// Handed in, rather than filled in when the round was paired.
    pub submitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Absent {
    White,
    Black,
    /// Neither team came.
    Both,
}

/// Two teams at a table. `white` has white on the odd boards.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Match {
    pub white: u32,
    /// None: the pairing bye.
    pub black: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forfeit: Option<Absent>,
    /// The match score as signed for, in halves, checked against the boards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared: Option<[u32; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamEvent {
    pub rules: TeamRules,
    pub teams: Vec<Team>,
    pub lineups: Vec<Lineup>,
    /// By round, then table.
    pub matches: Vec<Vec<Match>>,
}

/// One change to a team event.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum TeamChange {
    Enable { boards: u32 },
    Rules { rules: TeamRules },
    AddTeam { name: String, players: Vec<Player> },
    EditTeam { team: u32, name: String, short_name: String, federation: String, club: String, captain: Option<u32> },
    RemoveTeam { team: u32 },
    AddMember { team: u32, player: Player },
    MoveMember { team: u32, from: usize, to: usize },
    RemoveMember { team: u32, number: u32 },
    Withdraw { team: u32, from: Option<u32> },
    Lineup { round: u32, team: u32, boards: Vec<u32> },
    ClearLineup { round: u32, team: u32 },
    DefaultLineups { round: u32 },
    Forfeit { round: u32, table: u32, absent: Option<Absent> },
    Declare { round: u32, table: u32, score: Option<[u32; 2]> },
}

impl Tournament {
    pub(crate) fn team_event(&self) -> Result<&TeamEvent, Error> {
        self.teams.as_deref().ok_or(Error::NoSuchEntry)
    }

    fn team_event_mut(&mut self) -> Result<&mut TeamEvent, Error> {
        self.teams.as_deref_mut().ok_or(Error::NoSuchEntry)
    }

    fn team_mut(&mut self, team: u32) -> Result<&mut Team, Error> {
        (team as usize).checked_sub(1).and_then(|i| self.teams.as_deref_mut()?.teams.get_mut(i)).ok_or(Error::NoSuchEntry)
    }

    /// Applies one change, all of it or nothing.
    pub fn change_teams(&mut self, change: TeamChange) -> Result<(), Error> {
        if self.cancelled {
            return Err(Error::Cancelled);
        }
        let mut next = self.clone();
        next.apply_team_change(change)?;
        *self = next;
        Ok(())
    }

    fn apply_team_change(&mut self, change: TeamChange) -> Result<(), Error> {
        let started = !self.rounds.is_empty();
        match change {
            TeamChange::Enable { boards } => {
                if started || !self.players.is_empty() {
                    return Err(Error::AlreadyStarted);
                }
                let rules = TeamRules { boards: boards.clamp(1, 20), ..TeamRules::default() };
                self.teams = Some(Box::new(TeamEvent { rules, ..TeamEvent::default() }));
            }
            TeamChange::Rules { mut rules } => {
                let event = self.team_event_mut()?;
                // The number of boards is what the paired matches were made of.
                rules.boards = if started { event.rules.boards } else { rules.boards.clamp(1, 20) };
                event.rules = rules;
            }
            TeamChange::AddTeam { name, players } => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(Error::EmptyName);
                }
                if self.team_event()?.teams.iter().any(|t| t.name == name) {
                    return Err(Error::Duplicate);
                }
                let mut members = Vec::new();
                for player in players {
                    members.push(self.enter_member(player, &name)?);
                }
                self.team_event_mut()?.teams.push(Team { name, members, ..Team::default() });
            }
            TeamChange::EditTeam { team, name, short_name, federation, club, captain } => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(Error::EmptyName);
                }
                if (1..).zip(&self.team_event()?.teams).any(|(n, t)| n != team && t.name == name) {
                    return Err(Error::Duplicate);
                }
                let entry = self.team_mut(team)?;
                (entry.name, entry.short_name, entry.federation, entry.club, entry.captain) = (name, short_name, federation, club, captain);
            }
            TeamChange::RemoveTeam { team } => {
                if started {
                    return Err(Error::AlreadyStarted);
                }
                let members = self.team_mut(team)?.members.clone();
                let event = self.team_event_mut()?;
                event.teams.remove(team as usize - 1);
                event.lineups.retain(|l| l.team != team);
                event.lineups.iter_mut().filter(|l| l.team > team).for_each(|l| l.team -= 1);
                let mut members = members;
                members.sort_unstable();
                for number in members.into_iter().rev() {
                    self.remove_player(number)?;
                }
            }
            TeamChange::AddMember { team, player } => {
                let name = self.team_mut(team)?.name.clone();
                let number = self.enter_member(player, &name)?;
                self.team_mut(team)?.members.push(number);
            }
            TeamChange::MoveMember { team, from, to } => {
                if started && self.team_event()?.rules.lineup_locked {
                    return Err(Error::OrderLocked);
                }
                let members = &mut self.team_mut(team)?.members;
                if from >= members.len() || to >= members.len() {
                    return Err(Error::NoSuchEntry);
                }
                let member = members.remove(from);
                members.insert(to, member);
            }
            TeamChange::RemoveMember { team, number } => {
                if started {
                    return Err(Error::OrderLocked);
                }
                if !self.team_mut(team)?.members.contains(&number) {
                    return Err(Error::NoSuchEntry);
                }
                self.remove_player(number)?;
            }
            TeamChange::Withdraw { team, from } => {
                let from = from.map(|r| r.max(self.rounds.len() as u32 + 1));
                self.team_mut(team)?.withdrawn_from_round = from;
            }
            TeamChange::Lineup { round, team, boards } => self.submit_lineup(round, team, boards)?,
            TeamChange::ClearLineup { round, team } => {
                if round as usize <= self.rounds.len() {
                    return Err(Error::RoundPaired);
                }
                self.team_event_mut()?.lineups.retain(|l| l.round != round || l.team != team);
            }
            TeamChange::DefaultLineups { round } => self.default_lineups(round)?,
            TeamChange::Forfeit { round, table, absent } => self.forfeit_match(round, table, absent)?,
            TeamChange::Declare { round, table, score } => self.match_mut(round, table)?.declared = score,
        }
        Ok(())
    }

    fn match_mut(&mut self, round: u32, table: u32) -> Result<&mut Match, Error> {
        self.teams
            .as_deref_mut()
            .and_then(|e| e.matches.get_mut((round as usize).checked_sub(1)?)?.get_mut((table as usize).checked_sub(1)?))
            .ok_or(Error::NoSuchEntry)
    }

    /// Appends a player at the end, so that nobody else's number moves.
    fn enter_member(&mut self, mut player: Player, team: &str) -> Result<u32, Error> {
        player.name = player.name.trim().to_owned();
        if player.name.is_empty() {
            return Err(Error::EmptyName);
        }
        if player.fide_id.is_some_and(|id| self.players.iter().any(|p| p.fide_id == Some(id))) {
            return Err(Error::Duplicate);
        }
        if player.club.is_empty() {
            player.club = team.to_owned();
        }
        self.players.push(player);
        let number = self.players.len() as u32;
        // Rounds already paired say that the newcomer did not play them.
        for round in &mut self.rounds {
            round.byes.push(Bye { player: number, kind: ByeType::Zero, source: Source::Pairing, note: String::new() });
        }
        Ok(number)
    }

    /// Follows the players' new numbers; 0 is a player who is gone.
    pub(crate) fn renumber_teams(&mut self, to: &[u32]) {
        let Some(event) = self.teams.as_deref_mut() else { return };
        let new = |n: &u32| (*n as usize).checked_sub(1).and_then(|i| to.get(i).copied()).filter(|&n| n > 0);
        for team in &mut event.teams {
            team.members = team.members.iter().filter_map(new).collect();
            team.captain = team.captain.as_ref().and_then(new);
        }
        for lineup in &mut event.lineups {
            lineup.boards = lineup.boards.iter().filter_map(new).collect();
        }
    }

    /// Team numbers, members and matches all point at things that exist.
    pub(crate) fn teams_consistent(&self) -> bool {
        let Some(event) = &self.teams else { return true };
        let player = |n: &u32| *n >= 1 && *n as usize <= self.players.len();
        let team = |n: u32| n >= 1 && n as usize <= event.teams.len();
        event.teams.iter().all(|t| t.members.iter().all(player))
            && event.lineups.iter().all(|l| team(l.team) && l.boards.iter().all(player))
            && event.matches.iter().flatten().all(|m| team(m.white) && m.black.is_none_or(team))
            && event.matches.len() <= self.rounds.len()
    }
}
