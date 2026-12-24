//! Prize money and prizes (spec S12): the [R] cases. Invented players only.

mod fx;

use std::collections::BTreeMap;

use op_core::prizes::{allocate, eligible, Allocation, ConflictRule, Prize, PrizeTable, SplitMode};
use op_core::reports::{age_group, Format, List, Request, Table};
use op_core::standings::Standing;
use op_core::{Code, GameResult, Player, System, TieBreakSpec, Tournament};

const YEAR: i32 = 2027;

fn players(count: usize) -> Vec<Player> {
    (1..=count).map(|n| Player {
        birth: format!("{}", 2000 + n % 15),
        sex: if n % 2 == 1 { "m".into() } else { "f".into() },
        ..Player::named(&format!("Player{n:02}"), Some(2420 - 20 * n as u32))
    }).collect()
}

/// A ranking with these points, best first: player 1 is first.
fn ranking(points: &[f64]) -> Vec<Standing> {
    points.iter().enumerate()
        .map(|(i, &points)| Standing { rank: i as u32 + 1, number: i as u32 + 1, points, values: vec![30.0 - i as f64], tied: false })
        .collect()
}

fn prize(category: &str, place: u32, amount: f64) -> Prize {
    Prize { id: place, category: category.into(), place, amount, ..Prize::default() }
}

fn cup() -> Prize {
    Prize { non_cash: true, label: "Cup".into(), ..prize("overall", 1, 0.0) }
}

fn overall(amounts: &[f64]) -> Vec<Prize> {
    amounts.iter().enumerate().map(|(i, &a)| prize("overall", i as u32 + 1, a)).collect()
}

fn table(split_mode: SplitMode, prizes: Vec<Prize>) -> PrizeTable {
    PrizeTable { split_mode, prizes, ..PrizeTable::default() }
}

/// What each player got, in money.
fn got(all: &Allocation) -> BTreeMap<u32, f64> {
    let mut got = BTreeMap::new();
    for award in &all.awards {
        *got.entry(award.player).or_insert(0.0) += award.amount as f64 / 100.0;
    }
    got
}

fn money(pairs: &[(u32, f64)]) -> BTreeMap<u32, f64> {
    pairs.iter().copied().collect()
}

#[test]
fn s12_t01_without_splitting_each_place_takes_its_prize() {
    let all = allocate(&table(SplitMode::NoSplit, overall(&[3000.0, 2000.0, 1000.0])), &ranking(&[7.0, 6.0, 6.0, 6.0]), &players(4), YEAR);
    assert_eq!(got(&all), money(&[(1, 3000.0), (2, 2000.0), (3, 1000.0)]));
}

#[test]
fn s12_t02_level_on_points_share_the_places_they_take() {
    let t = table(SplitMode::SplitEqual, overall(&[8000.0, 3000.0, 2000.0, 1000.0]));
    let all = allocate(&t, &ranking(&[7.0, 6.0, 6.0, 6.0, 5.0]), &players(5), YEAR);
    assert_eq!(got(&all), money(&[(1, 8000.0), (2, 2000.0), (3, 2000.0), (4, 2000.0)]));
    assert_eq!(all.remainder, 0);
}

#[test]
fn s12_t03_hort_keeps_half_by_place_and_shares_the_rest() {
    let t = table(SplitMode::Hort, overall(&[8000.0, 3000.0, 2000.0, 1000.0]));
    let all = allocate(&t, &ranking(&[7.0, 6.0, 6.0, 6.0]), &players(4), YEAR);
    assert_eq!(got(&all), money(&[(1, 8000.0), (2, 2500.0), (3, 2000.0), (4, 1500.0)]));
    // A group reaching past the prizes: the last of it still has a part of the pool.
    let long = allocate(&table(SplitMode::Hort, overall(&[900.0])), &ranking(&[5.0, 5.0, 5.0]), &players(3), YEAR);
    assert_eq!(got(&long), money(&[(1, 600.0), (2, 150.0), (3, 150.0)]));
}

#[test]
fn s12_t04_of_two_prizes_the_higher_is_kept_and_the_other_goes_down() {
    // Players 2 and 4 are girls; player 2 is second overall and best girl.
    let mut prizes = overall(&[5000.0, 600.0]);
    prizes.push(prize("sex:f", 1, 1000.0));
    let t = table(SplitMode::NoSplit, prizes);
    let rank = ranking(&[7.0, 6.0, 5.0, 4.0]);
    let all = allocate(&t, &rank, &players(4), YEAR);
    assert_eq!(got(&all), money(&[(1, 5000.0), (2, 1000.0), (3, 600.0)]));
    assert_eq!(all.passed.len(), 1);
    assert_eq!((all.passed[0].player, all.passed[0].category.as_str(), all.passed[0].amount), (2, "overall", 60_000));
    // Allowed to keep both, they do.
    let both = PrizeTable { one_prize_per_player: false, ..t.clone() };
    assert_eq!(got(&allocate(&both, &rank, &players(4), YEAR)), money(&[(1, 5000.0), (2, 1600.0)]));
    // The overall one first, whatever it is worth; or the category first.
    let main = PrizeTable { conflict_rule: ConflictRule::MainFirst, ..t.clone() };
    assert_eq!(got(&allocate(&main, &rank, &players(4), YEAR)), money(&[(1, 5000.0), (2, 600.0), (4, 1000.0)]));
    let category = PrizeTable { conflict_rule: ConflictRule::CategoryFirst, ..t };
    assert_eq!(got(&allocate(&category, &rank, &players(4), YEAR)), money(&[(1, 5000.0), (2, 1000.0), (3, 600.0)]));
}

#[test]
fn s12_t05_shares_are_worked_out_again_after_a_prize_goes_down() {
    let mut prizes = overall(&[3000.0, 2000.0, 1000.0]);
    prizes.push(prize("sex:f", 1, 2500.0));
    let t = table(SplitMode::SplitEqual, prizes);
    // Player 2 takes the girls' 2500 over a third of 6000; the two others level
    // with them then share the first two places.
    let all = allocate(&t, &ranking(&[6.0, 6.0, 6.0, 1.0]), &players(4), YEAR);
    assert_eq!(got(&all), money(&[(1, 2500.0), (2, 2500.0), (3, 2500.0), (4, 1000.0)]));
}

#[test]
fn s12_t06_worth_the_same_the_overall_prize_is_taken() {
    let mut prizes = vec![prize("sex:f", 1, 1000.0)];
    prizes.extend(overall(&[5000.0, 1000.0]));
    let all = allocate(&table(SplitMode::NoSplit, prizes), &ranking(&[7.0, 6.0, 5.0, 4.0]), &players(4), YEAR);
    let second: Vec<_> = all.awards.iter().filter(|a| a.player == 2).map(|a| a.category.as_str()).collect();
    assert_eq!(second, ["overall"]);
    assert_eq!(got(&all), money(&[(1, 5000.0), (2, 1000.0), (4, 1000.0)]));
}

#[test]
fn s12_t07_a_trophy_goes_to_the_first_by_tie_break() {
    let mut prizes = overall(&[3000.0, 2000.0]);
    prizes.push(cup());
    let all = allocate(&table(SplitMode::SplitEqual, prizes), &ranking(&[6.0, 6.0]), &players(2), YEAR);
    assert_eq!(got(&all), money(&[(1, 2500.0), (2, 2500.0)]));
    let cups: Vec<_> = all.awards.iter().filter(|a| a.labels.contains(&"Cup".to_owned())).map(|a| a.player).collect();
    assert_eq!(cups, [1]);
    // A trophy alone is no money, and costs its winner no prize.
    let mut list = players(2);
    list[0].sex = "f".into();
    let all = allocate(&table(SplitMode::NoSplit, vec![cup(), prize("sex:f", 1, 100.0)]), &ranking(&[6.0, 5.0]), &list, YEAR);
    assert_eq!(got(&all), money(&[(1, 100.0)]));
    assert!(all.awards.iter().any(|a| a.player == 1 && a.labels == ["Cup"]));
}

#[test]
fn s12_t08_what_rounding_leaves_is_said() {
    let mut t = table(SplitMode::SplitEqual, overall(&[8000.0, 3000.0, 2000.0, 1001.0]));
    t.round_to = 0.01;
    let all = allocate(&t, &ranking(&[7.0, 6.0, 6.0, 6.0]), &players(4), YEAR);
    assert_eq!([got(&all)[&2], got(&all)[&3], got(&all)[&4]], [2000.33; 3]);
    assert_eq!(all.remainder, 1);
    let shares: i64 = all.awards.iter().filter(|a| a.player > 1).map(|a| a.amount).sum();
    assert_eq!(shares + all.remainder, 600_100);
    t.round_to = 1.0;
    assert_eq!(allocate(&t, &ranking(&[7.0, 6.0, 6.0, 6.0]), &players(4), YEAR).remainder, 100);
}

#[test]
fn s12_b01_a_prize_nobody_qualifies_for_stays_empty() {
    let t = table(SplitMode::NoSplit, vec![prize("overall", 1, 500.0), prize("federation:XXX", 1, 300.0)]);
    let all = allocate(&t, &ranking(&[5.0, 4.0]), &players(2), YEAR);
    assert_eq!(got(&all), money(&[(1, 500.0)]));
    assert_eq!(all.vacant.len(), 1);
    assert_eq!((all.vacant[0].category.as_str(), all.vacant[0].amount, all.total), ("federation:XXX", 30_000, 80_000));
}

#[test]
fn s12_e01_no_year_of_birth_keeps_out_of_age_prizes() {
    let mut list = players(16);
    for p in &mut list[..3] {
        p.birth.clear();
    }
    let t = table(SplitMode::NoSplit, vec![prize("age:U15", 1, 100.0), prize("age:U15", 2, 50.0)]);
    let all = allocate(&t, &ranking(&[5.0; 16]), &list, YEAR);
    assert_eq!(all.missing_birth, 3);
    assert!(all.awards.iter().all(|a| a.player > 3));
    // No age prize, nothing to say.
    assert_eq!(allocate(&table(SplitMode::NoSplit, overall(&[1.0])), &ranking(&[5.0; 16]), &list, YEAR).missing_birth, 0);
}

#[test]
fn s12_the_printed_age_group_and_the_age_prize_count_the_same_way() {
    let born = |birth: &str| Player { birth: birth.into(), ..Player::default() };
    for (birth, group) in [("2015-01-01", "U12"), ("2015-12-31", "U12"), ("2014-01-01", "U14"), ("2014-12-31", "U14")] {
        assert_eq!(age_group(birth, YEAR), group, "{birth}");
        assert!(eligible(&format!("age:{group}"), &born(birth), YEAR), "{birth}");
    }
}

#[test]
fn s12_a_year_of_birth_is_read_from_every_way_of_writing_the_date() {
    for birth in ["2015", "2015-09-15", "15.09.2015", "15/09/2015", "2015.09.15", "20150915"] {
        assert_eq!(age_group(birth, YEAR), "U12", "{birth}");
    }
    // The spec's own example: born 2014-09-15 is U14 in 2027.
    assert_eq!(age_group("2014-09-15", YEAR), "U14");
    assert_eq!(age_group("", YEAR), "");
}

#[test]
fn s12_age_and_rating_categories_take_everyone_within_them() {
    let born = |birth: &str| Player { birth: birth.into(), sex: "f".into(), rating: Some(1700), ..Player::default() };
    // FIDE counts by the year of birth: U12 in 2027 is born 2015 or later, and
    // holds the under tens; over 50 holds the over 65s.
    assert_eq!(YEAR, 2027);
    for birth in ["2015-01-01", "2015-12-31", "2016-01-01", "2018"] {
        assert!(eligible("age:U12", &born(birth), YEAR), "{birth}");
    }
    for birth in ["2014-12-31", "2014-01-01"] {
        assert!(!eligible("age:U12", &born(birth), YEAR), "{birth}");
    }
    assert!(eligible("age:S50", &born("1950"), YEAR) && !eligible("age:S65", &born("1970"), YEAR));
    assert!(eligible("age:U12+sex:f", &born("2018"), YEAR) && !eligible("age:U12+sex:m", &born("2018"), YEAR));
    assert!(eligible("below:1800", &born(""), YEAR) && !eligible("below:1700", &born(""), YEAR));
    assert!(!eligible("below:1800", &Player::default(), YEAR));
}

fn words() -> BTreeMap<String, String> {
    [
        ("prize.overall", "总排名"), ("prize.female", "女子"), ("prize.place", "{category}第 {place}"), ("prize.places", "{category}第 {from}–{to}"),
        ("prize.final", "第 {n} 轮后（最终）"), ("prize.provisional", "第 {n} 轮后（预计）"), ("prize.noSplit", "不均分"), ("prize.mode", "分配方式：{mode}"),
        ("prize.excluded", "不参与"), ("prize.vacant", "空缺"), ("prize.remainder", "取整差额 {amount} {currency}"), ("prize.remainderYuan", "取整差额 {amount} 元"),
        ("prize.unawarded", "{name} {points} 分，{tie} {value}，低于{winner}的 {other}"), ("prize.buchholz", "Buchholz"), ("prize.splitNote", "均分：{pool} ÷ {n}"), ("prize.hortNote", "霍特制：{own} + 池 {pool}"),
        ("prize.passedLower", "{category}奖 {amount} 较低，已改发此奖"), ("prize.joiner", "；"),
        ("prize.missingBirth", "{n} 人没有出生年，未参加年龄组奖项"), ("empty.prizes", "还没有设置奖金。"),
    ].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// FX-02@R9, ranked by points and Buchholz.
fn fx02() -> Tournament {
    let mut t = fx::fx02_at(9);
    t.info.start_date = "2027-03-01".into();
    t.set_tie_breaks(vec![TieBreakSpec::new(Code::BH)]);
    t
}

fn report(t: &Tournament, list: List) -> Table {
    let mut request = Request { labels: words(), date: "2027-03-09".into(), ..Request::of(list) };
    // Every column the list has.
    request.items[0].columns = op_core::reports::columns(list).0.iter().map(|c| c.to_string()).collect();
    t.report_table(&request, &request.items[0])
}

fn column(table: &Table, key: &str) -> Vec<String> {
    let at = table.columns.iter().position(|c| c.key == key).unwrap();
    table.rows.iter().map(|row| row[at].show()).collect()
}

#[test]
fn t_c_81_the_excluded_is_marked_and_the_level_without_a_prize_are_listed() {
    let mut t = fx02();
    let before = t.standings();
    // Prizes end inside a group level on points, so that others of it go without.
    let cut = (1..before.len()).find(|&i| before[i].points == before[i + 1].points && before[i - 1].points != before[i].points).unwrap();
    let amounts: Vec<f64> = (0..=cut).map(|i| 1000.0 - 10.0 * i as f64).collect();
    let second = before[1].number;
    t.set_prizes(table(SplitMode::NoSplit, overall(&amounts)), &[second]);
    let list = report(&t, List::PrizeList);
    assert_eq!(list.subtitle, "第 9 轮后（最终） · 分配方式：不均分");
    let (names, shown, notes) = (column(&list, "name"), column(&list, "amount"), column(&list, "note"));
    let name = |i: usize| t.players[before[i].number as usize - 1].name.clone();
    // The second is shown as taking no part, and third has second's money.
    let at = names.iter().position(|n| *n == name(1)).unwrap();
    assert_eq!((notes[at].as_str(), shown[at].as_str()), ("不参与", ""));
    assert_eq!(shown[names.iter().position(|n| *n == name(2)).unwrap()], "990");
    let paid = before.iter().filter(|r| r.number != second).take(cut + 1).last().unwrap();
    let without: Vec<&Standing> = before.iter().filter(|r| r.number != second && r.points == paid.points && r.rank > paid.rank).collect();
    assert!(!without.is_empty(), "the event has someone level and unpaid");
    let winner = &t.players[paid.number as usize - 1].name;
    for row in without {
        let start = format!("{} {} 分", t.players[row.number as usize - 1].name, row.points);
        let line = list.notes.iter().find(|n| n.starts_with(&start)).unwrap_or_else(|| panic!("no line for {start}: {:?}", list.notes));
        assert!(line.contains(winner.as_str()), "{line}");
        // The values are those of the ranking table.
        if row.values[0] != paid.values[0] {
            assert!(line.contains(&format!("Buchholz {:.1}，低于{winner}的 {:.1}", row.values[0], paid.values[0])), "{line}");
        }
    }
}

#[test]
fn s12_n02_the_line_under_the_list_says_which_tie_break_and_by_how_much() {
    let mut rows = ranking(&[5.0, 5.0]);
    rows[0].values = vec![29.0];
    rows[1].values = vec![28.5];
    let all = allocate(&table(SplitMode::NoSplit, overall(&[100.0])), &rows, &players(2), YEAR);
    assert_eq!(all.unawarded.len(), 1);
    assert_eq!((all.unawarded[0].player, all.unawarded[0].winner, all.unawarded[0].tie), (2, 1, Some(0)));
    // As printed: an event where two on 5 points have exactly those values.
    let (mut t, first, next) = (1..5000).find_map(level_at_five).expect("such an event");
    t.players[first.number as usize - 1].name = "王五".into();
    t.players[next.number as usize - 1].name = "李四".into();
    t.set_prizes(table(SplitMode::NoSplit, overall(&vec![100.0; first.rank as usize])), &[]);
    let line = "李四 5 分，Buchholz 28.5，低于王五的 29.0".to_owned();
    let notes = report(&t, List::PrizeList).notes;
    assert!(notes.contains(&line), "{notes:?}");
}

/// An event with its results drawn from a seed, ranked by points and Buchholz.
fn seeded(seed: u64, rounds: u32) -> (Tournament, Vec<Standing>) {
    let mut t = Tournament::new("Harbour Open", System::Swiss, rounds);
    t.add_players(players(40)).unwrap();
    let mut r = seed;
    for round in 0..rounds as usize {
        t.pair_next_round().unwrap();
        for board in 0..t.rounds[round].boards.len() {
            r = (r * 1_103_515_245 + 12_345) % (1 << 31);
            let result = [GameResult::WhiteWins, GameResult::Draw, GameResult::BlackWins][(r >> 16) as usize % 3];
            t.set_result(round, board, Some(result)).unwrap();
        }
    }
    t.set_tie_breaks(vec![TieBreakSpec::new(Code::BH)]);
    let rows = t.standings();
    (t, rows)
}

/// Seven rounds, if two neighbours on 5 points have Buchholz 29 and 28.5.
fn level_at_five(seed: u64) -> Option<(Tournament, Standing, Standing)> {
    let (t, rows) = seeded(seed, 7);
    let pair = rows.windows(2).find(|w| w[0].points == 5.0 && w[1].points == 5.0 && w[0].values[0] == 29.0 && w[1].values[0] == 28.5)?;
    let copy = |s: &Standing| Standing { rank: s.rank, number: s.number, points: s.points, values: s.values.clone(), tied: s.tied };
    let (first, next) = (copy(&pair[0]), copy(&pair[1]));
    Some((t, first, next))
}

#[test]
fn t_c_160_the_prize_audit_adds_up_to_the_table() {
    let mut t = fx02();
    let mut prizes = overall(&[8000.0, 5000.0, 3000.0, 2000.0, 1500.0, 1001.0]);
    prizes.extend([prize("sex:f", 1, 1000.0), prize("sex:f", 2, 500.0), prize("federation:XXX", 1, 300.0)]);
    let mut set = table(SplitMode::Hort, prizes);
    set.round_to = 10.0;
    let first = t.standings()[0].number;
    t.set_prizes(set, &[first]);
    let audit = report(&t, List::PrizeAudit);
    let sum = |values: Vec<String>| values.iter().filter_map(|v| v.parse::<f64>().ok()).sum::<f64>();
    let total = 8000.0 + 5000.0 + 3000.0 + 2000.0 + 1500.0 + 1001.0 + 1000.0 + 500.0 + 300.0;
    assert!((sum(column(&audit, "amount")) - total).abs() < 1e-9);
    let vacant: f64 = column(&audit, "amount").iter().zip(column(&audit, "name"))
        .filter(|(_, name)| name == "空缺").map(|(a, _)| a.parse::<f64>().unwrap()).sum();
    let remainder = t.prize_allocation(9, YEAR).remainder as f64 / 100.0;
    assert!(vacant == 300.0 && remainder > 0.0);
    assert!((sum(column(&audit, "received")) + vacant + remainder - total).abs() < 1e-9);
    assert!(audit.notes[0].starts_with("取整差额"));
}

#[test]
fn s12_states_no_table_provisional_and_saved() {
    let mut t = fx02();
    assert_eq!(report(&t, List::PrizeList).empty.as_deref(), Some("还没有设置奖金。"));
    t.set_prizes(table(SplitMode::NoSplit, overall(&[100.0])), &[3]);
    t.rounds_planned = 11;
    assert_eq!(report(&t, List::PrizeList).subtitle, "第 9 轮后（预计） · 分配方式：不均分");
    let back = Tournament::from_json(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(back.prize_table, t.prize_table);
    assert!(back.players[2].no_prize);
    // Nothing of it is written for an event without prizes.
    let plain = serde_json::to_string(&fx02()).unwrap();
    assert!(!plain.contains("prizeTable") && !plain.contains("noPrize"));
    let request = Request { labels: words(), ..Request::of(List::PrizeList) };
    assert!(t.report(&request, Format::Json).text.starts_with('['));
}

/// Places two to four level, the first ahead of them.
fn three_level_behind_one() -> Tournament {
    (1..5000).find_map(|seed| {
        let (t, rows) = seeded(seed, 7);
        (rows[0].points > rows[1].points && rows[1].points == rows[3].points && rows[3].points > rows[4].points).then_some(t)
    }).expect("such an event")
}

#[test]
fn s12_t08_and_t04_as_the_prize_list_words_them() {
    let mut t = three_level_behind_one();
    let mut set = table(SplitMode::SplitEqual, overall(&[8000.0, 3000.0, 2000.0, 1001.0]));
    set.round_to = 0.01;
    t.set_prizes(set.clone(), &[]);
    let list = report(&t, List::PrizeList);
    assert_eq!(column(&list, "amount"), ["8000", "2000.33", "2000.33", "2000.33"]);
    assert_eq!(column(&list, "prize")[1], "总排名第 2–4");
    assert_eq!(column(&list, "note")[1], "均分：6001 ÷ 3");
    assert!(list.notes.contains(&"取整差额 0.01 元".to_owned()), "{:?}", list.notes);
    // The prize list prints on an upright sheet.
    let request = Request { labels: words(), ..Request::of(List::PrizeList) };
    assert!(t.report(&request, Format::Html).text.contains("data-orientation=\"portrait\""));
    set.split_mode = SplitMode::Hort;
    set.round_to = 1.0;
    t.set_prizes(set, &[]);
    assert_eq!(column(&report(&t, List::PrizeList), "note")[1], "霍特制：1500 + 池 1000.16");
    // The girls' prize is worth more than second overall.
    let second = t.standings()[1].number;
    t.players.iter_mut().for_each(|p| p.sex = "m".into());
    t.players[second as usize - 1].sex = "f".into();
    let mut prizes = overall(&[5000.0, 600.0]);
    prizes.push(prize("sex:f", 1, 1000.0));
    t.set_prizes(table(SplitMode::NoSplit, prizes), &[]);
    assert!(column(&report(&t, List::PrizeList), "note").contains(&"总排名奖 600 较低，已改发此奖".to_owned()));
}
