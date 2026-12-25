//! S33 China scenarios: names and pinyin, grades, grade groups, privacy.

mod fx;

use op_core::categories::{Categories, Category};
use op_core::organize::split::{preview, split, SplitBy, SplitPlan};
use op_core::reports::{Format, List, Request};
use op_core::{latin_name, Discipline, GameResult, Player, System, Tournament};

fn spelt(name: &str) -> Player {
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    t.add_players(vec![Player::named(name, None)]).unwrap();
    t.generate_latin();
    t.players.remove(0)
}

fn played(mut t: Tournament, rounds: usize) -> Tournament {
    for round in 0..rounds {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(round + board) % 3];
            t.set_result(round, board, Some(result)).unwrap();
        }
    }
    t
}

#[test]
fn t01_a_given_name_is_written_as_one_word() {
    assert_eq!(latin_name("张小明").as_deref(), Some("Zhang, Xiaoming"));
}

#[test]
fn t02_surnames_read_their_own_way() {
    assert_eq!(latin_name("曾广").as_deref(), Some("Zeng, Guang"));
    assert_eq!(latin_name("单宁").as_deref(), Some("Shan, Ning"));
}

#[test]
fn t03_compound_surnames_stay_together() {
    assert_eq!(latin_name("欧阳天").as_deref(), Some("Ouyang, Tian"));
}

#[test]
fn t04_a_character_with_two_readings_in_a_given_name_is_marked_to_confirm() {
    let p = spelt("杨乐乐");
    assert_eq!((p.latin_name.as_str(), p.latin_source.as_str()), ("Yang, Lele", "auto"));
    assert_eq!(p.latin_doubt.len(), 1, "one mark a character");
    assert_eq!((p.latin_doubt[0].hanzi.as_str(), p.latin_doubt[0].readings.clone()), ("乐", vec!["le".to_owned(), "yue".to_owned()]));
    for plain in ["张小明", "曾广", "单宁", "欧阳天"] {
        assert!(spelt(plain).latin_doubt.is_empty(), "{plain}");
    }
}

#[test]
fn s33_e01_picking_a_reading_spells_the_name_and_clears_the_mark() {
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    t.add_players(vec![Player::named("杨乐乐", None)]).unwrap();
    t.generate_latin();
    for (reading, latin) in [("yue", "Yang, Yueyue"), ("le", "Yang, Lele")] {
        let mut t = t.clone();
        let mut sent = t.players[0].clone();
        sent.latin_doubt[0].chosen = reading.into();
        t.update_player(1, sent).unwrap();
        let p = &t.players[0];
        assert_eq!((p.latin_name.as_str(), p.latin_source.as_str(), p.latin_doubt.len()), (latin, "manual", 0));
    }
}

#[test]
fn s33_b01_a_name_with_one_reading_is_not_marked() {
    let p = spelt("王五");
    assert_eq!(p.latin_name, "Wang, Wu");
    assert!(p.latin_doubt.is_empty());
}

#[test]
fn t05_a_fide_players_spelling_is_never_generated_over() {
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    let fide = |name: &str, latin: &str| Player { fide_id: Some(1), latin_name: latin.into(), ..Player::named(name, None) };
    t.add_players(vec![fide("张伟", "Zhang, Wei Test"), fide("王五", ""), Player { latin_name: "Typed, By Hand".into(), ..Player::named("李四", None) }]).unwrap();
    t.generate_latin();
    for (name, latin) in [("张伟", "Zhang, Wei Test"), ("王五", "Wang, Wu"), ("李四", "Typed, By Hand")] {
        assert_eq!(t.players.iter().find(|p| p.name == name).unwrap().latin_name, latin, "{name}");
    }
    // A new Chinese name moves an automatic spelling, never a typed one.
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    t.add_players(vec![Player::named("张三", None)]).unwrap();
    t.generate_latin();
    t.update_player(1, Player { name: "张四".into(), ..t.players[0].clone() }).unwrap();
    assert_eq!(t.players[0].latin_name, "Zhang, Si");
    t.update_player(1, Player { latin_name: "Zhang, S.".into(), ..t.players[0].clone() }).unwrap();
    t.update_player(1, Player { name: "张五".into(), ..t.players[0].clone() }).unwrap();
    assert_eq!(t.players[0].latin_name, "Zhang, S.");
}

#[test]
fn names_are_shown_as_the_reader_reads_them() {
    let p = Player { latin_name: "Zhang, San".into(), ..Player::named("张三", None) };
    assert_eq!(p.shown_name("local"), "张三");
    assert_eq!(p.shown_name("latin"), "Zhang, San");
    assert_eq!(p.shown_name("both"), "张三（Zhang, San）");
    let fide = Player { local_name: "张三".into(), ..Player::named("Zhang, San", None) };
    assert_eq!(fide.shown_name("local"), "张三");
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    t.add_players(vec![p]).unwrap();
    let mut ask = Request::of(List::StartingList);
    ask.names = "both".into();
    assert!(t.report(&ask, Format::Csv).text.contains("张三（Zhang, San）"));
}

#[test]
fn a_list_with_chinese_headings_brings_both_names_grade_and_level() {
    let t = op_core::exchange::parse_players("中文名,拼音名,级位,年级\n王五,\"Wang, Wu\",3级,小学三年级\n");
    let p = &t[0];
    assert_eq!((p.name.as_str(), p.latin_name.as_str(), p.level.as_str(), p.grade.as_str()), ("王五", "Wang, Wu", "3级", "小学三年级"));
}

/// FX-08@R5 with a player grade on twenty players.
fn graded() -> Tournament {
    let mut t = played(fx::fx08(), 5);
    for (i, p) in t.players.iter_mut().enumerate().filter(|(i, _)| i % 2 == 0) {
        p.level = format!("{}级", i / 8 + 2);
    }
    t
}

#[test]
fn t06_a_level_category_keeps_the_overall_order_and_numbers_anew() {
    let t = graded();
    for level in ["2级", "3级", "6级"] {
        let category = Category { name: level.into(), levels: vec![level.into()], ..Category::default() };
        let placed = t.category_ranking(&category, 5, 2026);
        let expected: Vec<u32> = t.standings_after(5).iter().map(|r| r.number).filter(|&n| t.players[n as usize - 1].level == level).collect();
        assert!(!expected.is_empty(), "{level}");
        assert_eq!(placed.iter().map(|p| p.number).collect::<Vec<_>>(), expected, "{level}");
        assert_eq!(placed.first().map(|p| p.rank), Some(1));
    }
}

#[test]
fn school_years_make_categories_and_groups() {
    let mut t = fx::fx08();
    for (i, p) in t.players.iter_mut().enumerate() {
        p.grade = ["小学三年级", "小学四年级"][i % 2].into();
    }
    t.categories = Categories::default();
    let view = t.category_view(None, 0, 2026);
    assert_eq!(view.by_grade.len(), 2);
    assert_eq!(view.by_grade[0].grades, [view.by_grade[0].name.clone()]);
    let cut = preview(&t, &SplitPlan { by: SplitBy::Grade, chosen: Default::default() }).unwrap();
    assert_eq!(cut.parts.iter().map(|p| p.players.len()).collect::<Vec<_>>(), [20, 20]);
}

/// Sixty invented players: 2级 to 16级, then some still to be graded.
fn sixty() -> Tournament {
    let mut t = Tournament::new("Sample", System::Swiss, 5);
    let players = (0..60).map(|i| Player {
        level: if i >= 54 { "定级".into() } else { format!("{}级", i % 15 + 2) },
        ..Player::named(&format!("P{i:02}"), Some(2000 - i))
    });
    t.add_players(players.collect()).unwrap();
    t
}

fn bands() -> SplitPlan {
    let bands = ["2-3", "4-6", "7-定级"].map(String::from).to_vec();
    SplitPlan { by: SplitBy::Level { bands }, chosen: Default::default() }
}

#[test]
fn t_r2_33_sixty_players_split_into_three_level_bands_as_counted_by_hand() {
    let t = sixty();
    let cut = preview(&t, &bands()).unwrap();
    assert!(cut.unassigned.is_empty());
    // 54 graded players cycle 2..16: 4 each of 2-10, 3 each of 11-16. So 2-3 is
    // 8, 4-6 is 12, and the rest 34 graded plus 6 to be graded.
    assert_eq!(cut.parts.iter().map(|p| p.players.len()).collect::<Vec<_>>(), [8, 12, 40]);
}

#[test]
fn t_r2_32_each_group_exports_the_report_it_would_alone() {
    let mut all = vec![sixty()];
    let names = ["G1", "G2", "G3"].map(String::from);
    split(&mut all, 0, &bands(), &names, false).unwrap();
    let groups: Vec<&Tournament> = all.iter().filter(|t| names.contains(&t.name)).collect();
    assert_eq!(groups.len(), 3);
    for group in groups {
        let mut alone = Tournament::new(&group.name, System::Swiss, group.rounds_planned);
        alone.info = group.info.clone();
        alone.add_players(group.players.clone()).unwrap();
        let group = played(group.clone(), 2);
        let alone = played(alone, 2);
        assert_eq!(group.trf(), alone.trf(), "{}", group.name);
    }
}

#[test]
fn t08_a_phone_number_is_on_no_page_that_is_published() {
    let phone = "13800001111";
    let mut t = fx::fx08();
    for p in &mut t.players {
        p.contact = phone.into();
    }
    t.office.online.both_names = true;
    let t = played(t, 2);
    assert!(!serde_json::to_string(&t.snapshot()).unwrap().contains(phone));
    assert!(!t.published().to_string().contains(phone));
}

#[test]
fn t_c_118_a_xiangqi_event_keeps_seeded_players_at_their_tables_colour_rules_pending_sample() {
    let mut t = fx::fx08();
    t.discipline = Discipline::Xiangqi;
    for (i, p) in t.players.iter_mut().take(2).enumerate() {
        p.fixed_board = Some(i as u32 + 1);
    }
    let t = played(t, 3);
    for round in &t.rounds {
        for (seed, table) in [(1, 1), (2, 2)] {
            let at = round.boards.iter().position(|b| b.white == seed || b.black == seed).unwrap();
            // Two seeds who meet share a table.
            let met = round.boards[at].white + round.boards[at].black == 3;
            assert_eq!(round.board_number(at), if met { 1 } else { table });
        }
    }
}

#[test]
fn t_c_119_chess_is_as_before_and_go_pairs_the_same_until_its_tie_break_has_a_sample() {
    let chess = fx::fx08();
    assert!(serde_json::to_value(&chess).unwrap().get("discipline").is_none());
    let mut go = chess.clone();
    go.discipline = Discipline::Go;
    assert_eq!(serde_json::to_value(&go).unwrap()["discipline"], "go");
    assert_eq!(played(go, 3).rounds, played(chess, 3).rounds);
}

#[test]
fn a_prize_for_a_school_year_goes_to_its_best_placed_player() {
    use op_core::prizes::{Prize, PrizeTable};
    let mut t = played(fx::fx08(), 3);
    for (i, p) in t.players.iter_mut().enumerate() {
        p.grade = ["小学三年级", "小学四年级"][i % 2].into();
    }
    let prize = Prize { id: 1, category: "grade:小学四年级".into(), place: 1, non_cash: true, ..Prize::default() };
    t.set_prizes(PrizeTable { prizes: vec![prize], ..PrizeTable::default() }, &[]);
    let best = t.standings().into_iter().map(|r| r.number).find(|&n| t.players[n as usize - 1].grade == "小学四年级").unwrap();
    let awards = serde_json::to_value(t.prize_allocation(3, 2026)).unwrap().to_string();
    assert!(awards.contains(&format!("\"player\":{best},")), "{awards}");
}
