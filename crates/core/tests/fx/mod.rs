//! The shared fixtures of the spec, section 14.3. Invented players only.
//! `mod fx;` in a test file; `fx_check.rs` keeps the copies under `fixtures/`
//! (which the window tests load) equal to what is built here.
//!
//! Results come from the small seeded generator below, not from the generator of
//! S19, which does not exist yet. When it does, these files are made again.
//!
//! Not here, because what they need has not been built or written down:
//! FX-07 (team events, S15), FX-10 (the bad data of S34), FX-14 (a publish
//! server, S17), FX-15 (mock services). FX-11 has the bbpPairings tournaments
//! only. FX-13 is in `fide.rs`, without the exercises on teams.

#![allow(dead_code)]

pub mod fide;

use std::path::PathBuf;

use op_core::{latin_name, Bye, ByeType, GameResult, Player, Source, System, Tournament};

pub const SEED: u64 = 20261224;

/// `fixtures/` at the top of the repository.
pub fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Player `n` of FX-02.
fn player(n: u32) -> Player {
    Player {
        rating: Some(2420 - 20 * n),
        fide_id: Some(u64::from(8_600_000 + n)),
        federation: "CHN".into(),
        birth: (2000 + n % 15).to_string(),
        sex: if n % 2 == 1 { "m" } else { "f" }.into(),
        ..Player::named(&format!("Player{n:02}"), None)
    }
}

fn event(name: &str, system: System, rounds: u32, players: Vec<Player>) -> Tournament {
    let mut t = Tournament::new(name, system, rounds);
    if !players.is_empty() {
        t.add_players(players).unwrap();
    }
    t
}

fn first(n: u32) -> Vec<Player> {
    (1..=n).map(player).collect()
}

/// Empty Dutch Swiss of 9 rounds, every setting as it starts.
pub fn fx01() -> Tournament {
    event("FX-01", System::Swiss, 9, Vec::new())
}

/// 40 players, 2400 down to 1620, nothing paired. The allocated bye is worth a
/// win and two half-point byes are allowed, which is how an event starts.
pub fn fx02() -> Tournament {
    event("FX-02", System::Swiss, 9, first(40))
}

/// splitmix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// Pairs the next round and enters every result.
fn play_round(t: &mut Tournament, dice: &mut Dice) {
    t.pair_next_round().unwrap();
    let round = t.rounds.len() - 1;
    for board in 0..t.rounds[round].boards.len() {
        let game = &t.rounds[round].boards[board];
        let rating = |n: u32| i64::from(t.players[n as usize - 1].rating.unwrap_or(0));
        // White's chance in percent, from the rating difference; a fifth are draws.
        let white = (50 + (rating(game.white) - rating(game.black)) / 8).clamp(10, 90);
        let roll = (dice.roll() % 100) as i64;
        let result = if roll < white - 10 {
            GameResult::WhiteWins
        } else if roll < white + 10 {
            GameResult::Draw
        } else {
            GameResult::BlackWins
        };
        t.set_result(round, board, Some(result)).unwrap();
    }
}

/// FX-02 played for `k` rounds under another scoring: the same dice, other pairings.
pub fn fx02_scored(k: u32, scoring: op_core::Scoring) -> Tournament {
    let mut t = fx02();
    t.scoring = scoring;
    let mut dice = Dice(SEED);
    for _ in 0..k {
        play_round(&mut t, &mut dice);
    }
    t
}

/// FX-02@Rk: rounds 1 to `k` paired and played.
pub fn fx02_at(k: u32) -> Tournament {
    let mut t = fx02();
    let mut dice = Dice(SEED);
    for _ in 0..k {
        play_round(&mut t, &mut dice);
    }
    t
}

/// FX-02@Rk+: round `k + 1` paired, with no results.
pub fn fx02_at_plus(k: u32) -> Tournament {
    let mut t = fx02_at(k);
    t.pair_next_round().unwrap();
    t
}

/// 11 players, so that there is a bye.
pub fn fx03() -> Tournament {
    event("FX-03", System::Swiss, 9, first(11))
}

/// 2000 players for the timings. Twenty points a place would go below zero, so
/// ratings run from 2599 down to 600, one a place.
fn large(name: &str, rounds: u32) -> Tournament {
    let players = (1..=2000)
        .map(|n| Player {
            name: format!("Player{n:04}"),
            rating: Some(2600 - n),
            fide_id: Some(u64::from(8_700_000 + n)),
            ..player(n)
        })
        .collect();
    event(name, System::Swiss, rounds, players)
}

pub fn fx04() -> Tournament {
    large("FX-04", 9)
}

pub fn fx05() -> Tournament {
    large("FX-05", 23)
}

/// Round robin (Berger), not paired.
pub fn fx06() -> Tournament {
    event("FX-06", System::RoundRobin, 5, first(6))
}

pub fn fx06b() -> Tournament {
    event("FX-06b", System::RoundRobin, 9, first(10))
}

/// FX-02 with Chinese placeholder names and their pinyin.
pub fn fx08() -> Tournament {
    let mut names: Vec<String> = ["张三", "李四", "王五", "赵六", "周七", "孙八", "吴九", "郑十"].map(String::from).into();
    names.extend(["冯", "陈", "杨", "黄"].iter().flat_map(|s| "甲乙丙丁戊己庚辛".chars().map(move |g| format!("{s}{g}"))));
    let players = first(40)
        .into_iter()
        .zip(names)
        .map(|(p, name)| Player { latin_name: latin_name(&name).unwrap(), name, ..p })
        .collect();
    event("FX-08", System::Swiss, 9, players)
}

/// Five rounds of FX-02 in which 5 took a half-point bye and 7 a zero-point bye
/// in round 3, 11 entered for round 3, and 9 has withdrawn from round 6.
pub fn fx09() -> Tournament {
    let mut t = fx02();
    t.name = "FX-09".into();
    t.players[4].requested.insert(3, ByeType::Half);
    t.players[6].requested.insert(3, ByeType::Zero);
    // 11 keeps its number: away for rounds 1 and 2, then marked as a late entry.
    t.players[10].requested.extend([(1, ByeType::Zero), (2, ByeType::Zero)]);
    let mut dice = Dice(SEED);
    for _ in 0..2 {
        play_round(&mut t, &mut dice);
    }
    for round in &mut t.rounds {
        for bye in round.byes.iter_mut().filter(|b| b.player == 11) {
            *bye = Bye { source: Source::LateEntry, ..bye.clone() };
        }
    }
    t.players[10].requested.clear();
    t.players[10].entered_at_round = 3;
    for _ in 2..5 {
        play_round(&mut t, &mut dice);
    }
    t.withdraw(9, 6, true).unwrap();
    t
}

/// FX-12: the FIDE rating list of "2026-11" or "2026-12", 500 players, all of
/// FX-02 among them. In December players 1, 2 and 3 have new ratings and player
/// 4 a new name.
pub fn fx12(version: &str) -> String {
    let december = match version {
        "2026-11" => false,
        "2026-12" => true,
        _ => panic!("FX-12 has 2026-11 and 2026-12"),
    };
    let row = |id: &str, name: &str, fed: &str, sex: &str, title: [&str; 2], rating: &str, born: &str| {
        let [open, women] = title;
        format!("{id:<15}{name:<61}{fed:<4}{sex:<4}{open:<5}{women:<5}{rating:<6}{born:<7}Flag\r\n")
    };
    let mut text = row("ID Number", "Name", "Fed", "Sex", ["Tit", "WTit"], "SRtng", "B-day");
    for n in 1..=500 {
        let p = player(n.min(40));
        let (id, name, rating, born, sex) = if n <= 40 {
            let mut rating = p.rating.unwrap();
            if december && n <= 3 {
                rating += 10 * n;
            }
            let name = if december && n == 4 { "Player04, Renamed".into() } else { p.name };
            (p.fide_id.unwrap(), name, rating, p.birth, p.sex)
        } else {
            let sex = if n % 2 == 1 { "m" } else { "f" };
            (u64::from(8_610_000 + n), format!("Listed{n:03}"), 1400 + n, (1970 + n % 40).to_string(), sex.into())
        };
        text += &row(&id.to_string(), &name, "CHN", &sex.to_uppercase(), ["", ""], &rating.to_string(), &born);
    }
    text
}

/// A file of `fixtures/FX-11`.
pub fn fx11(name: &str) -> String {
    std::fs::read_to_string(dir().join("FX-11").join(name)).unwrap()
}
