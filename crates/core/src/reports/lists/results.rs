//! A result as a report writes it.

use crate::GameResult;

/// A result as it is written on a report.
pub fn written(result: GameResult) -> &'static str {
    use GameResult::*;
    match result {
        WhiteWins => "1 - 0",
        Draw => "½ - ½",
        BlackWins => "0 - 1",
        WhiteForfeitWin => "+ - -",
        BlackForfeitWin => "- - +",
        DoubleForfeit => "- - -",
        WhiteWinUnrated => "1 - 0 ⁿ",
        DrawUnrated => "½ - ½ ⁿ",
        BlackWinUnrated => "0 - 1 ⁿ",
        HalfZero => "½ - 0",
        ZeroHalf => "0 - ½",
        ZeroZero => "0 - 0",
        Adjourned => "…",
    }
}

/// One side of a result, as in a cross table.
pub(crate) fn side(result: GameResult, white: bool) -> &'static str {
    let text = written(result);
    if result == GameResult::Adjourned {
        return text;
    }
    let text = text.trim_end_matches(" ⁿ");
    let half = |s: &'static str| match s {
        "1" => "1",
        "0" => "0",
        "½" => "½",
        "+" => "+",
        _ => "-",
    };
    // "+ - -" and its like: the outer signs are the players'.
    let mut parts = text.split(' ');
    let first = parts.next().unwrap_or("");
    let last = parts.next_back().unwrap_or("");
    half(if white { first } else { last })
}
