//! What is on the screen and what a key does to it. No terminal here.

use op_core::{ByeType, GameResult, Tournament};

use crate::lang::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Players,
    Pairings,
    Standings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Up,
    Down,
    Tab,
    Delete,
    F5,
    F6,
    F7,
}

/// What has to be done to the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Result { round: usize, board: usize, result: Option<GameResult> },
    Pair,
}

pub struct Screen {
    pub tab: Tab,
    /// The row the keys act on, or the first shown of a list.
    pub focus: usize,
    /// F6 has been pressed once, and once more pairs.
    asked: bool,
    pub message: String,
}

/// Columns a character takes in a terminal.
fn wide(c: char) -> usize {
    match u32::from(c) {
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD => 2,
        0x300..=0x36F | 0x93A..=0x94F | 0x610..=0x61A | 0x64B..=0x65F => 0,
        _ => 1,
    }
}

/// Cut or filled to exactly `columns`.
pub fn fit(text: &str, columns: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars().filter(|c| !c.is_control()) {
        if used + wide(c) > columns {
            break;
        }
        used += wide(c);
        out.push(c);
    }
    out.extend(std::iter::repeat_n(' ', columns - used));
    out
}

/// The keys of the result window (S01): 1 2 3 played, 4 5 6 forfeits.
fn result_of(key: char) -> Option<GameResult> {
    use GameResult::*;
    Some(match key {
        '1' => WhiteWins,
        '2' => Draw,
        '3' => BlackWins,
        '4' => WhiteForfeitWin,
        '5' => BlackForfeitWin,
        '6' => DoubleForfeit,
        _ => return None,
    })
}

fn shown(result: Option<GameResult>) -> &'static str {
    use GameResult::*;
    match result {
        None => "",
        Some(WhiteWins | WhiteWinUnrated) => "1 - 0",
        Some(BlackWins | BlackWinUnrated) => "0 - 1",
        Some(Draw | DrawUnrated) => "½ - ½",
        Some(WhiteForfeitWin) => "+ - -",
        Some(BlackForfeitWin) => "- - +",
        Some(DoubleForfeit) => "- - -",
        Some(HalfZero) => "½ - 0",
        Some(ZeroHalf) => "0 - ½",
        Some(ZeroZero) => "0 - 0",
        Some(Adjourned) => "*",
    }
}

fn boards(t: &Tournament) -> usize {
    t.rounds.last().map_or(0, |r| r.boards.len())
}

/// The first game still to be entered in the last round.
fn open(t: &Tournament) -> usize {
    t.rounds.last().and_then(|r| r.boards.iter().position(|b| b.result.is_none())).unwrap_or(0)
}

impl Screen {
    pub fn new(t: &Tournament) -> Self {
        Screen { tab: Tab::Pairings, focus: open(t), asked: false, message: String::new() }
    }

    fn rows(&self, t: &Tournament) -> usize {
        match self.tab {
            Tab::Pairings => boards(t),
            Tab::Players | Tab::Standings => t.players.len(),
        }
    }

    fn to(&mut self, tab: Tab, t: &Tournament) {
        self.tab = tab;
        self.focus = if tab == Tab::Pairings { open(t) } else { 0 };
    }

    pub fn press(&mut self, key: Key, t: &Tournament, lang: &Lang) -> Option<Act> {
        let asked = std::mem::take(&mut self.asked);
        self.message.clear();
        let last = self.rows(t).saturating_sub(1);
        let entering = self.tab == Tab::Pairings && boards(t) > 0;
        let write = |focus: usize, result| Some(Act::Result { round: t.rounds.len() - 1, board: focus, result });
        match key {
            Key::F5 => self.to(Tab::Standings, t),
            Key::F7 => self.to(Tab::Pairings, t),
            Key::F6 if self.tab != Tab::Pairings => self.to(Tab::Pairings, t),
            Key::F6 if asked => return Some(Act::Pair),
            Key::F6 => {
                self.asked = true;
                self.message = format!("F6 → {}?", lang.say("round", &[&(t.rounds.len() + 1).to_string()]));
            }
            Key::Tab => self.to(match self.tab {
                Tab::Players => Tab::Pairings,
                Tab::Pairings => Tab::Standings,
                Tab::Standings => Tab::Players,
            }, t),
            Key::Up => self.focus = self.focus.saturating_sub(1),
            Key::Down => self.focus = (self.focus + 1).min(last),
            // 0 goes on; Del clears and stays; a result goes on, and stops at the end.
            Key::Char('0') if entering => self.focus = (self.focus + 1).min(last),
            Key::Delete if entering => return write(self.focus, None),
            Key::Char(c) if entering => {
                let result = result_of(c)?;
                let at = self.focus;
                self.focus = (at + 1).min(last);
                return write(at, Some(result));
            }
            _ => {}
        }
        None
    }

    /// The whole screen, `rows` lines of `columns`.
    pub fn frame(&self, t: &Tournament, lang: &Lang, columns: usize, rows: usize) -> Vec<String> {
        let say = |key: &str| lang.say(key, &[]);
        let tabs: Vec<String> = [(Tab::Players, "tabPlayers"), (Tab::Pairings, "tabPairings"), (Tab::Standings, "tabStandings")]
            .iter()
            .map(|(tab, key)| if *tab == self.tab { format!("[{}]", say(key)) } else { format!(" {} ", say(key)) })
            .collect();
        let name = |n: u32| t.players.get((n as usize).wrapping_sub(1)).map_or("", |p| p.name.as_str());
        let mut lines = vec![fit(&format!("{}   {}", tabs.join(""), t.name), columns)];
        let body = rows.saturating_sub(4).max(1);
        let from = self.focus.saturating_sub(body - 1);
        match self.tab {
            Tab::Pairings => {
                let half = (columns.saturating_sub(17)) / 2;
                let row = |mark: &str, table: &str, white: &str, result: &str, black: &str| format!("{mark}{} {} {} {}", fit(table, 4), fit(white, half), fit(result, 7), fit(black, half));
                lines.push(fit(&row(" ", &say("board"), &say("white"), &say("result"), &say("black")), columns));
                match t.rounds.last() {
                    None => lines.push(fit(&say("noRound"), columns)),
                    Some(round) => {
                        for (i, b) in round.boards.iter().enumerate().skip(from).take(body) {
                            let mark = if i == self.focus { ">" } else { " " };
                            lines.push(fit(&row(mark, &round.board_number(i).to_string(), name(b.white), shown(b.result), name(b.black)), columns));
                        }
                        for bye in &round.byes {
                            let kind = say(if bye.kind == ByeType::Pairing { "bye" } else { "absent" });
                            lines.push(fit(&format!("      {}  {kind}", name(bye.player)), columns));
                        }
                    }
                }
            }
            Tab::Players => {
                lines.push(fit(&format!("{} {} {}", fit("#", 5), fit(&say("name"), 40), say("rating")), columns));
                for (number, p) in (1..).zip(&t.players).skip(from).take(body) {
                    let rating = p.rating.map(|r| r.to_string()).unwrap_or_default();
                    lines.push(fit(&format!("{} {} {rating}", fit(&number.to_string(), 5), fit(&p.name, 40)), columns));
                }
            }
            Tab::Standings => {
                lines.push(fit(&format!("{} {} {}", fit(&say("rank"), 5), fit(&say("name"), 40), say("points")), columns));
                for s in t.standings().into_iter().skip(from).take(body) {
                    lines.push(fit(&format!("{} {} {:.1}", fit(&s.rank.to_string(), 5), fit(name(s.number), 40), s.points), columns));
                }
            }
        }
        lines.truncate(rows.saturating_sub(2));
        lines.resize(rows.saturating_sub(2), fit("", columns));
        lines.push(fit(&self.message, columns));
        lines.push(fit(&format!("F5 {}  F6 {}  F7 {}  Tab  1-6  0 ↓  Del ×  q ⏻", say("tabStandings"), say("tabPairings"), say("result")), columns));
        lines
    }
}
