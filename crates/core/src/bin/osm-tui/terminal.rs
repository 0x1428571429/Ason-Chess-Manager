//! The terminal itself: its size, keys one at a time, and putting it back.
//! Keys are read raw through `stty`, which Windows has not: there the keys
//! arrive a line at a time.

use std::io::{IsTerminal as _, Read, Write as _};
use std::process::{Command, Stdio};

use crate::screen::Key;

fn stty(args: &[&str]) -> Option<String> {
    let out = Command::new("stty").args(args).stdin(Stdio::inherit()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Columns and rows: the terminal's, else what COLUMNS and LINES say.
pub fn size() -> (usize, usize) {
    let told = |name: &str| std::env::var(name).ok().and_then(|v| v.parse().ok());
    let seen = std::io::stdin().is_terminal().then(|| stty(&["size"])).flatten();
    let seen = seen.and_then(|s| {
        let (rows, columns) = s.split_once(' ')?;
        Some((columns.parse().ok()?, rows.parse().ok()?))
    });
    seen.unwrap_or_else(|| (told("COLUMNS").unwrap_or(80), told("LINES").unwrap_or(24)))
}

/// Keys as they are typed, without echo, until dropped.
pub struct Raw(Option<String>);

impl Raw {
    pub fn on() -> Raw {
        let before = std::io::stdin().is_terminal().then(|| stty(&["-g"])).flatten();
        if before.is_some() {
            stty(&["-icanon", "-echo", "-isig", "min", "1", "time", "0"]);
            print!("\x1b[?1049h\x1b[?25l");
        }
        Raw(before)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        if let Some(before) = &self.0 {
            print!("\x1b[?25h\x1b[?1049l");
            let _ = std::io::stdout().flush();
            stty(&[before]);
        }
    }
}

fn byte(input: &mut impl Read) -> Option<u8> {
    let mut one = [0];
    input.read_exact(&mut one).ok()?;
    Some(one[0])
}

/// The next key; `None` when the person leaves (q, Ctrl+C) or there is no more.
pub fn key(input: &mut impl Read) -> Option<Key> {
    loop {
        return Some(match byte(input)? {
            b'q' | 3 | 4 => return None,
            b'\t' => Key::Tab,
            8 | 127 => Key::Delete,
            0x1b => {
                if !matches!(byte(input)?, b'[' | b'O') {
                    continue;
                }
                let mut code = String::new();
                loop {
                    let next = byte(input)?;
                    code.push(char::from(next));
                    if next.is_ascii_alphabetic() || next == b'~' {
                        break;
                    }
                }
                match code.as_str() {
                    "A" => Key::Up,
                    "B" => Key::Down,
                    "3~" => Key::Delete,
                    "15~" => Key::F5,
                    "17~" => Key::F6,
                    "18~" => Key::F7,
                    _ => continue,
                }
            }
            c => Key::Char(char::from(c)),
        });
    }
}
