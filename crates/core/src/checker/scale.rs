//! The long tests (S19 `stress` and `fuzz`): whole events are generated round
//! by round, and each is held to three things: everyone seated once, the colour
//! rules of C.04.3, and the same pairing as a reference program gives for the
//! same input. What fails is kept to be run again.

use std::path::Path;

use serde::Serialize;

use crate::generator::{before_pairing, play, start, Dice, Params};
use crate::{Error, Tournament};

/// Another program's boards for one TRF input, black 0 for the bye.
pub type Reference<'a> = &'a dyn Fn(&str) -> Result<Vec<(u32, u32)>, String>;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScaleReport {
    pub events: u32,
    pub rounds: u32,
    pub most_difference: u32,
    /// Three of one colour running, the last round's exceptions not counted.
    pub thrice: u32,
    pub balance: u32,
    pub allowed: u32,
    pub seat_problems: u32,
    pub repeats: u32,
    pub second_byes: u32,
    pub compared: u32,
    /// Rounds the reference program paired otherwise.
    pub differing: u32,
}

impl ScaleReport {
    pub fn passed(&self) -> bool {
        self.thrice + self.balance + self.seat_problems + self.repeats + self.second_byes + self.differing == 0
    }

    pub fn add(&mut self, other: &ScaleReport) {
        self.events += other.events;
        self.rounds += other.rounds;
        self.most_difference = self.most_difference.max(other.most_difference);
        self.thrice += other.thrice;
        self.balance += other.balance;
        self.allowed += other.allowed;
        self.seat_problems += other.seat_problems;
        self.repeats += other.repeats;
        self.second_byes += other.second_byes;
        self.compared += other.compared;
        self.differing += other.differing;
    }
}

/// bbpPairings itself, where the program is built with it.
#[cfg(feature = "reference")]
pub fn bbp(trf: &str) -> Result<Vec<(u32, u32)>, String> {
    let boards = op_pairing::reference::pair_trf(trf).map_err(|e| format!("{e:?}"))?;
    Ok(boards.into_iter().map(|b| (b.white, b.black.unwrap_or(0))).collect())
}

fn keep(folder: &Path, name: &str, text: &str) {
    // The report is made all the same if the file cannot be written.
    let _ = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(folder.join(name), text));
}

/// Plays `params.rounds` rounds of `event`, which has its players already.
pub fn run(mut event: Tournament, mut dice: Dice, params: &Params, reference: Option<Reference>, failures: &Path) -> Result<ScaleReport, Error> {
    let mut report = ScaleReport { events: 1, ..ScaleReport::default() };
    for _ in 0..params.rounds {
        before_pairing(&mut event, &mut dice, params)?;
        crate::set_recording(false);
        let paired = event.pair_next_round();
        crate::set_recording(true);
        match paired {
            Ok(()) => {}
            // A small field can run out of opponents.
            Err(Error::NoValidPairing | Error::TooFewPlayers) if !event.rounds.is_empty() => break,
            Err(error) => return Err(error),
        }
        let round = event.rounds.len() as u32;
        report.rounds += 1;
        if let Some(reference) = reference {
            let files = event.engine_files(round)?;
            let mut ours = event.current_pairs(round);
            let answer = reference(&files.trf).map(|mut theirs| {
                ours.sort_unstable();
                theirs.sort_unstable();
                (theirs == ours, format!("{theirs:?}"))
            });
            report.compared += 1;
            let (same, theirs) = answer.unwrap_or_else(|error| (false, error));
            if !same {
                report.differing += 1;
                let name = format!("seed{}-players{}-round{round}", params.seed, params.players);
                keep(failures, &format!("{name}.trf"), &files.trf);
                keep(failures, &format!("{name}.txt"), &format!("ours: {ours:?}\nreference: {theirs}\n"));
            }
        }
        play(&mut event, &mut dice, params)?;
    }
    let checked = event.absolute_conditions();
    report.most_difference = checked.most_difference;
    report.thrice = checked.thrice.len() as u32;
    report.balance = checked.balance.len() as u32;
    report.allowed = checked.allowed;
    report.repeats = checked.repeats.len() as u32;
    report.second_byes = checked.second_byes.len() as u32;
    report.seat_problems = event.seat_problems().len() as u32;
    if !report.passed() {
        keep(failures, &format!("seed{}-players{}.json", params.seed, params.players), &event.json()?);
    }
    Ok(report)
}

/// One generated event, seeded and sized by `params`.
pub fn stress(params: &Params, reference: Option<Reference>, failures: &Path) -> Result<ScaleReport, Error> {
    let (event, dice) = start(params, "Stress")?;
    run(event, dice, params, reference, failures)
}

/// `count` events, their sizes drawn from the two ranges.
#[allow(clippy::too_many_arguments)]
pub fn fuzz(count: u32, players: (u32, u32), rounds: (u32, u32), seed: u64, reference: Option<Reference>, failures: &Path) -> Result<ScaleReport, Error> {
    let mut sizes = Dice(seed);
    let mut total = ScaleReport::default();
    for i in 0..count {
        let between = |dice: &mut Dice, (low, high): (u32, u32)| low + dice.roll(u64::from(high.saturating_sub(low)) + 1) as u32;
        let params = Params {
            players: between(&mut sizes, players),
            rounds: between(&mut sizes, rounds),
            forfeits: 2,
            late: (i % 4 == 0).then_some(2).unwrap_or(0),
            accelerated: i % 9 == 0,
            seed: seed.wrapping_add(u64::from(i)),
            ..Params::default()
        };
        total.add(&stress(&params, reference, failures)?);
    }
    Ok(total)
}
