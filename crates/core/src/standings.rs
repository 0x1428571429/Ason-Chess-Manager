//! Standings and tie-breaks after FIDE Handbook C.07 (applied from 1 March
//! 2026). Article numbers refer to that text.

use std::cmp::Ordering;

use op_pairing::{ByeKind, Outcome, Round as Played};
use serde::{Deserialize, Deserializer, Serialize};

use crate::byes::{category, voluntary};
use crate::{GameResult, System, Tournament};

/// How many tie-breaks a tournament may list.
pub const MAX_TIE_BREAKS: usize = 10;

/// The acronyms of article 5, and the two columns an arbiter fills in by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Code {
    DE,
    WIN,
    WON,
    BPG,
    BWG,
    PS,
    REP,
    STD,
    TPN,
    BH,
    AOB,
    FB,
    SB,
    KS,
    ARO,
    TPR,
    PTP,
    APRO,
    APPO,
    RTNG,
    MANUAL,
    PLAYOFF,
    // For teams: kept in files, counted as nothing until there are teams.
    MPvGP,
    ESB,
    EDE,
    SSSC,
    BC,
    TBR,
    BBE,
}

impl Code {
    pub fn team(self) -> bool {
        matches!(self, Code::MPvGP | Code::ESB | Code::EDE | Code::SSSC | Code::BC | Code::TBR | Code::BBE)
    }

    /// Built on the opponents' ratings or performances (article 10).
    pub fn rated(self) -> bool {
        matches!(self, Code::ARO | Code::TPR | Code::PTP | Code::APRO | Code::APPO | Code::RTNG)
    }

    /// Never in a round robin (article 8).
    pub fn swiss_only(self) -> bool {
        matches!(self, Code::BH | Code::AOB | Code::FB)
    }

    pub fn allows(self, modifier: Modifier) -> bool {
        match self {
            _ if modifier == Modifier::None => true,
            Code::BH | Code::FB => true,
            Code::SB | Code::ARO | Code::PS => modifier == Modifier::C1,
            _ => false,
        }
    }
}

/// Article 14: values left out of a sum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modifier {
    #[default]
    #[serde(rename = "NONE")]
    None,
    C1,
    C2,
    M1,
    M2,
}

impl Modifier {
    /// (lowest values cut, highest values cut)
    fn cuts(self) -> (usize, usize) {
        match self {
            Modifier::None => (0, 0),
            Modifier::C1 => (1, 0),
            Modifier::C2 => (2, 0),
            Modifier::M1 => (1, 1),
            Modifier::M2 => (2, 2),
        }
    }
}

/// One line of the tie-break list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TieBreakSpec {
    pub code: Code,
    pub modifier: Modifier,
    /// TPN and RTNG: the other way round (articles 7.8 and 10.6).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// DE: count forfeits as games (article 6.1.1).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forfeits: bool,
    /// KS: the limit moved up or down, in half points (article 14.5).
    #[serde(skip_serializing_if = "is_zero")]
    pub limit: i8,
}

fn is_zero(n: &i8) -> bool {
    *n == 0
}

impl TieBreakSpec {
    pub const fn new(code: Code) -> Self {
        TieBreakSpec { code, modifier: Modifier::None, reverse: false, forfeits: false, limit: 0 }
    }

    pub const fn with(code: Code, modifier: Modifier) -> Self {
        TieBreakSpec { modifier, ..Self::new(code) }
    }

    /// As it is written in a report: BH-C1.
    pub fn label(&self) -> String {
        match self.modifier {
            Modifier::None => format!("{:?}", self.code),
            modifier => format!("{:?}-{modifier:?}", self.code),
        }
    }

    /// Without the parts its code has no use for.
    fn normal(mut self) -> Self {
        if !self.code.allows(self.modifier) {
            self.modifier = Modifier::None;
        }
        self.reverse &= matches!(self.code, Code::TPN | Code::RTNG);
        self.forfeits &= self.code == Code::DE;
        if self.code != Code::KS {
            self.limit = 0;
        }
        self
    }
}

/// Files made before the list had modifiers named each tie-break in one word.
impl<'de> Deserialize<'de> for TieBreakSpec {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        enum Old {
            Buchholz,
            BuchholzCut1,
            SonnebornBerger,
            DirectEncounter,
            Wins,
            GamesWon,
            GamesWithBlack,
            WinsWithBlack,
            Progressive,
            Koya,
            AverageOpponentRating,
            Performance,
        }
        #[derive(Deserialize)]
        struct New {
            code: Code,
            #[serde(default)]
            modifier: Modifier,
            #[serde(default)]
            reverse: bool,
            #[serde(default)]
            forfeits: bool,
            #[serde(default)]
            limit: i8,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Old(Old),
            New(New),
        }
        Ok(match Saved::deserialize(from)? {
            Saved::Old(old) => match old {
                Old::Buchholz => Self::new(Code::BH),
                Old::BuchholzCut1 => Self::with(Code::BH, Modifier::C1),
                Old::SonnebornBerger => Self::new(Code::SB),
                Old::DirectEncounter => Self::new(Code::DE),
                Old::Wins => Self::new(Code::WIN),
                Old::GamesWon => Self::new(Code::WON),
                Old::GamesWithBlack => Self::new(Code::BPG),
                Old::WinsWithBlack => Self::new(Code::BWG),
                Old::Progressive => Self::new(Code::PS),
                Old::Koya => Self::new(Code::KS),
                Old::AverageOpponentRating => Self::new(Code::ARO),
                Old::Performance => Self::new(Code::TPR),
            },
            Saved::New(n) => TieBreakSpec {
                code: n.code,
                modifier: n.modifier,
                reverse: n.reverse,
                forfeits: n.forfeits,
                limit: n.limit,
            },
        })
    }
}

/// What a result is worth, in half points. The allocated bye has its own rule
/// (`ByeRules::pab_points`); a half-point bye is worth a draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Scoring {
    pub win: u8,
    pub draw: u8,
    pub loss: u8,
    /// The same as a win or a loss when not given.
    pub forfeit_win: Option<u8>,
    pub forfeit_loss: Option<u8>,
}

impl Default for Scoring {
    fn default() -> Self {
        Scoring { win: 2, draw: 1, loss: 0, forfeit_win: None, forfeit_loss: None }
    }
}

impl Scoring {
    fn halves(&self, round: &Played) -> u8 {
        match *round {
            Played::Game { outcome, forfeit, .. } => match outcome {
                Outcome::Win if forfeit => self.forfeit_win.unwrap_or(self.win),
                Outcome::Win => self.win,
                Outcome::Draw => self.draw,
                Outcome::Loss if forfeit => self.forfeit_loss.unwrap_or(self.loss),
                Outcome::Loss => self.loss,
            },
            Played::Bye(ByeKind::Pairing | ByeKind::Full) => self.win,
            Played::Bye(ByeKind::Half | ByeKind::PairingDraw) => self.draw,
            Played::Bye(ByeKind::PairingLoss) => self.loss,
            Played::Bye(ByeKind::Zero) => 0,
        }
    }

    /// The same system for the pairing engine, which groups players by it.
    pub(crate) fn pairing(&self) -> op_pairing::Points {
        let (win, draw, loss) = (u32::from(self.win), u32::from(self.draw), u32::from(self.loss));
        op_pairing::Points {
            win,
            draw,
            loss,
            forfeit_win: self.forfeit_win.map_or(win, u32::from),
            forfeit_loss: self.forfeit_loss.map_or(loss, u32::from),
        }
    }

    fn points(&self, round: &Played) -> f64 {
        f64::from(self.halves(round)) / 2.0
    }

    pub fn fide(&self) -> bool {
        *self == Scoring::default()
    }
}

/// What happens to players still level after the last tie-break.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ranking {
    /// They share the place. Otherwise lots are drawn (article 4.2).
    pub shared_places: bool,
    /// The rating an unrated opponent counts as. Without one the rating
    /// tie-breaks are dropped while anyone is unrated (article 10).
    pub unrated: Option<u32>,
    /// The organizer emptied the list. Without this an empty list means the
    /// defaults of the system, as in files from before the list could be set.
    pub no_tie_breaks: bool,
}

/// The order drawn for players the tie-breaks left level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lots {
    /// When, in milliseconds since 1970, as the caller's clock had it.
    pub at: u64,
    /// How many rounds had all their results: the table that was drawn for.
    #[serde(default)]
    pub round: u32,
    pub groups: Vec<Vec<u32>>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Standing {
    pub rank: u32,
    pub number: u32,
    pub points: f64,
    /// One value per tie-break, in the order of `tie_break_list`.
    pub values: Vec<f64>,
    /// Level with a neighbour and no lot drawn for it.
    pub tied: bool,
}

/// How one round went into a tie-break.
#[derive(Debug, PartialEq, Serialize)]
pub struct Detail {
    pub round: u32,
    /// The opponent on the board; none for a bye.
    pub opponent: Option<u32>,
    /// The number that round offers: an opponent's score or rating, or points.
    pub base: f64,
    /// What it adds to the tie-break.
    pub value: f64,
    /// Left out by the modifier.
    pub cut: bool,
    /// The article that stood a dummy in for the opponent, or adjusted a score.
    pub rule: Option<&'static str>,
}

impl Tournament {
    /// What each player took from each finished round, in starting order.
    pub fn round_points(&self) -> Vec<Vec<f64>> {
        self.scored_histories().iter().map(|h| h.iter().map(|r| self.scoring.points(r)).collect()).collect()
    }

    /// The list as chosen, or the defaults of the system.
    pub fn chosen_tie_breaks(&self) -> Vec<TieBreakSpec> {
        use Code::*;
        match (&self.tie_breaks[..], self.system) {
            ([], _) if self.ranking.no_tie_breaks => Vec::new(),
            ([], System::Swiss) => vec![
                TieBreakSpec::with(BH, Modifier::C1),
                TieBreakSpec::new(BH),
                TieBreakSpec::new(SB),
                TieBreakSpec::new(WIN),
            ],
            ([], System::RoundRobin) => {
                vec![TieBreakSpec::new(DE), TieBreakSpec::new(SB), TieBreakSpec::new(WIN)]
            }
            (chosen, _) => chosen.to_vec(),
        }
    }

    /// Whether this one is left out because someone has no rating.
    fn unusable(&self, spec: &TieBreakSpec) -> bool {
        (spec.code.rated() && self.ranking.unrated.is_none() && self.players.iter().any(|p| p.rating.is_none()))
            || (spec.code.swiss_only() && self.system == System::RoundRobin)
            || spec.code.team()
    }

    /// The tie-breaks the standings are worked out with.
    pub fn tie_break_list(&self) -> Vec<TieBreakSpec> {
        self.chosen_tie_breaks().into_iter().filter(|s| !self.unusable(s)).collect()
    }

    /// Chosen, but not applied.
    pub fn dropped_tie_breaks(&self) -> Vec<TieBreakSpec> {
        self.chosen_tie_breaks().into_iter().filter(|s| self.unusable(s)).collect()
    }

    /// Keeps the list within its rules: ten at most and none twice.
    pub fn set_tie_breaks(&mut self, list: Vec<TieBreakSpec>) {
        let mut kept: Vec<TieBreakSpec> = Vec::new();
        for spec in list.into_iter().map(TieBreakSpec::normal) {
            if !kept.contains(&spec) && kept.len() < MAX_TIE_BREAKS {
                kept.push(spec);
            }
        }
        self.tie_breaks = kept;
    }

    pub fn standings(&self) -> Vec<Standing> {
        Table::new(self).standings()
    }

    /// The standings as they stood when round `rounds` had been played: nothing
    /// entered since counts, neither for a player nor for an opponent.
    pub fn standings_after(&self, rounds: u32) -> Vec<Standing> {
        if rounds as usize >= self.rounds.len() {
            return self.standings();
        }
        Table::new(&self.as_after(rounds)).standings()
    }

    fn as_after(&self, rounds: u32) -> Tournament {
        let mut then = self.clone();
        then.rounds.truncate(rounds as usize);
        for player in &mut then.players {
            if player.withdrawn_from_round.is_some_and(|from| from > rounds + 1) {
                player.withdrawn_from_round = None;
            }
        }
        then
    }

    /// Whether a player had not entered yet after `rounds` rounds.
    fn not_yet_in(&self, i: usize) -> bool {
        self.players[i].entered_at_round > self.rounds.len() as u32 + 1
    }

    /// The figures behind one number in the standings, round by round.
    pub fn explain(&self, number: u32, index: usize, rounds: u32) -> Vec<Detail> {
        let then;
        let tournament = if (rounds as usize) < self.rounds.len() {
            then = self.as_after(rounds);
            &then
        } else {
            self
        };
        let Some(spec) = tournament.tie_break_list().get(index).copied() else { return Vec::new() };
        let i = number as usize - 1;
        if i >= tournament.players.len() {
            return Vec::new();
        }
        match drawn_last_round(tournament).filter(|_| spec.code == Code::FB) {
            Some(drawn) => Table::new(&drawn).details(i, TieBreakSpec::with(Code::BH, spec.modifier)),
            None => Table::new(tournament).details(i, spec),
        }
    }

    /// Draws an order for every group the tie-breaks left level.
    pub fn draw_lots(&mut self, at: u64, seed: u64) {
        self.lots = None;
        let table = self.standings();
        let mut groups: Vec<Vec<u32>> = Vec::new();
        let mut i = 0;
        let order = self.tie_break_list();
        while i < table.len() {
            let mut j = i + 1;
            while j < table.len()
                && table[j].tied
                && table[j].points == table[i].points
                && table[j].values[..order.len()] == table[i].values[..]
            {
                j += 1;
            }
            if j - i > 1 {
                groups.push(table[i..j].iter().map(|s| s.number).collect());
            }
            i = j;
        }
        // xorshift64*: enough to draw lots, and the same on every platform.
        let mut state = seed | 1;
        let mut next = |below: usize| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as usize % below
        };
        for group in &mut groups {
            for k in (1..group.len()).rev() {
                group.swap(k, next(k + 1));
            }
        }
        self.lots = Some(Lots { at, round: self.finished_rounds(), groups });
    }

    fn finished_rounds(&self) -> u32 {
        self.rounds.iter().take_while(|r| r.boards.iter().all(|b| b.result.is_some())).count() as u32
    }

    pub fn undo_lots(&mut self) {
        self.lots = None;
    }
}

struct Table<'a> {
    tournament: &'a Tournament,
    histories: Vec<Vec<Played>>,
    points: Vec<f64>,
    /// Art. 16.3: a player's score as it counts in an opponent's tie-break.
    adjusted: Vec<f64>,
}

/// One round's part in a sum that a modifier can cut.
#[derive(Clone)]
struct Part {
    round: u32,
    opponent: Option<u32>,
    /// Orders the parts from least to most significant.
    base: f64,
    value: f64,
    voluntary: bool,
    cut: bool,
    rule: Option<&'static str>,
}

/// Article 14 with the exception of article 16.5.
fn cut(parts: &mut [Part], modifier: Modifier) {
    let (low, high) = modifier.cuts();
    let least = |a: &Part, b: &Part| a.base.total_cmp(&b.base).then(a.value.total_cmp(&b.value));
    for _ in 0..low {
        let lowest = parts.iter().enumerate().filter(|p| !p.1.cut).min_by(|a, b| least(a.1, b.1)).map(|p| p.0);
        let missed = parts
            .iter()
            .enumerate()
            .filter(|p| !p.1.cut && p.1.voluntary)
            .min_by(|a, b| a.1.value.total_cmp(&b.1.value))
            .map(|p| p.0);
        let target = match (missed, lowest) {
            // 16.5: the higher of the voluntary round's contribution and the
            // least significant one.
            (Some(v), Some(l)) => Some(if parts[v].value >= parts[l].value { v } else { l }),
            (_, lowest) => lowest,
        };
        if let Some(k) = target {
            parts[k].cut = true;
        }
    }
    for _ in 0..high {
        let highest = parts.iter().enumerate().filter(|p| !p.1.cut).max_by(|a, b| least(a.1, b.1)).map(|p| p.0);
        if let Some(k) = highest {
            parts[k].cut = true;
        }
    }
}

fn total(parts: &[Part]) -> f64 {
    parts.iter().filter(|p| !p.cut).map(|p| p.value).sum()
}

fn round_half_up(x: f64) -> f64 {
    (x + 0.5 + 1e-9).floor()
}

impl<'a> Table<'a> {
    fn new(tournament: &'a Tournament) -> Self {
        let scoring = &tournament.scoring;
        let mut histories = tournament.scored_histories();
        let struck: Vec<bool> = (1..=histories.len() as u32).map(|n| tournament.struck_out(n)).collect();
        for (i, history) in histories.iter_mut().enumerate() {
            for round in history {
                if let Played::Game { opponent, .. } = *round {
                    if struck[i] || struck[opponent as usize - 1] {
                        *round = Played::Bye(ByeKind::Zero);
                    }
                }
            }
        }
        let points: Vec<f64> = histories.iter().map(|h| h.iter().map(|r| scoring.points(r)).sum()).collect();
        let draw = f64::from(scoring.draw) / 2.0;
        let adjusted = histories
            .iter()
            .zip(&points)
            .map(|(history, &points)| {
                if tournament.system == System::RoundRobin {
                    return points;
                }
                history.iter().enumerate().fold(points, |total, (i, round)| {
                    // Art. 16.2.5: a requested bye with nothing but voluntary
                    // unplayed rounds after it counts as a draw.
                    if matches!(round, Played::Bye(_)) && category(history, i) == Some(5) {
                        total - scoring.points(round) + draw
                    } else {
                        total
                    }
                })
            })
            .collect();
        Table { tournament, histories, points, adjusted }
    }

    fn round_robin(&self) -> bool {
        self.tournament.system == System::RoundRobin
    }

    fn score(&self, round: &Played) -> f64 {
        self.tournament.scoring.points(round)
    }

    fn draw(&self) -> f64 {
        f64::from(self.tournament.scoring.draw) / 2.0
    }

    /// Every round that goes into Buchholz (`value` is the opponent's score) and
    /// Sonneborn-Berger (that score times the points taken from it).
    fn opponents(&self, i: usize, adjusted: &[f64], sonneborn: bool) -> Vec<Part> {
        let round_robin = self.round_robin();
        let cap = self.draw() * f64::from(self.tournament.rounds_planned);
        self.histories[i]
            .iter()
            .enumerate()
            .filter_map(|(index, round)| {
                let (opponent, base, rule) = match *round {
                    // Art. 15.2: in predetermined pairings a forfeit is a game.
                    Played::Game { opponent, forfeit, .. } if !forfeit || round_robin => {
                        let them = opponent as usize - 1;
                        let changed = adjusted[them] != self.points[them];
                        (Some(opponent), adjusted[them], changed.then_some("16.3"))
                    }
                    // Art. 16.4: a dummy with the player's own score, capped.
                    Played::Game { opponent, .. } => {
                        (Some(opponent), self.points[i].min(adjusted[opponent as usize - 1]), Some("16.4.1"))
                    }
                    Played::Bye(_) if round_robin => return None,
                    Played::Bye(_) => (None, self.points[i].min(cap), Some("16.4.2")),
                };
                Some(Part {
                    round: index as u32 + 1,
                    opponent,
                    base,
                    value: if sonneborn { base * self.score(round) } else { base },
                    voluntary: !round_robin && voluntary(round),
                    cut: false,
                    rule,
                })
            })
            .collect()
    }

    fn buchholz(&self, i: usize, modifier: Modifier) -> f64 {
        let mut parts = self.opponents(i, &self.adjusted, false);
        cut(&mut parts, modifier);
        total(&parts)
    }

    /// Games that count as played over the board: (round, opponent, white,
    /// outcome). In a round robin a forfeit won counts as one too (art. 15.2).
    fn games(&self, i: usize, forfeit_wins: bool) -> impl Iterator<Item = (u32, usize, bool, Outcome)> + '_ {
        let forfeit_wins = forfeit_wins && self.round_robin();
        self.histories[i].iter().enumerate().filter_map(move |(index, round)| match *round {
            Played::Game { opponent, color, outcome, forfeit }
                if !forfeit || (forfeit_wins && outcome == Outcome::Win) =>
            {
                Some((index as u32 + 1, opponent as usize - 1, color == op_pairing::Color::White, outcome))
            }
            _ => None,
        })
    }

    fn rating(&self, i: usize) -> Option<f64> {
        self.tournament.players[i].rating.or(self.tournament.ranking.unrated).map(f64::from)
    }

    /// The ratings faced over the board and the points made against them.
    fn faced(&self, i: usize) -> (Vec<f64>, f64) {
        let mut ratings = Vec::new();
        let mut won = 0.0;
        for (_, o, _, outcome) in self.games(i, false) {
            let Some(rating) = self.rating(o) else { continue };
            ratings.push(rating);
            won += match outcome {
                Outcome::Win => 1.0,
                Outcome::Draw => 0.5,
                Outcome::Loss => 0.0,
            };
        }
        (ratings, won)
    }

    fn average(values: &[f64]) -> f64 {
        if values.is_empty() {
            0.0
        } else {
            round_half_up(values.iter().sum::<f64>() / values.len() as f64)
        }
    }

    /// Article 10.2.
    fn performance(&self, i: usize) -> f64 {
        let (ratings, won) = self.faced(i);
        if ratings.is_empty() {
            return 0.0;
        }
        Self::average(&ratings) + rating_difference(won / ratings.len() as f64)
    }

    /// Article 10.3: the lowest rating expected to make this score.
    fn perfect(&self, i: usize) -> f64 {
        let (ratings, won) = self.faced(i);
        let Some(lowest) = ratings.iter().copied().reduce(f64::min) else { return 0.0 };
        if won == 0.0 {
            return lowest - 800.0;
        }
        let highest = ratings.iter().copied().fold(lowest, f64::max);
        // Expected scores in hundredths, to add them exactly.
        let needed = (won * 100.0).round() as i64;
        let (mut low, mut high) = (lowest as i64 - 800, highest as i64 + 800);
        while low < high {
            let mid = (low + high).div_euclid(2);
            let expected: i64 = ratings.iter().map(|&r| probability(mid - r as i64)).sum();
            if expected >= needed {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        low as f64
    }

    /// The parts of the tie-breaks that are sums a modifier can cut.
    fn parts(&self, i: usize, spec: TieBreakSpec) -> Vec<Part> {
        let part = |round: u32, opponent: Option<u32>, base: f64, value: f64| Part {
            round,
            opponent,
            base,
            value,
            voluntary: false,
            cut: false,
            rule: None,
        };
        let mut parts: Vec<Part> = match spec.code {
            // FB comes here only before the last round is paired, when it is BH.
            Code::BH | Code::FB => self.opponents(i, &self.adjusted, false),
            Code::SB => self.opponents(i, &self.adjusted, true),
            Code::ARO => self
                .games(i, false)
                .filter_map(|(round, o, ..)| {
                    let rating = self.rating(o)?;
                    Some(part(round, Some(o as u32 + 1), rating, rating))
                })
                .collect(),
            Code::PS => {
                let mut running = 0.0;
                let mut parts: Vec<Part> = self.histories[i]
                    .iter()
                    .enumerate()
                    .map(|(index, r)| {
                        running += self.score(r);
                        part(index as u32 + 1, None, self.score(r), running)
                    })
                    .collect();
                // Art. 14.1.1: the score after the first round is the one cut.
                if spec.modifier == Modifier::C1 {
                    if let Some(first) = parts.first_mut() {
                        first.cut = true;
                    }
                }
                return parts;
            }
            _ => return Vec::new(),
        };
        cut(&mut parts, spec.modifier);
        parts
    }

    fn details(&self, i: usize, spec: TieBreakSpec) -> Vec<Detail> {
        let detail = |p: Part| Detail {
            round: p.round,
            opponent: p.opponent,
            base: p.base,
            value: p.value,
            cut: p.cut,
            rule: p.rule,
        };
        if matches!(spec.code, Code::BH | Code::FB | Code::SB | Code::ARO | Code::PS) {
            return self.parts(i, spec).into_iter().map(detail).collect();
        }
        let buchholz: Vec<f64> = if spec.code == Code::AOB {
            (0..self.histories.len()).map(|o| self.buchholz(o, Modifier::None)).collect()
        } else {
            Vec::new()
        };
        self.histories[i]
            .iter()
            .enumerate()
            .filter_map(|(index, round)| {
                let opponent = match *round {
                    Played::Game { opponent, .. } => Some(opponent),
                    Played::Bye(_) => None,
                };
                let them = opponent.map(|o| o as usize - 1);
                let board = !matches!(round, Played::Bye(_) | Played::Game { forfeit: true, .. });
                let points = self.score(round);
                let (base, value) = match spec.code {
                    Code::WIN => (points, self.win_of(round)),
                    Code::WON | Code::BPG | Code::BWG => {
                        (points, self.games(i, true).filter(|g| g.0 == index as u32 + 1).map(|g| counted(spec.code, g.2, g.3)).sum())
                    }
                    Code::REP => (points, elected(round)),
                    Code::STD => (points, self.standard(round)),
                    Code::KS => {
                        let them = them?;
                        (self.points[them], if self.in_koya(them, spec.limit) { points } else { 0.0 })
                    }
                    Code::AOB => {
                        let them = them.filter(|_| board)?;
                        (buchholz[them], buchholz[them])
                    }
                    Code::APRO | Code::APPO => {
                        let them = them.filter(|_| board)?;
                        let v = if spec.code == Code::APRO { self.performance(them) } else { self.perfect(them) };
                        (v, v)
                    }
                    Code::TPR | Code::PTP => {
                        let rating = self.rating(them.filter(|_| board)?)?;
                        (rating, points)
                    }
                    _ => return None,
                };
                Some(Detail { round: index as u32 + 1, opponent, base, value, cut: false, rule: None })
            })
            .collect()
    }

    fn win_of(&self, round: &Played) -> f64 {
        f64::from(u8::from(self.tournament.scoring.halves(round) == self.tournament.scoring.win))
    }

    /// Article 7.7.
    fn standard(&self, round: &Played) -> f64 {
        let scoring = &self.tournament.scoring;
        let (mine, other) = match *round {
            Played::Game { outcome, forfeit: false, .. } => {
                let theirs = match outcome {
                    Outcome::Win => scoring.loss,
                    Outcome::Draw => scoring.draw,
                    Outcome::Loss => scoring.win,
                };
                (scoring.halves(round), theirs)
            }
            _ => (scoring.halves(round), scoring.draw),
        };
        match mine.cmp(&other) {
            Ordering::Greater => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Less => 0.0,
        }
    }

    /// Article 9.2: the opponent made half of what could be made.
    fn in_koya(&self, them: usize, limit: i8) -> bool {
        let most = f64::from(self.tournament.scoring.win) / 2.0 * f64::from(self.tournament.rounds_planned);
        self.points[them] >= most / 2.0 + f64::from(limit) / 2.0
    }

    fn value(&self, i: usize, spec: TieBreakSpec) -> f64 {
        use Code::*;
        match spec.code {
            BH | FB | SB | PS => total(&self.parts(i, spec)),
            ARO => {
                let kept: Vec<f64> = self.parts(i, spec).iter().filter(|p| !p.cut).map(|p| p.value).collect();
                Self::average(&kept)
            }
            // Filled in for each tied group.
            DE => 0.0,
            WIN | REP | STD | WON | BPG | BWG | KS => self.details(i, spec).iter().map(|d| d.value).sum(),
            AOB => {
                let theirs: Vec<f64> =
                    self.games(i, false).map(|g| self.buchholz(g.1, Modifier::None)).collect();
                if theirs.is_empty() {
                    0.0
                } else {
                    // Rounded so that equal averages compare equal.
                    (theirs.iter().sum::<f64>() / theirs.len() as f64 * 1e6).round() / 1e6
                }
            }
            TPR => self.performance(i),
            PTP => self.perfect(i),
            APRO | APPO => {
                let theirs: Vec<f64> = self
                    .games(i, false)
                    .map(|g| if spec.code == APRO { self.performance(g.1) } else { self.perfect(g.1) })
                    .collect();
                Self::average(&theirs)
            }
            TPN => i as f64 + 1.0,
            RTNG => self.rating(i).unwrap_or(0.0),
            MANUAL => f64::from(self.tournament.players[i].rank_correction.unwrap_or(0)),
            PLAYOFF => self.tournament.players[i].playoff_points.unwrap_or(0.0),
            MPvGP | ESB | EDE | SSSC | BC | TBR | BBE => 0.0,
        }
    }

    fn standings(&self) -> Vec<Standing> {
        let tournament = self.tournament;
        let order = tournament.tie_break_list();
        // Worked out once for everyone who needs it.
        let drawn = order.iter().any(|s| s.code == Code::FB).then(|| drawn_last_round(tournament)).flatten();
        let fore = drawn.as_ref().map(Table::new);
        let mut rows: Vec<Standing> = (0..tournament.players.len())
            .filter(|&i| !tournament.struck_out(i as u32 + 1) && !tournament.not_yet_in(i))
            .map(|i| Standing {
                rank: 0,
                number: i as u32 + 1,
                // A sum of nothing is -0.0, which paper would show as such.
                points: self.points[i] + 0.0,
                values: order
                    .iter()
                    .map(|&spec| match &fore {
                        Some(fore) if spec.code == Code::FB => fore.value(i, spec),
                        _ => self.value(i, spec),
                    })
                    .map(|v| v + 0.0)
                    .collect(),
                tied: false,
            })
            .collect();
        rows.sort_by(|a, b| b.points.total_cmp(&a.points).then(a.number.cmp(&b.number)));
        // The groups of positions in `rows` still level, in place order.
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for i in 0..rows.len() {
            match groups.last_mut() {
                Some(g) if rows[g[0]].points == rows[i].points => g.push(i),
                _ => groups.push(vec![i]),
            }
        }
        let mut done = Vec::new();
        for group in groups {
            self.separate(&mut rows, group, &order, 0, &mut done);
        }
        let mut ranked = Vec::with_capacity(rows.len());
        let mut rows: Vec<Option<Standing>> = rows.into_iter().map(Some).collect();
        for group in done {
            let mut group: Vec<Standing> = group.into_iter().filter_map(|i| rows[i].take()).collect();
            let first = ranked.len() as u32 + 1;
            let mut tied = group.len() > 1;
            if tied && !tournament.ranking.shared_places {
                // A lot holds for the players and the round it was drawn for.
                let drawn = tournament.lots.as_ref().filter(|lots| lots.round == tournament.finished_rounds()).and_then(|lots| {
                    lots.groups.iter().find(|g| g.len() == group.len() && group.iter().all(|s| g.contains(&s.number)))
                });
                if let Some(drawn) = drawn {
                    group.sort_by_key(|s| drawn.iter().position(|&n| n == s.number));
                    tied = false;
                }
            }
            for mut row in group {
                let place = ranked.len() as u32 + 1;
                row.rank = if tied && tournament.ranking.shared_places { first } else { place };
                row.tied = tied && !tournament.ranking.shared_places;
                ranked.push(row);
            }
        }
        ranked
    }

    /// Article 4.2: each tie-break in turn, within each group still level.
    fn separate(
        &self,
        rows: &mut [Standing],
        mut group: Vec<usize>,
        order: &[TieBreakSpec],
        k: usize,
        done: &mut Vec<Vec<usize>>,
    ) {
        if group.len() < 2 || k == order.len() {
            group.sort_by_key(|&i| rows[i].number);
            done.push(group);
            return;
        }
        let spec = order[k];
        if spec.code == Code::DE {
            match self.direct_encounter(rows, &group, k, spec.forfeits) {
                // Art. 6.2: a smaller tied set starts the direct encounter over.
                Some(parts) => parts.into_iter().for_each(|p| self.separate(rows, p, order, k, done)),
                None => self.separate(rows, group, order, k + 1, done),
            }
            return;
        }
        let ascending = match spec.code {
            Code::TPN => !spec.reverse,
            Code::RTNG => spec.reverse,
            Code::MANUAL | Code::BC => true,
            _ => false,
        };
        group.sort_by(|&a, &b| {
            let by_value = rows[a].values[k].total_cmp(&rows[b].values[k]);
            if ascending { by_value } else { by_value.reverse() }.then(rows[a].number.cmp(&rows[b].number))
        });
        let mut start = 0;
        for i in 1..=group.len() {
            if i == group.len() || rows[group[i]].values[k] != rows[group[start]].values[k] {
                self.separate(rows, group[start..i].to_vec(), order, k + 1, done);
                start = i;
            }
        }
    }

    /// Article 6: the points scored among the tied players. `None` when that
    /// separates nobody.
    fn direct_encounter(
        &self,
        rows: &mut [Standing],
        group: &[usize],
        k: usize,
        forfeits: bool,
    ) -> Option<Vec<Vec<usize>>> {
        let count_forfeits = forfeits || self.round_robin();
        let members: Vec<usize> = group.iter().map(|&i| rows[i].number as usize - 1).collect();
        let mut scores = vec![0.0; members.len()];
        let mut missing = vec![0u32; members.len()];
        for (m, &i) in members.iter().enumerate() {
            for &other in members.iter().filter(|&&o| o != i) {
                let games: Vec<f64> = self.histories[i]
                    .iter()
                    .filter_map(|r| match *r {
                        Played::Game { opponent, forfeit, .. }
                            if opponent as usize - 1 == other && (!forfeit || count_forfeits) =>
                        {
                            Some(self.score(r))
                        }
                        _ => None,
                    })
                    .collect();
                if games.is_empty() {
                    missing[m] += 1;
                } else {
                    // Art. 6.1.2: repeated meetings count as their average.
                    scores[m] += games.iter().sum::<f64>() / games.len() as f64;
                }
            }
        }
        let all_met = missing.iter().all(|&n| n == 0);
        // Art. 6.3: first whatever the games not played would have brought.
        let win = f64::from(self.tournament.scoring.win) / 2.0;
        let leader = (!all_met && !self.round_robin())
            .then(|| {
                (0..members.len()).find(|&a| {
                    (0..members.len())
                        .all(|b| a == b || scores[a] > scores[b] + f64::from(missing[b]) * win)
                })
            })
            .flatten();
        if !all_met && leader.is_none() {
            return None;
        }
        for (m, &i) in group.iter().enumerate() {
            rows[i].values[k] = scores[m];
        }
        if let Some(a) = leader {
            let rest: Vec<usize> = group.iter().copied().filter(|&i| i != group[a]).collect();
            return Some(vec![vec![group[a]], rest]);
        }
        let mut sorted: Vec<usize> = (0..group.len()).collect();
        sorted.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        let mut parts: Vec<Vec<usize>> = Vec::new();
        let mut last = f64::NAN;
        for m in sorted {
            if scores[m] != last {
                parts.push(Vec::new());
                last = scores[m];
            }
            parts.last_mut().expect("just pushed").push(group[m]);
        }
        (parts.len() > 1).then_some(parts)
    }
}

/// Article 8.3: the tournament with every paired game of its last round drawn,
/// once that round is paired.
fn drawn_last_round(t: &Tournament) -> Option<Tournament> {
    let last = t.rounds_planned as usize;
    if t.system == System::RoundRobin || last == 0 || t.rounds.len() < last {
        return None;
    }
    let mut drawn = t.clone();
    drawn.rounds.truncate(last);
    for board in &mut drawn.rounds[last - 1].boards {
        board.result = Some(GameResult::Draw);
    }
    Some(drawn)
}

/// Points made with black, games with black or games won, for one game.
fn counted(code: Code, white: bool, outcome: Outcome) -> f64 {
    let yes = match code {
        Code::WON => outcome == Outcome::Win,
        Code::BPG => !white,
        _ => !white && outcome == Outcome::Win,
    };
    f64::from(u8::from(yes))
}

/// Article 7.6: the round counts unless the player chose to miss it.
fn elected(round: &Played) -> f64 {
    f64::from(u8::from(!voluntary(round)))
}

/// FIDE Rating Regulations, table 8.1.1: fractional score to rating difference.
fn rating_difference(fraction: f64) -> f64 {
    const DP: [u16; 51] = [
        0, 7, 14, 21, 29, 36, 43, 50, 57, 65, 72, 80, 87, 95, 102, 110, 117, 125, 133, 141, 149, 158, 166, 175, 184,
        193, 202, 211, 220, 230, 240, 251, 262, 273, 284, 296, 309, 322, 336, 351, 366, 383, 401, 422, 444, 470,
        501, 538, 589, 677, 800,
    ];
    let percent = (fraction * 100.0).round() as i32;
    let difference = f64::from(DP[(percent - 50).unsigned_abs().min(50) as usize]);
    match percent.cmp(&50) {
        Ordering::Less => -difference,
        _ => difference,
    }
}

/// Table 8.1.2: the expected score, in hundredths, at a difference in rating.
fn probability(difference: i64) -> i64 {
    /// The largest difference giving 0.50, 0.51 and so on to 0.99.
    const UPTO: [i64; 50] = [
        3, 10, 17, 25, 32, 39, 46, 53, 61, 68, 76, 83, 91, 98, 106, 113, 121, 129, 137, 145, 153, 162, 170, 179, 188,
        197, 206, 215, 225, 235, 245, 256, 267, 278, 290, 302, 315, 328, 344, 357, 374, 391, 411, 432, 456, 484, 517,
        559, 619, 735,
    ];
    let higher = 50 + UPTO.partition_point(|&upto| upto < difference.abs()) as i64;
    if difference < 0 {
        100 - higher
    } else {
        higher
    }
}
