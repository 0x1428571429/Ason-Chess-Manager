//! What the publish service tells the followers of a player. The service is not
//! this program; this is the rule it has to keep, in Chinese as the spec words it.

use std::collections::BTreeMap;

use serde_json::Value;

use super::snapshot::{Game, Snapshot};

/// At most this many messages for one player in one round.
const PER_ROUND: u32 = 3;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Push {
    pub player: u32,
    pub round: u32,
    pub text: String,
}

fn score(result: &Value) -> &'static str {
    match result.as_str().unwrap_or_default() {
        "whiteWins" | "whiteWinUnrated" => "1-0",
        "blackWins" | "blackWinUnrated" => "0-1",
        "draw" | "drawUnrated" => "½-½",
        "whiteForfeitWin" => "+/-",
        "blackForfeitWin" => "-/+",
        "doubleForfeit" => "-/-",
        "halfZero" => "½-0",
        "zeroHalf" => "0-½",
        "zeroZero" => "0-0",
        "adjourned" => "*",
        _ => "",
    }
}

fn outcome(result: &Value, white: bool) -> Option<&'static str> {
    Some(match score(result) {
        "½-½" => "和了",
        "1-0" | "+/-" => if white { "赢了" } else { "输给了" },
        "0-1" | "-/+" => if white { "输给了" } else { "赢了" },
        _ => return None,
    })
}

fn name(s: &Snapshot, number: u32) -> &str {
    s.players.get(number as usize - 1).map_or("", |p| p.name.as_str())
}

fn game(s: &Snapshot, round: u32, player: u32) -> Option<&Game> {
    s.rounds.iter().find(|r| r.round == round)?.games.iter().find(|g| g.white == player || g.black == player)
}

/// The messages `next` brings over what was there before. `sent` counts them by
/// player and round, and keeps counting from one publication to the next.
pub fn pushes(before: Option<&Snapshot>, next: &Snapshot, follows: &[u32], sent: &mut BTreeMap<(u32, u32), u32>) -> Vec<Push> {
    let mut made = Vec::new();
    let mut tell = |player: u32, round: u32, text: String| {
        let count = sent.entry((player, round)).or_default();
        if *count < PER_ROUND {
            *count += 1;
            made.push(Push { player, round, text });
        }
    };
    for &player in follows {
        for round in &next.rounds {
            let Some(now) = game(next, round.round, player) else { continue };
            let was = before.and_then(|b| game(b, round.round, player));
            let white = now.white == player;
            let opponent = if white { now.black } else { now.white };
            let repaired = was.is_none_or(|w| (w.white, w.black) != (now.white, now.black));
            if repaired {
                let rating = next.players.get(opponent as usize - 1).and_then(|p| p.rating).map_or(String::new(), |r| format!("（{r}）"));
                let colour = if white { "白" } else { "黑" };
                tell(player, round.round, format!("{} 第 {} 轮：第 {} 台执{colour}，对手 {}{rating}", name(next, player), round.round, now.board, name(next, opponent)));
            }
            let old = was.filter(|_| !repaired).map_or(Value::Null, |w| w.result.clone());
            if now.result != old {
                if old.is_null() {
                    if let Some(how) = outcome(&now.result, white) {
                        tell(player, round.round, format!("{} 第 {} 轮 {how} {}", name(next, player), round.round, name(next, opponent)));
                    }
                } else if !now.result.is_null() {
                    let text = format!(
                        "第 {} 轮成绩已更正：{} 对 {} 由 {} 改为 {}",
                        round.round, name(next, now.white), name(next, now.black), score(&old), score(&now.result)
                    );
                    tell(player, round.round, text);
                }
            }
        }
        if next.status.finished && !before.is_some_and(|b| b.status.finished) {
            if let Some(place) = next.standings.last().and_then(|t| t.places.iter().find(|p| p.number == player)) {
                let text = format!("{}已结束，{} 第 {} 名，{} 分", next.info.title, name(next, player), place.rank, place.points);
                tell(player, next.status.round, text);
            }
        }
    }
    made
}
