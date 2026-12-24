//! The player card, the event in numbers and the check lists (spec S06, 4 to 6).

mod fx;

use op_core::reports::{Format, Item, List, Request};
use op_core::{ByeType, GameResult, System, Tournament};

/// Four players: 1 beats 2, 3 draws 4; then 4 is away, 1 v 3 is won by forfeit.
fn small() -> Tournament {
    let mut t = Tournament::new("Small", System::Swiss, 5);
    for (name, rating, sex, federation) in [("A", Some(2000), "m", "CHN"), ("B", Some(1801), "f", "UAE"), ("C", None, "", "CHN"), ("D", Some(1500), "f", "")] {
        t.add_player(op_core::Player { sex: sex.into(), federation: federation.into(), ..op_core::Player::named(name, rating) }).unwrap();
    }
    t.pair_by_hand(&[(1, 2), (3, 4)], &[]).unwrap();
    t.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    t.set_result(0, 1, Some(GameResult::Draw)).unwrap();
    t.pair_by_hand(&[(3, 1)], &[(2, ByeType::Pairing), (4, ByeType::Zero)]).unwrap();
    t.set_result(1, 0, Some(GameResult::BlackForfeitWin)).unwrap();
    t
}

#[test]
fn s06_card_tells_each_round_of_one_player() {
    let t = small();
    let card = t.player_card(1, 2);
    assert_eq!((card.number, card.rank, card.colours.as_str()), (1, Some(1), "W-"));
    let first = &card.rows[0];
    assert_eq!((first.board, first.white, first.opponent, first.score.as_str()), (Some(1), true, Some(2), "1"));
    // One point: the pairing bye of round 2.
    assert_eq!(first.opponent_points, Some(1.0));
    assert_eq!((card.rows[1].opponent, card.rows[1].score.as_str()), (Some(3), "+"));
    let away = t.player_card(4, 2);
    assert_eq!((away.rows[1].bye, away.rows[1].opponent, away.colours.as_str()), (Some(ByeType::Zero), None, "B-"));
    assert!(t.player_card(1, 0).rows.is_empty() && t.player_card(1, 0).rank.is_none());
}

#[test]
fn s06_statistics_count_players_results_and_changes() {
    let mut t = small();
    let s = t.statistics(2, "2026-12-24");
    let of = |shares: &[op_core::stats::Share]| shares.iter().map(|s| (s.of.clone(), s.count)).collect::<Vec<_>>();
    assert_eq!((s.players, s.rated, s.average, s.highest), (4, 3, Some(1767), Some(2000)));
    assert_eq!(of(&s.sexes), [("f".into(), 2), ("m".into(), 1)]);
    assert_eq!(of(&s.federations), [("CHN".into(), 2), ("UAE".into(), 1)]);
    assert_eq!((s.games, s.white_wins, s.draws, s.black_wins, s.forfeits), (2, 1, 1, 0, 1));
    assert_eq!((s.rounds[0].boards, s.rounds[0].done), (2, 2));
    t.set_result(1, 0, None).unwrap();
    assert_eq!(t.statistics(2, "").rounds[1].done, 0);
    assert_eq!(t.statistics(1, "").forfeits, 0);
}

#[test]
fn s06_check_lists_show_what_is_missing_and_who_sits_out() {
    let mut t = small();
    t.set_result(1, 0, None).unwrap();
    let rows = |list: List, group: &str| {
        let mut request = Request::of(list);
        request.items[0] = Item { round: 2, group: group.into(), ..Item::new(list) };
        let tables: serde_json::Value = serde_json::from_str(&t.report(&request, Format::Json).text).unwrap();
        tables[0]["rows"].as_array().unwrap().len()
    };
    assert_eq!(rows(List::MissingResults, ""), 1);
    assert_eq!(rows(List::ResultCheck, ""), 1);
    assert_eq!(rows(List::RoundStatus, ""), 2);
    // One player's card, as the card on the screen prints it.
    assert_eq!(rows(List::PlayerCards, "player:1"), 2);
}
