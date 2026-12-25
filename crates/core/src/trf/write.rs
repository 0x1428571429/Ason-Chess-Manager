//! Writing a report, record by record.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use op_pairing::cell;

use super::{reported_name, Version, NAME_WIDTH, ROUNDS_AT};
use crate::{ByeType, GameResult, Score, Scoring, System, Tournament};

const TITLES: [(&str, &[&str]); 8] = [
    ("GM", &["G"]), ("IM", &["M"]), ("WGM", &["WG"]), ("FM", &["F"]),
    ("WIM", &["WM"]), ("CM", &["C"]), ("WFM", &["WF"]), ("WCM", &["WC"]),
];

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

fn cut(s: &str, n: usize) -> String {
    one_line(s).chars().take(n).collect()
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

impl Tournament {

    /// `filing` is the report to hand in: every record in FIDE's order, dates,
    /// titles and births in FIDE's forms.
    pub(super) fn write_trf(&self, version: Version, filing: bool) -> String {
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
        let kind = match (self.teams.is_some(), self.system) {
            (true, System::Swiss) => "Team: Swiss-System (Dutch)",
            (true, System::RoundRobin) => "Team: Round-Robin",
            _ => kind,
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
        self.write_trf_teams(&mut out);
        out
    }

    /// Record 132: YY/MM/DD above the column of each round.
    fn write_round_dates(&self, out: &mut String) {
        if self.info.round_dates.trim().is_empty() {
            return;
        }
        let mut line = format!("{:<width$}", "132", width = ROUNDS_AT + 2);
        for day in self.info.round_dates.split(',') {
            // A time may follow the date (S34); the report has none.
            let day = date(day.split_whitespace().next().unwrap_or_default());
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

}
