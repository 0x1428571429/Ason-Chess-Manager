//! What the chief arbiter's helpers may ask over the local network (S31). Who
//! may do what is decided by the core; here are only the doors.

use std::net::IpAddr;

use op_core::phone::crew::Request;
use serde::Deserialize;
use serde_json::json;

use super::routes::{no, now, ok, token, Desk, Reply};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub invite: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub key: String,
    pub request: Request,
}

fn refusal(why: &str) -> Reply {
    let status = match why {
        "busy" => "503 Service Unavailable",
        "inviteExpired" => "410 Gone",
        _ => "403 Forbidden",
    };
    no(status, why)
}

impl Desk {
    pub(super) fn join(&self, invite: &str, peer: IpAddr) -> Reply {
        if self.guessing(peer, false) {
            return no("429 Too Many Requests", "busy");
        }
        let Ok(key) = token() else { return refusal("busy") };
        let mut taken = Err("busy");
        let saved = self.book().take(&mut |t| {
            taken = t.crew_join(invite, &key, now()).map(|_| ());
            false
        });
        match saved.map_err(|_| "busy").and(taken) {
            Ok(()) => ok(json!({ "key": key })),
            Err(why) => {
                self.guessing(peer, true);
                refusal(why)
            }
        }
    }

    pub(super) fn apply(&self, key: &str, request: Request, peer: IpAddr) -> Reply {
        if self.guessing(peer, false) {
            return no("429 Too Many Requests", "busy");
        }
        // Looking changes nothing and is asked every few seconds.
        if matches!(request, Request::Look {}) {
            let Ok(mut t) = self.book().read() else { return refusal("busy") };
            return match t.crew_apply(key, request, now()) {
                Ok(view) => ok(view),
                Err(why) => {
                    self.guessing(peer, why == "notAllowed");
                    refusal(why)
                }
            };
        }
        let mut taken = Err("busy");
        let at = now();
        let saved = self.book().take(&mut |t| {
            taken = t.crew_apply(key, request.clone(), at);
            taken.as_ref().is_ok_and(|v| v["answer"] == "ok")
        });
        match saved.map_err(|_| "busy").and(taken) {
            Ok(value) => ok(value),
            Err(why) => refusal(why),
        }
    }
}
