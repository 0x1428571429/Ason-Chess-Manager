//! S13: the paper of a team event. Teams and players are invented.

use op_core::reports::{Format, List, Request};
use op_core::team::TeamChange;
use op_core::{Player, System, Tournament};

fn event(teams: usize) -> Tournament {
    let mut t = Tournament::new("B15", System::Swiss, 3);
    t.change_teams(TeamChange::Enable { boards: 4 }).unwrap();
    for team in 0..teams {
        t.change_teams(TeamChange::AddTeam {
            name: format!("Team {team:02}"),
            players: (0..4).map(|board| Player { rating: Some(2400 - 50 * team as u32 - board), ..Player::named(&format!("P{team:02}-{board}"), None) }).collect(),
        }).unwrap();
    }
    t.pair_next_round().unwrap();
    t
}

/// Each page's rows, as the team of each row's white player.
fn pages(t: &Tournament, rows: u32) -> Vec<Vec<(String, String)>> {
    let mut request = Request::of(List::Pairings);
    request.items[0].round = 1;
    request.items[0].layout.rows_per_page = rows;
    let out = t.report(&request, Format::Html).text;
    out.split("<section").skip(1).map(|page| {
        let names: Vec<String> = page.split(">P").skip(1).map(|rest| rest[..2].to_owned()).collect();
        names.chunks(2).map(|pair| (pair[0].clone(), pair[1].clone())).collect()
    }).collect()
}

#[test]
fn s13_n18_the_four_boards_of_a_team_match_are_on_one_page() {
    let t = event(10);
    // 20 boards in five matches; six lines a column would split the second.
    for rows in [6, 7, 9, 11] {
        let pages = pages(&t, rows);
        assert!(pages.len() > 2, "{rows}: {}", pages.len());
        assert_eq!(pages.iter().map(Vec::len).sum::<usize>(), 20, "{rows}");
        for page in &pages {
            for (white, black) in page {
                let of_match = |(w, b): &&(String, String)| (w, b) == (white, black) || (w, b) == (black, white);
                assert_eq!(page.iter().filter(of_match).count(), 4, "{rows} lines: {white} v {black} is split: {pages:?}");
            }
        }
    }
}
