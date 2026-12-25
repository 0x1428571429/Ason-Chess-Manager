//! S22: a national federation's rating service. Reports come in as TRF files,
//! a rating officer accepts or returns them, and a period is computed, then
//! published and locked. The whole state is one [`Book`] the caller keeps;
//! the desktop app and the web page run this same code.

mod books;
mod intake;
mod rating;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use intake::{Game, Reported, Status, Submission};
pub use rating::{dwz_factor, dwz_expected, dwz_new, Change, KRow, Params, RatingSystem, SystemKind};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Member {
    pub national_id: String,
    pub fide_id: Option<u64>,
    pub name: String,
    pub birth: String,
    pub sex: String,
    /// Before any period this book published.
    pub rating: Option<u32>,
    pub games: u32,
    /// How many evaluations are behind the rating (DWZ).
    pub index: u32,
    /// Membership runs out on this day, YYYY-MM-DD; empty is not said.
    pub expires: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatedPeriod {
    pub period: String,
    pub locked_at: String,
    pub version: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Book {
    pub code: String,
    pub name: String,
    /// Periods are quarters ("2027-Q1") and not months ("2027-01").
    pub quarterly: bool,
    pub systems: Vec<RatingSystem>,
    pub members: Vec<Member>,
    pub submissions: Vec<Submission>,
    pub periods: Vec<RatedPeriod>,
    /// What was done by hand to published figures.
    pub log: Vec<String>,
    pub next_id: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Request {
    /// Who this federation is.
    Setup { code: String, name: String, quarterly: bool },
    /// A new version of the rules, from a period on.
    System { system: RatingSystem },
    /// Members from a list (CSV with headings, as published).
    Members { csv: String },
    Member { member: Member },
    /// A report: a TRF file and, if the sender knows them, national IDs by
    /// starting number.
    Upload { period: String, trf: String, /// Member number by starting number; keys are text, as JSON has them.
        #[serde(default)] ids: BTreeMap<String, String>, by: String, at: String },
    Assign { submission: u32, number: u32, national_id: String },
    NewMember { submission: u32, number: u32, national_id: String },
    Accept { submission: u32 },
    Return { submission: u32, note: String },
    /// The figures without publishing them.
    Compute { period: String },
    Publish { period: String, at: String },
    Unlock { period: String, by: String, at: String },
    /// What a period shows: its reports, duplicates and state.
    Overview { period: String },
    /// The published list after a period.
    List { period: String },
    History { national_id: String },
}

/// One request from the app: the new state with the answer, or why not.
pub fn call(state: Option<Book>, request: Request) -> Value {
    let mut book = state.unwrap_or_default();
    match book.handle(request) {
        Ok(reply) => json!({ "state": book, "reply": reply }),
        Err(error) => json!({ "error": error }),
    }
}

impl Book {
    pub fn handle(&mut self, request: Request) -> Result<Value, &'static str> {
        use Request::*;
        match request {
            Setup { code, name, quarterly } => {
                if !self.periods.is_empty() && quarterly != self.quarterly {
                    return Err("fedPeriodsExist");
                }
                (self.code, self.name, self.quarterly) = (code.trim().to_uppercase(), name.trim().to_owned(), quarterly);
            }
            System { system } => self.add_system(system)?,
            Members { csv } => return Ok(json!(self.import_members(&csv)?)),
            Member { member } => self.set_member(member)?,
            Upload { period, trf, ids, by, at } => return Ok(json!(self.upload(&period, &trf, &ids, &by, &at)?)),
            Assign { submission, number, national_id } => self.assign(submission, number, &national_id)?,
            NewMember { submission, number, national_id } => self.new_member(submission, number, &national_id)?,
            Accept { submission } => self.review(submission, Status::Accepted, "")?,
            Return { submission, note } => {
                if note.trim().is_empty() {
                    return Err("fedReasonNeeded");
                }
                self.review(submission, Status::Rejected, note.trim())?
            }
            Compute { period } => return Ok(json!(self.compute(&period)?)),
            Publish { period, at } => self.publish(&period, &at)?,
            Unlock { period, by, at } => self.unlock(&period, &by, &at)?,
            Overview { period } => return Ok(self.overview(&period)),
            List { period } => return Ok(json!(self.list(&period)?)),
            History { national_id } => return Ok(json!(self.history(&national_id))),
        }
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests;
