//! The calls about notifications (S30), on behalf of the organiser and of the
//! visitor of the results site.

use serde::Deserialize;
use serde_json::{json, Value};

use super::client::Client;
use super::notify::{Channel, Kind, KINDS};
use super::snapshot::Snapshot;
use crate::Tournament;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Ask {
    /// Switches, channels, subscribers and the send log.
    State {},
    Settings { on: bool, off: Vec<Kind> },
    /// A channel was set up or taken away. The key itself is not kept.
    Channel { channel: Channel, key: String },
    Subscribe { #[serde(default)] player: u32, #[serde(default)] signup: u32, channel: Channel, address: String },
    Unsubscribe { token: String },
    Announce { text: String, now: u64 },
    /// When a round starts, 0 for not set.
    Start { round: u32, at: u64 },
    Tick { now: u64 },
    Retry { id: u32, now: u64 },
    /// Testing: what a channel delivered, or make it fail.
    Fail { channel: Channel, fail: bool },
    Delivered {},
}

impl Client {
    /// Called once a publication has arrived.
    pub(super) fn published(&mut self, t: &Tournament, number: &str, before: Option<&Snapshot>, now: u64) {
        let Some(after) = self.service.as_ref().and_then(|s| s.events.get(number)).and_then(|e| e.snapshot.clone()) else { return };
        self.notifier.observe(t, number, before, &after, now);
        self.notifier.tick(t, number, Some(&after), now);
    }

    pub(super) fn notify(&mut self, t: &mut Tournament, ask: Ask) -> Value {
        match ask {
            Ask::Settings { on, off } => {
                (t.office.online.notify_on, t.office.online.notify_off) = (on, off);
                return Value::Null;
            }
            Ask::Channel { channel, key } => {
                if key.trim().is_empty() {
                    self.notifier.ready.remove(&channel);
                } else {
                    self.notifier.ready.insert(channel);
                }
                return Value::Null;
            }
            Ask::Fail { channel, fail } => {
                if fail {
                    self.notifier.sender.failing.insert(channel);
                } else {
                    self.notifier.sender.failing.remove(&channel);
                }
                return Value::Null;
            }
            Ask::Unsubscribe { token } => return json!({ "ok": self.notifier.unsubscribe(&token) }),
            Ask::Delivered {} => {
                return json!(self.notifier.sender.delivered.iter().map(|(channel, address, message)| json!({ "channel": channel, "address": address, "message": message })).collect::<Vec<_>>());
            }
            _ => {}
        }
        let number = Client::number_here(t).to_owned();
        let published = self.service.as_ref().and_then(|s| s.events.get(&number)).and_then(|e| e.snapshot.clone());
        if let Ask::State {} = ask {
            let channels: Vec<Value> = [Channel::WebPush, Channel::Email, Channel::Wechat, Channel::Sms]
                .into_iter()
                .map(|c| json!({ "channel": c, "ready": self.notifier.configured(c) }))
                .collect();
            let watched = self.notifier.events.get(&number);
            let log = watched.map_or(&[][..], |w| w.log.as_slice());
            let online = &t.office.online;
            return json!({
                "published": published.is_some(),
                "on": online.notify_on,
                "kinds": KINDS.map(|k| json!({ "kind": k, "on": !online.notify_off.contains(&k) })),
                "channels": channels,
                "audience": self.notifier.audience(&number),
                "sent": log.iter().filter(|e| e.ok).count(),
                "failed": log.iter().filter(|e| !e.ok).count(),
                "log": log,
                "starts": watched.map(|w| w.starts.clone()).unwrap_or_default(),
            });
        }
        if published.is_none() {
            return json!({ "refused": "needPublish" });
        }
        match ask {
            Ask::Subscribe { player, signup, channel, address } => self
                .notifier
                .subscribe(t, &number, player, signup, channel, &address)
                .map_or_else(|e| json!({ "refused": e }), |token| json!({ "token": token })),
            Ask::Announce { text, now } => json!({ "told": self.notifier.announce(t, &number, &text, now) }),
            Ask::Start { round, at } => {
                let starts = &mut self.notifier.events.entry(number).or_default().starts;
                if at == 0 {
                    starts.remove(&round);
                } else {
                    starts.insert(round, at);
                }
                Value::Null
            }
            Ask::Tick { now } => {
                self.notifier.tick(t, &number, published.as_ref(), now);
                Value::Null
            }
            Ask::Retry { id, now } => json!({ "ok": self.notifier.retry(&number, id, now) }),
            _ => Value::Null,
        }
    }
}
