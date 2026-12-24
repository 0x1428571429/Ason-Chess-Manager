//! What results are worth, and how level players are left or drawn apart.

use op_pairing::{ByeKind, Outcome, Round as Played};
use serde::{Deserialize, Serialize};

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
    pub(super) fn halves(&self, round: &Played) -> u8 {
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

    pub(crate) fn points(&self, round: &Played) -> f64 {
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
