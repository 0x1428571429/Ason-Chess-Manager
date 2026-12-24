//! Which columns each list has.

use crate::reports::List;

/// Columns that need data the program does not keep yet. They are offered
/// nowhere; a template that names one is told so.
pub const MISSING_COLUMNS: [&str; 3] = ["nationalTitle", "grade", "ratingChange"];

/// A player's whole profile, for the export of every field (S11); the last
/// three are what was typed into the entry form.
const PLAYER: [&str; 18] = [
    "number", "title", "name", "rating", "federation", "club", "fideId", "birth", "sex", "ageGroup", "type", "group",
    "latinName", "nationalRating", "nationalId", "contact", "answers", "reference",
];

/// Every column a list can show, and those it shows unless told otherwise.
pub fn columns(list: List) -> (Vec<&'static str>, Vec<&'static str>) {
    let player = |extra: &[&'static str]| [&PLAYER[..], extra].concat();
    match list {
        List::StartingList | List::Alphabetical => (player(&[]), vec!["number", "title", "name", "rating", "federation", "club"]),
        List::SignIn => (player(&["signature"]), vec!["number", "title", "name", "federation", "club", "signature"]),
        List::Federations | List::Clubs => (player(&[]), vec!["number", "title", "name", "rating", "federation", "club"]),
        List::Pairings => (
            vec!["board", "whiteNumber", "whiteTitle", "white", "whiteRating", "whitePoints", "result", "blackPoints", "blackTitle", "black", "blackRating", "blackNumber"],
            vec!["board", "whiteNumber", "white", "whiteRating", "whitePoints", "result", "blackPoints", "black", "blackRating", "blackNumber"],
        ),
        List::Results => (
            vec!["board", "whiteNumber", "white", "result", "black", "blackNumber"],
            vec!["board", "white", "result", "black"],
        ),
        List::AlphaPairings => (vec!["name", "board", "colour", "opponent", "number"], vec!["name", "board", "colour", "opponent"]),
        List::Standings => (
            vec!["rank", "number", "title", "name", "federation", "rating", "points", "ties", "club", "sex", "ageGroup", "type", "group", "bonus", "opponentAverage", "performance"],
            vec!["rank", "number", "title", "name", "federation", "rating", "points", "ties"],
        ),
        List::CrossTable => (
            vec!["rank", "number", "title", "name", "federation", "rating", "rounds", "points", "ties", "club", "sex", "ageGroup", "bonus", "opponentAverage", "performance"],
            vec!["rank", "number", "name", "rating", "rounds", "points", "ties"],
        ),
        List::PlayerCards => (
            vec!["round", "board", "colour", "opponentNumber", "opponent", "opponentRating", "result", "opponentPoints", "total"],
            vec!["round", "board", "colour", "opponentNumber", "opponent", "opponentRating", "result", "opponentPoints", "total"],
        ),
        List::ClubStandings => (vec!["rank", "club", "players", "points"], vec!["rank", "club", "players", "points"]),
        List::ResultCheck => (vec!["board", "white", "black", "result"], vec!["board", "white", "black", "result"]),
        List::MissingResults => (vec!["board", "whiteNumber", "white", "black", "blackNumber"], vec!["board", "whiteNumber", "white", "black", "blackNumber"]),
        List::RoundStatus => (player(&["state", "note"]), vec!["number", "name", "state", "note"]),
        List::Statistics => (vec!["item", "value"], vec!["item", "value"]),
        List::Scoresheets | List::TableTents | List::GameCards => (
            vec!["board", "whiteNumber", "white", "whiteRating", "black", "blackRating", "blackNumber"],
            vec!["board", "whiteNumber", "white", "whiteRating", "black", "blackRating", "blackNumber"],
        ),
        List::Certificates => (vec!["rank", "title", "name", "points", "federation", "club"], vec!["rank", "title", "name", "points", "federation", "club"]),
        List::ResultSlips => (
            vec!["number", "name", "board", "colour", "opponent", "points", "rank"],
            vec!["number", "name", "board", "colour", "opponent", "points", "rank"],
        ),
        List::PrizeList => (
            player(&["rank", "points", "prize", "amount", "note", "derivation"]),
            vec!["rank", "name", "points", "prize", "amount", "note"],
        ),
        List::PrizeAudit => {
            let all = vec!["prize", "rule", "amount", "name", "tiedWith", "received", "unawarded"];
            (all.clone(), all)
        }
        List::PairingCheck => {
            let all = vec!["board", "white", "black", "whitePoints", "blackPoints", "whiteColours", "blackColours", "whiteDifference", "blackDifference", "whiteFloats", "blackFloats", "rematch"];
            (all.clone(), all)
        }
    }
}

pub(super) fn numeric(key: &str) -> bool {
    matches!(key, "number" | "rating" | "fideId" | "board" | "whiteNumber" | "blackNumber" | "whiteRating" | "blackRating" | "whitePoints" | "blackPoints"
        | "rank" | "overall" | "points" | "bonus" | "opponentAverage" | "performance" | "players" | "opponentNumber" | "opponentRating" | "round" | "total"
        | "opponentPoints" | "whiteDifference" | "blackDifference" | "amount" | "received")
}
