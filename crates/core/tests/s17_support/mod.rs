//! What the S17 tests share: the stand-in service and a published event.

#![allow(dead_code)]

use crate::fx::fx02_at;
use op_core::online::{Call, Client};
use op_core::Tournament;
use serde_json::Value;

pub const A: &str = "arbiter-a";
pub const B: &str = "arbiter-b";
/// 2026-12-24 12:00 UTC.
pub const NOW: u64 = 1_798_113_600_000;
pub const DAY: u64 = 86_400_000;

pub fn connected() -> Client {
    let mut c = Client::default();
    c.run(&mut fx02_at(1), Call::Connect);
    c
}

/// FX-14: FX-02 after round 5, with a title that says its year.
pub fn event() -> Tournament {
    let mut t = fx02_at(5);
    t.id = "event-1".into();
    t.name = "2026 汕头公开赛".into();
    t.info.start_date = "2026-12-20".into();
    t.info.city = "汕头".into();
    t.info.organizer = "汕头棋协".into();
    t
}

pub fn publish(c: &mut Client, t: &mut Tournament, account: &str) -> Value {
    c.run(t, Call::Publish { account: account.into(), at: NOW, reason: String::new() })
}

pub fn view(c: &mut Client, t: &mut Tournament, number: &str) -> Value {
    c.run(t, Call::View { number: number.into() })
}

pub fn status(c: &mut Client, t: &mut Tournament) -> Value {
    c.run(t, Call::Status {})
}

pub fn published(c: &mut Client) -> (Tournament, String) {
    let mut t = event();
    let answer = publish(c, &mut t, A);
    let number = answer["number"].as_str().unwrap_or_else(|| panic!("{answer}")).to_owned();
    (t, number)
}

pub fn events(c: &Client) -> usize {
    c.service.as_ref().unwrap().events.len()
}
