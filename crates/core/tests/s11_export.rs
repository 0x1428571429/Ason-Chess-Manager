//! S11 section 6: saving lists of players. Invented players only.

mod fx;

use op_core::reports::{catalog, Format, Request};
use op_core::{Player, Tournament};

fn event() -> Tournament {
    let mut t = fx::fx02();
    for (i, p) in t.players.iter_mut().take(2).enumerate() {
        p.contact = format!("+10000000{i}, player{i}@example.com");
    }
    t.players[0] = Player {
        title: "CM".into(),
        club: "Test Club".into(),
        latin_name: "Player One".into(),
        national_rating: Some(2000),
        national_id: "N-1".into(),
        player_type: "Guest".into(),
        group: "A".into(),
        answers: [("Shirt".to_owned(), "M".to_owned())].into(),
        reference: "R-1".into(),
        ..t.players[0].clone()
    };
    t
}

fn lists(t: &Tournament) -> serde_json::Value {
    let request: Request = serde_json::from_value(serde_json::json!({ "items": [] })).unwrap();
    catalog(t, &request)
}

fn columns(t: &Tournament, which: &str) -> Vec<String> {
    let all = lists(t);
    let list = all["lists"].as_array().unwrap().iter().find(|l| l["list"] == "startingList").unwrap();
    list[which].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect()
}

fn csv(t: &Tournament, columns: &[String]) -> String {
    let labels: serde_json::Map<String, serde_json::Value> = columns.iter().map(|c| (format!("col.{c}"), c.clone().into())).collect();
    let request: Request = serde_json::from_value(serde_json::json!({ "items": [{ "list": "startingList", "columns": columns }], "labels": labels })).unwrap();
    t.report(&request, Format::Csv).text
}

#[test]
fn s11_b01_the_usual_fields_carry_no_contact_or_birth_date() {
    let t = event();
    let usual = columns(&t, "usual");
    assert!(["contact", "birth"].iter().all(|c| !usual.iter().any(|u| u == c)));
    let out = csv(&t, &usual);
    assert!(out.contains("Player01") && !out.contains("@example.com"), "{out}");
}

#[test]
fn s11_n01_all_fields_carry_phone_and_email() {
    let t = event();
    let out = csv(&t, &columns(&t, "all"));
    assert!(out.contains("+100000000, player0@example.com") && out.contains("player1@example.com"), "{out}");
}

#[test]
fn t_c_79_all_fields_are_the_whole_profile_and_every_value_is_there() {
    let t = event();
    let all = columns(&t, "all");
    assert_eq!(all.len(), 18);
    let out = csv(&t, &all);
    let head = out.lines().next().unwrap();
    assert_eq!(head.split(',').count(), 18, "{head}");
    let p = &t.players[0];
    let row = out.lines().find(|l| l.contains("Player01")).unwrap();
    for value in ["CM", "Test Club", "Player One", "2000", "N-1", "Guest", ",A,", "8600001", "CHN", &p.birth, &p.sex, "Shirt: M", "R-1", "player0@example.com"] {
        assert!(row.contains(value), "{value}: {row}");
    }
}
