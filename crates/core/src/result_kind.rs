//! What a game ended as.

use serde::{Deserialize, Serialize};
use op_pairing::Outcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameResult {
    WhiteWins,
    Draw,
    BlackWins,
    /// 1F:0F, black did not play.
    WhiteForfeitWin,
    /// 0F:1F, white did not play.
    BlackForfeitWin,
    DoubleForfeit,
    /// Played but not rated: the game ended before both sides had moved.
    WhiteWinUnrated,
    DrawUnrated,
    BlackWinUnrated,
    /// Played, and the arbiter gave white half a point and black nothing.
    HalfZero,
    ZeroHalf,
    /// Played, and neither side scores. Not the same as two players absent.
    ZeroZero,
    /// To be finished later: a draw for pairing, nothing yet in the standings.
    Adjourned,
}

impl GameResult {
    pub fn forfeit(self) -> bool {
        matches!(self, Self::WhiteForfeitWin | Self::BlackForfeitWin | Self::DoubleForfeit)
    }

    pub(crate) fn outcome(self, white: bool) -> Outcome {
        match self {
            Self::Draw | Self::DrawUnrated | Self::Adjourned => Outcome::Draw,
            Self::DoubleForfeit | Self::ZeroZero => Outcome::Loss,
            Self::HalfZero if white => Outcome::Draw,
            Self::ZeroHalf if !white => Outcome::Draw,
            Self::WhiteWins | Self::WhiteForfeitWin | Self::WhiteWinUnrated if white => Outcome::Win,
            Self::BlackWins | Self::BlackForfeitWin | Self::BlackWinUnrated if !white => Outcome::Win,
            _ => Outcome::Loss,
        }
    }
}
