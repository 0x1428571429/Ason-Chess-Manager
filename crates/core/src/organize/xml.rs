//! A chess-results player list in XML (S11 R73). No file exported by
//! chess-results has been seen yet, so these element and attribute names are
//! ours and wait for a sample (待样本): a `player` element a person, with each
//! field as an attribute or a child element.

use super::sheet::{attribute, elements, unescape, Rows};

/// The heading each field is read under, and the names it may go by.
const FIELDS: [(&str, &[&str]); 9] = [
    ("uid", &["uid"]),
    ("name", &["name"]),
    ("fide id", &["fideid", "fide_id"]),
    ("national id", &["nationalid", "national_id"]),
    ("rating", &["rating", "elo"]),
    ("title", &["title"]),
    ("federation", &["fed", "federation"]),
    ("birth", &["birth", "birthday"]),
    ("club", &["club"]),
];

pub(super) fn player_list(xml: &str) -> Option<Rows> {
    let mut rows = vec![(1, FIELDS.iter().map(|(heading, _)| (*heading).to_owned()).collect())];
    for (number, (attributes, inner)) in (2..).zip(elements(xml, "player")) {
        let field = |names: &[&str]| {
            names.iter().find_map(|name| attribute(attributes, name).or_else(|| elements(inner, name).next().map(|(_, text)| text)))
                .map(|v| unescape(v.trim()))
                .unwrap_or_default()
        };
        rows.push((number, FIELDS.iter().map(|(_, names)| field(names)).collect()));
    }
    (rows.len() > 1).then_some(rows)
}
