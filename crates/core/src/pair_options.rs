//! What the pairing window (S10) asks for, and pairing a round in parts.

use serde::{Deserialize, Serialize};

use crate::adjust::{Action, Change};
use crate::{ByeType, Error, Round, System, Tournament};

/// The window's choices. Kept with the event, so the next round starts from them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PairOptions {
    pub accelerated: bool,
    /// Size of the accelerated group; 0 is C.04.7's.
    pub group_size: u32,
    /// Players of one club, federation or group are kept apart.
    pub avoid: bool,
    /// For how many rounds; 0 is every round.
    pub avoid_rounds: u32,
    /// "club", "federation" or "group".
    pub avoid_by: String,
    pub use_forbidden: bool,
    /// Round 1 only: "draw", "white" or "black"; empty leaves it.
    pub colour: String,
    /// The lot, for "draw".
    pub seed: u32,
    /// Pair this many tables now and the rest later; 0 is all of them.
    pub tables: u32,
    /// Pair those not checked in too (S21); asked each time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pair_unseen: bool,
}

/// What the window shows before pairing.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairPreview {
    pub options: PairOptions,
    pub round: u32,
    /// Part of the round is already paired.
    pub rest: bool,
    pub playing: u32,
    pub byes: u32,
    pub absent: u32,
    pub forbidden: u32,
    pub default_group: u32,
    pub accelerated_rounds: u32,
}

/// A player nobody is left for, and the forbidden pairs that could be lifted.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Conflict {
    /// 0 when no single player is the trouble.
    pub player: u32,
    pub pairs: Vec<[u32; 2]>,
}

impl Tournament {
    /// The accelerated group of C.04.7: half the field, rounded up to even.
    pub fn default_group(&self) -> u32 {
        self.players.len().div_ceil(4) as u32 * 2
    }

    /// Accelerated rounds still to get their virtual points.
    pub(crate) fn accelerating(&self) -> bool {
        self.accelerated && self.desk.acceleration_stopped.is_none()
    }

    /// Players who are neither away nor already seated in a part-paired round.
    fn unseated(&self) -> (Vec<u32>, u32) {
        let mut t = std::borrow::Cow::Borrowed(self);
        let mut seated = Vec::new();
        if self.rounds.last().is_some_and(|r| r.partial) {
            seated = seats(&self.rounds[self.rounds.len() - 1]);
            t.to_mut().rounds.pop();
        }
        let numbers = 1..=t.players.len() as u32;
        let present: Vec<u32> = numbers.clone().filter(|&n| t.absence(n).is_none() && !seated.contains(&n)).collect();
        let absent = numbers.filter(|&n| t.absence(n).is_some()).count() as u32;
        (present, absent)
    }

    pub fn pair_preview(&self) -> PairPreview {
        let rest = self.rounds.last().is_some_and(|r| r.partial);
        let (present, absent) = self.unseated();
        PairPreview {
            options: PairOptions {
                pair_unseen: false,
                accelerated: self.accelerating(),
                group_size: self.desk.group_a.unwrap_or(0),
                avoid: self.protect_club,
                avoid_rounds: self.desk.club_rounds(),
                avoid_by: self.desk.avoid_by().to_owned(),
                use_forbidden: !self.desk.forbidden_off,
                colour: "draw".into(),
                seed: 0,
                tables: 0,
            },
            round: self.rounds.len() as u32 + u32::from(!rest),
            rest,
            playing: present.len() as u32,
            byes: present.len() as u32 % 2,
            absent,
            forbidden: self.desk.forbidden.len() as u32,
            default_group: self.default_group(),
            accelerated_rounds: self.rounds_planned.div_ceil(2),
        }
    }

    fn take_options(&mut self, o: &PairOptions) -> Result<(), Error> {
        let started = !self.rounds.is_empty();
        if o.accelerated && !self.accelerating() {
            if started {
                return Err(Error::AccelerationLate);
            }
            self.accelerated = true;
            self.desk.acceleration_stopped = None;
        } else if !o.accelerated && self.accelerating() {
            if started {
                let round = self.rounds.len() as u32 + 1;
                self.desk.acceleration_stopped = Some(round);
                self.desk.log.push(Change { round, action: Action::AccelerationStopped, ..Change::default() });
            } else {
                self.accelerated = false;
            }
        }
        if !started {
            let size = o.group_size;
            if o.accelerated && size > 0 && (size % 2 == 1 || size as usize > self.players.len()) {
                return Err(Error::AccelerationGroup);
            }
            self.desk.group_a = (o.accelerated && size > 0).then_some(size);
            if !o.colour.is_empty() {
                self.colour_drawn = o.colour == "draw";
                self.black_first = o.colour == "black" || (self.colour_drawn && o.seed % 2 == 1);
            }
        }
        self.protect_club = o.avoid;
        self.desk.club_rounds = Some(o.avoid_rounds);
        self.desk.avoid_by = o.avoid_by.clone();
        self.desk.forbidden_off = !o.use_forbidden;
        self.desk.split = o.tables;
        Ok(())
    }

    /// Takes the window's choices and pairs; nothing changes when that fails.
    pub fn pair_with(&mut self, options: Option<&PairOptions>, ignored: &[String], at: &str) -> Result<(), Error> {
        let mut next = self.clone();
        if let Some(options) = options {
            next.take_options(options)?;
            next.pair_unseen = options.pair_unseen;
        }
        next.pair_past(ignored, at)?;
        next.pair_unseen = false;
        next.desk.split = 0;
        *self = next;
        Ok(())
    }

    /// The next round, or only its top tables (SM's split pairing): the leading
    /// players by score and number, paired among themselves.
    pub(crate) fn pair_top(&mut self) -> Result<Round, Error> {
        let tables = self.desk.split as usize;
        let (present, _) = self.unseated();
        if tables == 0 || present.len() <= tables * 2 {
            return self.pair_around_presets();
        }
        let held = self.below_the_top(present, tables);
        let (mut round, _) = self.swiss_round_without(&held)?;
        round.partial = true;
        Ok(round)
    }

    fn below_the_top(&self, mut present: Vec<u32>, tables: usize) -> Vec<u32> {
        let points: Vec<f64> = self.round_points().iter().map(|r| r.iter().sum()).collect();
        let extra = self.acceleration(self.rounds.len() as u32 + 1);
        let score = |n: u32| {
            let virtual_points = extra.get(n as usize - 1).and_then(|p| p.last()).map_or(0.0, |&halves| f64::from(halves) / 2.0);
            points.get(n as usize - 1).copied().unwrap_or(0.0) + virtual_points
        };
        present.sort_by(|&a, &b| score(b).total_cmp(&score(a)).then(a.cmp(&b)));
        present.split_off((tables * 2).min(present.len()))
    }

    /// Pairs those a part-paired round has left out, in the same round.
    pub(crate) fn pair_rest(&mut self) -> Result<(), Error> {
        let (present, _) = self.unseated();
        let mut before = self.clone();
        let Some(mut round) = before.rounds.pop() else { return Err(Error::NoSuchEntry) };
        let mut held = seats(&round);
        let tables = self.desk.split as usize;
        let more = tables > 0 && present.len() > tables * 2;
        if more {
            held.extend(before.below_the_top(present, tables));
        }
        let (added, _) = before.swiss_round_without(&held)?;
        round.boards.extend(added.boards);
        round.byes = added.byes;
        round.partial = more;
        *self.rounds.last_mut().ok_or(Error::NoSuchEntry)? = round;
        Ok(())
    }

    /// Why no legal pairing was found, as far as the forbidden pairs explain it.
    pub fn pair_conflicts(&self) -> Vec<Conflict> {
        if self.system != System::Swiss {
            return Vec::new();
        }
        let (present, _) = self.unseated();
        let barred = self.forbidden_groups(self.rounds.len() as u32 + 1, false);
        let met = |a: u32, b: u32| self.rounds.iter().flat_map(|r| &r.boards).any(|g| (g.white == a && g.black == b) || (g.white == b && g.black == a));
        let lift = |of: Option<u32>| {
            let has = |p: &&[u32; 2]| of.is_none_or(|n| p.contains(&n));
            if self.desk.forbidden_off { Vec::new() } else { self.desk.forbidden.iter().filter(has).copied().collect() }
        };
        let alone: Vec<Conflict> = present
            .iter()
            .filter(|&&a| !present.iter().any(|&b| a != b && !met(a, b) && !barred.iter().any(|g| g.contains(&a) && g.contains(&b))))
            .map(|&player| Conflict { player, pairs: lift(Some(player)) })
            .collect();
        if alone.is_empty() {
            return vec![Conflict { player: 0, pairs: lift(None) }];
        }
        alone
    }
}

/// Everyone at a table or given the allocated bye.
fn seats(round: &Round) -> Vec<u32> {
    let byes = round.byes.iter().filter(|b| b.kind == ByeType::Pairing).map(|b| b.player);
    round.boards.iter().flat_map(|b| [b.white, b.black]).chain(byes).collect()
}

impl crate::adjust::Desk {
    /// What keeping teammates apart goes by.
    pub(crate) fn avoid_by(&self) -> &str {
        if self.avoid_by.is_empty() { "club" } else { &self.avoid_by }
    }
}
