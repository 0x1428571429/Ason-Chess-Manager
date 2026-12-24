//! Team records of a TRF report: `013`, the name in columns 5 to 36 and then
//! the starting numbers in board order, five columns each.

use std::fmt::Write as _;

use crate::Tournament;

use super::{Team, TeamEvent, TeamRules};

impl Tournament {
    pub(crate) fn write_trf_teams(&self, out: &mut String) {
        for team in self.teams.iter().flat_map(|e| &e.teams) {
            let name: String = team.name.chars().filter(|c| !c.is_control()).take(32).collect();
            let _ = write!(out, "013 {name:<32}");
            for number in &team.members {
                let _ = write!(out, "{number:>4} ");
            }
            out.truncate(out.trim_end_matches(' ').len());
            out.push('\n');
        }
    }

    /// Takes the teams of a report read in. The pairings stay individual
    /// games: a TRF does not say which of them made a match.
    pub(crate) fn read_trf_teams(&mut self, lines: &[String]) {
        let teams: Vec<Team> = lines
            .iter()
            .map(|line| {
                let chars: Vec<char> = line.chars().collect();
                let part = |from: usize, to: usize| chars.get(from..to.min(chars.len())).map_or_else(String::new, |c| c.iter().collect::<String>());
                let numbers = part(36, chars.len()).split_whitespace().filter_map(|n| n.parse().ok()).filter(|&n| n >= 1 && n as usize <= self.players.len()).collect();
                Team { name: part(4, 36).trim().to_owned(), members: numbers, ..Team::default() }
            })
            .collect();
        if teams.is_empty() {
            return;
        }
        let boards = teams.iter().map(|t| t.members.len()).min().unwrap_or(4).clamp(1, 4) as u32;
        self.teams = Some(Box::new(TeamEvent { rules: TeamRules { boards, ..TeamRules::default() }, teams, ..TeamEvent::default() }));
    }
}
