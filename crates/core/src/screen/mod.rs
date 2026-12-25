//! What a screen in the hall may show (S29): published rounds only, and of a
//! player no more than the name, rating, unit and ID, each of which can be left out.

use serde::{Deserialize, Serialize};

use crate::{ByeType, GameResult, RoundState, Tournament};

pub mod live;

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Columns not sent out: "rating", "unit", "id", "tieBreak".
    pub hide: Vec<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Person {
    pub name: String,
    pub rating: Option<u32>,
    pub unit: Option<String>,
    pub id: Option<u64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Game {
    pub board: u32,
    pub white: Person,
    pub black: Person,
    pub points: (f64, f64),
    pub result: Option<GameResult>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Sitting {
    pub player: Person,
    pub kind: ByeType,
}

/// A line of "find your table by name".
#[derive(Debug, PartialEq, Serialize)]
pub struct Seat {
    pub name: String,
    /// None for a player who sits out.
    pub board: Option<u32>,
    pub white: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Rank {
    pub rank: u32,
    pub player: Person,
    pub points: f64,
    pub tie_break: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Data {
    pub event: String,
    /// The round shown: the latest one, once it is published.
    pub round: Option<u32>,
    /// A round paired and not yet published, of which nothing is shown.
    pub coming: Option<u32>,
    /// Every result of the round shown is in.
    pub finished: bool,
    pub games: Vec<Game>,
    pub sitting: Vec<Sitting>,
    pub seats: Vec<Seat>,
    pub standings: Vec<Rank>,
}

impl Tournament {
    /// How many rounds, from the first, are public.
    fn shown_rounds(&self) -> u32 {
        (1..=self.rounds.len() as u32).take_while(|&n| self.round_state(n) >= RoundState::Published).count() as u32
    }

    fn person(&self, number: u32, options: &Options) -> Person {
        let shown = |column: &str| !options.hide.iter().any(|h| h == column);
        let player = &self.players[number as usize - 1];
        Person {
            name: player.name.clone(),
            rating: player.rating.filter(|_| shown("rating")),
            unit: Some(player.club.clone()).filter(|u| shown("unit") && !u.is_empty()),
            id: player.fide_id.filter(|_| shown("id")),
        }
    }

    /// The name as it is filed: Chinese names by their pinyin.
    fn filed(&self, number: u32) -> String {
        let player = &self.players[number as usize - 1];
        let latin = if player.latin_name.is_empty() { crate::pinyin::latin_name(&player.name) } else { Some(player.latin_name.clone()) };
        latin.unwrap_or_else(|| player.name.clone()).to_lowercase()
    }

    pub fn screen_data(&self, options: &Options) -> Data {
        let shown = self.shown_rounds();
        let mut public = self.clone();
        public.rounds.truncate(shown as usize);
        let standings = public.standings();
        let points = |number: u32| standings.iter().find(|s| s.number == number).map_or(0.0, |s| s.points);
        let coming = (self.rounds.len() as u32 > shown).then_some(shown + 1);
        // While the next round is being prepared, its pairings stay off the screen.
        let round = public.rounds.last().filter(|_| coming.is_none());
        let games: Vec<Game> = round.map_or_else(Vec::new, |r| {
            (0..).zip(&r.boards).map(|(i, b)| Game { board: r.board_number(i), white: self.person(b.white, options), black: self.person(b.black, options), points: (points(b.white), points(b.black)), result: b.result }).collect()
        });
        let mut seats: Vec<(String, Seat)> = Vec::new();
        if let Some(r) = round {
            for (i, b) in (0..).zip(&r.boards) {
                for (number, white) in [(b.white, true), (b.black, false)] {
                    seats.push((self.filed(number), Seat { name: self.players[number as usize - 1].name.clone(), board: Some(r.board_number(i)), white }));
                }
            }
            for bye in &r.byes {
                seats.push((self.filed(bye.player), Seat { name: self.players[bye.player as usize - 1].name.clone(), board: None, white: false }));
            }
        }
        seats.sort_by(|a, b| a.0.cmp(&b.0));
        let tie_break = !options.hide.iter().any(|h| h == "tieBreak");
        Data {
            event: self.name.clone(),
            round: round.map(|_| shown),
            coming,
            finished: round.is_some_and(|r| r.boards.iter().all(|b| b.result.is_some())),
            sitting: round.map_or_else(Vec::new, |r| r.byes.iter().map(|b| Sitting { player: self.person(b.player, options), kind: b.kind }).collect()),
            games,
            seats: seats.into_iter().map(|(_, s)| s).collect(),
            standings: standings.iter().map(|s| Rank { rank: s.rank, player: self.person(s.number, options), points: s.points, tie_break: s.values.first().copied().filter(|_| tie_break) }).collect(),
        }
    }
}
