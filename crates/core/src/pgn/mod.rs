//! Game scores in PGN: matching a file to the pairings, keeping what was
//! imported, writing it out again and replaying it.

mod chess;
mod parse;
pub mod pinyin;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{Error, GameResult, Player, Round, Tournament};
use parse::{tag_line, Fault, Game};

/// The score of one board, as it was imported.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredGame {
    /// Who sat there when it was imported: after players have traded places
    /// the score no longer belongs to the board.
    pub white: u32,
    pub black: u32,
    pub pgn: Arc<str>,
    /// "import", "dgt" or "manual".
    pub source: String,
    /// The Result tag: "1-0", "0-1", "1/2-1/2" or "*".
    pub result: String,
}

impl Round {
    /// The score of the game at `index`, if it is still the one paired there.
    pub fn game(&self, index: usize) -> Option<&StoredGame> {
        let board = self.boards.get(index)?;
        let pair = |a: u32, b: u32| (a.min(b), a.max(b));
        [board.white, board.black].iter().filter_map(|n| self.games.get(n)).find(|g| pair(g.white, g.black) == pair(board.white, board.black))
    }
}

/// What the arbiter decided about one game of the file.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choice {
    /// Round and game (both from 0) picked by hand.
    pub at: Option<(usize, usize)>,
    /// A match that was only close, or in another round, is the right one.
    pub confirm: bool,
    /// Colours are the other way round in the file: the pairings are right.
    pub use_table: bool,
    /// Replace the recorded result with the one in the file.
    pub take_result: bool,
    /// Take the tags and result of a game whose moves cannot be read.
    pub tags_only: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// The round (from 0) the import was started from.
    pub round: Option<usize>,
    /// Also match names written differently and games under another round.
    pub lenient: bool,
    pub choices: BTreeMap<usize, Choice>,
    /// Results of the file go into games that have none.
    pub fill_results: bool,
    /// Rewrite the tags from the tournament's data.
    pub replace_tags: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Problem {
    Colours,
    Result { recorded: String },
    Round { tagged: u32 },
    NoGame,
    Illegal { number: u32, white: bool, san: String },
    Broken,
    BadFen,
    /// The names are only nearly those of the pairing.
    Variant,
    /// An earlier game of the file already goes to this board.
    Duplicate,
}

/// What would happen to one game of the file.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    /// As the file has them.
    pub white: String,
    pub black: String,
    pub result: String,
    /// Round and game (both from 0) it goes to.
    pub at: Option<(usize, usize)>,
    pub table: Option<u32>,
    /// The two of that pairing, white first.
    pub paired: Option<(u32, u32)>,
    pub moves: usize,
    pub problems: Vec<Problem>,
    pub import: bool,
}

#[derive(Serialize)]
pub struct Replay {
    pub white: String,
    pub black: String,
    pub result: String,
    pub start: Option<String>,
    /// Per half-move: as written, as squares ("" for a passed turn), comment.
    pub line: Vec<(String, String, String)>,
    pub pgn: String,
}

fn replay(text: &str) -> Replay {
    let game = parse::read(text);
    Replay {
        white: game.tag("White").to_owned(),
        black: game.tag("Black").to_owned(),
        result: game.tag("Result").to_owned(),
        line: game.line.into_iter().map(|p| (p.san, p.made.map_or_else(String::new, |m| m.uci()), p.comment)).collect(),
        start: game.start,
        pgn: text.to_owned(),
    }
}

/// The PGN result a recorded one amounts to; `None` for a game not over, and
/// "?" for a result PGN cannot say.
fn code(result: GameResult) -> Option<&'static str> {
    use GameResult::*;
    Some(match result {
        WhiteWins | WhiteWinUnrated | WhiteForfeitWin => "1-0",
        BlackWins | BlackWinUnrated | BlackForfeitWin => "0-1",
        Draw | DrawUnrated => "1/2-1/2",
        HalfZero | ZeroHalf | ZeroZero | DoubleForfeit => "?",
        Adjourned => return None,
    })
}

fn decided(result: &str) -> Option<GameResult> {
    match result {
        "1-0" => Some(GameResult::WhiteWins),
        "0-1" => Some(GameResult::BlackWins),
        "1/2-1/2" => Some(GameResult::Draw),
        _ => None,
    }
}

fn result_tag(game: &Game) -> String {
    match game.tag("Result") {
        "½-½" => "1/2-1/2".into(),
        r @ ("1-0" | "0-1" | "1/2-1/2") => r.into(),
        _ => "*".into(),
    }
}

fn words(name: &str) -> String {
    name.replace(',', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The ways a name is written exactly: itself, and a Chinese name in pinyin,
/// surname first.
fn exact_keys(name: &str) -> Vec<String> {
    let mut keys = vec![words(name)];
    keys.extend(pinyin::name(name).map(|(surname, given)| format!("{surname} {given}")));
    keys
}

fn unaccented(c: char) -> char {
    const FROM: &str = "àáâãäåāăąçćĉċčďđèéêëēĕėęěĝğġģĥħìíîïĩīĭįıĵķĺļľŀłñńņňòóôõöøōŏőŕŗřśŝşšţťŧùúûüũūŭůűųŵýÿŷźżž";
    const TO: &str = "aaaaaaaaacccccddeeeeeeeeegggghhiiiiiiiiijklllllnnnnooooooooorrrsssstttuuuuuuuuuuwyyyzzz";
    FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c)
}

/// The ways of being nearly the same: case, accents, hyphens, the order of the
/// parts, a given name written apart.
fn loose_keys(name: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for written in exact_keys(name) {
        let folded: String = written.chars().flat_map(char::to_lowercase).map(unaccented).collect();
        let parts: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
        let Some((last, rest)) = parts.split_last() else { continue };
        let mut sorted = parts.clone();
        sorted.sort_unstable();
        keys.push(sorted.join(" "));
        // "Xiao Ming Wang" and "Wang Xiaoming".
        keys.push(parts.concat());
        keys.push(format!("{last}{}", rest.concat()));
    }
    keys
}

fn known(name: &str) -> bool {
    !matches!(name, "" | "?" | "-")
}

struct Index<'a> {
    players: &'a [Player],
    ids: HashMap<u64, u32>,
    exact: HashMap<String, Vec<u32>>,
    loose: HashMap<String, Vec<u32>>,
    pairs: HashMap<(u32, u32), Vec<(usize, usize)>>,
}

impl<'a> Index<'a> {
    fn new(t: &'a Tournament) -> Self {
        let mut index = Index { players: &t.players, ids: HashMap::new(), exact: HashMap::new(), loose: HashMap::new(), pairs: HashMap::new() };
        for (number, player) in (1..).zip(&t.players) {
            if let Some(id) = player.fide_id {
                index.ids.insert(id, number);
            }
            for (map, keys) in [(&mut index.exact, exact_keys(&player.name)), (&mut index.loose, loose_keys(&player.name))] {
                for key in keys {
                    let numbers = map.entry(key).or_default();
                    if numbers.last() != Some(&number) {
                        numbers.push(number);
                    }
                }
            }
        }
        for (r, round) in t.rounds.iter().enumerate() {
            for (b, board) in round.boards.iter().enumerate() {
                index.pairs.entry((board.white.min(board.black), board.white.max(board.black))).or_default().push((r, b));
            }
        }
        index
    }

    /// Who a name and FIDE ID stand for, and whether only nearly.
    fn find(&self, name: &str, id: &str, lenient: bool) -> (Vec<u32>, bool) {
        let id: Option<u64> = id.parse().ok().filter(|n| *n > 0);
        if let Some(&number) = id.and_then(|id| self.ids.get(&id)) {
            return (vec![number], false);
        }
        // A different FIDE ID is a different person.
        let fits = |n: &u32| id.is_none() || self.players[*n as usize - 1].fide_id.is_none();
        let look = |map: &HashMap<String, Vec<u32>>, keys: Vec<String>| {
            let mut found: Vec<u32> = keys.iter().filter_map(|k| map.get(k)).flatten().copied().filter(fits).collect();
            found.sort_unstable();
            found.dedup();
            found.truncate(8);
            found
        };
        if !known(name) {
            return (Vec::new(), false);
        }
        let exact = look(&self.exact, exact_keys(name));
        if !exact.is_empty() || !lenient {
            return (exact, false);
        }
        (look(&self.loose, loose_keys(name)), true)
    }
}

/// "6.12" is round 6, table 12; either may be missing.
fn round_tag(game: &Game) -> (Option<u32>, Option<u32>) {
    let mut parts = game.tag("Round").split('.').map(|p| p.parse().ok().filter(|n| *n > 0));
    (parts.next().flatten(), parts.next().flatten())
}

impl Tournament {
    fn table(&self, round: usize, board: usize) -> u32 {
        self.rounds[round].board_number(board)
    }

    /// The pairing a game belongs to, and whether its names were only close.
    fn locate(&self, index: &Index, game: &Game, options: &Options) -> Option<((usize, usize), bool)> {
        let (tagged, table) = round_tag(game);
        let (white, black) = (game.tag("White"), game.tag("Black"));
        let at_table = |r: usize, number: u32| (0..self.rounds.get(r)?.boards.len()).find(|&b| self.table(r, b) == number);
        let (whites, near_white) = index.find(white, game.tag("WhiteFideId"), options.lenient);
        let (blacks, near_black) = index.find(black, game.tag("BlackFideId"), options.lenient);
        if !known(white) && !known(black) && whites.is_empty() && blacks.is_empty() {
            let r = tagged? as usize - 1;
            return Some(((r, at_table(r, table?)?), false));
        }
        let mut best = None;
        for &w in &whites {
            for &b in &blacks {
                for &(r, i) in index.pairs.get(&(w.min(b), w.max(b))).into_iter().flatten() {
                    let rank = (
                        tagged == Some(r as u32 + 1),
                        table == Some(self.table(r, i)),
                        self.rounds[r].boards[i].white == w,
                        options.round == Some(r),
                        self.rounds[r].game(i).is_none(),
                        std::cmp::Reverse((r, i)),
                    );
                    if best.is_none_or(|(top, _)| rank > top) {
                        best = Some((rank, (r, i)));
                    }
                }
            }
        }
        best.map(|(_, at)| (at, near_white || near_black))
    }

    /// Whether the file has the one who played white down as black.
    fn reversed(&self, index: &Index, game: &Game, (r, i): (usize, usize)) -> bool {
        let board = &self.rounds[r].boards[i];
        let is = |name: &str, id: &str, number: u32| index.find(name, id, true).0.contains(&number);
        let sits = |white: u32, black: u32| {
            is(game.tag("White"), game.tag("WhiteFideId"), white) || is(game.tag("Black"), game.tag("BlackFideId"), black)
        };
        !sits(board.white, board.black) && sits(board.black, board.white)
    }

    fn examine(&self, index: &Index, number: usize, game: &Game, options: &Options, taken: &mut HashSet<(usize, usize)>) -> Row {
        let choice = options.choices.get(&number).cloned().unwrap_or_default();
        let result = result_tag(game);
        let mut row = Row {
            white: game.tag("White").to_owned(),
            black: game.tag("Black").to_owned(),
            result: result.clone(),
            at: None,
            table: None,
            paired: None,
            moves: game.line.len(),
            problems: Vec::new(),
            import: false,
        };
        let by_hand = choice.at.filter(|&(r, i)| self.rounds.get(r).is_some_and(|round| i < round.boards.len()));
        let located = by_hand.map(|at| (at, false)).or_else(|| self.locate(index, game, options));
        match &game.fault {
            Some(Fault::Illegal { number, white, san }) => row.problems.push(Problem::Illegal { number: *number, white: *white, san: san.clone() }),
            Some(Fault::Broken) => row.problems.push(Problem::Broken),
            Some(Fault::BadFen) => row.problems.push(Problem::BadFen),
            None => {}
        }
        let mut allowed = game.fault.is_none() || choice.tags_only;
        let Some(((r, i), near)) = located else {
            row.problems.push(Problem::NoGame);
            return row;
        };
        let board = &self.rounds[r].boards[i];
        (row.at, row.table, row.paired) = (Some((r, i)), Some(self.table(r, i)), Some((board.white, board.black)));
        if self.reversed(index, game, (r, i)) {
            row.problems.push(Problem::Colours);
            allowed &= choice.use_table;
        }
        if by_hand.is_none() {
            if let (Some(tagged), _) = round_tag(game) {
                if tagged != r as u32 + 1 {
                    row.problems.push(Problem::Round { tagged });
                    allowed &= options.lenient && choice.confirm;
                }
            }
            if near {
                row.problems.push(Problem::Variant);
                allowed &= choice.confirm;
            }
        }
        if let Some(recorded) = board.result.and_then(code) {
            if result != "*" && recorded != result {
                row.problems.push(Problem::Result { recorded: recorded.to_owned() });
            }
        }
        if allowed && !taken.insert((r, i)) {
            row.problems.push(Problem::Duplicate);
            allowed = false;
        }
        row.import = allowed;
        row
    }

    fn examined(&self, text: &str, options: &Options) -> Result<Vec<(String, Row)>, Error> {
        // Scores are stored with one kind of line end, whatever wrote the file.
        let text = text.replace("\r\n", "\n");
        let games = parse::split(&text);
        // An empty file has no games; other text without one is not a PGN.
        if games.is_empty() && !text.trim_start_matches('\u{feff}').trim().is_empty() {
            return Err(Error::BadFile);
        }
        let index = Index::new(self);
        let mut taken = HashSet::new();
        Ok(games
            .into_iter()
            .enumerate()
            .map(|(number, text)| {
                let game = parse::read(text);
                (text.to_owned(), self.examine(&index, number, &game, options, &mut taken))
            })
            .collect())
    }

    /// What importing the file would do, game by game. Nothing is changed.
    pub fn pgn_preview(&self, text: &str, options: &Options) -> Result<Vec<Row>, Error> {
        Ok(self.examined(text, options)?.into_iter().map(|(_, row)| row).collect())
    }

    /// Imports every game the preview marks. A recorded result changes only
    /// where the arbiter said so.
    pub fn pgn_import(&mut self, text: &str, options: &Options) -> Result<(), Error> {
        for (number, (mut game, row)) in self.examined(text, options)?.into_iter().enumerate() {
            let (true, Some((r, i))) = (row.import, row.at) else { continue };
            let choice = options.choices.get(&number).cloned().unwrap_or_default();
            if row.problems.iter().any(|p| matches!(p, Problem::Illegal { .. } | Problem::Broken | Problem::BadFen)) {
                let (tags, _) = parse::tags(&game);
                let lines: Vec<String> = tags.iter().filter(|(n, _)| n != "FEN" && n != "SetUp").map(|(n, v)| tag_line(n, v)).collect();
                game = format!("{}\n\n{}", lines.join("\n"), row.result);
            }
            let board = self.rounds[r].boards[i].clone();
            if options.replace_tags {
                game = rewritten(&game, &self.game_tags(r, i, true));
            } else if row.problems.contains(&Problem::Colours) {
                game = rewritten(&game, &self.game_tags(r, i, false));
            }
            let stored = StoredGame { white: board.white, black: board.black, pgn: game.into(), source: "import".into(), result: row.result.clone() };
            let round = &mut self.rounds[r];
            round.games.remove(&board.black);
            round.games.insert(board.white, stored);
            if let Some(result) = decided(&row.result) {
                if (choice.take_result && board.result.and_then(code) != Some(row.result.as_str())) || (options.fill_results && board.result.is_none()) {
                    self.set_result(r, i, Some(result))?;
                }
            }
        }
        Ok(())
    }

    /// The tags the tournament's data gives a board; with `event`, those of
    /// the event and the game too, else only the players'.
    fn game_tags(&self, r: usize, i: usize, event: bool) -> Vec<(&'static str, String)> {
        let board = &self.rounds[r].boards[i];
        let mut tags = Vec::new();
        let date = self.info.start_date.replace('-', ".");
        if event {
            tags.push(("Event", self.name.clone()));
            tags.push(("Site", self.info.city.clone()));
            tags.push(("Date", date.clone()));
            tags.push(("Round", format!("{}.{}", r + 1, self.table(r, i))));
        }
        let player = |n: u32| self.players.get((n as usize).wrapping_sub(1)).cloned().unwrap_or_default();
        let (white, black) = (player(board.white), player(board.black));
        tags.push(("White", white.name.clone()));
        tags.push(("Black", black.name.clone()));
        if let Some(result) = board.result.and_then(code).filter(|c| *c != "?") {
            if event {
                tags.push(("Result", result.to_owned()));
            }
        }
        let number = |n: Option<u64>| n.filter(|n| *n > 0).map_or_else(String::new, |n| n.to_string());
        tags.push(("WhiteElo", number(white.rating.map(u64::from))));
        tags.push(("BlackElo", number(black.rating.map(u64::from))));
        tags.push(("WhiteTitle", white.title.clone()));
        tags.push(("BlackTitle", black.title.clone()));
        tags.push(("WhiteFideId", number(white.fide_id)));
        tags.push(("BlackFideId", number(black.fide_id)));
        if event {
            tags.push(("EventDate", date));
            tags.push(("TimeControl", self.info.time_control.clone()));
        }
        tags
    }

    /// A board with no score: the tags and the result.
    fn bare_game(&self, r: usize, i: usize) -> String {
        const ROSTER: [&str; 7] = ["Event", "Site", "Date", "Round", "White", "Black", "Result"];
        let result = self.rounds[r].boards[i].result.and_then(code).filter(|c| *c != "?").unwrap_or("*");
        let given = self.game_tags(r, i, true);
        let value = |name: &str| given.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
        let mut lines: Vec<String> = ROSTER
            .iter()
            .map(|&name| {
                let unknown = if name == "Date" { "????.??.??" } else { "?" };
                tag_line(name, if name == "Result" { result } else { value(name).unwrap_or(unknown) })
            })
            .collect();
        lines.extend(given.iter().filter(|(n, v)| !v.is_empty() && !ROSTER.contains(n)).map(|(n, v)| tag_line(n, v)));
        format!("{}\n\n{result}", lines.join("\n"))
    }

    /// One PGN file of a round or of every round. Imported games come out as
    /// they went in unless `replace` asks for the tournament's tags.
    pub fn pgn(&self, round: Option<usize>, forfeits: bool, replace: bool) -> String {
        let mut games = Vec::new();
        for (r, played) in self.rounds.iter().enumerate().filter(|(r, _)| round.is_none_or(|w| w == *r)) {
            for (i, board) in played.boards.iter().enumerate() {
                if !forfeits && board.result.is_some_and(GameResult::forfeit) {
                    continue;
                }
                games.push(match played.game(i) {
                    Some(g) if replace => rewritten(&g.pgn, &self.game_tags(r, i, true)),
                    Some(g) => g.pgn.to_string(),
                    None => self.bare_game(r, i),
                });
            }
        }
        games.iter().map(|g| format!("{g}\n\n")).collect()
    }

    /// Another program's PGN with its tags taken from this tournament; moves,
    /// comments and games that match nothing stay as they are.
    pub fn adjust_pgn(&self, text: &str) -> Result<String, Error> {
        let mut options = Options { lenient: true, ..Options::default() };
        for number in 0..parse::split(text).len() {
            options.choices.insert(number, Choice { confirm: true, use_table: true, tags_only: true, ..Choice::default() });
        }
        Ok(self
            .examined(text, &options)?
            .into_iter()
            .map(|(game, row)| match row.at.filter(|_| row.import) {
                Some((r, i)) => format!("{}\n\n", rewritten(&game, &self.game_tags(r, i, true))),
                None => format!("{game}\n\n"),
            })
            .collect())
    }

    pub fn pgn_replay(&self, round: usize, board: usize) -> Option<Replay> {
        self.rounds.get(round)?.game(board).map(|g| replay(&g.pgn))
    }

    /// The rounds with each score ready to be replayed, for the results page.
    pub(crate) fn published_rounds(&self) -> serde_json::Value {
        let mut rounds = serde_json::json!(self.rounds);
        for (r, round) in self.rounds.iter().enumerate() {
            if let Some(map) = rounds[r].as_object_mut() {
                map.remove("games");
            }
            for i in 0..round.boards.len() {
                if let Some(game) = round.game(i) {
                    rounds[r]["boards"][i]["game"] = serde_json::json!(replay(&game.pgn));
                }
            }
        }
        rounds
    }
}

/// The game with these tags set; empty values change nothing.
fn rewritten(game: &str, values: &[(&str, String)]) -> String {
    let (mut tags, moves) = parse::tags(game);
    let mut movetext = game[moves..].to_owned();
    for (name, value) in values.iter().filter(|(_, v)| !v.is_empty()) {
        match tags.iter_mut().find(|(n, _)| n == name) {
            Some((_, old)) => {
                if *name == "Result" && old != value {
                    movetext = parse::with_result(&movetext, value);
                }
                old.clone_from(value);
            }
            None => tags.push(((*name).to_owned(), value.clone())),
        }
    }
    let lines: Vec<String> = tags.iter().map(|(n, v)| tag_line(n, v)).collect();
    format!("{}\n\n{movetext}", lines.join("\n"))
}
