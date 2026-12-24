//! FIDE Tournament Report Files: TRF16 and the 2026 format read and written,
//! what has to be put right before an event can be reported, and what a report
//! says before it is taken in.
//!
//! The 2026 records are laid out as the parser of bbpPairings (its TRF-2026)
//! reads them.

mod check;
mod preview;
mod read;
mod rebuild;
mod write;

pub use check::TrfCheck;
pub use preview::{preview, Preview, PreviewRow};
pub use read::{read, Points, Report, TrfError, Warning};

use crate::Player;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Trf16,
    Trf26,
}

const NAME_WIDTH: usize = 33;
/// Where the first round starts on a player's line, and how wide a round is.
const ROUNDS_AT: usize = 89;

/// Latin letters, whatever their accents, and everything that is not a letter.
fn is_latin(name: &str) -> bool {
    name.chars().all(|c| !c.is_alphabetic() || c < '\u{250}' || ('\u{1e00}'..='\u{1eff}').contains(&c))
}

/// The spelling a report carries.
fn reported_name(p: &Player) -> &str {
    if p.latin_name.trim().is_empty() { &p.name } else { p.latin_name.trim() }
}
