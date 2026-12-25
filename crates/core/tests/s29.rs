//! S29: what the hall's screen may show.

use op_core::{
    screen::Options,
    GameResult, Player, System, Tournament,
};

fn event(names: &[&str]) -> Tournament {
    let mut t = Tournament::new("Open", System::Swiss, 3);
    let players = names.iter().zip(0..).map(|(name, i)| {
        let mut p = Player::named(name, Some(2000 - i));
        (p.birth, p.club, p.contact) = ("2015-03-04".into(), "North Club".into(), "secret@example.com".into());
        p
    });
    t.add_players(players.collect()).unwrap();
    t.pair_next_round().unwrap();
    t
}

fn published() -> Tournament {
    let mut t = event(&["Ada", "Boris", "Cleo", "Dan", "Eve", "Finn", "Gus", "Hana"]);
    t.publish_round(1).unwrap();
    t
}

#[test]
fn s29_t01_an_unpublished_round_is_not_on_the_screen() {
    let mut t = event(&["Ada", "Boris", "Cleo", "Dan"]);
    let data = t.screen_data(&Options::default());
    assert_eq!((data.round, data.coming, data.games.len(), data.seats.len()), (None, Some(1), 0, 0));
    t.publish_round(1).unwrap();
    let data = t.screen_data(&Options::default());
    assert_eq!((data.round, data.coming, data.games.len()), (Some(1), None, 2));
    for board in 0..2 {
        t.set_result(0, board, Some(GameResult::Draw)).unwrap();
    }
    t.pair_next_round().unwrap();
    let data = t.screen_data(&Options::default());
    assert_eq!((data.coming, data.games.len(), data.standings.len()), (Some(2), 0, 4));
}

#[test]
fn s29_t03_names_are_filed_by_pinyin() {
    let mut t = event(&["张伟明", "Baker", "王小鱼", "阿诺", "Young", "李雷"]);
    t.publish_round(1).unwrap();
    let names: Vec<String> = t.screen_data(&Options::default()).seats.into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["阿诺", "Baker", "李雷", "王小鱼", "Young", "张伟明"]);
}

#[test]
fn t_c_115_hidden_columns_are_not_sent_and_contacts_never() {
    let t = published();
    let all = serde_json::to_string(&t.screen_data(&Options::default())).unwrap();
    assert!(all.contains("North Club") && !all.contains("secret@") && !all.contains("2015-03"));
    let bare = t.screen_data(&Options { hide: vec!["rating".into(), "unit".into()] });
    assert!(bare.games.iter().all(|g| g.white.rating.is_none() && g.black.unit.is_none()));
    assert!(!serde_json::to_string(&bare).unwrap().contains("North Club"));
}

fn file(t: &Tournament, board: usize, result: &str) -> String {
    let game = &t.rounds[0].boards[board];
    let name = |n: u32| &t.players[n as usize - 1].name;
    format!(
        "[White \"{}\"]\n[Black \"{}\"]\n[Result \"{result}\"]\n\n1. e4 {{[%clk 1:29:50]}} e5 {{[%clk 1:29:40]}} 2. Nf3 {{[%clk 1:29:30]}} {result}\n",
        name(game.white),
        name(game.black)
    )
}

#[test]
fn s29_t06_a_finished_electronic_board_game_only_joins_the_queue() {
    let mut t = published();
    let live = t.live_boards(&file(&t, 0, "1-0"), &[1]);
    assert_eq!((live[0].last_move.as_deref(), live[0].white_clock.as_deref(), live[0].black_clock.as_deref()), (Some("2. Nf3"), Some("1:29:30"), Some("1:29:40")));
    assert_eq!(t.live_report(&live, 1), 1);
    assert_eq!(t.live_report(&live, 2), 0);
    assert_eq!((t.rounds[0].boards[0].result, t.phone_queue().len()), (None, 1));
}

#[test]
fn t_c_116_only_the_chosen_tables_are_live_and_keep_their_address() {
    let t = published();
    let games: String = (0..4).map(|b| file(&t, b, "*") + "\n").collect();
    let live = t.live_boards(&games, &[1, 2, 3]);
    assert_eq!(live.iter().map(|b| b.board).collect::<Vec<_>>(), [1, 2, 3]);
    let lost = t.live_boards("", &[1, 2, 3]);
    assert!(lost.iter().all(|b| !b.found));
    let back = t.live_boards(&games, &[1, 2, 3]);
    assert_eq!(lost.iter().map(|b| &b.id).collect::<Vec<_>>(), back.iter().map(|b| &b.id).collect::<Vec<_>>());
    assert_eq!(live, back);
}
