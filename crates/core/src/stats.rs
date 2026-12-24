//! One player's event on a card, and the event in numbers (spec S06, 4 and 6).

use serde::Serialize;

use crate::adjust::Action;
use crate::reports::lists::{age_group, performances, side};
use crate::{ByeType, GameResult, Tournament};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardRow {
    pub round: u32,
    /// None in a round without a game, and `bye` says why.
    pub board: Option<u32>,
    pub white: bool,
    pub opponent: Option<u32>,
    pub bye: Option<ByeType>,
    /// The player's own side of the result.
    pub score: String,
    pub opponent_points: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCard {
    pub number: u32,
    pub rank: Option<u32>,
    pub rows: Vec<CardRow>,
    pub opponent_average: Option<f64>,
    pub performance: Option<f64>,
    /// "WBW-W": a round not played at the board is a dash.
    pub colours: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Share {
    pub of: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundCount {
    pub boards: u32,
    pub done: u32,
    /// What the arbiter changed in it.
    pub changes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistics {
    pub players: u32,
    pub sexes: Vec<Share>,
    pub federations: Vec<Share>,
    pub titles: Vec<Share>,
    pub ages: Vec<Share>,
    pub rated: u32,
    pub average: Option<u32>,
    pub highest: Option<u32>,
    /// Games played at the board; the wins and draws are out of these.
    pub games: u32,
    pub white_wins: u32,
    pub draws: u32,
    pub black_wins: u32,
    pub forfeits: u32,
    pub rounds: Vec<RoundCount>,
}

fn shares(values: impl Iterator<Item = String>) -> Vec<Share> {
    let mut all: Vec<Share> = Vec::new();
    for of in values.filter(|v| !v.is_empty()) {
        match all.iter_mut().find(|s| s.of == of) {
            Some(share) => share.count += 1,
            None => all.push(Share { of, count: 1 }),
        }
    }
    all.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.of.cmp(&b.of)));
    all
}

impl Tournament {
    pub fn player_card(&self, number: u32, rounds: u32) -> PlayerCard {
        let me = number as usize - 1;
        let played = &self.rounds[..(rounds as usize).min(self.rounds.len())];
        let table = self.standings_after(played.len() as u32);
        let points = |n: u32| table.iter().find(|s| s.number == n).map(|s| s.points);
        let mut colours = String::new();
        let mut rows = Vec::new();
        for (r, round) in played.iter().enumerate() {
            let game = round.boards.iter().enumerate().find(|(_, b)| b.white == number || b.black == number);
            let bye = round.byes.iter().find(|b| b.player == number).map(|b| b.kind);
            let white = game.is_some_and(|(_, b)| b.white == number);
            let opponent = game.map(|(_, b)| if white { b.black } else { b.white });
            if game.is_none() && bye.is_none() {
                continue;
            }
            colours.push(match game {
                Some((_, b)) if !b.result.is_some_and(|r| r.forfeit()) => if white { 'W' } else { 'B' },
                _ => '-',
            });
            rows.push(CardRow {
                round: r as u32 + 1,
                board: game.map(|(i, _)| round.board_number(i)),
                white,
                opponent,
                bye,
                score: game.and_then(|(_, b)| b.result).map_or(String::new(), |r| if r == GameResult::Adjourned { "*".into() } else { side(r, white).into() }),
                opponent_points: opponent.and_then(points),
            });
        }
        let (opponent_average, performance) = performances(self, played.len() as u32)[me];
        PlayerCard {
            number,
            rank: table.iter().find(|s| s.number == number && !played.is_empty()).map(|s| s.rank),
            rows,
            opponent_average,
            performance,
            colours,
        }
    }

    /// `today` is for the ages when the event has no date.
    pub fn statistics(&self, rounds: u32, today: &str) -> Statistics {
        use GameResult::*;
        let year = self.info.start_date.get(..4).or_else(|| today.get(..4)).and_then(|y| y.parse().ok()).unwrap_or(0);
        let rated: Vec<u32> = self.players.iter().filter_map(|p| p.rating).collect();
        let played = &self.rounds[..(rounds as usize).min(self.rounds.len())];
        let results: Vec<GameResult> = played.iter().flat_map(|r| &r.boards).filter_map(|b| b.result).filter(|r| *r != Adjourned).collect();
        let count = |wanted: &[GameResult]| results.iter().filter(|r| wanted.contains(r)).count() as u32;
        Statistics {
            players: self.players.len() as u32,
            sexes: shares(self.players.iter().map(|p| p.sex.to_lowercase())),
            federations: shares(self.players.iter().map(|p| p.federation.clone())),
            titles: shares(self.players.iter().map(|p| p.title.clone())),
            ages: shares(self.players.iter().map(|p| age_group(&p.birth, self.reference(year)))),
            rated: rated.len() as u32,
            average: (!rated.is_empty()).then(|| (rated.iter().map(|&r| r as f64).sum::<f64>() / rated.len() as f64).round() as u32),
            highest: rated.iter().max().copied(),
            games: results.iter().filter(|r| !r.forfeit()).count() as u32,
            white_wins: count(&[WhiteWins, WhiteWinUnrated]),
            draws: count(&[Draw, DrawUnrated]),
            black_wins: count(&[BlackWins, BlackWinUnrated]),
            forfeits: count(&[WhiteForfeitWin, BlackForfeitWin, DoubleForfeit]),
            rounds: played.iter().enumerate().map(|(r, round)| RoundCount {
                boards: round.boards.len() as u32,
                done: round.boards.iter().filter(|b| b.result.is_some_and(|r| r != Adjourned)).count() as u32,
                changes: self.desk.log.iter().filter(|c| c.round == r as u32 + 1 && !matches!(c.action, Action::Ignored | Action::Renumber | Action::LateEntry)).count() as u32,
            }).collect(),
        }
    }
}
