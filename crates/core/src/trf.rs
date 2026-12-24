//! FIDE Tournament Report Files: TRF16 and the 2026 format read and written,
//! what has to be put right before an event can be reported, and what a report
//! says before it is taken in.
//!
//! The 2026 records are laid out as the parser of bbpPairings (its TRF-2026)
//! reads them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use op_pairing::cell;
use serde::{Deserialize, Serialize};

use crate::{latin_name, Board, Bye, ByeType, Error, Exception, GameResult, Player, Round, Score, Scoring, Source, System, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Trf16,
    Trf26,
}

const TITLES: [(&str, &[&str]); 8] = [
    ("GM", &["G"]), ("IM", &["M"]), ("WGM", &["WG"]), ("FM", &["F"]),
    ("WIM", &["WM"]), ("CM", &["C"]), ("WFM", &["WF"]), ("WCM", &["WC"]),
];
const NAME_WIDTH: usize = 33;
/// Where the first round starts on a player's line, and how wide a round is.
const ROUNDS_AT: usize = 89;
/// The records this program reads or knowingly passes over.
const KNOWN: [&str; 33] = [
    "001", "012", "013", "022", "032", "042", "052", "062", "072", "082", "092", "102", "112", "122", "132", "142", "152",
    "162", "172", "192", "222", "240", "250", "260", "310", "362", "XXR", "XXC", "XXA", "XXS", "XXP", "XXZ", "###",
];

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

fn cut(s: &str, n: usize) -> String {
    one_line(s).chars().take(n).collect()
}

/// Latin letters, whatever their accents, and everything that is not a letter.
fn is_latin(name: &str) -> bool {
    name.chars().all(|c| !c.is_alphabetic() || c < '\u{250}' || ('\u{1e00}'..='\u{1eff}').contains(&c))
}

/// The spelling a report carries.
fn reported_name(p: &Player) -> &str {
    if p.latin_name.trim().is_empty() { &p.name } else { p.latin_name.trim() }
}

fn title_code(title: &str) -> &'static str {
    let title = title.trim().to_ascii_uppercase();
    TITLES.iter().find(|(code, other)| *code == title || other.contains(&title.as_str())).map_or("", |(code, _)| code)
}

/// YYYY/MM/DD, or YYYY/00/00 when only the year is known. Anything else is left
/// as written.
fn date(text: &str) -> String {
    let parts: Vec<&str> = text.trim().split(['-', '/', '.']).collect();
    let digits = |s: &str, n: usize| !s.is_empty() && s.len() <= n && s.bytes().all(|b| b.is_ascii_digit());
    match parts.as_slice() {
        [y] if y.len() == 4 && digits(y, 4) => format!("{y}/00/00"),
        [y, m, d] if y.len() == 4 && digits(y, 4) && digits(m, 2) && digits(d, 2) => format!("{y}/{m:0>2}/{d:0>2}"),
        _ => cut(text.trim(), 10),
    }
}

fn halves(n: u8) -> String {
    format!("{}.{}", n / 2, n % 2 * 5)
}

fn read_halves(text: &str) -> Option<u8> {
    let value: f64 = text.trim().parse().ok()?;
    (value >= 0.0 && value <= 100.0 && (value * 2.0).fract() == 0.0).then_some((value * 2.0) as u8)
}

/// What stands between an event and its report.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrfCheck {
    /// Players with no Latin spelling. Nothing is written while there is one.
    pub missing_latin: Vec<String>,
    /// Round and table (from 1) of a game still adjourned. Blocks too.
    pub adjourned: Option<(u32, u32)>,
    /// The first round with games still without a result, and how many.
    pub unfinished: Option<(u32, u32)>,
    pub no_arbiter_id: bool,
    pub no_federation: u32,
    /// Names too long for the report's column.
    pub truncated: Vec<String>,
    /// A round that does not read back as it is kept. Blocks.
    pub mismatch: Option<u32>,
}

impl Tournament {
    /// The report the pairing engine and its checker read: what the games
    /// say, with fields as they were typed.
    pub fn trf(&self) -> String {
        self.write_trf(Version::Trf16, false)
    }

    /// The report to hand in: the rounds up to `upto`, or all that are paired.
    pub fn trf_report(&self, version: Version, upto: Option<u32>) -> Result<String, Error> {
        let mut event = self.clone();
        if let Some(upto) = upto {
            event.rounds.truncate(upto as usize);
        }
        if event.adjourned() {
            return Err(Error::Adjourned);
        }
        if event.players.iter().any(|p| !is_latin(reported_name(p))) {
            return Err(Error::NotLatin);
        }
        let text = event.write_trf(version, true);
        if event.read_back(&text).is_some() {
            return Err(Error::ReportMismatch);
        }
        Ok(text.replace('\n', "\r\n"))
    }

    /// `filing` is the report to hand in: every record in FIDE's order, dates,
    /// titles and births in FIDE's forms.
    fn write_trf(&self, version: Version, filing: bool) -> String {
        let mut out = String::new();
        let info = &self.info;
        let record = |out: &mut String, code: &str, value: &str| {
            if !value.trim().is_empty() {
                let _ = writeln!(out, "{code} {}", one_line(value.trim()));
            }
        };
        record(&mut out, "012", &self.name);
        record(&mut out, "022", &info.city);
        record(&mut out, "032", &info.federation);
        let day = |text: &str| if filing { date(text) } else { text.to_owned() };
        record(&mut out, "042", &day(&info.start_date));
        record(&mut out, "052", &day(&info.end_date));
        let players = self.players.len().to_string();
        if filing {
            record(&mut out, "062", &players);
            record(&mut out, "072", &self.players.iter().filter(|p| p.rating.is_some()).count().to_string());
        }
        let kind = match self.system {
            System::Swiss => "Individual: Swiss-System (Dutch)",
            System::RoundRobin => "Individual: Round-Robin",
        };
        record(&mut out, "092", kind);
        match (info.arbiter.trim(), info.arbiter_fide_id.trim()) {
            (name, "") => record(&mut out, "102", name),
            (name, id) => record(&mut out, "102", &format!("{name} ({id})")),
        }
        for deputy in info.deputy_arbiters.lines() {
            record(&mut out, "112", deputy);
        }
        record(&mut out, "122", &info.time_control);
        if filing {
            self.write_round_dates(&mut out);
        } else {
            record(&mut out, "062", &players);
        }
        match version {
            Version::Trf16 => self.write_extensions(&mut out),
            Version::Trf26 => self.write_2026(&mut out),
        }
        self.write_players(&mut out, filing);
        out
    }

    /// Record 132: YY/MM/DD above the column of each round.
    fn write_round_dates(&self, out: &mut String) {
        if self.info.round_dates.trim().is_empty() {
            return;
        }
        let mut line = format!("{:<width$}", "132", width = ROUNDS_AT + 2);
        for day in self.info.round_dates.split(',') {
            let day = date(day);
            let short = if day.len() == 10 && day.as_bytes()[4] == b'/' { &day[2..] } else { &day };
            let _ = write!(line, "{:<10}", cut(short, 8));
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }

    /// The extension lines of TRF16 that pairing programs read.
    fn write_extensions(&self, out: &mut String) {
        let colour = if self.black_first { "black1" } else { "white1" };
        let _ = writeln!(out, "XXR {}\nXXC {colour}", self.rounds_planned);
        let s = self.scoring;
        if s != Scoring::default() {
            for (code, value) in [("BBW", s.win), ("BBD", s.draw), ("BBL", s.loss), ("BBF", s.forfeit_loss.unwrap_or(s.loss))] {
                let _ = writeln!(out, "{code} {:>4}", halves(value));
            }
        }
        match self.bye_rules.pab_points {
            Score::Win => {}
            Score::Draw => {
                let _ = writeln!(out, "BBU {:>4}", halves(s.draw));
            }
            Score::Loss => {
                let _ = writeln!(out, "BBU {:>4}", halves(s.loss));
            }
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
        for group in self.forbidden_groups(through, true).into_iter().filter(|_| self.system == System::Swiss) {
            out.push_str("XXP");
            for number in group {
                let _ = write!(out, " {number}");
            }
            out.push('\n');
        }
    }

    /// Who may not meet, and up to which round, for record 260.
    fn barred(&self) -> Vec<(u32, Vec<u32>)> {
        if self.system != System::Swiss {
            return Vec::new();
        }
        let all = self.rounds_planned;
        let mut groups: Vec<(u32, Vec<u32>)> = self.desk.forbidden.iter().map(|p| (all, p.to_vec())).collect();
        // A tag kept apart for the first rounds only shows up in the early ones.
        let mut ends: Vec<u32> = self.desk.tag_rules.iter().map(|r| if r.rounds == 0 { all } else { r.rounds.min(all) }).collect();
        ends.push(all);
        ends.sort_unstable();
        ends.dedup();
        for &end in ends.iter().rev() {
            for group in self.tag_groups(end) {
                if !groups.iter().any(|g| g.1 == group) {
                    groups.push((end, group));
                }
            }
        }
        let clubs = match self.desk.club_rounds() {
            0 => all,
            first => first.min(all),
        };
        groups.extend(self.club_groups_in(1).into_iter().map(|g| (clubs, g)));
        groups
    }

    fn pab_halves(&self) -> u8 {
        match self.bye_rules.pab_points {
            Score::Win => self.scoring.win,
            Score::Draw => self.scoring.draw,
            Score::Loss => self.scoring.loss,
        }
    }

    fn write_2026(&self, out: &mut String) {
        let s = self.scoring;
        let _ = writeln!(out, "142 {}", self.rounds_planned);
        let _ = writeln!(out, "152 {}", if self.black_first { "B" } else { "W" });
        let system = [("W", s.win), ("D", s.draw), ("L", s.loss), ("Z", s.forfeit_loss.unwrap_or(s.loss)), ("P", self.pab_halves())];
        let line: String = system.iter().map(|(letter, value)| format!("{letter}{:>4}    ", halves(*value))).collect();
        let _ = writeln!(out, "162  {}", line.trim_end());
        if self.system == System::Swiss {
            let rules = if self.pairing_rules.is_empty() { crate::PAIRING_RULES } else { &self.pairing_rules };
            let _ = writeln!(out, "192 {rules}{}", if self.accelerated { "_BAKU" } else { "" });
        }
        if !self.info.time_control.trim().is_empty() {
            let _ = writeln!(out, "222 {}", one_line(self.info.time_control.trim()));
        }
        // Acceleration: players in a row with the same points, round by round.
        let points = self.acceleration(self.rounds_planned);
        let mut first = 0;
        while first < points.len() {
            let last = first + points[first..].iter().take_while(|p| **p == points[first]).count() - 1;
            let mut start = 0;
            while start < points[first].len() {
                let value = points[first][start];
                let end = start + points[first][start..].iter().take_while(|p| **p == value).count() - 1;
                if value > 0 {
                    let value = format!("{}.{}", value / 2, value % 2 * 5);
                    let _ = writeln!(out, "250      {value:>4} {:>3} {:>3} {:>4} {:>4}", start + 1, end + 1, first + 1, last + 1);
                }
                start = end + 1;
            }
            first = last + 1;
        }
        self.write_future_byes(out);
        for (last, group) in self.barred() {
            let _ = write!(out, "260 {:>3} {last:>3}", 1);
            for number in group {
                let _ = write!(out, " {number:>4}");
            }
            out.push('\n');
        }
        self.write_notes(out);
    }

    /// Record 240: who already is to miss a round not yet paired.
    fn write_future_byes(&self, out: &mut String) {
        for round in self.rounds.len() as u32 + 1..=self.rounds_planned {
            let mut kinds: [(char, Vec<u32>); 3] = [('F', Vec::new()), ('H', Vec::new()), ('Z', Vec::new())];
            for (number, p) in (1..).zip(&self.players) {
                let kind = if p.withdrawn_from_round.is_some_and(|from| round >= from) {
                    Some(&ByeType::Zero)
                } else {
                    p.requested.get(&round)
                };
                let at = match kind {
                    Some(ByeType::Full) => 0,
                    Some(ByeType::Half) => 1,
                    Some(ByeType::Zero) => 2,
                    _ => continue,
                };
                kinds[at].1.push(number);
            }
            for (letter, numbers) in kinds.iter().filter(|k| !k.1.is_empty()) {
                let _ = write!(out, "240 {letter} {round:>3}");
                for number in numbers {
                    let _ = write!(out, " {number:>4}");
                }
                out.push('\n');
            }
        }
    }

    /// Comment lines for what no record can say: the rules the arbiter set
    /// aside, pairings made by hand, the order of the tables, withdrawals.
    fn write_notes(&self, out: &mut String) {
        for exception in &self.exceptions {
            if let Ok(text) = serde_json::to_string(exception) {
                let _ = writeln!(out, "### OP exception {text}");
            }
        }
        for (r, round) in (1..).zip(&self.rounds) {
            let list = |numbers: Vec<u32>| numbers.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            if !round.boards.is_empty() {
                let _ = writeln!(out, "### OP tables {r} {}", list(round.boards.iter().map(|b| b.white).collect()));
            }
            if !round.vacated.is_empty() {
                let _ = writeln!(out, "### OP empty {r} {}", list(round.vacated.clone()));
            }
            let manual: Vec<u32> = round.boards.iter().filter(|b| b.manual).map(|b| b.white).collect();
            if !manual.is_empty() {
                let _ = writeln!(out, "### OP manual {r} {}", list(manual));
            }
        }
        for (number, p) in (1..).zip(&self.players) {
            if let Some(from) = p.withdrawn_from_round {
                let _ = writeln!(out, "### OP withdrawn {number} {from}");
            }
        }
        self.write_desk(out);
    }

    fn write_players(&self, out: &mut String, filing: bool) {
        let standings: BTreeMap<u32, _> = self.standings().into_iter().map(|s| (s.number, s)).collect();
        // Every game stays in the report, also those that count for nobody.
        let scores = self.round_points();
        let histories = self.histories();
        for (i, p) in self.players.iter().enumerate() {
            let number = i as u32 + 1;
            let row = standings.get(&number);
            let _ = write!(
                out,
                "001 {number:>4} {sex:1}{title:>3} {name:<33} {rating:>4} {fed:<3} {fide:>11} {birth:<10} {points:>4.1} {rank:>4}",
                sex = match p.sex.chars().next().map(|c| c.to_ascii_lowercase()) {
                    Some('f' | 'w' | '女') => "w",
                    Some('m' | '男') => "m",
                    _ => "",
                },
                title = if filing { title_code(&p.title).to_owned() } else { cut(&p.title, 3) },
                name = cut(reported_name(p), NAME_WIDTH),
                rating = p.rating.map_or(String::new(), |r| r.to_string()),
                fed = cut(&p.federation, 3),
                fide = p.fide_id.map_or(String::new(), |r| r.to_string()),
                birth = if filing { date(&p.birth) } else { cut(&p.birth, 10) },
                // An empty sum is -0.0, which no reader takes.
                points = 0.0 + if self.struck_out(number) { scores[i].iter().sum() } else { row.map_or(0.0, |r| r.points) },
                rank = row.map_or(number, |r| r.rank),
            );
            for (r, round) in histories[i].iter().enumerate() {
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

    /// Reads the report with our own importer and compares it round by round.
    /// The first round that differs.
    fn read_back(&self, text: &str) -> Option<u32> {
        let Ok(back) = read(text, None) else { return Some(1) };
        let back = back.tournament;
        if back.players.len() != self.players.len() {
            return Some(1);
        }
        for (r, round) in self.rounds.iter().enumerate() {
            let number = r as u32 + 1;
            // Players of a game without a result have nothing written for it.
            let open: BTreeSet<u32> = self.rounds[..=r]
                .iter()
                .flat_map(|x| &x.boards)
                .filter(|b| b.result.is_none())
                .flat_map(|b| [b.white, b.black])
                .collect();
            let games = |x: &Round| -> BTreeSet<(u32, u32, Option<String>)> {
                x.boards
                    .iter()
                    .filter(|b| !open.contains(&b.white) && !open.contains(&b.black))
                    .map(|b| (b.white, b.black, b.result.map(|r| format!("{r:?}"))))
                    .collect()
            };
            // A round robin's free round has no worth, so it is written as none.
            let byes = |x: &Round| -> BTreeSet<(u32, u8)> {
                let kind = |k: ByeType| if self.system == System::RoundRobin { 0 } else { k as u8 };
                x.byes.iter().filter(|b| !open.contains(&b.player)).map(|b| (b.player, kind(b.kind))).collect()
            };
            let mine = (games(round), byes(round));
            match back.rounds.get(r) {
                Some(theirs) if (games(theirs), byes(theirs)) == mine => {}
                None if mine.0.is_empty() && mine.1.is_empty() => {}
                _ => return Some(number),
            }
        }
        None
    }

    pub fn trf_check(&self) -> TrfCheck {
        let games = |round: &Round, wanted: Option<GameResult>| round.boards.iter().enumerate().filter(move |(_, b)| b.result == wanted).map(|(i, _)| i).collect::<Vec<_>>();
        let rounds = (1u32..).zip(&self.rounds);
        let mut check = TrfCheck {
            missing_latin: self.players.iter().filter(|p| !is_latin(reported_name(p))).map(|p| p.name.clone()).collect(),
            adjourned: rounds
                .clone()
                .find_map(|(n, r)| games(r, Some(GameResult::Adjourned)).first().map(|&i| (n, r.board_number(i)))),
            unfinished: rounds.clone().find_map(|(n, r)| Some((n, games(r, None).len() as u32)).filter(|x| x.1 > 0)),
            no_arbiter_id: self.info.arbiter_fide_id.trim().is_empty(),
            no_federation: self.players.iter().filter(|p| p.federation.trim().is_empty()).count() as u32,
            truncated: self.players.iter().map(reported_name).filter(|n| n.chars().count() > NAME_WIDTH).map(str::to_owned).collect(),
            mismatch: None,
        };
        if check.missing_latin.is_empty() && check.adjourned.is_none() {
            check.mismatch = [Version::Trf16, Version::Trf26].into_iter().find_map(|v| self.read_back(&self.write_trf(v, true)));
        }
        check
    }

    /// Spells out the Chinese names that have no Latin spelling yet.
    pub fn generate_latin(&mut self) {
        for p in &mut self.players {
            if !is_latin(reported_name(p)) {
                if let Some(latin) = latin_name(&p.name) {
                    p.latin_name = latin;
                }
            }
        }
    }

    /// Reads a TRF report, so an event run elsewhere can be carried on here.
    /// Board order within a round is rebuilt from the starting numbers unless
    /// the report notes it.
    pub fn from_trf(text: &str) -> Result<Self, Error> {
        read(text, None).map(|r| r.tournament).map_err(|_| Error::BadFile)
    }

    /// Only the players of a report, added to this event. Those whose FIDE ID
    /// is here already are left out; nothing else is touched.
    pub fn add_trf_players(&mut self, text: &str) -> Result<(), Error> {
        let report = read(text, None).map_err(|_| Error::BadFile)?;
        let mut known: BTreeSet<u64> = self.players.iter().filter_map(|p| p.fide_id).collect();
        let new = report
            .tournament
            .players
            .into_iter()
            .filter(|p| p.fide_id.is_none_or(|id| known.insert(id)))
            .map(|p| Player { withdrawn_from_round: None, requested: BTreeMap::new(), entered_at_round: 0, ..p })
            .collect();
        self.add_players(new)
    }
}

/// Why a report was turned down: the line, the round, and the numbers involved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TrfError {
    pub line: usize,
    pub round: usize,
    /// "file", "opponent", "number" (no such player), "colour" or "result".
    pub kind: &'static str,
    pub player: usize,
    pub opponent: usize,
    /// Whom the opponent says they played; 0 for nobody.
    pub other: usize,
}

/// The points for a win, a draw and a loss (in halves) and for the allocated
/// bye, as told by the arbiter.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Points {
    pub win: u8,
    pub draw: u8,
    pub loss: u8,
    pub pab: Score,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Warning {
    UnknownRecords { codes: String },
    Teams,
    Forbidden,
    /// The points column says something else than the results add up to.
    Points { number: usize, name: String, file: f64, computed: f64 },
}

#[derive(Debug, Clone)]
pub struct Report {
    pub tournament: Tournament,
    pub version: &'static str,
    pub warnings: Vec<Warning>,
    /// Neither 1/½/0 nor 3/1/0 explains the points column.
    pub scoring_unknown: bool,
}

fn bad(line: usize) -> TrfError {
    TrfError { line, kind: "file", ..TrfError::default() }
}

/// The trimmed text of a fixed-width column.
fn field(line: &[char], from: usize, to: usize) -> String {
    let to = to.min(line.len());
    line[from.min(to)..to].iter().collect::<String>().trim().to_owned()
}

struct Line {
    at: usize,
    chars: Vec<char>,
    number: usize,
}

/// (opponent, colour, result code).
type Cell = (usize, char, char);

fn numbers(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.split([' ', ',']).filter_map(|n| n.parse().ok())
}

pub fn read(text: &str, told: Option<Points>) -> Result<Report, TrfError> {
    let mut t = Tournament::new("", System::Swiss, 0);
    let mut records: Vec<Line> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut warnings = Vec::new();
    let mut unknown = BTreeSet::new();
    let mut version = "TRF16";
    // What the report says outright about the scoring.
    let (mut explicit, mut pab) = (false, None::<u8>);
    let (mut deputies, mut future) = (Vec::new(), Vec::new());
    // Whether there is a heading: with one, a report may list nobody.
    let mut headed = false;
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    for (at, line) in (1..).zip(text.split('\n')) {
        let Some(code) = line.get(..3) else { continue };
        let value = line.get(3..).unwrap_or("").trim().to_owned();
        if matches!(code, "142" | "152" | "162" | "172" | "192" | "222" | "240" | "250" | "260") {
            version = "TRF26";
        }
        headed |= matches!(code, "012" | "142" | "XXR");
        match code {
            "012" => t.name = value,
            "022" => t.info.city = value,
            "032" => t.info.federation = value,
            "042" => t.info.start_date = value,
            "052" => t.info.end_date = value,
            "092" if value.to_lowercase().contains("robin") => t.system = System::RoundRobin,
            "102" => match value.strip_suffix(')').and_then(|v| v.rsplit_once('(')) {
                Some((name, id)) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
                    t.info.arbiter = name.trim().to_owned();
                    t.info.arbiter_fide_id = id.to_owned();
                }
                _ => t.info.arbiter = value,
            },
            "112" => deputies.push(value),
            "122" => t.info.time_control = value,
            "222" if t.info.time_control.is_empty() => t.info.time_control = value,
            "132" => {
                let chars: Vec<char> = line.chars().collect();
                let days: Vec<String> = (ROUNDS_AT + 2..chars.len())
                    .step_by(10)
                    .map(|from| field(&chars, from, from + 8))
                    .map(|day| if day.len() == 8 && day.as_bytes()[2] == b'/' { format!("20{day}") } else { day })
                    .collect();
                t.info.round_dates = days.join(",");
            }
            "142" | "XXR" => t.rounds_planned = value.parse().map_err(|_| bad(at))?,
            "152" => t.black_first = value.eq_ignore_ascii_case("b"),
            "XXC" => t.black_first = value.to_lowercase().contains("black"),
            "162" => {
                explicit = true;
                let chars: Vec<char> = line.chars().collect();
                for from in (5..chars.len()).step_by(9) {
                    let points = read_halves(&field(&chars, from + 1, from + 5)).ok_or_else(|| bad(at))?;
                    match chars[from] {
                        'W' => t.scoring.win = points,
                        'D' => t.scoring.draw = points,
                        'L' => t.scoring.loss = points,
                        'P' => pab = Some(points),
                        'Z' | 'A' if points != 0 => t.scoring.forfeit_loss = Some(points),
                        _ => {}
                    }
                }
            }
            "BBW" | "BBD" | "BBL" | "BBF" | "BBU" => {
                explicit = true;
                let points = read_halves(&value).ok_or_else(|| bad(at))?;
                match code {
                    "BBW" => t.scoring.win = points,
                    "BBD" => t.scoring.draw = points,
                    "BBL" => t.scoring.loss = points,
                    "BBF" if points != t.scoring.loss => t.scoring.forfeit_loss = Some(points),
                    "BBU" => pab = Some(points),
                    _ => {}
                }
            }
            "192" => {
                t.accelerated = value.ends_with("_BAKU");
                if value.starts_with("FIDE_DUTCH") {
                    t.pairing_rules = value.trim_end_matches("_BAKU").to_owned();
                }
            }
            "XXA" => {
                t.accelerated = true;
                t.accelerated_group += 1;
            }
            "250" => {
                t.accelerated = true;
                let chars: Vec<char> = line.chars().collect();
                let last = field(&chars, 27, 31).parse().map_err(|_| bad(at))?;
                t.accelerated_group = t.accelerated_group.max(last);
            }
            "240" => future.push((at, value)),
            "260" | "XXP" => {
                if !warnings.contains(&Warning::Forbidden) {
                    warnings.push(Warning::Forbidden);
                }
            }
            "013" | "310" | "362" => {
                if !warnings.contains(&Warning::Teams) {
                    warnings.push(Warning::Teams);
                }
            }
            "###" => notes.push(value),
            "001" => {
                let chars: Vec<char> = line.chars().collect();
                let number = field(&chars, 4, 8).parse().map_err(|_| bad(at))?;
                records.push(Line { at, chars, number });
            }
            _ if !KNOWN.contains(&code) && !code.starts_with("BB") => {
                if !code.trim().is_empty() {
                    unknown.insert(code.to_owned());
                }
            }
            _ => {}
        }
    }
    if !unknown.is_empty() {
        warnings.push(Warning::UnknownRecords { codes: unknown.into_iter().collect::<Vec<_>>().join(", ") });
    }
    records.sort_by_key(|r| r.number);
    if records.is_empty() && !headed {
        return Err(bad(0));
    }
    if let Some((_, r)) = records.iter().enumerate().find(|(i, r)| r.number != i + 1) {
        return Err(bad(r.at));
    }
    t.info.deputy_arbiters = deputies.join("\n");
    t.rounds = read_rounds(&mut t, &records)?;
    for r in &records {
        let chars = &r.chars;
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
        if t.players.last().is_some_and(|p| p.name.is_empty()) {
            return Err(bad(r.at));
        }
    }
    t.rounds_planned = t.rounds_planned.max(t.rounds.len() as u32);
    if records.is_empty() && t.rounds_planned == 0 && !t.info.round_dates.is_empty() {
        t.rounds_planned = t.info.round_dates.split(',').count() as u32;
    }
    if t.name.is_empty() {
        t.name = "TRF".to_owned();
    }
    for (at, value) in future {
        let mut words = value.split_whitespace();
        let kind = match words.next() {
            Some("F") => ByeType::Full,
            Some("H") => ByeType::Half,
            Some("Z") => ByeType::Zero,
            _ => return Err(bad(at)),
        };
        let round: u32 = words.next().and_then(|w| w.parse().ok()).ok_or_else(|| bad(at))?;
        for number in words.filter_map(|w| w.parse::<usize>().ok()) {
            let player = number.checked_sub(1).and_then(|i| t.players.get_mut(i)).ok_or_else(|| bad(at))?;
            player.requested.insert(round, kind);
        }
    }
    apply_notes(&mut t, &notes);
    let file_points: Vec<Option<f64>> = records.iter().map(|r| field(&r.chars, 80, 84).parse().ok()).collect();
    let scoring_unknown = settle_points(&mut t, &file_points, explicit, pab, told, &mut warnings);
    if !t.consistent() {
        return Err(bad(0));
    }
    Ok(Report { tournament: t, version, warnings, scoring_unknown })
}

fn read_rounds(t: &mut Tournament, records: &[Line]) -> Result<Vec<Round>, TrfError> {
    let count = records.len();
    let mut cells: Vec<Vec<Cell>> = Vec::with_capacity(count);
    for r in records {
        let mut own = Vec::new();
        let mut start = ROUNDS_AT + 2;
        while start + 8 <= r.chars.len() {
            let opponent: usize = match field(&r.chars, start, start + 4).as_str() {
                "" => 0,
                text => text.parse().map_err(|_| bad(r.at))?,
            };
            if opponent > count || opponent == r.number {
                return Err(TrfError { line: r.at, round: own.len() + 1, kind: "number", player: r.number, opponent, other: 0 });
            }
            own.push((opponent, r.chars[start + 5].to_ascii_lowercase(), r.chars[start + 7].to_ascii_uppercase()));
            start += 10;
        }
        cells.push(own);
    }
    let played = cells.iter().map(Vec::len).max().unwrap_or(0);
    let mut rounds = Vec::with_capacity(played);
    for r in 0..played {
        let mut round = Round::default();
        for (i, own) in cells.iter().enumerate() {
            let (number, line) = (i + 1, records[i].at);
            let (opponent, colour, code) = own.get(r).copied().unwrap_or((0, '-', 'Z'));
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
            let fail = |kind, other| TrfError { line, round: r + 1, kind, player: number, opponent, other };
            let other = cells[opponent - 1].get(r).copied().unwrap_or((0, '-', 'Z'));
            if other.0 != number {
                return Err(fail("opponent", other.0));
            }
            // Each game is read once, from the white side.
            let white = match (colour, other.1) {
                ('w', 'b' | '-') => true,
                ('b', 'w' | '-') => false,
                ('-', 'w') => false,
                ('-', 'b') => true,
                ('-', '-') => number < opponent,
                _ => return Err(fail("colour", 0)),
            };
            if !white {
                continue;
            }
            use GameResult::*;
            let result = match (code, other.2) {
                ('1', '0') => Some(WhiteWins),
                ('0', '1') => Some(BlackWins),
                ('=', '=') => Some(Draw),
                ('W', 'L') => Some(WhiteWinUnrated),
                ('L', 'W') => Some(BlackWinUnrated),
                ('D', 'D') => Some(DrawUnrated),
                ('+', '-') => Some(WhiteForfeitWin),
                ('-', '+') => Some(BlackForfeitWin),
                ('-', '-') => Some(DoubleForfeit),
                ('D', 'L') | ('=', '0') => Some(HalfZero),
                ('L', 'D') | ('0', '=') => Some(ZeroHalf),
                ('L', 'L') | ('0', '0') => Some(ZeroZero),
                (' ', ' ') => None,
                _ => return Err(fail("result", 0)),
            };
            // A rated letter on such a game means the event rates them.
            t.rate_special |= matches!((code, other.2), ('=', '0') | ('0', '=') | ('0', '0'));
            round.boards.push(Board { white: number as u32, black: opponent as u32, result, manual: false, verified: None });
        }
        round.boards.sort_by_key(|b| b.white.min(b.black));
        rounds.push(round);
    }
    Ok(rounds)
}

/// The `### OP` lines our own 2026 reports carry. Others are comments.
fn apply_notes(t: &mut Tournament, notes: &[String]) {
    for note in notes {
        let Some((what, rest)) = note.strip_prefix("OP ").and_then(|n| n.split_once(' ')) else { continue };
        if what == "desk" {
            if let Ok(desk) = serde_json::from_str(rest) {
                t.desk = desk;
            }
            continue;
        }
        if what == "exception" {
            if let Ok(exception) = serde_json::from_str::<Exception>(rest) {
                t.exceptions.push(exception);
            }
            continue;
        }
        let Some((first, list)) = rest.split_once(' ') else { continue };
        let Ok(first) = first.parse::<usize>() else { continue };
        let Some(index) = first.checked_sub(1) else { continue };
        if what == "withdrawn" {
            if let Some(player) = t.players.get_mut(index) {
                player.withdrawn_from_round = list.parse().ok();
                // Record 240 said the same as single rounds.
                let from = player.withdrawn_from_round.unwrap_or(u32::MAX);
                player.requested.retain(|&round, _| round < from);
            }
            continue;
        }
        let Some(round) = t.rounds.get_mut(index) else { continue };
        let list: Vec<u32> = numbers(list).collect();
        match what {
            "tables" => round.boards.sort_by_key(|b| list.iter().position(|&w| w == b.white).unwrap_or(list.len())),
            "empty" => round.vacated = list,
            "manual" => round.boards.iter_mut().for_each(|b| b.manual = list.contains(&b.white)),
            _ => {}
        }
    }
}

/// Finds the scoring the points column was added up with, and notes the lines
/// that do not add up. True when no usual scoring explains the column.
fn settle_points(t: &mut Tournament, file: &[Option<f64>], explicit: bool, pab: Option<u8>, told: Option<Points>, warnings: &mut Vec<Warning>) -> bool {
    let score = |points: u8, scoring: Scoring| {
        if points == scoring.win { Score::Win } else if points == scoring.draw { Score::Draw } else { Score::Loss }
    };
    let has_pab = t.rounds.iter().flat_map(|r| &r.byes).any(|b| b.kind == ByeType::Pairing);
    let candidates: Vec<(Scoring, Score)> = if let Some(p) = told {
        vec![(Scoring { win: p.win, draw: p.draw, loss: p.loss, ..Scoring::default() }, p.pab)]
    } else {
        let scorings = if explicit { vec![t.scoring] } else { vec![Scoring::default(), Scoring { win: 6, draw: 2, loss: 0, ..Scoring::default() }] };
        let byes: &[Score] = match pab {
            _ if !has_pab && pab.is_none() => &[Score::Win],
            Some(_) => &[],
            None => &[Score::Win, Score::Draw, Score::Loss],
        };
        scorings
            .into_iter()
            .flat_map(|s| match pab {
                Some(points) => vec![(s, score(points, s))],
                None => byes.iter().map(|&b| (s, b)).collect(),
            })
            .collect()
    };
    let wrong = |t: &Tournament| -> Vec<(usize, f64, f64)> {
        (1..)
            .zip(t.round_points())
            .zip(file)
            .filter_map(|((number, rounds), file)| {
                let computed: f64 = rounds.iter().sum();
                file.filter(|f| (f - computed).abs() > 0.01).map(|f| (number, f, computed))
            })
            .collect()
    };
    let best = candidates
        .into_iter()
        .map(|(scoring, bye)| {
            t.scoring = scoring;
            t.bye_rules.pab_points = bye;
            (wrong(t).len(), scoring, bye)
        })
        .min_by_key(|c| c.0);
    let Some((count, scoring, bye)) = best else { return false };
    t.scoring = scoring;
    t.bye_rules.pab_points = bye;
    for (number, file, computed) in wrong(t) {
        warnings.push(Warning::Points { number, name: t.players[number - 1].name.clone(), file, computed });
    }
    !explicit && told.is_none() && count * 2 > t.players.len()
}

/// What the import window shows before anything is taken in.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub version: &'static str,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub players: usize,
    pub rounds: usize,
    pub scoring: Scoring,
    pub pab: Score,
    pub scoring_unknown: bool,
    pub head: Vec<PreviewRow>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize)]
pub struct PreviewRow {
    pub number: usize,
    pub name: String,
    pub rating: Option<u32>,
    pub federation: String,
    pub points: f64,
}

pub fn preview(text: &str, told: Option<Points>) -> Result<Preview, TrfError> {
    let report = read(text, told)?;
    let t = report.tournament;
    let head = (1..)
        .zip(t.players.iter().zip(t.round_points()))
        .take(20)
        .map(|(number, (p, points))| PreviewRow { number, name: p.name.clone(), rating: p.rating, federation: p.federation.clone(), points: points.iter().sum() })
        .collect();
    Ok(Preview {
        version: report.version,
        name: t.name.clone(),
        start_date: t.info.start_date.clone(),
        end_date: t.info.end_date.clone(),
        players: t.players.len(),
        rounds: t.rounds.len(),
        scoring: t.scoring,
        pab: t.bye_rules.pab_points,
        scoring_unknown: report.scoring_unknown,
        head,
        warnings: report.warnings,
    })
}
