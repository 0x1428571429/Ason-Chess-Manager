//! S11 section 5: players from a file, each row new, matched to someone already
//! entered, or wrong, before anything is changed.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::columns::{self, Field, Mapping};
use super::people::{same_name, same_name_and_year};
use super::sheet::{self, Rows};
use crate::ratings::Library;
use crate::{Error, Player, Tournament};

/// Rows of the file shown before importing.
const SHOWN: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    Skip,
    /// Update the one matched, keeping the name. What matched rows do anyway.
    Update,
    /// Update, taking the name in the file too.
    TakeNew,
    /// Enter as someone new, although matched or doubted.
    Add,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Options {
    /// A field or nothing a column; guessed from the headings when not given.
    pub mapping: Option<Mapping>,
    /// Fill the gaps from the rating lists.
    pub fill: bool,
    /// The year it is, which no birth is after.
    pub year: Option<i32>,
    /// How "01/02/2014" is read, once said.
    #[serde(rename = "dayFirst")]
    pub day_first: Option<bool>,
    /// By row number.
    #[serde(deserialize_with = "super::numbered")]
    pub choices: BTreeMap<u32, Choice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    New,
    Match,
    /// The same Uid under another name: the arbiter says which stands.
    Confirm,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Code {
    EmptyName,
    BadRating,
    BadBirth,
    AmbiguousBirth,
    BadFideId,
    /// The rating list has another person under this FIDE ID.
    OtherPerson,
    /// The same person as an earlier row.
    Repeated,
    NameKept,
}

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub column: Option<Field>,
    pub code: Code,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub row: u32,
    pub name: String,
    pub status: Status,
    /// The starting number of the one matched, and the name they have now.
    pub number: Option<u32>,
    pub old_name: String,
    pub uid: String,
    pub problems: Vec<Problem>,
    /// Whether it goes in, with the choice made or left.
    pub taken: bool,
    #[serde(skip)]
    player: Player,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub headings: Vec<String>,
    pub cells: Vec<Vec<String>>,
    pub mapping: Mapping,
    pub lines: Vec<Line>,
    pub new: usize,
    pub updated: usize,
    pub skipped: usize,
    /// A file from the registration page: it is checked and queued, not entered.
    pub registration: bool,
}

/// One row as a player, with what is wrong with it.
fn parse(cells: &[String], mapping: &Mapping, year: i32, day_first: Option<bool>) -> (Player, Vec<Problem>) {
    let mut player = Player::default();
    let mut problems = Vec::new();
    let mut contacts = Vec::new();
    for (value, field) in cells.iter().zip(mapping) {
        let Some(field) = *field else { continue };
        // Undo the guard an exported CSV puts on a would-be formula.
        let value = value.strip_prefix('\'').filter(|v| v.starts_with(['=', '+', '-', '@'])).unwrap_or(value).trim();
        if value.is_empty() {
            continue;
        }
        let mut wrong = |code| problems.push(Problem { column: Some(field), code });
        match field {
            Field::Name => player.name = value.to_owned(),
            Field::LatinName => {
                player.latin_name = value.to_owned();
                player.latin_source = "manual".into();
            }
            Field::LocalName => player.local_name = value.to_owned(),
            Field::Grade => player.grade = value.to_owned(),
            Field::Level => player.level = value.to_owned(),
            Field::Rating | Field::NationalRating => {
                let number = value.parse::<u32>().ok().filter(|&r| r <= 4000);
                if number.is_none() {
                    wrong(Code::BadRating);
                }
                let number = number.filter(|&r| r > 0);
                match field {
                    Field::Rating => player.rating = number,
                    _ => player.national_rating = number,
                }
            }
            Field::FideId => match value.parse::<u64>() {
                Ok(id) => player.fide_id = Some(id).filter(|&id| id > 0),
                Err(_) => wrong(Code::BadFideId),
            },
            Field::Birth => match columns::birth(value, year, day_first) {
                Ok(birth) => player.birth = birth,
                Err(columns::Unread::Bad) => wrong(Code::BadBirth),
                Err(columns::Unread::Ambiguous) => wrong(Code::AmbiguousBirth),
            },
            Field::NationalId => player.national_id = value.to_owned(),
            Field::Sex => player.sex = value.to_owned(),
            Field::Club => player.club = value.to_owned(),
            Field::Federation => player.federation = value.to_uppercase(),
            Field::Title => player.title = value.to_owned(),
            Field::Contact => contacts.push(value.to_owned()),
            Field::Type => player.player_type = value.to_owned(),
            Field::Group => player.group = value.to_owned(),
            Field::Uid => player.uid = value.to_owned(),
        }
    }
    player.contact = contacts.join(", ");
    (player, problems)
}

/// By Uid, then FIDE ID, then national ID, then name and year of birth.
fn matched(players: &[Player], p: &Player) -> Option<usize> {
    let by = |same: &dyn Fn(&Player) -> bool| players.iter().position(same);
    (!p.uid.is_empty()).then(|| by(&|o| o.uid == p.uid)).flatten()
        .or_else(|| p.fide_id.and_then(|id| by(&|o| o.fide_id == Some(id))))
        .or_else(|| {
            (!p.national_id.is_empty()).then(|| by(&|o| {
                o.national_id.eq_ignore_ascii_case(&p.national_id) && (o.federation.is_empty() || p.federation.is_empty() || o.federation == p.federation)
            })).flatten()
        })
        // Two FIDE IDs that differ are two people, whatever their names.
        .or_else(|| by(&|o| same_name_and_year(o, p) && (o.fide_id.is_none() || p.fide_id.is_none())))
}

/// Gaps filled from the rating lists, by FIDE ID or else by an unmistaken name.
fn fill(t: &Tournament, library: &Library, p: &mut Player) {
    let entry = p.fide_id.and_then(|id| library.find_fide(id)).or_else(|| {
        let mut found = library.search(&p.name, t.rating_rules.kind, 20);
        found.retain(|e| same_name(&e.name, &p.name) || same_name(&e.latin_name, &p.name));
        (found.len() == 1 && p.fide_id.is_none()).then(|| found.remove(0))
    });
    let Some(entry) = entry else { return };
    let listed = entry.player(t.rating_rules.kind);
    p.rating = p.rating.or(listed.rating);
    p.fide_id = p.fide_id.or(listed.fide_id);
    p.k = p.k.or(listed.k);
    p.standard_rating = p.standard_rating.or(listed.standard_rating);
    if p.fide_id.is_some() && p.latin_name.is_empty() && !listed.latin_name.is_empty() {
        p.latin_source = "fide".into();
    }
    for (mine, theirs) in [
        (&mut p.title, listed.title),
        (&mut p.federation, listed.federation),
        (&mut p.birth, listed.birth),
        (&mut p.sex, listed.sex),
        (&mut p.club, listed.club),
        (&mut p.national_id, listed.national_id),
        (&mut p.latin_name, listed.latin_name),
        (&mut p.local_name, listed.local_name),
    ] {
        if mine.is_empty() {
            *mine = theirs;
        }
    }
}

fn lines(t: &Tournament, rows: &[(u32, Vec<String>)], mapping: &Mapping, options: &Options, library: Option<&Library>) -> Vec<Line> {
    let mut lines = Vec::with_capacity(rows.len());
    let mut used = BTreeSet::new();
    let mut fresh: Vec<(u32, Player)> = Vec::new();
    for (row, cells) in rows {
        let (mut player, mut problems) = parse(cells, mapping, options.year.unwrap_or(2100), options.day_first);
        if t.discipline == crate::Discipline::default() {
            crate::office::quality::fields::category_from_title(&mut player);
        }
        let choice = options.choices.get(row).copied();
        let mut status = Status::New;
        let (mut number, mut old_name) = (None, String::new());
        if player.name.is_empty() {
            player.name = std::mem::take(&mut player.local_name);
        }
        if player.name.is_empty() {
            status = Status::Error;
            problems.push(Problem { column: Some(Field::Name), code: Code::EmptyName });
        } else if problems.iter().any(|p| p.code == Code::BadFideId) {
            status = Status::Error;
        } else if player.fide_id.and_then(|id| library?.find_fide(id)).is_some_and(|e| !same_name(&e.name, &player.name) && !same_name(&e.latin_name, &player.name)) {
            status = Status::Error;
            problems.push(Problem { column: Some(Field::FideId), code: Code::OtherPerson });
        } else {
            if let (true, Some(library)) = (options.fill, library) {
                fill(t, library, &mut player);
            }
            if let Some(at) = matched(&t.players, &player) {
                let old = &t.players[at];
                number = Some(at as u32 + 1);
                old_name = old.name.clone();
                status = Status::Match;
                if !same_name(&old.name, &player.name) {
                    if !player.uid.is_empty() && old.uid == player.uid {
                        status = Status::Confirm;
                    } else {
                        problems.push(Problem { column: Some(Field::Name), code: Code::NameKept });
                    }
                }
                if choice != Some(Choice::Add) && !used.insert(at) {
                    status = Status::Error;
                    problems.push(Problem { column: None, code: Code::Repeated });
                }
            } else if fresh.iter().any(|(_, o)| (o.fide_id.is_some() && o.fide_id == player.fide_id) || (same_name_and_year(o, &player) && (o.fide_id.is_none() || player.fide_id.is_none()))) {
                status = Status::Error;
                problems.push(Problem { column: None, code: Code::Repeated });
            } else {
                fresh.push((*row, player.clone()));
            }
        }
        let doubted = problems.iter().any(|p| matches!(p.code, Code::OtherPerson | Code::Repeated));
        let taken = match (status, choice) {
            (_, Some(Choice::Skip)) => false,
            (Status::Error, Some(Choice::Add)) => doubted,
            (Status::Error, _) => false,
            _ => true,
        };
        lines.push(Line { row: *row, name: player.name.clone(), status, number, old_name, uid: player.uid.clone(), problems, taken, player });
    }
    lines
}

/// The mapping and where the players begin.
fn layout(rows: &Rows, chosen: Option<&Mapping>) -> (Vec<String>, Mapping, usize) {
    let first = rows.first().map(|(_, cells)| cells.as_slice()).unwrap_or_default();
    let width = rows.iter().map(|(_, c)| c.len()).max().unwrap_or(0);
    let (guessed, headed) = columns::guess(first, width);
    let mapping = chosen.filter(|m| m.len() == width).cloned().unwrap_or(guessed);
    let headings = if headed { first.to_vec() } else { Vec::new() };
    (headings, mapping, usize::from(headed))
}

pub fn preview(t: &Tournament, bytes: &[u8], options: &Options, library: Option<&Library>) -> Result<Preview, Error> {
    let rows = sheet::read(bytes)?;
    let (headings, mapping, skip) = layout(&rows, options.mapping.as_ref());
    let body = &rows[skip.min(rows.len())..];
    let lines = lines(t, body, &mapping, options, library);
    let adds = |l: &Line| l.taken && (l.number.is_none() || options.choices.get(&l.row) == Some(&Choice::Add));
    let new = lines.iter().filter(|l| adds(l)).count();
    let updated = lines.iter().filter(|l| l.taken && !adds(l)).count();
    let cells = body.iter().take(SHOWN).map(|(_, c)| c.clone()).collect();
    let registration = crate::exchange::is_registration(&sheet::decode(bytes));
    Ok(Preview { headings, cells, mapping, new, updated, skipped: lines.len() - new - updated, lines, registration })
}

/// What the file says of someone already entered; a gap in it changes nothing.
fn update(mine: &mut Player, theirs: &Player, take_name: bool) {
    if take_name {
        mine.name = theirs.name.clone();
    }
    mine.rating = theirs.rating.or(mine.rating);
    mine.national_rating = theirs.national_rating.or(mine.national_rating);
    mine.fide_id = theirs.fide_id.or(mine.fide_id);
    mine.k = theirs.k.or(mine.k);
    mine.standard_rating = theirs.standard_rating.or(mine.standard_rating);
    for (mine, theirs) in [
        (&mut mine.latin_name, &theirs.latin_name),
        (&mut mine.local_name, &theirs.local_name),
        (&mut mine.grade, &theirs.grade),
        (&mut mine.level, &theirs.level),
        (&mut mine.national_id, &theirs.national_id),
        (&mut mine.birth, &theirs.birth),
        (&mut mine.sex, &theirs.sex),
        (&mut mine.club, &theirs.club),
        (&mut mine.federation, &theirs.federation),
        (&mut mine.title, &theirs.title),
        (&mut mine.contact, &theirs.contact),
        (&mut mine.player_type, &theirs.player_type),
        (&mut mine.group, &theirs.group),
        (&mut mine.uid, &theirs.uid),
    ] {
        if !theirs.is_empty() {
            mine.clone_from(theirs);
        }
    }
}

pub fn apply(t: &mut Tournament, bytes: &[u8], options: &Options, library: Option<&Library>) -> Result<(), Error> {
    let preview = preview(t, bytes, options, library)?;
    if preview.registration {
        return t.add_text(&sheet::decode(bytes));
    }
    let mut added = Vec::new();
    for line in preview.lines.into_iter().filter(|l| l.taken) {
        let choice = options.choices.get(&line.row);
        match line.number.filter(|_| choice != Some(&Choice::Add)) {
            Some(number) => update(&mut t.players[number as usize - 1], &line.player, choice == Some(&Choice::TakeNew)),
            None => added.push(line.player),
        }
    }
    if t.rounds.is_empty() {
        t.rank_players();
    }
    if !added.is_empty() {
        t.add_players(added)?;
    }
    Ok(())
}
