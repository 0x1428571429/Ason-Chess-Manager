//! Comparing two pairings of one round by the criteria of C.04.3, in their
//! order; "why not" another opponent, and who could take a seat by hand.

use std::cmp::{Ordering, Reverse};
use std::collections::BTreeSet;

use serde::Serialize;

use super::Seen;
use crate::{ByeType, Error, Round, Tournament};

/// One criterion and what a pairing costs on it; less is better.
type Cost = (u8, Vec<u32>);

/// The score that makes a player a topscorer, in half points, if this is the
/// last round (C.04.3: over half of the most there is).
fn top(t: &Tournament, round: u32) -> Option<u32> {
    (round == t.rounds_planned).then(|| round - 1)
}

/// The costs as the engine weighs them: bracket by bracket from the top, so a
/// pairing that floats fewer players overall can still be the worse one.
fn costs(t: &Tournament, round: u32, seen: &[Seen], pairs: &[(u32, u32)]) -> Vec<Cost> {
    let top = top(t, round);
    let of = |n: u32| &seen[n as usize - 1];
    let mut scores: Vec<u32> = pairs.iter().flat_map(|&(w, b)| [w, b]).filter(|&n| n > 0).map(|n| of(n).score).collect();
    scores.sort_unstable_by_key(|&n| Reverse(n));
    scores.dedup();
    let sorted = |mut v: Vec<u32>| {
        v.sort_unstable_by_key(|&n| Reverse(n));
        v
    };
    let mut costs: Vec<Cost> = vec![(5, pairs.iter().filter(|p| p.1 == 0).map(|p| of(p.0).score).collect())];
    for bracket in scores {
        let [mut down, mut c10, mut c11] = [const { Vec::<u32>::new() }; 3];
        let mut missed = [0u32; 2];
        let mut again = [0u32; 4];
        let mut gaps: [Vec<u32>; 4] = Default::default();
        for &(w, b) in pairs.iter().filter(|p| p.1 > 0) {
            let (white, black) = (of(w), of(b));
            let (high, low) = if white.score >= black.score { (white, black) } else { (black, white) };
            if high.score >= bracket && low.score < bracket {
                down.push(high.score);
            }
            if low.score != bracket {
                continue;
            }
            let gap = high.score - low.score;
            if gap > 0 {
                // C14 to C17: floating the same way again, one or two rounds later.
                for (i, (player, way, ago)) in [(high, 1, 0), (low, -1, 0), (high, 1, 1), (low, -1, 1)].into_iter().enumerate() {
                    if player.floats[ago] == way {
                        again[i] += 1;
                        gaps[i].push(gap);
                    }
                }
            }
            for (player, got) in [(white, "w"), (black, "b")] {
                if !player.preference.is_empty() && player.preference != got {
                    missed[0] += 1;
                    if player.strength >= 2 {
                        missed[1] += 1;
                    }
                }
                if top.is_some_and(|top| player.score > top) {
                    let after = i64::from(player.white) - i64::from(player.black) + if got == "w" { 1 } else { -1 };
                    if after.abs() > 2 {
                        c10.push(1);
                    }
                    if player.strength == 3 && player.preference != got {
                        c11.push(1);
                    }
                }
            }
        }
        costs.extend([
            (6, vec![down.len() as u32]),
            (7, sorted(down)),
            (10, vec![c10.len() as u32]),
            (11, vec![c11.len() as u32]),
            (12, vec![missed[0]]),
            (13, vec![missed[1]]),
        ]);
        costs.extend(again.iter().enumerate().map(|(i, &n)| (14 + i as u8, vec![n])));
        costs.extend(gaps.into_iter().enumerate().map(|(i, v)| (18 + i as u8, sorted(v))));
    }
    costs
}

/// Downfloaters (C6): one for every game between two scores.
fn floaters(seen: &[Seen], pairs: &[(u32, u32)]) -> u32 {
    let score = |n: u32| seen[n as usize - 1].score;
    pairs.iter().filter(|&&(w, b)| b > 0 && score(w) != score(b)).count() as u32
}

/// The first criterion on which `a` and `b` differ, whether `a` is worse, and
/// by how much.
fn first_difference(a: &[Cost], b: &[Cost]) -> Option<(u8, bool, u32)> {
    a.iter().zip(b).find_map(|((criterion, a), (_, b))| match a.cmp(b) {
        Ordering::Equal => None,
        order => Some((*criterion, order == Ordering::Greater, a.iter().sum::<u32>().abs_diff(b.iter().sum()).max(1))),
    })
}

pub(super) fn relaxed(t: &Tournament, round: u32, seen: &[Seen], pairs: &[(u32, u32)]) -> Vec<String> {
    // A criterion is costed bracket by bracket: each is named once.
    let missed: BTreeSet<u8> = costs(t, round, seen, pairs)
        .into_iter()
        .filter(|(criterion, cost)| (10..=17).contains(criterion) && cost.iter().any(|&n| n > 0))
        .map(|(criterion, _)| criterion)
        .collect();
    missed.into_iter().map(|criterion| format!("C{criterion}")).collect()
}

/// What tells the arbiter's round from the engine's, by the first criterion that
/// does. `t` holds the rounds before `round` only.
pub(crate) fn why_differs(t: &Tournament, round: u32, engine: &[(u32, u32)], actual: &[(u32, u32)]) -> WhyNot {
    let seen = t.seen_before(round);
    let before = Before { t: t.clone(), round, seen, present: Vec::new() };
    for &(w, b) in actual.iter().filter(|p| p.1 > 0 && !engine.contains(p)) {
        if let Some(round) = before.met(w, b) {
            return WhyNot::Met { round };
        }
        if before.forbidden(w, b) {
            return WhyNot::Forbidden;
        }
        if before.same_absolute(w, b) {
            return WhyNot::Colour;
        }
    }
    let (now, then) = (before.costs(actual), before.costs(engine));
    match first_difference(&now, &then) {
        None => WhyNot::Equal,
        Some((criterion, false, _)) => WhyNot::Better { criterion },
        Some((criterion, true, _)) => {
            let (then, now) = (floaters(&before.seen, actual), floaters(&before.seen, engine));
            if then > now { WhyNot::Floaters { then, now, criterion } } else { WhyNot::Worse { criterion } }
        }
    }
}

/// Why a player does not meet another in place of their opponent.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WhyNot {
    Met { round: u32 },
    Forbidden,
    Absent { player: u32 },
    /// Both must have the same colour (C3).
    Colour,
    /// The others could then not all be paired (C4).
    Unpairable,
    Floaters { then: u32, now: u32, criterion: u8 },
    Worse { criterion: u8 },
    Equal,
    /// Better on paper: the round was changed by hand or results since.
    Better { criterion: u8 },
}

/// One possible opponent for a seat that is filled by hand.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub player: u32,
    /// 100 for the engine's own choice; nothing when it may not be.
    pub suitability: Option<u8>,
    /// Their score less the other's, in points.
    pub diff: f64,
    pub colour_ok: bool,
    /// The round in which the two have met.
    pub met: Option<u32>,
    pub forbidden: bool,
    pub floats: bool,
    /// Whether the others can still all be paired.
    pub rest: bool,
}

/// How many candidates are tried out, the nearest in score and number first:
/// each is a pairing of the whole field.
fn tried_of(players: usize) -> usize {
    if players > 200 { 8 } else { 60 }
}

/// The round as it stood before it was paired.
struct Before {
    t: Tournament,
    round: u32,
    seen: Vec<Seen>,
    present: Vec<u32>,
}

impl Before {
    fn new(t: &Tournament, round: u32) -> Self {
        let paired = t.rounds.get(round as usize - 1);
        let mut before = t.clone();
        before.rounds.truncate(round as usize - 1);
        let present = (1..=t.players.len() as u32)
            .filter(|&n| match paired {
                Some(r) => !r.byes.iter().any(|b| b.player == n && b.kind != ByeType::Pairing),
                None => before.absence(n).is_none(),
            })
            .collect();
        let seen = t.seen_before(round);
        Self { t: before, round, seen, present }
    }

    fn met(&self, a: u32, b: u32) -> Option<u32> {
        (1..).zip(&self.t.rounds).find_map(|(n, r): (u32, &Round)| r.boards.iter().any(|g| (g.white, g.black) == (a, b) || (g.white, g.black) == (b, a)).then_some(n))
    }

    fn forbidden(&self, a: u32, b: u32) -> bool {
        self.t.forbidden_groups(self.round, true).iter().any(|g| g.contains(&a) && g.contains(&b))
    }

    fn same_absolute(&self, a: u32, b: u32) -> bool {
        let (a, b) = (&self.seen[a as usize - 1], &self.seen[b as usize - 1]);
        let top = top(&self.t, self.round).is_some_and(|top| a.score > top || b.score > top);
        !top && a.strength == 3 && b.strength == 3 && a.preference == b.preference
    }

    /// The engine's answer for the players here without `held`.
    fn answer(&self, held: &[u32]) -> Result<Vec<(u32, u32)>, Error> {
        let mut out: Vec<u32> = (1..=self.t.players.len() as u32).filter(|n| !self.present.contains(n)).collect();
        out.extend_from_slice(held);
        let mut without = self.t.clone();
        for player in &mut without.players {
            player.requested.remove(&self.round);
            player.present = true;
        }
        // Whoever has withdrawn is out already.
        let held: Vec<u32> = out.into_iter().filter(|&n| without.absence(n).is_none()).collect();
        let (round, _) = without.swiss_round_without(&held)?;
        let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| (b.player, 0));
        Ok(round.boards.iter().map(|b| (b.white, b.black)).chain(byes).collect())
    }

    /// The best round in which `a` meets `b`, with the colours the two would get.
    fn with(&self, a: u32, b: u32) -> Result<Vec<(u32, u32)>, Error> {
        let alone = self.present.iter().filter(|&&n| n != a && n != b).count();
        let mut rest = if alone < 2 { self.present.iter().filter(|&&n| n != a && n != b).map(|&n| (n, 0)).collect() } else { self.answer(&[a, b])? };
        rest.push(self.colours(a, b));
        Ok(rest)
    }

    /// White and black for a game of these two, by their preferences.
    fn colours(&self, a: u32, b: u32) -> (u32, u32) {
        let (x, y) = (&self.seen[a as usize - 1], &self.seen[b as usize - 1]);
        let (higher, lower) = if (Reverse(x.score), x.tpn) <= (Reverse(y.score), y.tpn) { (x, y) } else { (y, x) };
        let white = if higher.strength >= lower.strength {
            match higher.preference.as_str() {
                "b" => lower.tpn,
                "w" => higher.tpn,
                _ if higher.tpn % 2 == 1 => higher.tpn,
                _ => lower.tpn,
            }
        } else if lower.preference == "w" {
            lower.tpn
        } else {
            higher.tpn
        };
        (white, if white == a { b } else { a })
    }

    fn costs(&self, pairs: &[(u32, u32)]) -> Vec<Cost> {
        costs(&self.t, self.round, &self.seen, pairs)
    }
}

impl Tournament {
    /// Why `player` does not meet `other` in `round`. Reads only.
    pub fn why_not(&self, round: u32, player: u32, other: u32) -> Result<WhyNot, Error> {
        let count = self.players.len() as u32;
        if round == 0 || round as usize > self.rounds.len() || player == other || [player, other].iter().any(|&n| n == 0 || n > count) {
            return Err(Error::NoSuchEntry);
        }
        let before = Before::new(self, round);
        if let Some(round) = before.met(player, other) {
            return Ok(WhyNot::Met { round });
        }
        if before.forbidden(player, other) {
            return Ok(WhyNot::Forbidden);
        }
        if let Some(&player) = [player, other].iter().find(|n| !before.present.contains(n)) {
            return Ok(WhyNot::Absent { player });
        }
        if before.same_absolute(player, other) {
            return Ok(WhyNot::Colour);
        }
        // Against what the engine said, not what was changed by hand since.
        let now = match self.desk.traces.get(&round) {
            Some(trace) => trace.boards.iter().map(|b| (b.white.tpn, b.black.tpn)).chain(trace.bye.iter().map(|b| (b.tpn, 0))).collect(),
            None => self.current_pairs(round),
        };
        let then = match before.with(player, other) {
            Ok(pairs) => pairs,
            Err(Error::NoValidPairing) => return Ok(WhyNot::Unpairable),
            Err(error) => return Err(error),
        };
        let (a, b) = (before.costs(&then), before.costs(&now));
        Ok(match first_difference(&a, &b) {
            None => WhyNot::Equal,
            Some((criterion, false, _)) => WhyNot::Better { criterion },
            Some((criterion, true, _)) => {
                let (then, now) = (floaters(&before.seen, &then), floaters(&before.seen, &now));
                if then > now { WhyNot::Floaters { then, now, criterion } } else { WhyNot::Worse { criterion } }
            }
        })
    }

    /// Who could meet `player` in the round about to be paired or in `round`,
    /// the best first; those who may not are at the end. Reads only.
    pub fn candidates(&self, round: u32, player: u32) -> Result<Vec<Candidate>, Error> {
        if round == 0 || round as usize > self.rounds.len() + 1 || player == 0 || player as usize > self.players.len() {
            return Err(Error::NoSuchEntry);
        }
        let before = Before::new(self, round);
        let mine = before.seen[player as usize - 1].score;
        let mut others: Vec<u32> = before.present.iter().copied().filter(|&n| n != player).collect();
        others.sort_by_key(|&n| (before.seen[n as usize - 1].score.abs_diff(mine), n));
        let engine = before.answer(&[]).ok();
        let best = engine.as_deref().map(|pairs| before.costs(pairs));
        let mut tried = 0;
        let mut list: Vec<Candidate> = others
            .into_iter()
            .map(|other| {
                let met = before.met(player, other);
                let forbidden = before.forbidden(player, other);
                let score = before.seen[other as usize - 1].score;
                let colour_ok = !before.same_absolute(player, other);
                let chosen = engine.as_ref().is_some_and(|e| e.contains(&(player, other)) || e.contains(&(other, player)));
                let allowed = met.is_none() && !forbidden && colour_ok;
                let mut rest = chosen;
                let mut suitability = chosen.then_some(100);
                if allowed && !chosen && tried < tried_of(self.players.len()) {
                    tried += 1;
                    if let Ok(pairs) = before.with(player, other) {
                        rest = true;
                        suitability = Some(best.as_ref().map_or(99, |best| suit(&before.costs(&pairs), best)));
                    }
                } else if allowed && !chosen {
                    // Far down a large field: not tried out.
                    rest = true;
                }
                Candidate { player: other, suitability, diff: (f64::from(score) - f64::from(mine)) / 2.0, colour_ok, met, forbidden, floats: score != mine, rest }
            })
            .collect();
        list.sort_by_key(|c| (c.met.is_some() || c.forbidden, Reverse(c.suitability), c.player));
        Ok(list)
    }
}

/// 99 for as good as the engine's; less the earlier the criterion it is worse
/// on, and a little less the more it misses it by.
fn suit(mine: &[Cost], best: &[Cost]) -> u8 {
    let Some((criterion, worse, by)) = first_difference(mine, best) else { return 99 };
    if !worse {
        return 99;
    }
    let base: u8 = match criterion {
        0..=5 => 20,
        6 => 30,
        7 => 40,
        8..=10 => 45,
        11 => 50,
        12 => 60,
        13 => 65,
        14 => 70,
        15 => 75,
        16 => 80,
        17 => 85,
        _ => 90,
    };
    base.saturating_sub((2 * by.saturating_sub(1)).min(9) as u8)
}
