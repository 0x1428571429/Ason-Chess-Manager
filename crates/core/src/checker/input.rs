//! "Export the engine input" (S19 R76): what the engine saw when it paired a
//! round, byte for byte, with a note of how it was asked. The text carries
//! player numbers and results only: no names, birth dates or contacts.

use op_pairing::report;

use crate::shelf::stored_zip;
use crate::{Error, Tournament};

/// The engine's name and the tag this program is built with.
pub const ENGINE: &str = "ason-chess-engine v0.5.0";

#[derive(Debug, Clone, PartialEq)]
pub struct EngineFiles {
    pub round: u32,
    pub trf: String,
    pub note: String,
}

impl EngineFiles {
    /// The two files in one zip; the same event gives the same bytes.
    pub fn zip(&self) -> Vec<u8> {
        stored_zip(&[("input.trf", self.trf.as_bytes()), ("info.txt", self.note.as_bytes())])
    }
}

impl Tournament {
    /// The report with the boards of the last round in it, their results left
    /// blank: what `osm-cli pair` writes.
    pub fn trf_with_pairing(&self) -> String {
        let mut lines: Vec<String> = self.trf().lines().map(str::to_owned).collect();
        let Some(round) = self.rounds.last() else { return lines.join("\n") + "\n" };
        // Each round is a cell of ten characters, the first from column 90.
        let from = 89 + 10 * (self.rounds.len() - 1);
        for b in &round.boards {
            for (number, other, colour) in [(b.white, b.black, 'w'), (b.black, b.white, 'b')] {
                let start = format!("001 {number:>4} ");
                if let Some(line) = lines.iter_mut().find(|l| l.starts_with(&start)) {
                    let mut chars: Vec<char> = line.chars().collect();
                    chars.resize(from, ' ');
                    chars.extend(format!("  {other:>4} {colour}  ").chars());
                    *line = chars.into_iter().collect();
                }
            }
        }
        lines.join("\n") + "\n"
    }

    /// For a round already paired, or the one about to be. Reads only.
    pub fn engine_files(&self, round: u32) -> Result<EngineFiles, Error> {
        if round == 0 || round as usize > self.rounds.len() + 1 {
            return Err(Error::NoSuchEntry);
        }
        if !self.replayable() {
            return Err(Error::SwissOnly);
        }
        let before = self.before_round(round);
        // What was set by hand before pairing was held back from the engine.
        let held: Vec<u32> = self.desk.presets.get(&round).map_or_else(Vec::new, |p| {
            let seated = |n: &u32| before.absence(*n).is_none();
            let boards = p.boards.iter().filter(|(w, b)| seated(w) && seated(b)).flat_map(|&(w, b)| [w, b]);
            boards.chain(p.byes.iter().copied().filter(|n| seated(n))).collect()
        });
        let input = before.engine_input(&held);
        let trf = report(&input.history, &input.constraints, input.planned, input.first);
        let colour = if before.black_first { "black1" } else { "white1" };
        let mut note = format!("engine: {ENGINE}\ncall: pair_next, total rounds {}, first colour {colour}\nround: {round}\n", input.planned);
        let dropped = self.desk.log.iter().any(|c| c.round == round && c.action == crate::adjust::Action::ClubDropped);
        if dropped {
            note.push_str("the engine found no pairing with the club condition and was asked again without it\n");
        }
        let seats: Vec<String> = self.seat_problems().into_iter().filter(|p| p.round == round).map(|p| format!("{:?} {}", p.trouble, p.player)).collect();
        if round as usize > self.rounds.len() {
            note.push_str("seat check: the round is not paired yet\n");
        } else if seats.is_empty() {
            note.push_str("seat check: passed\n");
        } else {
            note.push_str(&format!("seat check: {}\n", seats.join(", ")));
        }
        Ok(EngineFiles { round, trf, note })
    }
}
