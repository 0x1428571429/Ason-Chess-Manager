//! Cutting a PGN file into games and reading one. A game is kept as the text it
//! came as, so comments, NAGs, variations and tags come out as they went in.
//! Nothing here recurses: no input can run the stack out.

use super::chess::{Move, Position};

/// Variations inside variations; more than this is not a game score.
const DEEPEST: usize = 256;

/// One piece of movetext, with where it starts and ends.
enum Token<'a> {
    Tag(&'a str),
    Comment(&'a str),
    Open,
    Close,
    Word(&'a str),
    /// A brace comment that never ends.
    Unclosed,
}

struct Tokens<'a> {
    text: &'a str,
    at: usize,
}

/// `[Name "` — what tells a tag from a bracket in the moves.
fn starts_tag(text: &[u8]) -> bool {
    let name = text[1..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
    name > 0 && text[1 + name..].iter().find(|b| !matches!(b, b' ' | b'\t')) == Some(&b'"')
}

impl<'a> Iterator for Tokens<'a> {
    type Item = (usize, Token<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let bytes = self.text.as_bytes();
        let line_end = |from: usize| bytes[from..].iter().position(|&b| b == b'\n').map_or(bytes.len(), |n| from + n);
        loop {
            let start = self.at;
            let &first = bytes.get(start)?;
            let (end, token) = match first {
                b if b.is_ascii_whitespace() || matches!(b, b'}' | b']') => {
                    self.at += 1;
                    continue;
                }
                // The escape of the standard: a line that is none of ours.
                b'%' if start == 0 || bytes[start - 1] == b'\n' => {
                    self.at = line_end(start);
                    continue;
                }
                b'{' => match self.text[start + 1..].find('}') {
                    Some(n) => (start + n + 2, Token::Comment(&self.text[start + 1..start + 1 + n])),
                    None => (bytes.len(), Token::Unclosed),
                },
                b';' => {
                    let end = line_end(start);
                    (end, Token::Comment(self.text[start + 1..end].trim_end()))
                }
                b'(' => (start + 1, Token::Open),
                b')' => (start + 1, Token::Close),
                b'[' if starts_tag(&bytes[start..]) => {
                    let mut end = start + 1;
                    let mut quoted = false;
                    while end < bytes.len() && bytes[end] != b'\n' {
                        match bytes[end] {
                            b'\\' if quoted => end += 1,
                            b'"' => quoted = !quoted,
                            b']' if !quoted => {
                                end += 1;
                                break;
                            }
                            _ => {}
                        }
                        end += 1;
                    }
                    let mut end = end.min(bytes.len());
                    while !self.text.is_char_boundary(end) {
                        end += 1;
                    }
                    (end, Token::Tag(&self.text[start..end]))
                }
                _ => {
                    let mut end = start + 1;
                    while end < bytes.len() && !bytes[end].is_ascii_whitespace() && !b"{}();[]".contains(&bytes[end]) {
                        end += 1;
                    }
                    while !self.text.is_char_boundary(end) {
                        end += 1;
                    }
                    (end, Token::Word(&self.text[start..end]))
                }
            };
            self.at = end;
            return Some((start, token));
        }
    }
}

fn tokens(text: &str) -> Tokens<'_> {
    Tokens { text, at: 0 }
}

fn is_result(word: &str) -> bool {
    matches!(word, "1-0" | "0-1" | "1/2-1/2" | "½-½" | "*")
}

/// The games of a file, each as its own text. A new game starts at the first
/// tag after some moves, or at anything but a comment after a result.
pub fn split(text: &str) -> Vec<&str> {
    let text = text.trim_start_matches('\u{feff}');
    let mut games = Vec::new();
    let (mut from, mut moves, mut ended, mut depth) = (0, false, false, 0usize);
    for (at, token) in tokens(text) {
        let next = match token {
            Token::Tag(_) => moves,
            Token::Comment(_) | Token::Unclosed => false,
            _ => ended,
        };
        if next {
            games.push(&text[from..at]);
            (from, moves, ended, depth) = (at, false, false, 0);
        }
        match token {
            Token::Open => depth += 1,
            Token::Close => depth = depth.saturating_sub(1),
            Token::Word(word) => {
                moves = true;
                ended |= depth == 0 && is_result(word);
            }
            _ => {}
        }
    }
    games.push(&text[from..]);
    games.into_iter().map(str::trim).filter(|g| !g.is_empty()).collect()
}

/// `Name` and value of a tag such as `[White "Zhang, San"]`.
fn tag(text: &str) -> Option<(String, String)> {
    let inner = text.strip_prefix('[')?;
    let (name, rest) = inner.split_once('"')?;
    let mut value = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => value.extend(chars.next()),
            c => value.push(c),
        }
    }
    Some((name.trim().to_owned(), value))
}

pub fn tag_line(name: &str, value: &str) -> String {
    let value = value.replace(['\n', '\r'], " ").replace('\\', "\\\\").replace('"', "\\\"");
    format!("[{name} \"{value}\"]")
}

/// The tags of a game and where its movetext starts.
pub fn tags(game: &str) -> (Vec<(String, String)>, usize) {
    let mut found = Vec::new();
    for (at, token) in tokens(game) {
        match token {
            Token::Tag(text) => found.extend(tag(text)),
            _ => return (found, at),
        }
    }
    (found, game.len())
}

/// The movetext with the result that ends it changed; nothing else.
pub fn with_result(movetext: &str, result: &str) -> String {
    let mut depth = 0usize;
    let mut last = None;
    for (at, token) in tokens(movetext) {
        match token {
            Token::Open => depth += 1,
            Token::Close => depth = depth.saturating_sub(1),
            Token::Word(word) if depth == 0 && is_result(word) => last = Some((at, word.len())),
            _ => {}
        }
    }
    match last {
        Some((at, length)) => format!("{}{result}{}", &movetext[..at], &movetext[at + length..]),
        None => format!("{movetext} {result}"),
    }
}

/// What stops a game from being taken as it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// The move number, whose move, and the move as written.
    Illegal { number: u32, white: bool, san: String },
    /// Brackets or comments that do not close.
    Broken,
    BadFen,
}

pub struct Ply {
    pub san: String,
    pub made: Option<Move>,
    pub comment: String,
}

pub struct Game {
    pub tags: Vec<(String, String)>,
    /// The FEN tag, when the game does not start from the usual position.
    pub start: Option<String>,
    /// The main line, up to the first fault.
    pub line: Vec<Ply>,
    pub fault: Option<Fault>,
}

impl Game {
    pub fn tag(&self, name: &str) -> &str {
        self.tags.iter().find(|(n, _)| n == name).map_or("", |(_, v)| v.trim())
    }
}

/// The word without its move number: "12.e4" is "e4", "12..." is nothing.
fn without_number(word: &str) -> &str {
    let digits = word.len() - word.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &word[digits..];
    if rest.starts_with('.') || rest.starts_with('…') {
        rest.trim_start_matches(['.', '…'])
    } else if rest.is_empty() {
        ""
    } else {
        word
    }
}

/// Reads a game, trying every move of it, variations included.
pub fn read(text: &str) -> Game {
    let (tags, moves) = tags(text);
    let mut game = Game { tags, start: None, line: Vec::new(), fault: None };
    let fen = game.tag("FEN").to_owned();
    let first = if fen.is_empty() || game.tag("SetUp") == "0" {
        Some(Position::start())
    } else {
        game.start = Some(fen.clone());
        Position::from_fen(&fen)
    };
    let Some(mut now) = first else {
        game.fault = Some(Fault::BadFen);
        return game;
    };
    // The position a variation starts from is the one before the last move.
    let mut before: Option<Position> = None;
    let mut outer: Vec<(Position, Option<Position>)> = Vec::new();
    for (_, token) in tokens(&text[moves..]) {
        match token {
            Token::Comment(comment) => {
                if let (true, Some(ply)) = (outer.is_empty(), game.line.last_mut()) {
                    if !ply.comment.is_empty() {
                        ply.comment.push(' ');
                    }
                    ply.comment.push_str(comment.trim());
                }
            }
            Token::Open => match before {
                Some(back) if outer.len() < DEEPEST => {
                    outer.push((now, before));
                    (now, before) = (back, None);
                }
                _ => game.fault = Some(Fault::Broken),
            },
            Token::Close => match outer.pop() {
                Some(back) => (now, before) = back,
                None => game.fault = Some(Fault::Broken),
            },
            Token::Unclosed | Token::Tag(_) => game.fault = Some(Fault::Broken),
            Token::Word(word) => {
                if is_result(word) || word.starts_with('$') {
                    continue;
                }
                let san = without_number(word);
                if san.trim_start_matches(['!', '?', '+', '#', '=', '-', '/', '□', '±', '∓', '∞']).is_empty() && san != "--" {
                    continue;
                }
                if san == "e.p." {
                    continue;
                }
                let played = if matches!(san, "--" | "Z0") { Some((None, now.pass())) } else { now.play(san).map(|(m, p)| (Some(m), p)) };
                let Some((made, next)) = played else {
                    let shown = san.chars().take(20).collect();
                    game.fault = Some(Fault::Illegal { number: now.number, white: now.white_to_move(), san: shown });
                    break;
                };
                before = Some(now);
                now = next;
                if outer.is_empty() {
                    game.line.push(Ply { san: san.to_owned(), made, comment: String::new() });
                }
            }
        }
        if game.fault.is_some() {
            break;
        }
    }
    if game.fault.is_none() && !outer.is_empty() {
        game.fault = Some(Fault::Broken);
    }
    game
}
