//! Handing a report in: what has to be put right first, and taking players and
//! whole events from one.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{is_latin, read, reported_name, Version, NAME_WIDTH};
use crate::{latin_name, ByeType, Error, GameResult, Player, Round, System, Tournament};

/// What stands between an event and its report.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrfCheck {
    /// Players with no Latin spelling. Nothing is written while there is one.
    pub missing_latin: Vec<String>,
    /// Round and table (from 1) of a game still adjourned. Blocks too.
    pub adjourned: Option<(u32, u32)>,
    /// The first round with games still without a result, and how many.
    pub unfinished: Option<(u32, u32)>,
    pub no_arbiter_id: bool,
    pub no_federation: u32,
    /// Names too long for the report's column.
    pub truncated: Vec<String>,
    /// A round that does not read back as it is kept. Blocks.
    pub mismatch: Option<u32>,
}

impl Tournament {
    /// The report the pairing engine and its checker read: what the games
    /// say, with fields as they were typed.
    pub fn trf(&self) -> String {
        self.write_trf(Version::Trf16, false)
    }

    /// The report to hand in: the rounds up to `upto`, or all that are paired.
    pub fn trf_report(&self, version: Version, upto: Option<u32>) -> Result<String, Error> {
        let mut event = self.clone();
        if let Some(upto) = upto {
            event.rounds.truncate(upto as usize);
        }
        if event.adjourned() {
            return Err(Error::Adjourned);
        }
        if event.players.iter().any(|p| !is_latin(reported_name(p))) {
            return Err(Error::NotLatin);
        }
        let text = event.write_trf(version, true);
        if event.read_back(&text).is_some() {
            return Err(Error::ReportMismatch);
        }
        Ok(text.replace('\n', "\r\n"))
    }

    /// Reads the report with our own importer and compares it round by round.
    /// The first round that differs.
    fn read_back(&self, text: &str) -> Option<u32> {
        let Ok(back) = read(text, None) else { return Some(1) };
        let back = back.tournament;
        if back.players.len() != self.players.len() {
            return Some(1);
        }
        for (r, round) in self.rounds.iter().enumerate() {
            let number = r as u32 + 1;
            // Players of a game without a result have nothing written for it.
            let open: BTreeSet<u32> = self.rounds[..=r]
                .iter()
                .flat_map(|x| &x.boards)
                .filter(|b| b.result.is_none())
                .flat_map(|b| [b.white, b.black])
                .collect();
            let games = |x: &Round| -> BTreeSet<(u32, u32, Option<String>)> {
                x.boards
                    .iter()
                    .filter(|b| !open.contains(&b.white) && !open.contains(&b.black))
                    .map(|b| (b.white, b.black, b.result.map(|r| format!("{r:?}"))))
                    .collect()
            };
            // A round robin's free round has no worth, so it is written as none.
            let byes = |x: &Round| -> BTreeSet<(u32, u8)> {
                let kind = |k: ByeType| if self.system == System::RoundRobin { 0 } else { k as u8 };
                x.byes.iter().filter(|b| !open.contains(&b.player)).map(|b| (b.player, kind(b.kind))).collect()
            };
            let mine = (games(round), byes(round));
            match back.rounds.get(r) {
                Some(theirs) if (games(theirs), byes(theirs)) == mine => {}
                None if mine.0.is_empty() && mine.1.is_empty() => {}
                _ => return Some(number),
            }
        }
        None
    }

    pub fn trf_check(&self) -> TrfCheck {
        let games = |round: &Round, wanted: Option<GameResult>| round.boards.iter().enumerate().filter(move |(_, b)| b.result == wanted).map(|(i, _)| i).collect::<Vec<_>>();
        let rounds = (1u32..).zip(&self.rounds);
        let mut check = TrfCheck {
            missing_latin: self.players.iter().filter(|p| !is_latin(reported_name(p))).map(|p| p.name.clone()).collect(),
            adjourned: rounds
                .clone()
                .find_map(|(n, r)| games(r, Some(GameResult::Adjourned)).first().map(|&i| (n, r.board_number(i)))),
            unfinished: rounds.clone().find_map(|(n, r)| Some((n, games(r, None).len() as u32)).filter(|x| x.1 > 0)),
            no_arbiter_id: self.info.arbiter_fide_id.trim().is_empty(),
            no_federation: self.players.iter().filter(|p| p.federation.trim().is_empty()).count() as u32,
            truncated: self.players.iter().map(reported_name).filter(|n| n.chars().count() > NAME_WIDTH).map(str::to_owned).collect(),
            mismatch: None,
        };
        if check.missing_latin.is_empty() && check.adjourned.is_none() {
            check.mismatch = [Version::Trf16, Version::Trf26].into_iter().find_map(|v| self.read_back(&self.write_trf(v, true)));
        }
        check
    }

    /// Spells out the Chinese names that have no Latin spelling yet.
    pub fn generate_latin(&mut self) {
        for p in &mut self.players {
            if !is_latin(reported_name(p)) {
                if let Some(latin) = latin_name(&p.name) {
                    p.latin_name = latin;
                }
            }
        }
    }

    /// Reads a TRF report, so an event run elsewhere can be carried on here.
    /// Board order within a round is rebuilt from the starting numbers unless
    /// the report notes it.
    pub fn from_trf(text: &str) -> Result<Self, Error> {
        read(text, None).map(|r| r.tournament).map_err(|_| Error::BadFile)
    }

    /// Only the players of a report, added to this event. Those whose FIDE ID
    /// is here already are left out; nothing else is touched.
    pub fn add_trf_players(&mut self, text: &str) -> Result<(), Error> {
        let report = read(text, None).map_err(|_| Error::BadFile)?;
        let mut known: BTreeSet<u64> = self.players.iter().filter_map(|p| p.fide_id).collect();
        let new = report
            .tournament
            .players
            .into_iter()
            .filter(|p| p.fide_id.is_none_or(|id| known.insert(id)))
            .map(|p| Player { withdrawn_from_round: None, requested: BTreeMap::new(), entered_at_round: 0, ..p })
            .collect();
        self.add_players(new)
    }
}
