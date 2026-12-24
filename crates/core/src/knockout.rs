//! Knockouts, alone or after round-robin groups (S16). Each game is a round;
//! a tied match gets playoff games, each a round of its own.

use serde::{Deserialize, Serialize};

use crate::pairing::berger_round;
use crate::{Board, Error, GameResult, Round, Standing, System, Tournament};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Knockout {
    /// None for a bracket alone.
    pub groups: u32,
    /// How many of each group go through.
    pub qualifiers: u32,
    /// Regular games of a match.
    pub games: u32,
    /// A group's players in the order the arbiter set; empty follows the
    /// tie-breaks.
    pub places: Vec<Vec<u32>>,
    pub stages: Vec<Stage>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// Where its first game is in `rounds`.
    pub first: u32,
    /// In bracket order; 0 is a bye.
    pub matches: Vec<(u32, u32)>,
}

#[derive(Debug, Serialize)]
pub struct KnockoutView {
    pub groups: Vec<Vec<Standing>>,
    pub stages: Vec<Vec<MatchView>>,
    /// The group and the places that have to be decided by hand.
    pub blocked: Option<(u32, u32, u32)>,
}

#[derive(Debug, Serialize)]
pub struct MatchView {
    pub a: u32,
    pub b: u32,
    /// Regular and playoff games, in half points.
    pub score: (u32, u32),
    pub winner: Option<u32>,
    pub playoffs: u32,
}

/// Seeds in the order of the standard bracket, for `size` a power of two.
fn bracket(size: u32) -> Vec<u32> {
    let mut order = vec![1];
    while (order.len() as u32) < size {
        let double = order.len() as u32 * 2;
        order = order.iter().flat_map(|&s| [s, double + 1 - s]).collect();
    }
    order
}

impl Tournament {
    /// Turns the event into groups and a bracket (`groups` 0: a bracket alone).
    pub fn set_knockout(&mut self, groups: u32, qualifiers: u32, games: u32) -> Result<(), Error> {
        if !self.rounds.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        if self.teams.is_some() {
            return Err(Error::TeamEvent);
        }
        if games == 0 || games > 8 || (groups > 0 && (qualifiers == 0 || groups * qualifiers < 2)) {
            return Err(Error::BadGroups);
        }
        self.set_system(System::RoundRobin)?;
        self.swap_last = false;
        self.knockout = Some(Box::new(Knockout { groups, qualifiers, games, ..Knockout::default() }));
        Ok(())
    }

    /// The groups, seeded in a snake down the list.
    pub fn groups(&self) -> Vec<Vec<u32>> {
        let count = self.knockout.as_deref().map_or(0, |k| k.groups);
        let mut groups = vec![Vec::new(); count as usize];
        for i in 0..if count > 0 { self.players.len() as u32 } else { 0 } {
            let (row, at) = (i / count, i % count);
            groups[if row % 2 == 0 { at } else { count - 1 - at } as usize].push(i + 1);
        }
        groups
    }

    fn group_rounds(&self) -> u32 {
        self.groups().iter().map(|g| (g.len() + g.len() % 2).saturating_sub(1) as u32).max().unwrap_or(0) * self.cycles.max(1)
    }

    /// The table of one group, worked out as a round robin of its own.
    fn group_table(&self, members: &[u32]) -> Vec<Standing> {
        let local = |n: u32| members.iter().position(|&m| m == n).map(|i| i as u32 + 1);
        let mut own = Tournament { system: System::RoundRobin, knockout: None, lots: None, ..self.clone() };
        own.players = members.iter().map(|&n| self.players[n as usize - 1].clone()).collect();
        own.exceptions.clear();
        own.rounds = self.rounds.iter().take(self.group_rounds() as usize).map(|round| {
            let mut kept = Round::default();
            kept.boards = round.boards.iter().filter_map(|b| {
                let (white, black) = (local(b.white)?, local(b.black)?);
                Some(Board { white, black, ..b.clone() })
            }).collect();
            kept.byes = round.byes.iter().filter_map(|b| local(b.player).map(|player| crate::Bye { player, ..b.clone() })).collect();
            kept
        }).collect();
        let mut rows = own.standings();
        rows.iter_mut().for_each(|row| row.number = members[row.number as usize - 1]);
        rows
    }

    /// The group table in the arbiter's order where one is set.
    fn placed(&self, group: usize, members: &[u32]) -> (Vec<Standing>, bool) {
        let mut rows = self.group_table(members);
        let set = self.knockout.as_deref().and_then(|k| k.places.get(group)).filter(|p| !p.is_empty());
        if let Some(order) = set {
            rows.sort_by_key(|row| order.iter().position(|&n| n == row.number));
            for (row, place) in rows.iter_mut().zip(1..) {
                (row.rank, row.tied) = (place, false);
            }
        }
        (rows, set.is_some())
    }

    /// The first group whose places that matter are still level, and which.
    fn blocked(&self) -> Option<(u32, u32, u32)> {
        let k = self.knockout.as_deref()?;
        self.groups().iter().enumerate().find_map(|(g, members)| {
            let (rows, by_hand) = self.placed(g, members);
            let level = |i: usize| rows[i].tied && rows[i - 1].tied && rows[i].points == rows[i - 1].points && rows[i].values == rows[i - 1].values;
            (!by_hand).then_some(())?;
            (1..rows.len().min(k.qualifiers as usize + 1)).find(|&i| level(i)).map(|i| {
                let mut end = i;
                while end + 1 < rows.len() && level(end + 1) {
                    end += 1;
                }
                let mut from = i - 1;
                while from > 0 && level(from) {
                    from -= 1;
                }
                (g as u32, from as u32 + 1, end as u32 + 1)
            })
        })
    }

    /// Sets the places of a group by hand, before the bracket is made.
    pub fn set_group_places(&mut self, group: u32, order: &[u32]) -> Result<(), Error> {
        let groups = self.groups();
        let members = groups.get(group as usize).ok_or(Error::NoSuchEntry)?;
        let mut given = order.to_vec();
        given.sort_unstable();
        if &given != members {
            return Err(Error::BadGroups);
        }
        let k = self.knockout.as_deref_mut().ok_or(Error::NoSuchEntry)?;
        if !k.stages.is_empty() {
            return Err(Error::AlreadyStarted);
        }
        k.places.resize(groups.len(), Vec::new());
        k.places[group as usize] = order.to_vec();
        Ok(())
    }

    /// The first round of the bracket.
    fn first_matches(&self) -> Result<Vec<(u32, u32)>, Error> {
        let k = self.knockout.as_deref().ok_or(Error::NoSuchEntry)?;
        let q = k.qualifiers as usize;
        let groups = self.groups();
        let tables: Vec<Vec<Standing>> = groups.iter().enumerate().map(|(g, m)| self.placed(g, m).0).collect();
        if !groups.is_empty() && q == 2 && groups.len() % 2 == 0 {
            // A1–B2, B1–A2, C1–D2, D1–C2.
            return Ok(tables.chunks(2).flat_map(|p| [(p[0][0].number, p[1][1].number), (p[1][0].number, p[0][1].number)]).collect());
        }
        // Seeds: all the winners by their group results, then all the seconds.
        let mut seeds: Vec<(u32, usize)> = Vec::new();
        for place in 0..q.min(tables.iter().map(Vec::len).min().unwrap_or(0)) {
            let mut tier: Vec<(usize, &Standing)> = tables.iter().enumerate().map(|(g, t)| (g, &t[place])).collect();
            tier.sort_by(|a, b| b.1.points.total_cmp(&a.1.points).then(a.0.cmp(&b.0)));
            seeds.extend(tier.into_iter().map(|(g, row)| (row.number, g)));
        }
        if groups.is_empty() {
            seeds = (1..=self.players.len() as u32).filter(|&n| self.absence(n).is_none()).map(|n| (n, n as usize)).collect();
        }
        let count = seeds.len() as u32;
        if count < 2 {
            return Err(Error::TooFewPlayers);
        }
        let order = bracket(count.next_power_of_two());
        let pairs = |seeds: &[(u32, usize)]| -> Vec<(Option<(u32, usize)>, Option<(u32, usize)>)> {
            let seat = |s: u32| seeds.get(s as usize - 1).copied();
            order.chunks(2).map(|p| (seat(p[0].min(p[1])), seat(p[0].max(p[1])))).collect()
        };
        // Two of one group do not meet at once: the weaker one trades places
        // with the next seed, the last with the one before.
        for _ in 0..seeds.len() * 2 {
            let Some(at) = pairs(&seeds).iter().find_map(|p| match p {
                (Some(a), Some(b)) if a.1 == b.1 => seeds.iter().position(|s| s == b),
                _ => None,
            }) else { break };
            let other = if at + 1 < seeds.len() { at + 1 } else { at - 1 };
            seeds.swap(at, other);
        }
        Ok(pairs(&seeds).into_iter().map(|(a, b)| (a.map_or(0, |s| s.0), b.map_or(0, |s| s.0))).collect())
    }

    /// The score of a match of a stage, who goes on, and the playoffs played.
    fn outcome(&self, stage: usize, (a, b): (u32, u32)) -> MatchView {
        let k = self.knockout.as_deref().expect("a knockout");
        let mut view = MatchView { a, b, score: (0, 0), winner: (b == 0).then_some(a), playoffs: 0 };
        let end = k.stages.get(stage + 1).map_or(self.rounds.len(), |s| s.first as usize);
        let games = self.rounds[k.stages[stage].first as usize..end].iter();
        for (game, round) in games.enumerate() {
            let Some(board) = round.boards.iter().find(|x| (x.white, x.black) == (a, b) || (x.white, x.black) == (b, a)) else { continue };
            let Some(result) = board.result.filter(|&r| r != GameResult::Adjourned) else { return view };
            let halves = |white: bool| match result.outcome(white) {
                op_pairing::Outcome::Win => 2,
                op_pairing::Outcome::Draw => 1,
                op_pairing::Outcome::Loss => 0,
            };
            let a_white = board.white == a;
            let (for_a, for_b) = (halves(a_white), halves(!a_white));
            view.score = (view.score.0 + for_a, view.score.1 + for_b);
            let game = game as u32;
            let decided = if game >= k.games {
                view.playoffs += 1;
                // Rapid, blitz, then armageddon, where a draw is Black's.
                match for_a.cmp(&for_b) {
                    std::cmp::Ordering::Greater => Some(a),
                    std::cmp::Ordering::Less => Some(b),
                    std::cmp::Ordering::Equal => (game >= k.games + 2).then_some(board.black),
                }
            } else if game + 1 == k.games && view.score.0 != view.score.1 {
                Some(if view.score.0 > view.score.1 { a } else { b })
            } else {
                None
            };
            view.winner = view.winner.or(decided);
        }
        view
    }

    /// Pairs the next round: a group round, the next game of the matches, a
    /// playoff for the tied ones, or the next stage of the bracket.
    pub(crate) fn pair_knockout_round(&mut self) -> Result<(), Error> {
        self.ready_to_pair()?;
        let k = self.knockout.as_deref().ok_or(Error::NoSuchEntry)?;
        let groups = self.groups();
        if groups.iter().any(|g| g.len() < 2 || g.len() <= k.qualifiers as usize) {
            return Err(Error::BadGroups);
        }
        let index = self.rounds.len() as u32;
        let group_rounds = self.group_rounds();
        let mut pairs = Vec::new();
        let mut next = None;
        if index < group_rounds {
            for members in &groups {
                let size = members.len() as u32;
                let length = size + size % 2 - 1;
                if index >= length * self.cycles.max(1) {
                    continue;
                }
                for (white, black) in berger_round(size, index % length) {
                    if let Some(black) = black {
                        let (w, b) = (members[white as usize - 1], members[black as usize - 1]);
                        pairs.push(if (index / length) % 2 == 0 { (w, b) } else { (b, w) });
                    }
                }
            }
        } else {
            let game = |matches: &[(u32, u32)], game: u32| -> Vec<(u32, u32)> {
                matches.iter().filter(|m| m.1 != 0).map(|&(a, b)| if game % 2 == 0 { (a, b) } else { (b, a) }).collect()
            };
            match k.stages.last() {
                None => {
                    if self.blocked().is_some() {
                        return Err(Error::GroupTie);
                    }
                    let matches = self.first_matches()?;
                    pairs = game(&matches, 0);
                    next = Some(matches);
                }
                Some(stage) => {
                    let played = index - stage.first;
                    let views: Vec<MatchView> = stage.matches.iter().map(|&m| self.outcome(k.stages.len() - 1, m)).collect();
                    let tied: Vec<(u32, u32)> = views.iter().filter(|v| v.winner.is_none()).map(|v| (v.a, v.b)).collect();
                    if played < k.games {
                        pairs = game(&stage.matches, played);
                    } else if !tied.is_empty() {
                        pairs = game(&tied, played);
                    } else if views.len() > 1 {
                        let winners: Vec<u32> = views.iter().filter_map(|v| v.winner).collect();
                        let matches: Vec<(u32, u32)> = winners.chunks(2).map(|p| (p[0], *p.get(1).unwrap_or(&0))).collect();
                        pairs = game(&matches, 0);
                        next = Some(matches);
                    } else {
                        return Err(Error::AllRoundsPaired);
                    }
                }
            }
        }
        let boards = pairs.into_iter().map(|(white, black)| {
            let gone = |n: u32| self.absence(n).is_some();
            let result = match (gone(white), gone(black)) {
                (false, false) => None,
                (false, true) => Some(GameResult::WhiteForfeitWin),
                (true, false) => Some(GameResult::BlackForfeitWin),
                (true, true) => Some(GameResult::DoubleForfeit),
            };
            Board { white, black, result, manual: false, verified: None }
        }).collect();
        if let Some(matches) = next {
            self.knockout.iter_mut().for_each(|k| k.stages.push(Stage { first: index, matches: matches.clone() }));
        }
        self.rounds.push(Round { boards, ..Round::default() });
        self.rounds_planned = self.rounds_planned.max(self.rounds.len() as u32).max(group_rounds);
        Ok(())
    }

    /// How far each player got, which ranks before points; in starting order.
    pub(crate) fn knockout_reach(&self) -> Vec<u32> {
        let Some(k) = self.knockout.as_deref().filter(|k| !k.stages.is_empty()) else { return Vec::new() };
        let mut reach = vec![0; self.players.len()];
        for (at, stage) in k.stages.iter().enumerate() {
            for &(a, b) in &stage.matches {
                for n in [a, b].into_iter().filter(|&n| n > 0) {
                    reach[n as usize - 1] = at as u32 * 2 + 1;
                }
                if let Some(winner) = self.outcome(at, (a, b)).winner {
                    reach[winner as usize - 1] = at as u32 * 2 + 2;
                }
            }
        }
        reach
    }

    /// A bracket adds rounds as it goes, so what the screens call planned is
    /// one more than paired until the final is decided.
    pub(crate) fn knockout_planned(&self) -> Option<u32> {
        let k = self.knockout.as_deref()?;
        let paired = self.rounds.len() as u32;
        let over = k.stages.last().is_some_and(|s| s.matches.len() == 1 && self.outcome(k.stages.len() - 1, s.matches[0]).winner.is_some());
        Some(if over { paired } else { (paired + 1).max(self.group_rounds()) })
    }

    pub(crate) fn knockout_view(&self) -> Option<KnockoutView> {
        let k = self.knockout.as_deref()?;
        let groups = self.groups();
        let finished = !groups.is_empty() && self.rounds.len() as u32 >= self.group_rounds() && self.rounds.iter().flat_map(|r| &r.boards).all(|b| b.result.is_some());
        Some(KnockoutView {
            groups: groups.iter().enumerate().map(|(g, m)| self.placed(g, m).0).collect(),
            stages: k.stages.iter().enumerate().map(|(at, s)| s.matches.iter().map(|&m| self.outcome(at, m)).collect()).collect(),
            blocked: if finished && k.stages.is_empty() { self.blocked() } else { None },
        })
    }
}
