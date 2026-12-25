//! The pairing engine behind a seam: a test can stand in for it, and the window
//! can ask what it said when it gave up.

use std::cell::{Cell, RefCell};

use op_pairing::{Board, Color, Constraints, Error, Round};

use crate::Tournament;

/// The most players paired in one Swiss round; a larger event is split. The
/// engine itself takes any field that fits in memory, however long it runs.
pub(crate) const MOST_PAIRED: usize = 4000;

thread_local! {
    static STAND_IN: Cell<Option<fn() -> Error>> = const { Cell::new(None) };
    static HANDED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    static ANY_SIZE: Cell<bool> = const { Cell::new(false) };
}

/// The random generator (S19) pairs a field of any size; nobody waits on a
/// round of it at the desk.
pub(crate) fn any_size(on: bool) {
    ANY_SIZE.set(on);
}

/// For tests only: keeps what the engine on this thread is handed, as TRF text,
/// and gives back what was kept so far.
#[doc(hidden)]
pub fn record_inputs(on: bool) -> Vec<String> {
    HANDED.replace(on.then(Vec::new)).unwrap_or_default()
}

/// For tests only: makes the engine on this thread give up with that error.
#[doc(hidden)]
pub fn stand_in(error: Option<fn() -> Error>) {
    STAND_IN.set(error);
}

pub(crate) fn pair_next(history: &[Vec<Round>], constraints: &Constraints, rounds: u32, first: Color) -> Result<Vec<Board>, Error> {
    HANDED.with_borrow_mut(|kept| {
        if let Some(kept) = kept {
            kept.push(op_pairing::report(history, constraints, rounds, first));
        }
    });
    match STAND_IN.get() {
        Some(error) => Err(error()),
        None if !ANY_SIZE.get() && history.len().saturating_sub(constraints.absent.len()) > MOST_PAIRED => Err(Error::Engine("too many players to pair at once".into())),
        None => op_pairing::pair_next(history, constraints, rounds, first),
    }
}

impl Tournament {
    /// The engine's own words on why the next round cannot be paired, on one
    /// line and without the full stop; empty when it can.
    /// The clubs are let meet first, so it is asked without them.
    pub fn engine_says(&self) -> String {
        let absent = (1..=self.players.len() as u32).filter_map(|n| self.absence(n)).map(|b| (b.player, self.bye_kind(b.kind))).collect();
        let first = if self.black_first { Color::Black } else { Color::White };
        match pair_next(&self.histories(), &self.constraints(absent, false), self.rounds_planned, first) {
            Ok(_) => String::new(),
            Err(Error::NoValidPairing(said) | Error::Engine(said)) => {
                let line = said.split_whitespace().collect::<Vec<_>>().join(" ");
                line.trim_end_matches(['.', '。']).chars().take(200).collect()
            }
        }
    }
}
