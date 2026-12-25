//! S09: age groups, categories and category standings.

mod fx;

use op_core::categories::{Categories, Category, Placed};
use op_core::reports::{age_group, Format, List, Reference, Request};
use op_core::{Player, Tournament};

/// An event counting ages on 1 January 2027, with these players.
fn event(players: Vec<Player>) -> Tournament {
    let mut t = fx::fx02_at(3);
    t.categories.reference_date = "2027-01-01".into();
    if !players.is_empty() {
        t.rounds.clear();
        t.players = players;
    }
    t
}

fn born(birth: &str) -> Player {
    Player { name: birth.into(), birth: birth.into(), ..Player::default() }
}

fn category(name: &str, set: impl FnOnce(&mut Category)) -> Category {
    let mut c = Category { name: name.into(), ..Category::default() };
    set(&mut c);
    c
}

fn with(t: &mut Tournament, list: Vec<Category>) {
    let reference_date = t.categories.reference_date.clone();
    t.set_categories(Categories { reference_date, manual_types: false, list, ..Default::default() });
}

fn numbers(placed: &[Placed]) -> Vec<u32> {
    placed.iter().map(|p| p.number).collect()
}

fn types(t: &Tournament) -> Vec<String> {
    t.category_view(None, 0, 2027).types
}

#[test]
fn t01_born_2016_is_u12_in_2027() {
    assert_eq!(types(&event(vec![born("2016-05-20")])), ["U12"]);
}

#[test]
fn t02_seniors_born_1977_and_1962() {
    assert_eq!(types(&event(vec![born("1977"), born("1962")])), ["S50", "S65"]);
}

#[test]
fn t03_a_category_renumbers_in_the_order_of_the_whole_ranking() {
    let mut t = event(Vec::new());
    with(&mut t, vec![category("f", |c| c.sex = "f".into())]);
    let overall = t.standings_after(3);
    let ranking = t.category_ranking(&t.categories.list[0], 3, 2027);
    let women: Vec<u32> = overall.iter().filter(|r| t.players[r.number as usize - 1].sex == "f").map(|r| r.number).collect();
    assert_eq!(numbers(&ranking), women);
    assert_eq!(ranking[0].rank, 1);
    assert!(ranking.iter().enumerate().all(|(i, p)| p.rank <= i as u32 + 1 && p.overall >= p.rank));
    assert!(ranking.windows(2).all(|w| (w[0].overall == w[1].overall) == (w[0].rank == w[1].rank)));
}

#[test]
fn t04_the_rating_condition_reads_the_rating_entered_with() {
    let mut t = event(Vec::new());
    with(&mut t, vec![category("1800", |c| c.rating_to = Some(2300))]);
    let before: Vec<u32> = (1..=40).filter(|&n| t.players[n as usize - 1].rating.is_some_and(|r| r <= 2300)).collect();
    let members = |t: &Tournament| {
        let mut m = numbers(&t.category_ranking(&t.categories.list[0], 3, 2027));
        m.sort_unstable();
        m
    };
    assert_eq!(members(&t), before);
    // A list taken in after round 1 has moved everyone's rating up.
    for p in &mut t.players {
        p.entry_rating = p.rating;
        p.rating = p.rating.map(|r| r + 200);
    }
    assert_eq!(members(&t), before);
}

#[test]
fn t05_one_player_is_in_every_category_whose_conditions_are_met() {
    let mut t = event(vec![Player { sex: "f".into(), rating: Some(1500), ..born("2017") }]);
    with(&mut t, vec![
        category("U12 女子", |c| (c.age_to, c.sex) = (Some(12), "f".into())),
        category("1800 以下", |c| c.rating_to = Some(1800)),
    ]);
    assert!(t.categories.list.iter().all(|c| numbers(&t.category_ranking(c, 0, 2027)) == [1]));
}

#[test]
fn t06_without_a_year_of_birth_nobody_is_in_an_age_category() {
    let mut t = event(Vec::new());
    for p in &mut t.players[..6] {
        p.birth.clear();
    }
    let generated = t.category_view(None, 3, 2027).generated;
    with(&mut t, generated);
    let view = t.category_view(None, 3, 2027);
    assert_eq!(view.missing_birth, [1, 2, 3, 4, 5, 6]);
    assert!(view.members.iter().flatten().all(|p| p.number > 6));
}

#[test]
fn t07_categories_leave_the_trf_as_it_was() {
    let mut t = event(Vec::new());
    let before = t.export("trf26").unwrap();
    let generated = t.category_view(None, 3, 2027).generated;
    with(&mut t, generated);
    assert_eq!(t.export("trf26").unwrap(), before);
}

#[test]
fn t_f11_another_cut_off_regroups_the_same_birth_date() {
    let mut t = event(vec![born("2014-09-15"), born("2014-03-02"), born("2014")]);
    let on = |t: &mut Tournament, date: &str| {
        t.categories.reference_date = date.into();
        (types(t), t.category_view(None, 0, 2027).example_group)
    };
    assert_eq!(on(&mut t, "2027-12-31"), (vec!["U14".to_owned(); 3], "U14".to_owned()));
    // Twelve until the birthday in September; the year alone still counts as before.
    assert_eq!(on(&mut t, "2027-08-31"), (vec!["U12".into(), "U14".into(), "U14".into()], "U12".into()));
}

#[test]
fn s09_n02_the_example_is_computed_from_the_reference_date() {
    let t = event(Vec::new());
    let view = t.category_view(None, 0, 2027);
    assert_eq!(view.example_birth, "2014-09-15");
    assert_eq!(view.example_group, age_group("2014-09-15", Reference::parse("2027-01-01").unwrap()));
}

#[test]
fn s09_b01_the_first_and_the_last_day_of_a_year_of_birth() {
    // U12 written as "age 11 or less".
    let mut t = event(vec![born("2016-01-01"), born("2015-12-31"), born("2016-12-31"), born("2015-01-01")]);
    with(&mut t, vec![
        category("U12", |c| c.age_to = Some(11)),
        category("U14", |c| (c.age_from, c.age_to) = (Some(12), Some(13))),
    ]);
    let in_it = |at: usize| numbers(&t.category_ranking(&t.categories.list[at], 0, 2027));
    assert_eq!(in_it(0), [1, 3]);
    assert_eq!(in_it(1), [2, 4]);
}

#[test]
fn s09_age_group_counts_by_birth_year_on_the_first_and_last_day() {
    // FIDE D04.07: in 2027 everyone born in 2015 is still U12.
    for birth in ["2015-01-01", "2015-12-31"] {
        assert_eq!(age_group(birth, 2027), "U12", "{birth}");
    }
    for birth in ["2014-01-01", "2014-12-31"] {
        assert_eq!(age_group(birth, 2027), "U14", "{birth}");
    }
}

#[test]
fn s09_b02_no_year_and_no_sex_is_left_out_and_counted() {
    let mut t = event(Vec::new());
    t.players[0].birth.clear();
    t.players[0].sex.clear();
    with(&mut t, vec![category("U12 女子", |c| (c.age_to, c.sex) = (Some(12), "f".into()))]);
    let view = t.category_view(None, 3, 2027);
    assert!(!numbers(&view.members[0]).contains(&1));
    assert_eq!(view.missing_birth, [1]);
}

#[test]
fn s09_categories_print_together_and_survive_a_file_and_csv() {
    let mut t = event(Vec::new());
    t.players[0].player_type = "VIP".into();
    t.players[0].group = "三年级".into();
    with(&mut t, vec![category("女子", |c| c.sex = "f".into()), category("男子", |c| c.sex = "m".into())]);
    let ids: Vec<String> = t.categories.list.iter().map(|c| c.id.to_string()).collect();
    let mut request = Request::of(List::Standings);
    request.items[0].group = format!("category:{}", ids.join(","));
    let text = t.report(&request, Format::Text).text;
    let (women, men) = (text.find("女子").unwrap(), text.find("男子").unwrap());
    assert!(women < men, "{text}");
    let back: Tournament = serde_json::from_str(&t.export("json").unwrap().0).unwrap();
    assert_eq!(back.categories, t.categories);
    let read = op_core::exchange::parse_players(&t.players_csv());
    assert_eq!((read[0].player_type.as_str(), read[0].group.as_str()), ("VIP", "三年级"));
}
