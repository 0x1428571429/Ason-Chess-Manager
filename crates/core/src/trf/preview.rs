//! What the import window shows before a report is taken in.

use serde::Serialize;

use super::{read, Points, TrfError, Warning};
use crate::{Score, Scoring};

/// What the import window shows before anything is taken in.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub version: &'static str,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub players: usize,
    pub rounds: usize,
    pub scoring: Scoring,
    pub pab: Score,
    pub scoring_unknown: bool,
    pub head: Vec<PreviewRow>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize)]
pub struct PreviewRow {
    pub number: usize,
    pub name: String,
    pub rating: Option<u32>,
    pub federation: String,
    pub points: f64,
}

pub fn preview(text: &str, told: Option<Points>) -> Result<Preview, TrfError> {
    let report = read(text, told)?;
    let t = report.tournament;
    let head = (1..)
        .zip(t.players.iter().zip(t.round_points()))
        .take(20)
        .map(|(number, (p, points))| PreviewRow { number, name: p.name.clone(), rating: p.rating, federation: p.federation.clone(), points: points.iter().sum() })
        .collect();
    Ok(Preview {
        version: report.version,
        name: t.name.clone(),
        start_date: t.info.start_date.clone(),
        end_date: t.info.end_date.clone(),
        players: t.players.len(),
        rounds: t.rounds.len(),
        scoring: t.scoring,
        pab: t.bye_rules.pab_points,
        scoring_unknown: report.scoring_unknown,
        head,
        warnings: report.warnings,
    })
}
