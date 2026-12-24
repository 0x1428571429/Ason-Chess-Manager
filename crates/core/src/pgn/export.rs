//! Writing games out as PGN, with the tags the tournament's data gives them.

use super::parse::{self, tag_line};
use super::{code, Choice, Options};
use crate::{Error, GameResult, Tournament};

impl Tournament {

    /// The tags the tournament's data gives a board; with `event`, those of
    /// the event and the game too, else only the players'.
    pub(super) fn game_tags(&self, r: usize, i: usize, event: bool) -> Vec<(&'static str, String)> {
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

}

/// The game with these tags set; empty values change nothing.
pub(super) fn rewritten(game: &str, values: &[(&str, String)]) -> String {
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
