//! S34 4.3 and 4.5: what a field holds that does not belong there.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::encoding::{invisible, lost, redecode};
use super::text::{self, han};
use super::{token, Found, Level, ENTRY, EXPORT, PUBLISH};
use crate::{Player, Tournament};

const BOTH: &[&str] = &[ENTRY, PUBLISH];
const TITLES: [&str; 8] = ["GM", "IM", "FM", "CM", "WGM", "WIM", "WFM", "WCM"];
/// Longer club names are cut in a report of fixed columns (P51).
const CLUB_WIDTH: usize = 30;
// Checked 2026-12-25 against the codes on ratings.fide.com/top_federations.phtml
// (206, all here). The rest are older or unranked codes, kept so none is refused.
const FEDERATIONS: &str = include_str!("federations.txt");

pub fn federation_known(code: &str) -> bool {
    let code = text::federation(code);
    FEDERATIONS.split_whitespace().any(|f| f == code)
}

pub fn title_code(text: &str) -> Option<&'static str> {
    TITLES.iter().copied().find(|t| t.eq_ignore_ascii_case(text.trim()))
}

/// Only a FIDE title is stored as one; anything else is a national category
/// (S34 T-Q-16). Whatever the numbering ranks, the TRF codes too, and the Arena
/// titles stay where they are.
pub(crate) fn category_from_title(p: &mut crate::Player) {
    let arena = ["AGM", "AIM", "AFM", "ACM"].iter().any(|t| t.eq_ignore_ascii_case(p.title.trim()));
    if p.title.trim().is_empty() || arena || title_code(&p.title).is_some() || crate::Player::title_place(&p.title) < 8 {
        return;
    }
    let other = std::mem::take(&mut p.title);
    if p.level.is_empty() {
        p.level = other;
    }
}

/// Fewer than two different letters (one Chinese character), or a family name
/// with nothing after the comma.
fn incomplete(name: &str) -> bool {
    let letters: Vec<char> = name.chars().filter(|c| c.is_alphabetic()).collect();
    let short = if letters.iter().any(|&c| han(c)) {
        letters.len() < 2
    } else {
        letters.iter().flat_map(|c| c.to_lowercase()).collect::<BTreeSet<_>>().len() < 2
    };
    short || name.split_once([',', '，']).is_some_and(|(_, given)| !given.chars().any(char::is_alphabetic))
}

/// The name without its mark, and the mark: "(ZJ)" or a star at the end.
pub fn mark(name: &str) -> Option<(String, String)> {
    let name = name.trim();
    if text::without_withdrawal(name).is_some() {
        return None;
    }
    if let Some(rest) = name.strip_suffix('*') {
        return Some((rest.trim_end().to_owned(), "*".to_owned()));
    }
    let open = name.find(['(', '（'])?;
    let inside: String = name[open..].chars().skip(1).take_while(|&c| c != ')' && c != '）').collect();
    let close = name[open..].find([')', '）']).map(|i| open + i)?;
    if !inside.chars().any(char::is_alphabetic) {
        return None;
    }
    let after = name[close..].chars().skip(1).collect::<String>();
    Some((format!("{}{after}", name[..open].trim_end()).trim().to_owned(), inside.trim().to_owned()))
}

/// The two people one line names (Q46).
pub fn pair(name: &str) -> Option<(String, String)> {
    let at = [" + ", " & ", " / "].iter().find_map(|sep| name.split_once(sep))?;
    let (a, b) = (at.0.trim(), at.1.trim());
    (a.chars().any(char::is_alphabetic) && b.chars().any(char::is_alphabetic)).then(|| (a.to_owned(), b.to_owned()))
}

/// "Family, Given" where a club was asked for.
fn person(club: &str) -> bool {
    let word = |w: &str| w.chars().next().is_some_and(char::is_uppercase) && w.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\'');
    club.split_once(',').is_some_and(|(a, b)| word(a.trim()) && word(b.trim()))
}

/// A code of up to four capitals that says nothing to a reader, "PC".
fn code(group: &str) -> bool {
    (1..=4).contains(&group.len()) && group.chars().all(|c| c.is_ascii_uppercase())
}

/// Every text of a player that is shown, and what it is called.
fn shown(p: &Player) -> [(&'static str, &str); 4] {
    [("name", &p.name), ("name", &p.local_name), ("name", &p.latin_name), ("club", &p.club)]
}

impl Tournament {
    pub(super) fn field_findings(&self, found: &mut Found) {
        self.text_findings(found);
        let ignored = &self.office.quality.ignored;
        let paired = self.office.quality.pairs || self.teams.is_some();
        let mut clubs: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let mut codes: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        let mut long: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        let mut foreign: Vec<(u32, String)> = Vec::new();
        for (n, p) in (1u32..).zip(&self.players) {
            let key = |id: &str| format!("{id}:{}", token(p));
            // P47
            if incomplete(&p.name) {
                found.add("p47", Level::Should, BOTH, json!({ "name": p.name }), vec![n], vec![key("p47")]);
            }
            // P48
            if let Some((_, mark)) = mark(&p.name) {
                found.add("p48", Level::Should, &[ENTRY], json!({ "name": p.name, "mark": mark }), vec![n], vec![key("p48")]);
            }
            // Q46
            if !paired && pair(&p.name).is_some() && !ignored.contains(&key("q46")) {
                // Advice as it is typed; still there at publication, it closes the way.
                for (level, exit) in [(Level::Should, ENTRY), (Level::Must, PUBLISH)] {
                    found.add("q46", level, &[exit], json!({ "name": p.name }), vec![n], vec![key("q46")]);
                }
            }
            let club = p.club.trim();
            if title_code(club).is_some() || person(club) {
                clubs.entry(club.to_owned()).or_default().push(n);
            }
            if club.chars().count() > CLUB_WIDTH {
                long.entry(club).or_default().push(n);
            }
            if code(&p.group) && self.office.quality.group_notes.get(&p.group).is_none_or(|note| note.trim().is_empty()) {
                codes.entry(&p.group).or_default().push(n);
            }
            if !p.federation.trim().is_empty() && !federation_known(&p.federation) {
                foreign.push((n, p.federation.trim().to_ascii_uppercase()));
            }
        }
        // P49
        for (club, players) in clubs {
            let title = title_code(&club).is_some();
            let params = json!({ "n": players.len(), "club": club, "isTitle": title });
            found.add("p49", Level::Should, BOTH, params, players, vec![format!("p49:{club}")]);
        }
        for (group, players) in codes {
            found.add("p49", Level::Should, BOTH, json!({ "code": group }), players, vec![format!("p49:group:{group}")]);
        }
        self.rating_findings(found);
        // P51
        if !long.is_empty() {
            let names: Vec<&str> = long.keys().copied().collect();
            let keys = names.iter().map(|c| format!("p51:{c}")).collect();
            let players = long.values().flatten().copied().collect();
            found.add("p51", Level::Should, &[EXPORT], json!({ "n": names.len(), "width": CLUB_WIDTH, "names": names }), players, keys);
        }
        // Q45: a column of province or club codes, or one code mistyped.
        let exits: &[&str] = &[ENTRY, PUBLISH, EXPORT];
        let host = self.info.federation.trim().to_ascii_uppercase();
        match foreign.as_slice() {
            [] => {}
            [(n, fed)] => {
                let p = &self.players[*n as usize - 1];
                found.add("q45one", Level::Must, exits, json!({ "code": fed, "name": p.name }), vec![*n], vec![]);
            }
            many => {
                let codes: BTreeSet<&str> = many.iter().map(|f| f.1.as_str()).collect();
                let params = json!({ "n": many.len(), "codes": codes.iter().take(2).collect::<Vec<_>>(), "fed": host });
                found.add("q45", Level::Must, exits, params, many.iter().map(|f| f.0).collect(), vec![]);
            }
        }
    }

    /// P50: one figure for most players, or figures too small to be ratings.
    fn rating_findings(&self, found: &mut Found) {
        let rated: Vec<(u32, u32)> = (1u32..).zip(&self.players).filter_map(|(n, p)| Some((n, p.rating.filter(|&r| r > 0)?))).collect();
        if rated.len() < 5 {
            return;
        }
        let mut times: BTreeMap<u32, usize> = BTreeMap::new();
        rated.iter().for_each(|&(_, r)| *times.entry(r).or_default() += 1);
        let Some((&value, &count)) = times.iter().max_by_key(|(_, &count)| count) else { return };
        let small = rated.iter().filter(|r| r.1 < 100).count();
        if count * 100 < rated.len() * 80 && small * 2 <= rated.len() {
            return;
        }
        let players: Vec<u32> = rated.iter().filter(|r| r.1 == value).map(|r| r.0).collect();
        found.add("p50", Level::Should, BOTH, json!({ "n": count, "rating": value }), players, vec![format!("p50:{value}")]);
    }

    /// P44 and P45, over the players and the event's own words.
    fn text_findings(&self, found: &mut Found) {
        let office = &self.office.quality;
        let mut texts: Vec<(u32, &str, &str)> = vec![(0, "event", &self.name), (0, "event", &self.info.organizer), (0, "event", &self.info.arbiter), (0, "event", &office.notice)];
        for (n, p) in (1u32..).zip(&self.players) {
            texts.extend(shown(p).map(|(field, value)| (n, field, value)));
        }
        let garbled: Vec<_> = texts.iter().filter_map(|&(n, field, value)| {
            let page = redecode(value).map(|r| r.1).or_else(|| lost(value).then_some(""))?;
            Some((n, field, value, page))
        }).collect();
        if let Some(&(_, field, sample, page)) = garbled.first() {
            let players: BTreeSet<u32> = garbled.iter().map(|g| g.0).filter(|&n| n > 0).collect();
            let params = json!({ "field": field, "sample": sample, "page": page });
            found.add("p44", Level::Must, BOTH, params, players.into_iter().collect(), vec![]);
        }
        let hidden: usize = texts.iter().map(|t| t.2.chars().filter(|&c| invisible(c)).count()).sum();
        if hidden > 0 {
            found.add("p45", Level::Note, &[ENTRY], json!({ "n": hidden }), vec![], vec![]);
        }
    }
}
