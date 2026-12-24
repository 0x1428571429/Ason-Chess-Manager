//! Putting the players in order: each tie-break in turn, direct encounter and
//! lots.

use op_pairing::Round as Played;

use super::table::Table;
use super::{Code, Standing, TieBreakSpec};
use crate::{GameResult, System, Tournament};

impl Table<'_> {

    pub(super) fn standings(&self) -> Vec<Standing> {
        let tournament = self.tournament;
        let order = tournament.tie_break_list();
        // Worked out once for everyone who needs it.
        let drawn = order.iter().any(|s| s.code == Code::FB).then(|| drawn_last_round(tournament)).flatten();
        let fore = drawn.as_ref().map(Table::new);
        let mut rows: Vec<Standing> = (0..tournament.players.len())
            .filter(|&i| !tournament.struck_out(i as u32 + 1) && !tournament.not_yet_in(i))
            .map(|i| Standing {
                rank: 0,
                number: i as u32 + 1,
                // A sum of nothing is -0.0, which paper would show as such.
                points: self.points[i] + 0.0,
                values: order
                    .iter()
                    .map(|&spec| match &fore {
                        Some(fore) if spec.code == Code::FB => fore.value(i, spec),
                        _ => self.value(i, spec),
                    })
                    .map(|v| v + 0.0)
                    .collect(),
                tied: false,
            })
            .collect();
        // Matches of a double Swiss, or the stage of a knockout, come first.
        let matches = tournament.ranked_first();
        let mp = |row: &Standing| matches.get(row.number as usize - 1).copied().unwrap_or(0);
        rows.sort_by(|a, b| mp(b).cmp(&mp(a)).then(b.points.total_cmp(&a.points)).then(a.number.cmp(&b.number)));
        // The groups of positions in `rows` still level, in place order.
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for i in 0..rows.len() {
            match groups.last_mut() {
                Some(g) if rows[g[0]].points == rows[i].points && mp(&rows[g[0]]) == mp(&rows[i]) => g.push(i),
                _ => groups.push(vec![i]),
            }
        }
        let mut done = Vec::new();
        for group in groups {
            self.separate(&mut rows, group, &order, 0, &mut done);
        }
        let mut ranked = Vec::with_capacity(rows.len());
        let mut rows: Vec<Option<Standing>> = rows.into_iter().map(Some).collect();
        for group in done {
            let mut group: Vec<Standing> = group.into_iter().filter_map(|i| rows[i].take()).collect();
            let first = ranked.len() as u32 + 1;
            let mut tied = group.len() > 1;
            if tied && !tournament.ranking.shared_places {
                // A lot holds for the players and the round it was drawn for.
                let drawn = tournament.lots.as_ref().filter(|lots| lots.round == tournament.finished_rounds()).and_then(|lots| {
                    lots.groups.iter().find(|g| g.len() == group.len() && group.iter().all(|s| g.contains(&s.number)))
                });
                if let Some(drawn) = drawn {
                    group.sort_by_key(|s| drawn.iter().position(|&n| n == s.number));
                    tied = false;
                }
            }
            for mut row in group {
                let place = ranked.len() as u32 + 1;
                row.rank = if tied && tournament.ranking.shared_places { first } else { place };
                row.tied = tied && !tournament.ranking.shared_places;
                ranked.push(row);
            }
        }
        ranked
    }

    /// Article 4.2: each tie-break in turn, within each group still level.
    fn separate(
        &self,
        rows: &mut [Standing],
        mut group: Vec<usize>,
        order: &[TieBreakSpec],
        k: usize,
        done: &mut Vec<Vec<usize>>,
    ) {
        if group.len() < 2 || k == order.len() {
            group.sort_by_key(|&i| rows[i].number);
            done.push(group);
            return;
        }
        let spec = order[k];
        if spec.code == Code::DE {
            match self.direct_encounter(rows, &group, k, spec.forfeits) {
                // Art. 6.2: a smaller tied set starts the direct encounter over.
                Some(parts) => parts.into_iter().for_each(|p| self.separate(rows, p, order, k, done)),
                None => self.separate(rows, group, order, k + 1, done),
            }
            return;
        }
        let ascending = match spec.code {
            Code::TPN => !spec.reverse,
            Code::RTNG => spec.reverse,
            Code::MANUAL | Code::BC => true,
            _ => false,
        };
        group.sort_by(|&a, &b| {
            let by_value = rows[a].values[k].total_cmp(&rows[b].values[k]);
            if ascending { by_value } else { by_value.reverse() }.then(rows[a].number.cmp(&rows[b].number))
        });
        let mut start = 0;
        for i in 1..=group.len() {
            if i == group.len() || rows[group[i]].values[k] != rows[group[start]].values[k] {
                self.separate(rows, group[start..i].to_vec(), order, k + 1, done);
                start = i;
            }
        }
    }

    /// Article 6: the points scored among the tied players. `None` when that
    /// separates nobody.
    fn direct_encounter(
        &self,
        rows: &mut [Standing],
        group: &[usize],
        k: usize,
        forfeits: bool,
    ) -> Option<Vec<Vec<usize>>> {
        let count_forfeits = forfeits || self.round_robin();
        let members: Vec<usize> = group.iter().map(|&i| rows[i].number as usize - 1).collect();
        let mut scores = vec![0.0; members.len()];
        let mut missing = vec![0u32; members.len()];
        for (m, &i) in members.iter().enumerate() {
            for &other in members.iter().filter(|&&o| o != i) {
                let games: Vec<f64> = self.histories[i]
                    .iter()
                    .filter_map(|r| match *r {
                        Played::Game { opponent, forfeit, .. }
                            if opponent as usize - 1 == other && (!forfeit || count_forfeits) =>
                        {
                            Some(self.score(r))
                        }
                        _ => None,
                    })
                    .collect();
                if games.is_empty() {
                    missing[m] += 1;
                } else {
                    // Art. 6.1.2: repeated meetings count as their average.
                    scores[m] += games.iter().sum::<f64>() / games.len() as f64;
                }
            }
        }
        let all_met = missing.iter().all(|&n| n == 0);
        // Art. 6.3: first whatever the games not played would have brought.
        let win = f64::from(self.tournament.scoring.win) / 2.0;
        let leader = (!all_met && !self.round_robin())
            .then(|| {
                (0..members.len()).find(|&a| {
                    (0..members.len())
                        .all(|b| a == b || scores[a] > scores[b] + f64::from(missing[b]) * win)
                })
            })
            .flatten();
        if !all_met && leader.is_none() {
            return None;
        }
        for (m, &i) in group.iter().enumerate() {
            rows[i].values[k] = scores[m];
        }
        if let Some(a) = leader {
            let rest: Vec<usize> = group.iter().copied().filter(|&i| i != group[a]).collect();
            return Some(vec![vec![group[a]], rest]);
        }
        let mut sorted: Vec<usize> = (0..group.len()).collect();
        sorted.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        let mut parts: Vec<Vec<usize>> = Vec::new();
        let mut last = f64::NAN;
        for m in sorted {
            if scores[m] != last {
                parts.push(Vec::new());
                last = scores[m];
            }
            parts.last_mut().expect("just pushed").push(group[m]);
        }
        (parts.len() > 1).then_some(parts)
    }
}

/// Article 8.3: the tournament with every paired game of its last round drawn,
/// once that round is paired.
pub(super) fn drawn_last_round(t: &Tournament) -> Option<Tournament> {
    let last = t.rounds_planned as usize;
    if t.system == System::RoundRobin || last == 0 || t.rounds.len() < last {
        return None;
    }
    let mut drawn = t.clone();
    drawn.rounds.truncate(last);
    for board in &mut drawn.rounds[last - 1].boards {
        board.result = Some(GameResult::Draw);
    }
    Some(drawn)
}
