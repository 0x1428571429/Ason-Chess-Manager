//! Getting data in and out, so no step is locked into this program: player
//! lists and tables as CSV. FIDE reports are in `trf`.


use crate::{Error, Player, Tournament, TieBreakSpec};

/// Splits CSV (or semicolon / tab separated) text, honouring quotes.
fn rows(text: &str) -> Vec<Vec<String>> {
    numbered_rows(text).into_iter().map(|(_, row)| row).collect()
}

/// The same, with each row's number as a spreadsheet shows it.
pub(crate) fn numbered_rows(text: &str) -> Vec<(u32, Vec<String>)> {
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
    (1..).zip(rows).filter(|(_, r)| r.iter().any(|f| !f.is_empty())).collect()
}

/// The column a heading names, in the wordings registration forms use.
pub(crate) fn column(heading: &str) -> Option<&'static str> {
    let heading: String = heading.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    Some(match heading.as_str() {
        "name" | "nachname" | "player" | "playername" | "fullname" | "姓名" | "名字" | "棋手" => "name",
        "rating" | "rtg" | "elo" | "ratingint" | "standard" | "等级分" | "积分" => "rating",
        "fideid" | "fideno" | "fide" | "fide编号" | "棋联编号" => "fide",
        "nationalrating" | "ratingnat" | "natrating" | "国家等级分" | "国内等级分" => "national",
        "title" | "titel" | "称号" => "title",
        "fed" | "federation" | "land" | "country" | "协会" | "国家" => "federation",
        "birth" | "birthday" | "geburtsjahr" | "geboren" | "jahrgang" | "出生年" | "born" | "birthyear" | "dob" | "yearofbirth" | "出生" | "出生日期" | "出生年份" => "birth",
        "sex" | "gender" | "geschlecht" | "性别" => "sex",
        "club" | "verein" | "school" | "team" | "俱乐部" | "学校" | "单位" => "club",
        "contact" | "phone" | "email" | "mobile" | "联系方式" | "手机" | "邮箱" => "contact",
        "nationalid" | "国家id" | "会员号" | "协会编号" => "nationalid",
        "uid" | "chessresultsuid" => "uid",
        "answers" => "answers",
        "guardian" | "监护人" => "guardian",
        "consent" | "监护人同意" => "consent",
        "reference" => "reference",
        // Only the registration page writes this column.
        "form" => "form",
        "latinname" | "pinyin" | "拼音" | "拼音名" => "latin",
        "localname" | "chinesename" | "中文名" => "local",
        "grade" | "schoolyear" | "年级" => "grade",
        "level" | "级位" | "棋士等级" => "level",
        "type" | "类型" => "type",
        "group" | "组别" => "group",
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
    let headed = columns.contains(&Some("name")) || columns.contains(&Some("local"));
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
                        Some("national") => player.national_rating = value.parse().ok().filter(|r| *r > 0),
                        Some("title") => player.title = value.clone(),
                        Some("federation") => player.federation = value.to_uppercase(),
                        Some("birth") => player.birth = value.clone(),
                        Some("sex") => player.sex = value.clone(),
                        Some("club") => player.club = value.clone(),
                        Some("contact") => player.contact = value.clone(),
                        Some("reference") => player.reference = value.clone(),
                        Some("latin") => player.latin_name = value.clone(),
                        Some("local") => player.local_name = value.clone(),
                        Some("grade") => player.grade = value.clone(),
                        Some("level") => player.level = value.clone(),
                        Some("type") => player.player_type = value.clone(),
                        Some("group") => player.group = value.clone(),
                        Some("nationalid") => player.national_id = value.clone(),
                        Some("uid") => player.uid = value.clone(),
                        Some("guardian") if !value.is_empty() => player.signup.get_or_insert_default().guardian = value.clone(),
                        Some("consent") if value == "1" => player.signup.get_or_insert_default().guardian_consent = true,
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
            if player.name.is_empty() {
                player.name = std::mem::take(&mut player.local_name);
            }
            if !player.latin_name.is_empty() {
                player.latin_source = "manual".into();
            }
            (!player.name.is_empty()).then_some(player)
        })
        .collect()
}

/// A pasted list without the players at these places of `parse_players`.
pub(crate) fn without_players(text: &str, places: &[usize]) -> String {
    let mut all = rows(text);
    all.retain(|row| !row.first().is_some_and(|field| field.starts_with("# ")));
    let head = all.first().filter(|first| first.iter().any(|h| column(h) == Some("name"))).cloned();
    let name = head.as_ref().and_then(|h| h.iter().position(|h| column(h) == Some("name")));
    let mut place = 0;
    let mut out = String::new();
    for row in all {
        let player = head.as_ref() != Some(&row) && match name {
            Some(at) => row.get(at).is_some_and(|n| !n.is_empty()),
            None => row.iter().any(|field| !field.is_empty()),
        };
        if player {
            place += 1;
            if places.contains(&(place - 1)) {
                continue;
            }
        }
        csv_line(&mut out, &row);
    }
    out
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
        // A column for Latin spellings only when somebody has one.
        let latin = self.players.iter().any(|p| !p.latin_name.is_empty());
        let mut head = head.map(String::from).to_vec();
        head.extend(latin.then(|| "latin name".to_owned()));
        let typed = self.players.iter().any(|p| !p.player_type.is_empty());
        let grouped = self.players.iter().any(|p| !p.group.is_empty());
        head.extend(typed.then(|| "type".to_owned()));
        head.extend(grouped.then(|| "group".to_owned()));
        // The same for what S33 adds.
        let extra: Vec<(&str, fn(&crate::Player) -> &String)> = [("chinese name", (|p| &p.local_name) as fn(&crate::Player) -> &String), ("grade", |p| &p.grade), ("level", |p| &p.level)]
            .into_iter()
            .filter(|(_, get)| self.players.iter().any(|p| !get(p).is_empty()))
            .collect();
        head.extend(extra.iter().map(|(name, _)| (*name).to_owned()));
        csv_line(&mut out, &head);
        for p in &self.players {
            let mut fields = vec![
                p.name.clone(),
                p.rating.map_or(String::new(), |r| r.to_string()),
                p.fide_id.map_or(String::new(), |r| r.to_string()),
                p.title.clone(),
                p.federation.clone(),
                p.birth.clone(),
                p.sex.clone(),
                p.club.clone(),
                // What was given to register online stays at the arbiter's (S21).
                if p.signup.as_ref().is_some_and(|s| s.origin == crate::signup::Origin::Online) { String::new() } else { p.contact.clone() },
                p.answers.iter().map(|(q, a)| format!("{q}: {a}")).collect::<Vec<_>>().join("; "),
                p.reference.clone(),
            ];
            fields.extend(latin.then(|| p.latin_name.clone()));
            fields.extend(typed.then(|| p.player_type.clone()));
            fields.extend(grouped.then(|| p.group.clone()));
            fields.extend(extra.iter().map(|(_, get)| get(p).clone()));
            csv_line(&mut out, &fields);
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
            && self.teams_consistent()
            && self.rounds.iter().all(|r| {
                r.boards.iter().all(|b| known(b.white) && known(b.black) && b.white != b.black)
                    && r.byes.iter().all(|b| known(b.player))
            })
    }
}
