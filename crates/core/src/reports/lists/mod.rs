//! What each list says.

mod ages;
mod columns;
mod context;
mod cross;
mod ranked;
mod results;
mod round;
mod summaries;

pub use ages::{age_group, groups, Reference};
pub(crate) use ages::{age_in, birth_year, year_of};
pub use columns::{columns, MISSING_COLUMNS};
pub(in crate::reports) use context::Context;
pub(crate) use ranked::performances;
pub use ranked::{notes, tie_names};
pub(crate) use results::side;
pub use results::written;

use super::{Cell, Group, Item, List, Request, Table};
use crate::Tournament;

use context::player_row;
use cross::{cross, player_cards};
use ranked::{ranking, standings};
use round::{by_name, check, games, sitting_out, slips};
use summaries::{club_standings, statistics};

pub(in crate::reports) fn table(t: &Tournament, r: &Request, item: &Item) -> Table {
    let year = year_of(t, r);
    let round = if item.round > 0 { item.round } else { latest(t, item.list) };
    let c = Context { t, r, item, year, round };
    let mut table = c.table();
    match item.list {
        List::StartingList | List::Alphabetical | List::SignIn => {
            let numbers = if item.list == List::Alphabetical { c.by_name() } else { (1..=t.players.len() as u32).collect() };
            table.rows = numbers.into_iter().filter(|&n| c.shown(n)).map(|n| player_row(&c, &table.columns, n)).collect();
        }
        List::Federations | List::Clubs => {
            let of = |n: u32| if item.list == List::Federations { c.player(n).federation.clone() } else { c.player(n).club.clone() };
            let mut numbers: Vec<u32> = (1..=t.players.len() as u32).filter(|&n| !of(n).is_empty() && c.shown(n)).collect();
            numbers.sort_by_key(|&n| (of(n), n));
            for (i, &n) in numbers.iter().enumerate() {
                if i == 0 || of(numbers[i - 1]) != of(n) {
                    table.groups.push(Group { title: of(n), start: i });
                }
                table.rows.push(player_row(&c, &table.columns, n));
            }
        }
        List::Pairings | List::Results | List::Scoresheets | List::TableTents | List::GameCards | List::ResultCheck
        | List::MissingResults => return games(&c, table),
        List::AlphaPairings => return by_name(&c, table),
        List::RoundStatus => return sitting_out(&c, table),
        List::Standings => return standings(&c, table),
        List::CrossTable => return cross(&c, table),
        List::PlayerCards => player_cards(&c, &mut table),
        List::ClubStandings => club_standings(&c, &mut table),
        List::Statistics => statistics(&c, &mut table),
        List::Certificates => {
            table.rows = ranking(&c).iter().map(|(rank, row)| {
                table.columns.iter().map(|col| match col.key.as_str() {
                    "rank" => Cell::number(*rank),
                    "points" => Cell::number(row.points),
                    key => c.player_cell(key, row.number).unwrap_or(Cell::text("")),
                }).collect()
            }).collect();
        }
        List::ResultSlips => return slips(&c, table),
        List::PairingCheck => return check(&c, table),
        List::PrizeList => return super::prizes::list(&c, table),
        List::PrizeAudit => return super::prizes::audit(&c, table),
    }
    if table.rows.is_empty() {
        return c.nothing(table, "empty.players");
    }
    table
}

/// Pairing lists show the latest round; rankings the last one with every result.
fn latest(t: &Tournament, list: List) -> u32 {
    let ranked = matches!(list, List::Standings | List::CrossTable | List::Certificates | List::ClubStandings | List::PlayerCards | List::Statistics | List::PrizeList | List::PrizeAudit);
    let finished = t.rounds.iter().filter(|r| r.boards.iter().all(|b| b.result.is_some())).count();
    (if ranked && finished > 0 { finished } else { t.rounds.len() }) as u32
}
