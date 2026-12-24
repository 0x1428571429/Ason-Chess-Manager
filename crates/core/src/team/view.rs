//! Everything the team screens show, worked out in one go.

use serde::Serialize;

use crate::{Error, GameResult, Tournament};

use super::lineup::LineupSource;
use super::score::{halves_for, Score};
use super::{Absent, BoardRow, TeamBreak, TeamRow};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    number: u32,
    games: u32,
    points: f64,
    reserve: bool,
    /// Can play in the next round.
    free: bool,
}

#[derive(Serialize)]
pub struct TeamInfo {
    rating: u32,
    /// Fewer members than boards.
    short: bool,
    members: Vec<Member>,
}

#[derive(Serialize)]
pub struct Seat {
    /// The player of the `white` team, then of the other.
    players: [Option<u32>; 2],
    /// The index of the game among the round's boards.
    board: Option<usize>,
    result: Option<GameResult>,
}

#[derive(Serialize)]
pub struct MatchView {
    table: u32,
    white: u32,
    black: Option<u32>,
    forfeit: Option<Absent>,
    declared: Option<[u32; 2]>,
    /// The signed score and the boards disagree.
    mismatch: bool,
    seats: Vec<Seat>,
    #[serde(flatten)]
    score: Score,
}

#[derive(Serialize)]
pub struct LineupView {
    team: u32,
    boards: Vec<u32>,
    source: LineupSource,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamView {
    teams: Vec<TeamInfo>,
    rounds: Vec<Vec<MatchView>>,
    /// The next round's lineups, while there is a next round.
    next: Vec<LineupView>,
    standings: Vec<TeamRow>,
    breaks: Vec<TeamBreak>,
    boards: Vec<BoardRow>,
    min_games: u32,
}

impl Tournament {
    pub fn team_view(&self) -> Result<TeamView, Error> {
        let event = self.team_event()?;
        let next = self.rounds.len() as u32 + 1;
        let teams = (1..)
            .zip(&event.teams)
            .map(|(n, team)| TeamInfo {
                rating: self.team_rating(n),
                short: team.members.len() < event.rules.boards as usize,
                members: team.members.iter().enumerate().map(|(i, &number)| {
                    let played = self.rounds.iter().flat_map(|r| &r.boards).filter(|b| (b.white == number || b.black == number) && b.result.is_some_and(|r| !r.forfeit()));
                    let (mut games, mut halves) = (0, 0);
                    for b in played {
                        games += 1;
                        halves += b.result.map_or(0, |r| halves_for(r, b.white == number));
                    }
                    Member { number, games, points: f64::from(halves) / 2.0, reserve: i >= event.rules.boards as usize, free: self.can_play(number, next) }
                }).collect(),
            })
            .collect();
        let rounds = (1..)
            .zip(&event.matches)
            .map(|(round, matches)| {
                let boards = &self.rounds[round as usize - 1].boards;
                (1..).zip(matches).map(|(table, entry)| {
                    let score = self.match_score(round, entry);
                    let seats = self.seats(round, entry).into_iter().enumerate().map(|(i, players)| {
                        let board = match players {
                            [Some(a), Some(b)] => {
                                let white = if i % 2 == 0 { a } else { b };
                                boards.iter().position(|x| x.white == white)
                            }
                            _ => None,
                        };
                        Seat { players, board, result: board.and_then(|i| boards[i].result) }
                    }).collect();
                    let mismatch = entry.declared.is_some_and(|d| score.complete && d != score.gp);
                    MatchView { table, white: entry.white, black: entry.black, forfeit: entry.forfeit, declared: entry.declared, mismatch, seats, score }
                }).collect()
            })
            .collect();
        let upcoming = (1..=event.teams.len() as u32)
            .filter(|&n| !event.teams[n as usize - 1].withdrawn_from_round.is_some_and(|r| r <= next))
            .map(|team| {
                let (boards, source) = self.lineup_for(next, team);
                LineupView { team, boards, source }
            })
            .collect();
        Ok(TeamView { teams, rounds, next: upcoming, standings: self.team_standings(u32::MAX), breaks: self.team_breaks(), boards: self.board_standings(), min_games: self.min_board_games() })
    }
}
