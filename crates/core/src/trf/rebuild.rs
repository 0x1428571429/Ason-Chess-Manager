//! What the lines of a report are rebuilt into: the rounds, what our own notes
//! say, and the scoring the points column was added up with.

use super::read::{bad, field, Cell, Line, Points, TrfError, Warning};
use super::ROUNDS_AT;
use crate::{Board, Bye, ByeType, Exception, GameResult, Round, Score, Scoring, Source, Tournament};

fn numbers(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.split([' ', ',']).filter_map(|n| n.parse().ok())
}

pub(super) fn read_rounds(t: &mut Tournament, records: &[Line]) -> Result<Vec<Round>, TrfError> {
    let count = records.len();
    let mut cells: Vec<Vec<Cell>> = Vec::with_capacity(count);
    for r in records {
        let mut own = Vec::new();
        let mut start = ROUNDS_AT + 2;
        while start + 8 <= r.chars.len() {
            let opponent: usize = match field(&r.chars, start, start + 4).as_str() {
                "" => 0,
                text => text.parse().map_err(|_| bad(r.at))?,
            };
            if opponent > count || opponent == r.number {
                return Err(TrfError { line: r.at, round: own.len() + 1, kind: "number", player: r.number, opponent, other: 0 });
            }
            own.push((opponent, r.chars[start + 5].to_ascii_lowercase(), r.chars[start + 7].to_ascii_uppercase()));
            start += 10;
        }
        cells.push(own);
    }
    let played = cells.iter().map(Vec::len).max().unwrap_or(0);
    let mut rounds = Vec::with_capacity(played);
    for r in 0..played {
        let mut round = Round::default();
        for (i, own) in cells.iter().enumerate() {
            let (number, line) = (i + 1, records[i].at);
            let (opponent, colour, code) = own.get(r).copied().unwrap_or((0, '-', 'Z'));
            if opponent == 0 {
                let kind = match code {
                    'U' | '+' => ByeType::Pairing,
                    'F' => ByeType::Full,
                    'H' | '=' => ByeType::Half,
                    _ => ByeType::Zero,
                };
                let source = if kind == ByeType::Pairing { Source::Pairing } else { Source::Arbiter };
                round.byes.push(Bye { player: number as u32, kind, source, note: String::new() });
                continue;
            }
            let fail = |kind, other| TrfError { line, round: r + 1, kind, player: number, opponent, other };
            let other = cells[opponent - 1].get(r).copied().unwrap_or((0, '-', 'Z'));
            if other.0 != number {
                return Err(fail("opponent", other.0));
            }
            // Each game is read once, from the white side.
            let white = match (colour, other.1) {
                ('w', 'b' | '-') => true,
                ('b', 'w' | '-') => false,
                ('-', 'w') => false,
                ('-', 'b') => true,
                ('-', '-') => number < opponent,
                _ => return Err(fail("colour", 0)),
            };
            if !white {
                continue;
            }
            use GameResult::*;
            let result = match (code, other.2) {
                ('1', '0') => Some(WhiteWins),
                ('0', '1') => Some(BlackWins),
                ('=', '=') => Some(Draw),
                ('W', 'L') => Some(WhiteWinUnrated),
                ('L', 'W') => Some(BlackWinUnrated),
                ('D', 'D') => Some(DrawUnrated),
                ('+', '-') => Some(WhiteForfeitWin),
                ('-', '+') => Some(BlackForfeitWin),
                ('-', '-') => Some(DoubleForfeit),
                ('D', 'L') | ('=', '0') => Some(HalfZero),
                ('L', 'D') | ('0', '=') => Some(ZeroHalf),
                ('L', 'L') | ('0', '0') => Some(ZeroZero),
                (' ', ' ') => None,
                _ => return Err(fail("result", 0)),
            };
            // A rated letter on such a game means the event rates them.
            t.rate_special |= matches!((code, other.2), ('=', '0') | ('0', '=') | ('0', '0'));
            round.boards.push(Board { white: number as u32, black: opponent as u32, result, manual: false, verified: None });
        }
        round.boards.sort_by_key(|b| b.white.min(b.black));
        rounds.push(round);
    }
    Ok(rounds)
}

/// The `### OP` lines our own 2026 reports carry. Others are comments.
pub(super) fn apply_notes(t: &mut Tournament, notes: &[String]) {
    for note in notes {
        let Some((what, rest)) = note.strip_prefix("OP ").and_then(|n| n.split_once(' ')) else { continue };
        if what == "desk" {
            if let Ok(desk) = serde_json::from_str(rest) {
                t.desk = desk;
            }
            continue;
        }
        if what == "exception" {
            if let Ok(exception) = serde_json::from_str::<Exception>(rest) {
                t.exceptions.push(exception);
            }
            continue;
        }
        let Some((first, list)) = rest.split_once(' ') else { continue };
        let Ok(first) = first.parse::<usize>() else { continue };
        let Some(index) = first.checked_sub(1) else { continue };
        if what == "withdrawn" {
            if let Some(player) = t.players.get_mut(index) {
                player.withdrawn_from_round = list.parse().ok();
                // Record 240 said the same as single rounds.
                let from = player.withdrawn_from_round.unwrap_or(u32::MAX);
                player.requested.retain(|&round, _| round < from);
            }
            continue;
        }
        let Some(round) = t.rounds.get_mut(index) else { continue };
        let list: Vec<u32> = numbers(list).collect();
        match what {
            "tables" => round.boards.sort_by_key(|b| list.iter().position(|&w| w == b.white).unwrap_or(list.len())),
            "empty" => round.vacated = list,
            "manual" => round.boards.iter_mut().for_each(|b| b.manual = list.contains(&b.white)),
            _ => {}
        }
    }
}

/// Finds the scoring the points column was added up with, and notes the lines
/// that do not add up. True when no usual scoring explains the column.
pub(super) fn settle_points(t: &mut Tournament, file: &[Option<f64>], explicit: bool, pab: Option<u8>, told: Option<Points>, warnings: &mut Vec<Warning>) -> bool {
    let score = |points: u8, scoring: Scoring| {
        if points == scoring.win { Score::Win } else if points == scoring.draw { Score::Draw } else { Score::Loss }
    };
    let has_pab = t.rounds.iter().flat_map(|r| &r.byes).any(|b| b.kind == ByeType::Pairing);
    let candidates: Vec<(Scoring, Score)> = if let Some(p) = told {
        vec![(Scoring { win: p.win, draw: p.draw, loss: p.loss, ..Scoring::default() }, p.pab)]
    } else {
        let scorings = if explicit { vec![t.scoring] } else { vec![Scoring::default(), Scoring { win: 6, draw: 2, loss: 0, ..Scoring::default() }] };
        let byes: &[Score] = match pab {
            _ if !has_pab && pab.is_none() => &[Score::Win],
            Some(_) => &[],
            None => &[Score::Win, Score::Draw, Score::Loss],
        };
        scorings
            .into_iter()
            .flat_map(|s| match pab {
                Some(points) => vec![(s, score(points, s))],
                None => byes.iter().map(|&b| (s, b)).collect(),
            })
            .collect()
    };
    let wrong = |t: &Tournament| -> Vec<(usize, f64, f64)> {
        (1..)
            .zip(t.round_points())
            .zip(file)
            .filter_map(|((number, rounds), file)| {
                let computed: f64 = rounds.iter().sum();
                file.filter(|f| (f - computed).abs() > 0.01).map(|f| (number, f, computed))
            })
            .collect()
    };
    let best = candidates
        .into_iter()
        .map(|(scoring, bye)| {
            t.scoring = scoring;
            t.bye_rules.pab_points = bye;
            (wrong(t).len(), scoring, bye)
        })
        .min_by_key(|c| c.0);
    let Some((count, scoring, bye)) = best else { return false };
    t.scoring = scoring;
    t.bye_rules.pab_points = bye;
    for (number, file, computed) in wrong(t) {
        warnings.push(Warning::Points { number, name: t.players[number - 1].name.clone(), file, computed });
    }
    !explicit && told.is_none() && count * 2 > t.players.len()
}
