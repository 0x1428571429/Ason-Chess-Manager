//! Team standings with the team tie-breaks of C.07, and the board prizes.
//! A bye or a match not played is counted against a dummy opponent with the
//! team's own totals.

use serde::{Deserialize, Serialize};

use crate::Tournament;

use super::{score::halves_for, Primary};

/// Team tie-breaks. The extended Sonneborn-Berger scores multiply the
/// opponent's total (first letters) by the score made against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TeamBreak {
    Mp,
    Gp,
    Direct,
    /// Opponents' match points times own game points (EMGSB).
    SbMpGp,
    /// EMMSB.
    SbMpMp,
    /// EGGSB.
    SbGpGp,
    BuchholzMp,
    BuchholzGp,
    Wins,
    /// Board count: points weighted by board number, the lower the better.
    BoardCount,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamRow {
    pub rank: u32,
    pub team: u32,
    pub played: u32,
    pub mp: u32,
    pub gp: f64,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardRow {
    /// 0 is the reserves.
    pub board: u32,
    pub rank: u32,
    pub player: u32,
    pub team: u32,
    pub games: u32,
    pub points: f64,
    pub percent: f64,
    pub performance: Option<u32>,
}

struct Met {
    /// None: the dummy opponent.
    opponent: Option<u32>,
    mp: u32,
    gp: u32,
}

#[derive(Default)]
struct Totals {
    mp: u32,
    gp: u32,
    wins: u32,
    board_count: u32,
    met: Vec<Met>,
}

impl Tournament {
    pub fn team_breaks(&self) -> Vec<TeamBreak> {
        let Some(event) = &self.teams else { return Vec::new() };
        if !event.rules.tie_breaks.is_empty() {
            return event.rules.tie_breaks.clone();
        }
        let other = match event.rules.primary {
            Primary::Mp => TeamBreak::Gp,
            Primary::Gp => TeamBreak::Mp,
        };
        vec![other, TeamBreak::Direct, TeamBreak::SbMpGp, TeamBreak::BuchholzMp]
    }

    fn totals(&self, rounds: u32) -> Vec<Totals> {
        let Some(event) = &self.teams else { return Vec::new() };
        let mut all: Vec<Totals> = event.teams.iter().map(|_| Totals::default()).collect();
        for round in 1..=(event.matches.len() as u32).min(rounds) {
            for entry in &event.matches[round as usize - 1] {
                let score = self.match_score(round, entry);
                if !score.complete {
                    continue;
                }
                let seats = self.seats(round, entry);
                let sides = [Some(entry.white), entry.black];
                for side in 0..2 {
                    let Some(team) = sides[side] else { continue };
                    let t = &mut all[team as usize - 1];
                    t.mp += score.mp[side];
                    t.gp += score.gp[side];
                    let played = entry.black.is_some() && entry.forfeit.is_none();
                    t.wins += u32::from(score.gp[side] > score.gp[1 - side] && entry.black.is_some());
                    t.met.push(Met { opponent: sides[1 - side].filter(|_| played), mp: score.mp[side], gp: score.gp[side] });
                    for (i, seat) in seats.iter().enumerate() {
                        let Some(player) = seat[side] else { continue };
                        let halves = match seat[1 - side] {
                            Some(_) => self.rounds[round as usize - 1].boards.iter().find_map(|b| {
                                let r = b.result?;
                                let (w, bl) = (b.white == player, b.black == player);
                                (w || bl).then(|| halves_for(r, w))
                            }),
                            None => Some(2),
                        };
                        t.board_count += halves.unwrap_or(0) * (i as u32 + 1);
                    }
                }
            }
        }
        all
    }

    /// The table after `rounds` rounds.
    pub fn team_standings(&self, rounds: u32) -> Vec<TeamRow> {
        let Some(event) = &self.teams else { return Vec::new() };
        let breaks = self.team_breaks();
        let totals = self.totals(rounds);
        let half = |n: u32| f64::from(n) / 2.0;
        let primary = |t: &Totals| if event.rules.primary == Primary::Mp { f64::from(t.mp) } else { half(t.gp) };
        let value = |t: &Totals, code: TeamBreak| -> f64 {
            // The opponent's totals, or the team's own for a dummy.
            let of = |m: &Met| m.opponent.map_or(t, |n| &totals[n as usize - 1]);
            let sum = |f: &dyn Fn(&Met) -> f64| t.met.iter().map(f).sum::<f64>();
            match code {
                TeamBreak::Mp => f64::from(t.mp),
                TeamBreak::Gp => half(t.gp),
                TeamBreak::Direct => 0.0,
                TeamBreak::SbMpGp => sum(&|m| f64::from(of(m).mp) * half(m.gp)),
                TeamBreak::SbMpMp => sum(&|m| f64::from(of(m).mp) * f64::from(m.mp)),
                TeamBreak::SbGpGp => sum(&|m| half(of(m).gp) * half(m.gp)),
                TeamBreak::BuchholzMp => sum(&|m| f64::from(of(m).mp)),
                TeamBreak::BuchholzGp => sum(&|m| half(of(m).gp)),
                TeamBreak::Wins => f64::from(t.wins),
                TeamBreak::BoardCount => half(t.board_count),
            }
        };
        let mut values: Vec<Vec<f64>> = totals.iter().map(|t| breaks.iter().map(|&code| value(t, code)).collect()).collect();
        let mut groups: Vec<Vec<usize>> = vec![(0..totals.len()).collect()];
        let split = |groups: Vec<Vec<usize>>, key: &dyn Fn(usize, &[usize]) -> f64| -> Vec<Vec<usize>> {
            groups
                .into_iter()
                .flat_map(|group| {
                    let mut keyed: Vec<(f64, usize)> = group.iter().map(|&i| (key(i, &group), i)).collect();
                    keyed.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                    keyed.chunk_by(|a, b| a.0 == b.0).map(|c| c.iter().map(|&(_, i)| i).collect()).collect::<Vec<Vec<usize>>>()
                })
                .collect()
        };
        groups = split(groups, &|i, _| primary(&totals[i]));
        for (column, &code) in breaks.iter().enumerate() {
            if code == TeamBreak::Direct {
                // C.07 6: only when everyone level has met everyone else level.
                let direct = |i: usize, group: &[usize]| -> Option<f64> {
                    let mut score = 0.0;
                    for &other in group.iter().filter(|&&o| o != i) {
                        let met: Vec<&Met> = totals[i].met.iter().filter(|m| m.opponent == Some(other as u32 + 1)).collect();
                        if met.is_empty() {
                            return None;
                        }
                        score += met.iter().map(|m| if event.rules.primary == Primary::Mp { f64::from(m.mp) } else { half(m.gp) }).sum::<f64>() / met.len() as f64;
                    }
                    Some(score)
                };
                for group in groups.iter().filter(|g| g.len() > 1) {
                    if let Some(all) = group.iter().map(|&i| direct(i, group)).collect::<Option<Vec<f64>>>() {
                        group.iter().zip(all).for_each(|(&i, v)| values[i][column] = v);
                    }
                }
            }
            let sign = if code == TeamBreak::BoardCount { -1.0 } else { 1.0 };
            groups = split(groups, &|i, _| sign * values[i][column]);
        }
        let mut rows = Vec::new();
        for group in groups {
            let rank = rows.len() as u32 + 1;
            rows.extend(group.into_iter().map(|i| TeamRow { rank, team: i as u32 + 1, played: totals[i].met.len() as u32, mp: totals[i].mp, gp: half(totals[i].gp), values: values[i].clone() }));
        }
        rows
    }

    /// Games needed to be ranked on a board.
    pub fn min_board_games(&self) -> u32 {
        let set = self.teams.as_deref().and_then(|e| e.rules.min_games);
        set.unwrap_or_else(|| (self.rounds_planned * 3).div_ceil(5).max(1))
    }

    /// Players by their place in their team's order, ranked among those with
    /// enough games played over the board.
    pub fn board_standings(&self) -> Vec<BoardRow> {
        let Some(event) = &self.teams else { return Vec::new() };
        let least = self.min_board_games();
        let mut rows = Vec::new();
        for (team, entry) in (1..).zip(&event.teams) {
            for (place, &player) in entry.members.iter().enumerate() {
                let (mut games, mut halves, mut opponents) = (0, 0, Vec::new());
                for round in &self.rounds {
                    for b in &round.boards {
                        let (white, black) = (b.white == player, b.black == player);
                        let Some(result) = b.result.filter(|r| (white || black) && !r.forfeit() && *r != crate::GameResult::Adjourned) else { continue };
                        games += 1;
                        halves += halves_for(result, white);
                        opponents.extend(self.players[if white { b.black } else { b.white } as usize - 1].rating);
                    }
                }
                if games < least {
                    continue;
                }
                let percent = f64::from(halves) / f64::from(games * 2);
                let performance = (!opponents.is_empty()).then(|| {
                    let average = (opponents.iter().sum::<u32>() as f64 / opponents.len() as f64).round() as i32;
                    (average + crate::standings::rating_difference(percent) as i32).max(0) as u32
                });
                let board = if place < event.rules.boards as usize { place as u32 + 1 } else { 0 };
                rows.push(BoardRow { board, rank: 0, player, team, games, points: f64::from(halves) / 2.0, percent, performance });
            }
        }
        let by_performance = event.rules.boards_by_performance;
        let key = |r: &BoardRow| if by_performance { (f64::from(r.performance.unwrap_or(0)), r.percent) } else { (r.percent, f64::from(r.performance.unwrap_or(0))) };
        rows.sort_by(|a, b| {
            let order = (a.board == 0, a.board).cmp(&(b.board == 0, b.board));
            order.then_with(|| key(b).0.total_cmp(&key(a).0)).then_with(|| key(b).1.total_cmp(&key(a).1)).then(b.games.cmp(&a.games)).then(a.player.cmp(&b.player))
        });
        let mut at = (u32::MAX, 0);
        for row in &mut rows {
            at = if at.0 == row.board { (row.board, at.1 + 1) } else { (row.board, 1) };
            row.rank = at.1;
        }
        rows
    }
}
