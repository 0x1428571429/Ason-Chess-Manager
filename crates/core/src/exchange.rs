//! Getting data in and out, so no step is locked into this program: player
//! lists as CSV, the whole event as a FIDE TRF report, tables as CSV.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use op_pairing::cell;

use crate::{Board, Bye, ByeType, Error, GameResult, Player, Round, Score, Source, System, Tournament, TieBreakSpec};

/// Splits CSV (or semicolon / tab separated) text, honouring quotes.
fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let head = text.lines().next().unwrap_or("");
    let separator = *['\t', ';', ',', '，']
        .iter()
        .max_by_key(|c| head.matches(**c).count())
        .unwrap_or(&',');
    // The full-width comma is only a separator when the ASCII one is absent.
    let separator = if head.matches(separator).count() == 0 { ',' } else { separator };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if field.trim().is_empty() => quoted = true,
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c if c == separator && !quoted => row.push(std::mem::take(&mut field)),
            '\r' => {}
            c => field.push(c),
        }
    }
    row.push(field);
    rows.push(row);
    rows.iter_mut().flatten().for_each(|f| *f = f.trim().to_owned());
    rows.retain(|r| r.iter().any(|f| !f.is_empty()));
    rows
}

/// The column a heading names, in the wordings registration forms use.
fn column(heading: &str) -> Option<&'static str> {
    let heading: String = heading.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    Some(match heading.as_str() {
        "name" | "player" | "playername" | "fullname" | "姓名" | "名字" | "棋手" => "name",
        "rating" | "rtg" | "elo" | "ratingint" | "standard" | "等级分" | "积分" => "rating",
        "fideid" | "fideno" | "fide" | "fide编号" | "棋联编号" => "fide",
        "title" | "称号" => "title",
        "fed" | "federation" | "country" | "协会" | "国家" => "federation",
        "birth" | "birthday" | "born" | "birthyear" | "dob" | "yearofbirth" | "出生" | "出生日期" | "出生年份" => "birth",
        "sex" | "gender" | "性别" => "sex",
        "club" | "school" | "team" | "俱乐部" | "学校" | "单位" => "club",
        "contact" | "phone" | "email" | "mobile" | "联系方式" | "手机" | "邮箱" => "contact",
        "answers" => "answers",
        "reference" => "reference",
        // Only the registration page writes this column.
        "form" => "form",
        _ => return None,
    })
}

/// Whether pasted text came from the registration page, to be checked and queued
/// like a registration sent over the network.
pub fn is_registration(text: &str) -> bool {
    rows(text).first().is_some_and(|head| head.iter().any(|h| column(h) == Some("form")))
}

/// Reads a player list. With a heading row the columns may come in any order;
/// without one each line is "name, rating".
pub fn parse_players(text: &str) -> Vec<Player> {
    let mut rows = rows(text);
    // The notes an exported ranking starts with are not players.
    rows.retain(|row| !row.first().is_some_and(|field| field.starts_with("# ")));
    let Some(first) = rows.first() else { return Vec::new() };
    let columns: Vec<Option<&str>> = first.iter().map(|h| column(h)).collect();
    let headed = columns.contains(&Some("name"));
    if headed {
        // Registrations pasted one after another each bring the header again.
        let head = rows.remove(0);
        rows.retain(|row| *row != head);
    }
    rows.into_iter()
        .filter_map(|row| {
            let mut player = Player::default();
            if headed {
                for (value, column) in row.iter().zip(&columns) {
                    // Undo the guard `csv_line` puts on a would-be formula.
                    let value = &value.strip_prefix('\'').filter(|v| v.starts_with(['=', '+', '-', '@'])).unwrap_or(value).to_owned();
                    match *column {
                        Some("name") => player.name = value.clone(),
                        Some("rating") => player.rating = value.parse().ok().filter(|r| *r > 0),
                        Some("fide") => player.fide_id = value.parse().ok().filter(|r| *r > 0),
                        Some("title") => player.title = value.clone(),
                        Some("federation") => player.federation = value.to_uppercase(),
                        Some("birth") => player.birth = value.clone(),
                        Some("sex") => player.sex = value.clone(),
                        Some("club") => player.club = value.clone(),
                        Some("contact") => player.contact = value.clone(),
                        Some("reference") => player.reference = value.clone(),
                        // "question: answer; …", as the registration page writes it.
                        Some("answers") => {
                            // The page sends JSON; a list kept by hand says "question: answer; …".
                            player.answers = serde_json::from_str(value).unwrap_or_else(|_| {
                                value.split("; ").filter_map(|a| a.split_once(": ")).map(|(q, a)| (q.to_owned(), a.to_owned())).collect()
                            })
                        }
                        _ => {}
                    }
                }
            } else {
                let mut parts: Vec<&str> = row.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
                if parts.len() > 1 {
                    let last = parts[parts.len() - 1];
                    if (3..=4).contains(&last.len()) && last.parse::<u32>().is_ok() {
                        player.rating = last.parse().ok();
                        parts.pop();
                    }
                }
                player.name = parts.join(", ");
            }
            (!player.name.is_empty()).then_some(player)
        })
        .collect()
}

/// The trimmed text of a fixed-width column.
fn field(line: &[char], from: usize, to: usize) -> String {
    let to = to.min(line.len());
    line[from.min(to)..to].iter().collect::<String>().trim().to_owned()
}

pub(crate) fn csv_line(out: &mut String, fields: &[String]) {
    let quoted: Vec<String> = fields
        .iter()
        .map(|f| {
            // A leading =+-@ would be run as a formula by spreadsheets.
            let f = if f.starts_with(['=', '+', '-', '@']) { format!("'{f}") } else { f.clone() };
            if f.contains([',', '"', '\n']) { format!("\"{}\"", f.replace('"', "\"\"")) } else { f }
        })
        .collect();
    out.push_str(&quoted.join(","));
    out.push_str("\r\n");
}

impl Tournament {
    pub fn players_csv(&self) -> String {
        let mut out = String::from("\u{feff}");
        let head = ["name", "rating", "fide id", "title", "federation", "birth", "sex", "club", "contact", "answers", "reference"];
        csv_line(&mut out, &head.map(String::from));
        for p in &self.players {
            csv_line(&mut out, &[
                p.name.clone(),
                p.rating.map_or(String::new(), |r| r.to_string()),
                p.fide_id.map_or(String::new(), |r| r.to_string()),
                p.title.clone(),
                p.federation.clone(),
                p.birth.clone(),
                p.sex.clone(),
                p.club.clone(),
                p.contact.clone(),
                p.answers.iter().map(|(q, a)| format!("{q}: {a}")).collect::<Vec<_>>().join("; "),
                p.reference.clone(),
            ]);
        }
        out
    }

    pub fn standings_csv(&self) -> String {
        let mut out = String::from("\u{feff}");
        let mut head = vec!["rank".to_owned(), "name".to_owned(), "points".to_owned()];
        head.extend(self.tie_break_list().iter().map(TieBreakSpec::label));
        csv_line(&mut out, &head);
        for row in self.standings() {
            let mut fields = vec![row.rank.to_string(), self.players[row.number as usize - 1].name.clone(), row.points.to_string()];
            fields.extend(row.values.iter().map(f64::to_string));
            csv_line(&mut out, &fields);
        }
        out
    }

    /// FIDE Tournament Report File (TRF16).
    pub fn trf(&self) -> String {
        let one_line = |s: &str| s.replace(['\r', '\n'], " ");
        let mut out = String::new();
        let kind = match self.system {
            System::Swiss => "Individual: Swiss-System (Dutch)",
            System::RoundRobin => "Individual: Round-Robin",
        };
        let info = &self.info;
        for (code, value) in [
            ("012", self.name.as_str()),
            ("022", &info.city),
            ("032", &info.federation),
            ("042", &info.start_date),
            ("052", &info.end_date),
            ("092", kind),
            ("102", &info.arbiter),
            ("122", &info.time_control),
        ] {
            if !value.is_empty() {
                let _ = writeln!(out, "{code} {}", one_line(value));
            }
        }
        let _ = writeln!(out, "062 {}", self.players.len());
        let colour = if self.black_first { "black1" } else { "white1" };
        let _ = writeln!(out, "XXR {}\nXXC {colour}", self.rounds_planned);
        match self.bye_rules.pab_points {
            Score::Win => {}
            Score::Draw => out.push_str("BBU  0.5\n"),
            Score::Loss => out.push_str("BBU  0.0\n"),
        }
        let through = (self.rounds.len() as u32 + 1).min(self.rounds_planned);
        for (i, points) in self.acceleration(through).iter().enumerate() {
            if !points.is_empty() {
                let _ = write!(out, "XXA {:>4}", i + 1);
                for p in points {
                    let _ = write!(out, " {:>2}.{}", p / 2, p % 2 * 5);
                }
                out.push('\n');
            }
        }
        let standings: BTreeMap<u32, _> = self.standings().into_iter().map(|s| (s.number, s)).collect();
        // Every game stays in the report, also those that count for nobody.
        let scores = self.round_points();
        let histories = self.histories();
        for (i, p) in self.players.iter().enumerate() {
            let number = i as u32 + 1;
            let row = standings.get(&number);
            let history = &histories[i];
            let cut = |s: &str, n: usize| one_line(s).chars().take(n).collect::<String>();
            let _ = write!(
                out,
                "001 {number:>4} {sex:1}{title:>3} {name:<33} {rating:>4} {fed:<3} {fide:>11} {birth:<10} {points:>4.1} {rank:>4}",
                sex = match p.sex.chars().next().map(|c| c.to_ascii_lowercase()) {
                    Some('f' | 'w' | '女') => "w",
                    Some('m' | '男') => "m",
                    _ => "",
                },
                title = cut(&p.title, 3),
                name = cut(&p.name, 33),
                rating = p.rating.map_or(String::new(), |r| r.to_string()),
                fed = cut(&p.federation, 3),
                fide = p.fide_id.map_or(String::new(), |r| r.to_string()),
                birth = cut(&p.birth, 10),
                points = if self.struck_out(number) { scores[i].iter().sum() } else { row.map_or(0.0, |r| r.points) },
                rank = row.map_or(number, |r| r.rank),
            );
            for (r, round) in history.iter().enumerate() {
                let mut text = cell(round);
                // The report has its own letters for games that are not rated.
                if let Some(code) = self.unrated_code(r, number) {
                    text.pop();
                    text.push(code);
                }
                out.push_str(&text);
            }
            out.push('\n');
        }
        out
    }

    fn unrated_code(&self, round: usize, number: u32) -> Option<char> {
        let board = self.rounds.get(round)?.boards.iter().find(|b| b.white == number || b.black == number)?;
        let white = board.white == number;
        match board.result? {
            GameResult::DrawUnrated => Some('D'),
            // Unrated, these are a draw or a loss in the unrated letters.
            GameResult::HalfZero if !self.rate_special => Some(if white { 'D' } else { 'L' }),
            GameResult::ZeroHalf if !self.rate_special => Some(if white { 'L' } else { 'D' }),
            GameResult::ZeroZero if !self.rate_special => Some('L'),
            GameResult::WhiteWinUnrated => Some(if white { 'W' } else { 'L' }),
            GameResult::BlackWinUnrated => Some(if white { 'L' } else { 'W' }),
            _ => None,
        }
    }

    /// Reads a TRF report, so an event run elsewhere can be carried on here.
    /// Board order within a round is rebuilt from the starting numbers.
    pub fn from_trf(text: &str) -> Result<Self, Error> {
        let mut t = Tournament::new("", System::Swiss, 0);
        let mut records: Vec<(usize, Vec<char>)> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').split(['\r', '\n']) {
            let Some(code) = line.get(..3) else { continue };
            let value = line.get(3..).unwrap_or("").trim().to_owned();
            match code {
                "012" => t.name = value,
                "022" => t.info.city = value,
                "032" => t.info.federation = value,
                "042" => t.info.start_date = value,
                "052" => t.info.end_date = value,
                "092" if value.to_lowercase().contains("robin") => t.system = System::RoundRobin,
                "102" => t.info.arbiter = value,
                "122" => t.info.time_control = value,
                "142" | "XXR" => t.rounds_planned = value.parse().map_err(|_| Error::BadFile)?,
                "XXA" => {
                    t.accelerated = true;
                    t.accelerated_group += 1;
                }
                "BBU" => match value.as_str() {
                    "0.5" => t.bye_rules.pab_points = Score::Draw,
                    "0.0" => t.bye_rules.pab_points = Score::Loss,
                    _ => {}
                },
                "XXC" => t.black_first = value.to_lowercase().contains("black"),
                "001" => {
                    let chars: Vec<char> = line.chars().collect();
                    let number = field(&chars, 4, 8).parse().map_err(|_| Error::BadFile)?;
                    records.push((number, chars));
                }
                _ => {}
            }
        }
        records.sort_by_key(|r| r.0);
        if records.iter().enumerate().any(|(i, r)| r.0 != i + 1) {
            return Err(Error::BadFile);
        }
        let count = records.len();
        // (opponent, colour, result code) per player and round.
        let mut cells: Vec<Vec<(usize, char, char)>> = Vec::with_capacity(count);
        for (_, chars) in &records {
            t.players.push(Player {
                sex: field(chars, 9, 10),
                title: field(chars, 10, 13),
                name: field(chars, 14, 47),
                rating: field(chars, 48, 52).parse().ok().filter(|r| *r > 0),
                federation: field(chars, 53, 56),
                fide_id: field(chars, 57, 68).parse().ok().filter(|r| *r > 0),
                birth: field(chars, 69, 79),
                ..Player::default()
            });
            let mut own = Vec::new();
            let mut start = 91;
            while start + 8 <= chars.len() {
                let opponent: usize = match field(chars, start, start + 4).as_str() {
                    "" => 0,
                    text => text.parse().map_err(|_| Error::BadFile)?,
                };
                if opponent > count {
                    return Err(Error::BadFile);
                }
                own.push((opponent, chars[start + 5], chars[start + 7].to_ascii_uppercase()));
                start += 10;
            }
            cells.push(own);
        }
        let played = cells.iter().map(Vec::len).max().unwrap_or(0);
        for r in 0..played {
            let mut round = Round::default();
            for (i, own) in cells.iter().enumerate() {
                let (number, cell) = (i + 1, own.get(r).copied().unwrap_or((0, '-', 'Z')));
                let (opponent, color, code) = cell;
                if opponent == 0 {
                    let kind = match code {
                        'U' | '+' => ByeType::Pairing,
                        'F' => ByeType::Full,
                        'H' | '=' => ByeType::Half,
                        _ => ByeType::Zero,
                    };
                    let source = if kind == ByeType::Pairing { Source::Pairing } else { Source::Arbiter };
                    round.byes.push(Bye { player: number as u32, kind, source, note: String::new() });
                    continue;
                }
                let other = cells[opponent - 1].get(r).copied().ok_or(Error::BadFile)?;
                if other.0 != number || opponent == number {
                    return Err(Error::BadFile);
                }
                // Each game is read once, from the white side.
                if color != 'w' {
                    if other.1 != 'w' {
                        return Err(Error::BadFile);
                    }
                    continue;
                }
                let result = match (code, other.2) {
                    // Two sides that do not mirror each other are read first.
                    ('D', 'L') => Some(GameResult::HalfZero),
                    ('L', 'D') => Some(GameResult::ZeroHalf),
                    ('L', 'L') => Some(GameResult::ZeroZero),
                    ('=', '0') => Some(GameResult::HalfZero),
                    ('0', '=') => Some(GameResult::ZeroHalf),
                    ('0', '0') => Some(GameResult::ZeroZero),
                    ('1', _) => Some(GameResult::WhiteWins),
                    ('W', _) => Some(GameResult::WhiteWinUnrated),
                    ('0', _) => Some(GameResult::BlackWins),
                    ('L', _) => Some(GameResult::BlackWinUnrated),
                    ('=', _) => Some(GameResult::Draw),
                    ('D', _) => Some(GameResult::DrawUnrated),
                    ('+', _) => Some(GameResult::WhiteForfeitWin),
                    ('-', '+') => Some(GameResult::BlackForfeitWin),
                    ('-', _) => Some(GameResult::DoubleForfeit),
                    (' ', _) => None,
                    _ => return Err(Error::BadFile),
                };
                // A rated letter on such a game means the event rates them.
                t.rate_special |= matches!((code, other.2), ('=', '0') | ('0', '=') | ('0', '0'));
                round.boards.push(Board { white: number as u32, black: opponent as u32, result, manual: false, verified: None });
            }
            round.boards.sort_by_key(|b| b.white.min(b.black));
            t.rounds.push(round);
        }
        t.rounds_planned = t.rounds_planned.max(t.rounds.len() as u32);
        if t.name.is_empty() {
            t.name = "TRF".to_owned();
        }
        if t.players.iter().any(|p| p.name.is_empty()) || !t.consistent() {
            return Err(Error::BadFile);
        }
        Ok(t)
    }

    pub fn json(&self) -> Result<String, Error> {
        serde_json::to_string_pretty(self).map_err(|_| Error::BadFile)
    }

    /// Reads a file made by [`Tournament::json`], rejecting one whose rounds
    /// point at players it does not have.
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let t: Tournament = serde_json::from_str(text).map_err(|_| Error::BadFile)?;
        if t.consistent() { Ok(t) } else { Err(Error::BadFile) }
    }

    pub fn consistent(&self) -> bool {
        let known = |n: u32| n >= 1 && n as usize <= self.players.len();
        !self.name.trim().is_empty()
            && self.rounds.iter().all(|r| {
                r.boards.iter().all(|b| known(b.white) && known(b.black) && b.white != b.black)
                    && r.byes.iter().all(|b| known(b.player))
            })
    }
}
