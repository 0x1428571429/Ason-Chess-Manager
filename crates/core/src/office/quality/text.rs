//! Reading and tidying the text people type: names, titles, dates.

/// Days since 1970-01-01 of a `yyyy-mm-dd` date.
pub fn day(date: &str) -> Option<i64> {
    let mut parts = date.trim().split('-');
    let (y, m, d): (i64, i64, i64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// The date of a day number.
pub fn date(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{month:02}-{:02}", yoe + era * 400 + i64::from(month <= 2), doy - (153 * mp + 2) / 5 + 1)
}

/// One round of `Info::round_dates`: "2026-12-20 10:00".
pub fn schedule(round_dates: &str) -> Vec<(String, String)> {
    round_dates
        .split(',')
        .map(|entry| {
            let entry = entry.trim();
            match entry.split_once(' ') {
                Some((date, time)) => (date.to_owned(), time.trim().to_owned()),
                None if day(entry).is_some() => (entry.to_owned(), String::new()),
                None => (String::new(), entry.to_owned()),
            }
        })
        .collect()
}

fn undecided(time: &str) -> bool {
    matches!(time.to_lowercase().as_str(), "待定" | "tbd" | "tba")
}

/// A round with a date and a time, or said to be still open.
pub fn timed((date, time): &(String, String)) -> bool {
    let clock = time.split_once(':').is_some_and(|(h, m)| h.parse::<u8>().is_ok_and(|h| h < 24) && m.len() == 2 && m.parse::<u8>().is_ok_and(|m| m < 60));
    undecided(time) || (day(date).is_some() && clock)
}

pub fn han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

/// Spaces and commas only: the words are the same afterwards.
pub fn tidy_name(name: &str) -> String {
    let spaced = name.replace('，', ",").split_whitespace().collect::<Vec<_>>().join(" ");
    let parts: Vec<&str> = spaced.split(',').map(str::trim).collect();
    let kept: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    let joined = kept.join(", ");
    // "Li," says there is no given name (P22): that comma stays.
    if parts.len() == 2 && parts[1].is_empty() && !joined.is_empty() && !joined.chars().any(han) {
        format!("{joined},")
    } else {
        joined
    }
}

/// Codes FIDE has replaced.
const OLD_CODES: [(&str, &str); 4] = [("SAU", "KSA"), ("ROM", "ROU"), ("HOL", "NED"), ("SIN", "SGP")];

pub fn federation(code: &str) -> String {
    let upper = code.trim().to_ascii_uppercase();
    OLD_CODES.iter().find(|(old, _)| *old == upper).map_or(upper, |(_, new)| (*new).to_owned())
}

const WORDS: &str = include_str!("words.txt");

/// The words under one heading of `words.txt`.
pub fn words(heading: &str) -> impl Iterator<Item = &'static str> + '_ {
    WORDS
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .skip_while(move |l| l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) != Some(heading))
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter(|l| !l.is_empty())
}

/// Lower case, with the dotted capital of Turkish as a plain "i".
pub fn fold(text: &str) -> String {
    text.trim().replace('İ', "i").to_lowercase()
}

/// A bye dressed as a player: the word, perhaps numbered, and nothing else.
pub fn is_bye(name: &str) -> bool {
    let name = fold(name);
    let bare = name.trim_end_matches(|c: char| c.is_ascii_digit() || " .#-()".contains(c));
    words("bye").any(|w| w == bare)
}

pub fn is_divider(name: &str) -> bool {
    let name = fold(name);
    (!name.is_empty() && !name.chars().any(char::is_alphanumeric)) || words("divider").any(|w| w == name.trim_matches(|c: char| !c.is_alphanumeric()))
}

pub fn is_no_club(club: &str) -> bool {
    let club = fold(club);
    !club.is_empty() && (club.chars().all(|c| c.is_ascii_digit()) || words("club").any(|w| w == club))
}

pub fn rating_allowed(rating: u32) -> bool {
    rating == 0 || (100..=3500).contains(&rating)
}

const WITHDRAWN: [&str; 4] = ["withdrawn", "abgemeldet", "退赛", "弃权"];

/// The name without "（退赛）" and the like; none when it says nothing of the kind.
pub fn without_withdrawal(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let (at, word) = WITHDRAWN.iter().find_map(|w| lower.find(w).map(|at| (at, *w)))?;
    let mut rest = String::new();
    rest.push_str(name[..at].trim_end_matches([' ', '(', '（', '[', '-', ',']));
    rest.push(' ');
    rest.push_str(name[at + word.len()..].trim_start_matches([' ', ')', '）', ']', '-', ',']));
    Some(rest.trim().to_owned())
}

/// "Zhang San 2014" or "Zhang San (3)": the name without it, and the number.
pub fn trailing_number(name: &str) -> Option<(String, String)> {
    let name = name.trim();
    if let Some(open) = name.strip_suffix([')', '）']) {
        let (rest, number) = open.rsplit_once(['(', '（'])?;
        return (!number.is_empty() && number.chars().all(|c| c.is_ascii_digit())).then(|| (rest.trim().to_owned(), number.to_owned()));
    }
    let (rest, number) = name.rsplit_once(' ')?;
    let year = number.len() == 4 && number.parse::<u32>().is_ok_and(|y| (1900..2100).contains(&y));
    year.then(|| (rest.trim().to_owned(), number.to_owned()))
}

/// A comma with nothing but symbols after it.
pub fn surname_only(name: &str) -> bool {
    name.split_once([',', '，']).is_some_and(|(surname, given)| !surname.trim().is_empty() && !given.chars().any(char::is_alphanumeric))
}

fn symbol(c: char) -> bool {
    matches!(c, '\u{2600}'..='\u{27bf}' | '\u{2b00}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}' | '\u{fe0f}' | '\u{200d}')
}

/// How many characters at the end of `chars` are decoration.
fn decoration(chars: impl Iterator<Item = char> + Clone) -> usize {
    let symbols = chars.clone().take_while(|&c| symbol(c)).count();
    if symbols > 0 {
        return symbols;
    }
    let mut rest = chars;
    let Some(first) = rest.next().filter(|c| "!?.*~-=#_|+！？。".contains(*c)) else { return 0 };
    let same = 1 + rest.take_while(|&c| c == first).count();
    if same > 1 {
        same
    } else {
        0
    }
}

/// The title without what stands before and after it, and those pieces.
pub fn strip_title(title: &str) -> (String, Vec<String>) {
    let mut rest = title.trim();
    let (mut front, mut back) = (String::new(), String::new());
    loop {
        let n = decoration(rest.chars());
        if n == 0 {
            break;
        }
        let at = rest.char_indices().nth(n).map_or(rest.len(), |(i, _)| i);
        front.push_str(&rest[..at]);
        rest = rest[at..].trim_start();
    }
    loop {
        let n = decoration(rest.chars().rev());
        if n == 0 {
            break;
        }
        let at = rest.char_indices().rev().nth(n - 1).map_or(0, |(i, _)| i);
        back.insert_str(0, &rest[at..]);
        rest = rest[..at].trim_end();
    }
    (rest.to_owned(), [front, back].into_iter().filter(|s| !s.is_empty()).collect())
}

/// Seven digits or more, written as a telephone number is; a date is not one.
fn phone(part: &str) -> bool {
    part.split(|c: char| !(c.is_ascii_digit() || " +-()".contains(c))).any(|run| {
        let groups: Vec<&str> = run.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).collect();
        let year = |g: &str| g.len() == 4 && (g.starts_with("19") || g.starts_with("20"));
        let dated = groups.iter().any(|g| year(g)) && groups.iter().all(|g| year(g) || g.len() <= 2);
        !dated && groups.iter().map(|g| g.len()).sum::<usize>() >= 7 && !groups.iter().all(|g| year(g))
    })
}

fn contact_kinds(part: &str) -> Vec<&'static str> {
    let lower = part.to_lowercase();
    let email = lower.split_whitespace().any(|w| w.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')));
    let web = !email && ["http://", "https://", "www.", ".com", ".org", ".net", ".cn/"].iter().any(|s| lower.contains(s));
    let money = ["prize", "奖金", "奖池"].iter().any(|s| lower.contains(s)) || (["aed", "usd", "$", "€", "¥", "₹"].iter().any(|s| lower.contains(s)) && lower.chars().any(|c| c.is_ascii_digit()));
    [(phone(part) && !money, "phone"), (email, "email"), (web, "web"), (money, "prize")].into_iter().filter_map(|(is, kind)| is.then_some(kind)).collect()
}

const LEADS: [&str; 10] = ["电话", "联系", "奖金", "邮箱", "contact", "phone", "tel", "prize", "whatsapp", "email"];

/// The title without telephone numbers, addresses and prize money, what was
/// taken out, and the kinds found.
pub fn split_contacts(title: &str) -> Option<(String, String, Vec<&'static str>)> {
    let kinds = contact_kinds(title);
    if kinds.is_empty() {
        return None;
    }
    let parts: Vec<&str> = title.split('|').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (mut kept, mut moved) = (Vec::new(), Vec::new());
    for part in parts {
        if contact_kinds(part).is_empty() {
            kept.push(part.to_owned());
            continue;
        }
        // From the word that introduces it, else from the first piece that is one.
        let lower = part.to_ascii_lowercase();
        let lead = LEADS.iter().filter_map(|w| lower.find(w)).min();
        let at = lead.unwrap_or_else(|| {
            part.split_whitespace()
                .find(|w| !contact_kinds(w).is_empty() || (w.starts_with(['+', '$', '€', '¥']) && w.chars().any(|c| c.is_ascii_digit())))
                .map_or(0, |w| w.as_ptr() as usize - part.as_ptr() as usize)
        });
        kept.push(part[..at].trim_end_matches([' ', '-', ',', ':', '：', '，', '(', '（']).to_owned());
        moved.push(part[at..].trim().to_owned());
    }
    kept.retain(|p| !p.is_empty());
    Some((kept.join(" | "), moved.join(" · "), kinds))
}
