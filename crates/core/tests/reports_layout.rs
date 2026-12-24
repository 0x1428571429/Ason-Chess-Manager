//! S13 F4: what a list does with columns that do not fit.

use op_core::reports::{Format, List, Request};
use op_core::{GameResult, Player, System, Tournament};

/// A round robin of `n`, its first round paired and drawn: a column a player.
fn robin(n: u32) -> Tournament {
    let mut t = Tournament::new("B11", System::RoundRobin, n);
    t.add_players((1..=n).map(|i| Player { rating: Some(2600 - i), ..Player::named(&format!("Player {i:03}"), None) }).collect()).unwrap();
    t.pair_next_round().unwrap();
    for board in 0..t.rounds[0].boards.len() {
        t.set_result(0, board, Some(GameResult::Draw)).unwrap();
    }
    t
}

/// Each page's title and its column keys.
fn parts(t: &Tournament) -> Vec<(String, Vec<String>)> {
    let mut request = Request::of(List::CrossTable);
    request.labels.insert("part".into(), "part {n}/{m}".into());
    let out = t.report(&request, Format::Html);
    let between = |text: &str, from: &str, to: &str| -> Vec<String> {
        text.split(from).skip(1).map(|rest| rest.split(to).next().unwrap().to_owned()).collect()
    };
    out.text.split("<section").skip(1).map(|page| {
        assert!(page.contains("data-orientation=\"landscape\""));
        let size: f64 = between(page, "font-size:", "pt")[0].parse().unwrap();
        assert!(size >= 7.0, "{size}");
        (between(page, "<div class=\"title\">", "</div>")[0].clone(), between(page, "<th data-key=\"", "\""))
    }).collect()
}

#[test]
fn s13_b11_a_cross_table_too_wide_for_the_paper_is_dealt_over_parts() {
    // Forty and forty-one columns of rounds stay across one sheet, in smaller
    // type and with the paper turned.
    for n in [40, 41] {
        let pages = parts(&robin(n));
        assert!(pages.iter().all(|(title, keys)| !title.contains(" part ") && keys.iter().filter(|k| k.starts_with("round")).count() == n as usize), "{n}");
    }
    let pages = parts(&robin(200));
    let mut titles: Vec<&String> = pages.iter().map(|(title, _)| title).collect();
    titles.dedup();
    assert!(titles.len() > 1, "{titles:?}");
    for (k, title) in titles.iter().enumerate() {
        assert!(title.ends_with(&format!(" part {}/{}", k + 1, titles.len())), "{title}");
    }
    let mut rounds = Vec::new();
    for (_, keys) in &pages {
        for key in ["rank", "number", "name"] {
            assert!(keys.iter().any(|k| k == key), "{key} is missing from {keys:?}");
        }
        rounds.extend(keys.iter().filter(|k| k.starts_with("round")).cloned());
    }
    rounds.sort();
    rounds.dedup();
    assert_eq!(rounds.len(), 200, "no column is left out");
}
