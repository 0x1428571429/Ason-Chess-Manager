//! The three examples built in (S32), with invented players. They are made
//! anew whenever one is opened, marked as samples and never published.

use serde::Deserialize;

use crate::team::TeamChange;
use crate::{Error, GameResult, Player, System, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Example {
    /// 24 players, 7 rounds Swiss, three played and the fourth paired.
    Individual,
    /// Eight teams of four, 5 rounds.
    Team,
    /// Ten players, all against all.
    RoundRobin,
}

const SURNAMES_ZH: [&str; 12] = ["赵", "钱", "孙", "李", "周", "吴", "郑", "王", "冯", "陈", "褚", "卫"];
const GIVEN_ZH: [&str; 8] = ["明远", "清扬", "子涵", "书宁", "景行", "若溪", "云帆", "思齐"];
const SURNAMES: [&str; 12] = ["Archer", "Bright", "Calder", "Dunmore", "Ellery", "Fenwick", "Garland", "Hollis", "Ivers", "Jardine", "Kestrel", "Larkin"];
const GIVEN: [&str; 8] = ["Ada", "Bram", "Cleo", "Dov", "Edie", "Finn", "Gwen", "Hal"];

fn player(n: usize, chinese: bool) -> Player {
    // 5 shares no factor with 12, so 96 players get 96 different names.
    let (s, g) = (n * 5 % 12, (n / 12 + n) % 8);
    let name = if chinese { format!("{}{}", SURNAMES_ZH[s], GIVEN_ZH[g]) } else { format!("{}, {}", SURNAMES[s], GIVEN[g]) };
    Player::named(&name, Some(2300 - 25 * n as u32))
}

/// White wins, a draw and black wins in turn.
fn play(t: &mut Tournament, round: usize) -> Result<(), Error> {
    for board in 0..t.rounds[round].boards.len() {
        let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(board + round) % 3];
        t.set_result(round, board, Some(result))?;
    }
    Ok(())
}

impl Tournament {
    pub fn example(kind: Example, chinese: bool) -> Result<Tournament, Error> {
        let (title, system, rounds) = match (kind, chinese) {
            (Example::Individual, true) => ("个人公开赛（示例）", System::Swiss, 7),
            (Example::Individual, false) => ("Open (sample)", System::Swiss, 7),
            (Example::Team, true) => ("团体赛（示例）", System::Swiss, 5),
            (Example::Team, false) => ("Team event (sample)", System::Swiss, 5),
            (Example::RoundRobin, true) => ("单循环赛（示例）", System::RoundRobin, 9),
            (Example::RoundRobin, false) => ("Round robin (sample)", System::RoundRobin, 9),
        };
        let mut t = Tournament::new(title, system, rounds);
        t.office.sample = true;
        match kind {
            Example::Team => {
                t.change_teams(TeamChange::Enable { boards: 4 })?;
                for team in 0..8 {
                    let name = if chinese { format!("{}队", SURNAMES_ZH[team]) } else { format!("Club {}", SURNAMES[team]) };
                    let players = (0..4).map(|board| player(team + 8 * board, chinese)).collect();
                    t.change_teams(TeamChange::AddTeam { name, players })?;
                }
                t.pair_next_round()?;
            }
            Example::Individual => {
                t.add_players((0..24).map(|n| player(n, chinese)).collect())?;
                for round in 0..3 {
                    t.pair_next_round()?;
                    play(&mut t, round)?;
                }
                t.pair_next_round()?;
            }
            Example::RoundRobin => {
                t.add_players((0..10).map(|n| player(n, chinese)).collect())?;
                t.pair_next_round()?;
            }
        }
        Ok(t)
    }
}
