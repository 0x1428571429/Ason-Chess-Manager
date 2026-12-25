//! Several people working on one event (S31). The chief arbiter's computer is
//! the one that keeps it; the others reach it with a key of their own, and
//! every request is checked here against their role, whatever their screen
//! shows. Invitations last a day.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{Report, Source, Status};
use crate::{ByeType, GameResult, Tournament};

pub const INVITE: u64 = 24 * 3600 * 1000;
const MEMBERS: usize = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Deputy,
    Reviewer,
    Registrar,
    #[default]
    Viewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    View,
    Results,
    Absences,
    CheckIn,
    Verify,
    Registrations,
    Pair,
    Adjust,
    Settings,
    Publish,
}

/// What a role may do. The chief arbiter is no member and may do all of it.
pub fn may(role: Role, right: Right) -> bool {
    use Right::*;
    match right {
        View => true,
        Results | Absences | CheckIn => matches!(role, Role::Deputy | Role::Reviewer),
        Verify => role == Role::Reviewer,
        Registrations => role == Role::Registrar,
        Pair | Adjust | Settings | Publish => false,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub role: Role,
    /// The tables that are theirs; both 0 for all of them.
    pub from: u32,
    pub to: u32,
    /// The secret of the invitation link.
    pub invite: String,
    pub invited_at: u64,
    /// The member's own secret, once they have joined.
    pub key: String,
    /// When they were last heard from, in milliseconds.
    pub seen: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Crew {
    pub on: bool,
    pub members: Vec<Member>,
    /// Who acted last and how often anyone has: the log reads these.
    pub actor: String,
    pub acts: u64,
    next: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Manage {
    Switch { on: bool },
    /// `token` is made by the caller's secure random source.
    Invite { name: String, role: Role, from: u32, to: u32, token: String, now: u64 },
    Remove { id: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Request {
    /// What the member may see, and that they are there.
    Look {},
    /// Rounds and tables counted from 1.
    Result { round: u32, board: u32, result: GameResult },
    Verify { round: u32, board: u32 },
    Absent { player: u32, round: u32, absent: bool },
    Arrive { signup: u32, at: String },
    Pair {},
    Adjust {},
    Settings {},
    Publish {},
}

impl Member {
    fn has_board(&self, board: u32) -> bool {
        (self.from == 0 && self.to == 0) || (self.from..=self.to).contains(&board)
    }
}

impl Tournament {
    pub fn crew_manage(&mut self, change: Manage) -> Result<(), &'static str> {
        let crew = &mut self.phone.crew;
        match change {
            Manage::Switch { on } => crew.on = on,
            Manage::Invite { name, role, from, to, token, now } => {
                let name = name.trim().to_owned();
                if !crew.on {
                    return Err("collabOff");
                }
                if name.is_empty() || name.chars().count() > 80 || from > to || token.len() < 16 || crew.members.len() >= MEMBERS {
                    return Err("badMember");
                }
                crew.next += 1;
                let id = format!("m{}", crew.next);
                crew.members.push(Member { id, name, role, from, to, invite: token, invited_at: now, key: String::new(), seen: 0 });
            }
            Manage::Remove { id } => crew.members.retain(|m| m.id != id),
        }
        Ok(())
    }

    /// Takes up an invitation; `key` is the member's from then on.
    pub fn crew_join(&mut self, invite: &str, key: &str, now: u64) -> Result<String, &'static str> {
        let crew = &mut self.phone.crew;
        if !crew.on {
            return Err("collabOff");
        }
        let member = crew.members.iter_mut().find(|m| !invite.is_empty() && m.invite == invite).ok_or("inviteExpired")?;
        if now >= member.invited_at.saturating_add(INVITE) || !member.key.is_empty() || key.len() < 16 {
            return Err("inviteExpired");
        }
        (member.key, member.seen) = (key.to_owned(), now);
        Ok(member.id.clone())
    }

    /// One request of a member.
    pub fn crew_apply(&mut self, key: &str, request: Request, now: u64) -> Result<Value, &'static str> {
        if !self.phone.crew.on {
            return Err("collabOff");
        }
        let member = self.phone.crew.members.iter_mut().find(|m| !key.is_empty() && m.key == key).ok_or("notAllowed")?;
        member.seen = now;
        let member = member.clone();
        let right = match &request {
            Request::Look {} => Right::View,
            Request::Result { .. } => Right::Results,
            Request::Verify { .. } => Right::Verify,
            Request::Absent { .. } => Right::Absences,
            Request::Arrive { .. } => Right::CheckIn,
            Request::Pair {} => Right::Pair,
            Request::Adjust {} => Right::Adjust,
            Request::Settings {} => Right::Settings,
            Request::Publish {} => Right::Publish,
        };
        if !may(member.role, right) {
            return Err(if right == Right::Pair { "chiefOnly" } else { "notAllowed" });
        }
        let answer = match request {
            Request::Look {} => return Ok(self.crew_view(&member)),
            Request::Result { round, board, result } => self.crew_result(&member, round, board, result, now)?,
            Request::Verify { round, board } => {
                if !member.has_board(board) {
                    return Err("notYourBoard");
                }
                let (r, b) = (round.checked_sub(1).ok_or("notFound")?, board.checked_sub(1).ok_or("notFound")?);
                self.verify_result(r as usize, b as usize, true).map_err(|_| "notFound")?;
                "ok"
            }
            Request::Absent { player, round, absent } => {
                self.set_absences(player, &[(round, absent.then_some(ByeType::Zero))], "", false).map_err(|_| "refused")?;
                "ok"
            }
            Request::Arrive { signup, at } => {
                let found = self.players.iter_mut().chain(&mut self.registrations).find(|p| p.signup.as_ref().is_some_and(|s| s.number == signup)).ok_or("notFound")?;
                found.present = true;
                if let Some(s) = found.signup.as_deref_mut() {
                    s.arrived_at = at;
                }
                "ok"
            }
            Request::Pair {} | Request::Adjust {} | Request::Settings {} | Request::Publish {} => return Err("notAllowed"),
        };
        self.phone.crew.actor.clone_from(&member.id);
        self.phone.crew.acts += 1;
        Ok(json!({ "answer": answer }))
    }

    /// The first result of a game counts; a different one after it waits for
    /// the arbiter with the other phone reports (S28).
    fn crew_result(&mut self, member: &Member, round: u32, board: u32, result: GameResult, now: u64) -> Result<&'static str, &'static str> {
        if !member.has_board(board) {
            return Err("notYourBoard");
        }
        if round != self.rounds.len() as u32 {
            return Err("notCurrentRound");
        }
        let at = board.checked_sub(1).ok_or("notFound")?;
        let game = self.rounds[round as usize - 1].boards.get(at as usize).ok_or("notFound")?;
        let (white, black, recorded) = (game.white, game.black, game.result);
        match recorded {
            None => {
                self.set_result(round as usize - 1, at as usize, Some(result)).map_err(|_| "refused")?;
                Ok("ok")
            }
            Some(old) if old == result => Ok("same"),
            Some(_) => {
                let same = |r: &Report| r.status == Status::Pending && r.round == round && r.board == at && r.by == member.name && r.result == result;
                if !self.phone.reports.iter().any(same) {
                    let id = self.phone.reports.iter().map(|r| r.id).max().unwrap_or(0) + 1;
                    self.phone.reports.push(Report { id, round, board: at, white, black, source: Source::Deputy, side: None, by: member.name.clone(), result, at: now, key: String::new(), status: Status::Pending, held: false });
                }
                Ok("pending")
            }
        }
    }

    /// Names, tables and results; no contacts.
    fn crew_view(&self, member: &Member) -> Value {
        let name = |n: u32| n.checked_sub(1).and_then(|i| self.players.get(i as usize)).map_or("", |p| p.name.as_str());
        let round = self.rounds.len() as u32;
        let boards: Vec<Value> = self.rounds.last().map_or_else(Vec::new, |r| {
            r.boards
                .iter()
                .enumerate()
                .map(|(i, g)| json!({ "board": i + 1, "white": name(g.white), "black": name(g.black), "result": g.result, "mine": member.has_board(i as u32 + 1) }))
                .collect()
        });
        json!({
            "event": self.name,
            "name": member.name,
            "role": member.role,
            "from": member.from,
            "to": member.to,
            "round": round,
            "boards": boards,
            "results": may(member.role, Right::Results),
            "verify": may(member.role, Right::Verify),
        })
    }
}
