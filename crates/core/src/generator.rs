//! S19: random tournaments for tests. Everything is made from the seed with
//! whole numbers only, so the desktop and the web build make the same event.

use serde::{Deserialize, Serialize};

use crate::{ByeType, Error, GameResult, Player, System, Tournament};

pub const MOST_PLAYERS: u32 = 20_000;
pub const MOST_ROUNDS: u32 = 30;
/// Beyond this the record of why each game was made (S27) is not taken.
const EXPLAINED: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Params {
    pub players: u32,
    pub rounds: u32,
    /// Ratings are normally distributed about this.
    pub mean: u32,
    pub deviation: u32,
    /// The rest are shares out of 100.
    pub unrated: u32,
    pub draws: u32,
    /// Games decided by one not turning up.
    pub forfeits: u32,
    /// Players asking to miss a round, for half a point.
    pub byes: u32,
    /// Players leaving for good, per round.
    pub withdrawals: u32,
    /// Players who enter after the first round.
    pub late: u32,
    pub accelerated: bool,
    pub seed: u64,
}

impl Default for Params {
    fn default() -> Self {
        Params { players: 100, rounds: 9, mean: 1800, deviation: 300, unrated: 10, draws: 25, forfeits: 1, byes: 2, withdrawals: 1, late: 0, accelerated: false, seed: 1 }
    }
}

/// splitmix64.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % below.max(1)
    }

    fn share(&mut self, percent: u32) -> bool {
        self.roll(100) < u64::from(percent)
    }

    /// Twelve even draws added up are close to a normal one with deviation 1.
    fn rating(&mut self, mean: u32, deviation: u32) -> u32 {
        const ONE: i64 = 1_000_000;
        let sum: i64 = (0..12).map(|_| self.roll(ONE as u64) as i64).sum();
        (i64::from(mean) + (sum - 6 * ONE) * i64::from(deviation) / ONE).clamp(100, 3500) as u32
    }
}

/// White's expected score in thousandths: a straight line in the difference of
/// the ratings, 800 points to the whole, kept between 80 and 920. Not the
/// FIDE table: it only has to make the stronger player the likelier winner.
fn expected(white: u32, black: u32) -> u64 {
    (500 + (i64::from(white) - i64::from(black)) * 10 / 8).clamp(80, 920) as u64
}

fn result(dice: &mut Dice, params: &Params, white: u32, black: u32) -> GameResult {
    if dice.share(params.forfeits) {
        return [GameResult::WhiteForfeitWin, GameResult::BlackForfeitWin, GameResult::DoubleForfeit][dice.roll(3) as usize];
    }
    let expected = expected(white, black);
    // Draws are rarer the more one-sided the game.
    let draw = (u64::from(params.draws) * 10).min(2 * expected.min(1000 - expected));
    let roll = dice.roll(1000);
    if roll < expected - draw / 2 {
        GameResult::WhiteWins
    } else if roll < expected - draw / 2 + draw {
        GameResult::Draw
    } else {
        GameResult::BlackWins
    }
}

fn invented(dice: &mut Dice, params: &Params, number: u32) -> Player {
    let rated = !dice.share(params.unrated);
    let rating = dice.rating(params.mean, params.deviation);
    Player::named(&format!("Test, Player {number:05}"), rated.then_some(rating))
}

/// The event without any round: the players who are there from the start.
pub fn start(params: &Params, name: &str) -> Result<(Tournament, Dice), Error> {
    if !(2..=MOST_PLAYERS).contains(&params.players) || !(1..=MOST_ROUNDS).contains(&params.rounds) {
        return Err(Error::NoSuchEntry);
    }
    let mut dice = Dice(params.seed);
    let mut event = Tournament::new(name, System::Swiss, params.rounds);
    event.test = true;
    event.accelerated = params.accelerated;
    event.black_first = dice.roll(2) == 1;
    let from_start = params.players.saturating_sub(if params.rounds > 1 { params.late } else { 0 }).max(2);
    let players = (1..=from_start).map(|n| invented(&mut dice, params, n)).collect();
    event.add_players(players)?;
    Ok((event, dice))
}

/// Who asks to be away, who leaves and who arrives before the next pairing.
pub fn before_pairing(event: &mut Tournament, dice: &mut Dice, params: &Params) -> Result<(), Error> {
    let round = event.rounds.len() as u32 + 1;
    let coming = params.players.saturating_sub(event.players.len() as u32);
    if round > 1 && coming > 0 {
        // Spread over the rounds still to come.
        let now = coming.div_ceil(params.rounds + 1 - round);
        let first = event.players.len() as u32 + 1;
        let players = (first..first + now).map(|n| invented(dice, params, n)).collect();
        event.add_players(players)?;
    }
    for player in &mut event.players {
        if player.withdrawn_from_round.is_some() {
            continue;
        }
        if round > 1 && dice.share(params.withdrawals) {
            player.withdrawn_from_round = Some(round);
        } else if dice.share(params.byes) {
            player.requested.insert(round, ByeType::Half);
        }
    }
    Ok(())
}

pub fn play(event: &mut Tournament, dice: &mut Dice, params: &Params) -> Result<(), Error> {
    let index = event.rounds.len() - 1;
    let rating = |event: &Tournament, n: u32| event.players[n as usize - 1].rating.unwrap_or(params.mean);
    for board in 0..event.rounds[index].boards.len() {
        let pair = &event.rounds[index].boards[board];
        let result = result(dice, params, rating(event, pair.white), rating(event, pair.black));
        event.rounds[index].boards[board].result = Some(result);
    }
    Ok(())
}

/// A whole event. It ends early where the players have run out of opponents.
/// `after` is told of each round as it is done.
pub fn generate_with(params: &Params, name: &str, mut after: impl FnMut(&Tournament)) -> Result<Tournament, Error> {
    let (mut event, mut dice) = start(params, name)?;
    let explained = params.players <= EXPLAINED;
    for _ in 0..params.rounds {
        before_pairing(&mut event, &mut dice, params)?;
        crate::set_recording(explained);
        crate::engine::any_size(true);
        let paired = event.pair_next_round();
        crate::engine::any_size(false);
        crate::set_recording(true);
        match paired {
            Ok(()) => {}
            Err(Error::NoValidPairing | Error::TooFewPlayers) if !event.rounds.is_empty() => break,
            Err(error) => return Err(error),
        }
        play(&mut event, &mut dice, params)?;
        after(&event);
    }
    Ok(event)
}

pub fn generate(params: &Params, name: &str) -> Result<Tournament, Error> {
    generate_with(params, name, |_| {})
}
