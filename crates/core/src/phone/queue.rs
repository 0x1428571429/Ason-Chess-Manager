//! The queue the arbiter works through (S28 4): one line a game.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Report, Side, Source, Status};
use crate::{Error, GameResult, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Both players say the same.
    Agreed,
    /// One player has spoken.
    OneSide,
    /// The reports do not say the same.
    Disagree,
    /// Another result is recorded already.
    Conflict,
    Deputy,
    Board,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub round: u32,
    pub board: u32,
    pub number: u32,
    pub white: u32,
    pub black: u32,
    pub kind: Kind,
    /// The side of the only player heard from.
    pub side: Option<Side>,
    /// What all the reports say, when they say one thing.
    pub result: Option<GameResult>,
    pub recorded: Option<GameResult>,
    pub recorded_at: Option<u64>,
    pub reports: Vec<Report>,
    pub held: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Action {
    /// Takes what the reports say, or what the arbiter keys in instead.
    Accept { round: u32, board: u32, result: Option<GameResult> },
    Reject { round: u32, board: u32 },
    Hold { round: u32, board: u32, held: bool },
    /// Everything both players agree on, or everything without a conflict.
    AcceptAll { agreed: bool },
}

impl Tournament {
    /// Oldest first, those put aside last. A report that says what the board
    /// already says is not listed (S28 4).
    pub fn phone_queue(&self) -> Vec<Row> {
        let mut games: BTreeMap<(u32, u32), Vec<&Report>> = BTreeMap::new();
        for report in self.phone.reports.iter().filter(|r| r.status == Status::Pending) {
            if self.game_at(report.round, report.board).is_some_and(|g| report.of(report.round, report.board, g) && g.result != Some(report.result)) {
                games.entry((report.round, report.board)).or_default().push(report);
            }
        }
        let mut rows: Vec<Row> = games
            .into_iter()
            .filter_map(|((round, board), mut reports)| {
                let game = self.game_at(round, board)?;
                reports.sort_by_key(|r| (r.at, r.id));
                let first = reports.first()?.result;
                let result = reports.iter().all(|r| r.result == first).then_some(first);
                let said = |side| reports.iter().any(|r| r.source == Source::Player && r.side == Some(side));
                let kind = match (game.result, result) {
                    (Some(_), _) => Kind::Conflict,
                    (None, None) => Kind::Disagree,
                    _ if said(Side::White) && said(Side::Black) => Kind::Agreed,
                    _ if said(Side::White) || said(Side::Black) => Kind::OneSide,
                    _ if reports.iter().any(|r| r.source == Source::Deputy) => Kind::Deputy,
                    _ => Kind::Board,
                };
                let side = (kind == Kind::OneSide).then(|| if said(Side::White) { Side::White } else { Side::Black });
                Some(Row {
                    round,
                    board,
                    number: self.rounds[round as usize - 1].board_number(board as usize),
                    white: game.white,
                    black: game.black,
                    kind,
                    side,
                    result,
                    recorded: game.result,
                    recorded_at: self.phone.entered.get(&format!("{round}.{board}")).copied(),
                    held: reports.iter().any(|r| r.held),
                    reports: reports.into_iter().cloned().collect(),
                })
            })
            .collect();
        rows.sort_by_key(|row| (row.held, row.reports[0].at, row.reports[0].id));
        rows
    }

    pub fn phone_held(&self) -> usize {
        self.phone_queue().iter().filter(|r| r.held).count()
    }

    /// One action is one step to undo.
    pub fn phone_act(&mut self, action: Action) -> Result<(), Error> {
        match action {
            Action::Accept { round, board, result } => {
                let row = self.phone_row(round, board)?;
                let result = result.or(row.result).ok_or(Error::NeedsCheck)?;
                self.take(round, board, result)
            }
            Action::Reject { round, board } => {
                self.phone_row(round, board)?;
                self.each_pending(round, board, |r| r.status = Status::Rejected);
                Ok(())
            }
            Action::Hold { round, board, held } => {
                self.phone_row(round, board)?;
                self.each_pending(round, board, |r| r.held = held);
                Ok(())
            }
            Action::AcceptAll { agreed } => {
                let take: Vec<(u32, u32, GameResult)> = self
                    .phone_queue()
                    .into_iter()
                    .filter(|r| !r.held && if agreed { r.kind == Kind::Agreed } else { !matches!(r.kind, Kind::Conflict | Kind::Disagree) })
                    .filter_map(|r| Some((r.round, r.board, r.result?)))
                    .collect();
                take.into_iter().try_for_each(|(round, board, result)| self.take(round, board, result))
            }
        }
    }

    fn phone_row(&self, round: u32, board: u32) -> Result<Row, Error> {
        self.phone_queue().into_iter().find(|r| r.round == round && r.board == board).ok_or(Error::NoSuchEntry)
    }

    fn each_pending(&mut self, round: u32, board: u32, change: impl Fn(&mut Report)) {
        let Some(game) = self.game_at(round, board).cloned() else { return };
        self.phone.reports.iter_mut().filter(|r| r.status == Status::Pending && r.of(round, board, &game)).for_each(change);
    }

    /// The arbiter's word: the same as typing the result at the computer.
    fn take(&mut self, round: u32, board: u32, result: GameResult) -> Result<(), Error> {
        self.set_result(round as usize - 1, board as usize, Some(result))?;
        self.each_pending(round, board, |r| r.status = if r.result == result { Status::Accepted } else { Status::Rejected });
        Ok(())
    }
}
