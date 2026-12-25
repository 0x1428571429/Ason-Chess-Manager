//! S28: the phone routes over real connections on this computer.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    sync::{Arc, Mutex},
};

use op_core::{
    phone::{Deputy, Settings},
    GameResult, Player, System, Tournament,
};
use serde_json::{json, Value};

use super::{Book, Desk};
use crate::share::{Routes, Server};

const CODE: &str = "Kx7mPq2wRt9a";

#[derive(Clone)]
struct Kept(Arc<Mutex<(Tournament, usize)>>);

impl Book for Kept {
    fn read(&self) -> Result<Tournament, String> {
        Ok(self.0.lock().unwrap().0.clone())
    }

    fn take(&self, change: &mut dyn FnMut(&mut Tournament) -> bool) -> Result<(), String> {
        let mut kept = self.0.lock().unwrap();
        if change(&mut kept.0) {
            kept.1 += 1;
        }
        Ok(())
    }
}

struct Hall {
    server: Server,
    routes: Arc<Routes>,
    desk: Arc<Desk>,
    book: Kept,
}

impl Hall {
    fn open(change: impl FnOnce(&mut Settings)) -> Hall {
        let mut t = Tournament::new("Open", System::Swiss, 3);
        let players = (1..=12).map(|i| {
            let mut p = Player::named(&format!("Player {i}"), Some(2000 - i));
            (p.birth, p.club, p.contact) = ("2015-03-04".into(), "Secret Club".into(), "secret@example.com".into());
            p
        });
        t.add_players(players.collect()).unwrap();
        t.pair_next_round().unwrap();
        t.publish_round(1).unwrap();
        let mut settings = Settings {
            self_report: true,
            deputies: vec![Deputy { name: "Dee".into(), from: 1, to: 3, code: CODE.into() }],
            ..Settings::default()
        };
        change(&mut settings);
        t.set_phone(settings).unwrap();
        let book = Kept(Arc::new(Mutex::new((t, 0))));
        let desk = Arc::new(Desk::new(Box::new(book.clone())));
        let routes = Arc::new(Routes::default());
        *routes.phone.lock().unwrap() = Some(desk.clone());
        Hall { server: Server::start(routes.clone()).unwrap(), routes, desk, book }
    }

    fn raw(&self, request: &[u8]) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, self.server.port)).unwrap();
        // The server may answer and close before all is sent.
        let _ = stream.write_all(request);
        let mut reply = Vec::new();
        let _ = stream.read_to_end(&mut reply);
        String::from_utf8_lossy(&reply).into_owned()
    }

    fn send(&self, path: &str, kind: &str, body: &str) -> (u16, String) {
        let request = format!("POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let reply = self.raw(request.as_bytes());
        (reply.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0), reply)
    }

    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let (status, reply) = self.send(path, "application/json", &body.to_string());
        let body = reply.split_once("\r\n\r\n").map_or("", |(_, b)| b);
        assert!(!reply.contains("Access-Control-Allow-Origin"));
        for secret in ["2015", "Secret Club", "secret@", CODE] {
            assert!(!reply.contains(secret), "{secret} in {reply}");
        }
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    /// The code of the table with this number.
    fn code(&self, number: usize) -> String {
        self.desk.table_codes().unwrap()[number - 1].1.clone()
    }

    fn say(&self, code: &str, side: &str, result: &str) -> (u16, Value) {
        self.post("/phone/report", json!({ "t": code, "side": side, "result": result }))
    }

    fn result(&self, board: usize) -> Option<GameResult> {
        self.book.read().unwrap().rounds[0].boards[board].result
    }

    /// What a deputy's phone uploads: the table, the result, when.
    fn upload(&self, entries: &[(usize, &str, u64)]) -> (u16, Value) {
        let t = self.book.read().unwrap();
        let reports: Vec<Value> = entries
            .iter()
            .map(|&(number, result, at)| {
                let game = &t.rounds[t.rounds.len() - 1].boards[number - 1];
                json!({ "key": format!("{number}-{at}"), "round": t.rounds.len(), "board": number - 1,
                        "white": game.white, "black": game.black, "result": result, "at": at })
            })
            .collect();
        self.post("/phone/deputy/report", json!({ "code": CODE, "reports": reports }))
    }
}

#[test]
fn s28_t01_a_scan_report_over_the_network_counts_for_nothing_yet() {
    let hall = Hall::open(|_| {});
    let points = hall.book.read().unwrap().match_points();
    assert_eq!(hall.say(&hall.code(1), "white", "whiteWins"), (200, json!({ "taken": "queued" })));
    let t = hall.book.read().unwrap();
    assert_eq!((hall.result(0), t.match_points(), t.phone_queue().len(), hall.book.0.lock().unwrap().1), (None, points, 1, 0));
}

#[test]
fn s28_t05_the_table_code_ends_once_the_result_is_accepted() {
    let hall = Hall::open(|_| {});
    let code = hall.code(1);
    let (_, shown) = hall.post("/phone/board", json!({ "t": code }));
    assert_eq!((shown["state"].as_str(), shown["number"].as_u64()), (Some("open"), Some(1)));
    hall.say(&code, "white", "draw");
    hall.book.0.lock().unwrap().0.phone_act(op_core::phone::Action::Accept { round: 1, board: 0, result: None }).unwrap();
    assert_eq!(hall.post("/phone/board", json!({ "t": code })).1["state"], "confirmed");
    assert_eq!(hall.say(&code, "black", "draw"), (409, json!({ "error": "confirmed" })));
}

#[test]
fn s28_t06_the_fourth_report_of_one_side_is_refused() {
    let hall = Hall::open(|_| {});
    let code = hall.code(2);
    for result in ["whiteWins", "blackWins", "draw"] {
        assert_eq!(hall.say(&code, "white", result).0, 200);
    }
    assert_eq!(hall.say(&code, "white", "whiteWins"), (409, json!({ "error": "tooMany" })));
}

#[test]
fn s28_b01_the_queue_shows_the_third_report() {
    let hall = Hall::open(|_| {});
    let code = hall.code(1);
    for result in ["whiteWins", "blackWins", "draw", "whiteWins"] {
        hall.say(&code, "black", result);
    }
    let queue = hall.book.read().unwrap().phone_queue();
    assert_eq!((queue.len(), queue[0].reports.len(), queue[0].result), (1, 1, Some(GameResult::Draw)));
}

#[test]
fn s28_t07_a_deputy_sees_the_given_tables_only() {
    let hall = Hall::open(|_| {});
    let (status, view) = hall.post("/phone/deputy", json!({ "code": CODE }));
    let numbers: Vec<u64> = view["boards"].as_array().unwrap().iter().map(|b| b["number"].as_u64().unwrap()).collect();
    assert_eq!((status, numbers), (200, vec![1, 2, 3]));
    assert_eq!(hall.post("/phone/deputy", json!({ "code": "nobodynobody" })).0, 403);
}

#[test]
fn s28_b02_a_table_outside_the_range_is_refused_by_the_server() {
    let hall = Hall::open(|_| {});
    let (_, answer) = hall.upload(&[(4, "draw", 1)]);
    assert_eq!(answer["results"][0]["error"], "notAllowed");
    assert_eq!((hall.result(3), hall.book.read().unwrap().phone.reports.len()), (None, 0));
}

#[test]
fn s28_t08_entries_made_offline_arrive_in_the_order_made() {
    let hall = Hall::open(|s| s.deputy_review = true);
    let (status, answer) = hall.upload(&[(2, "blackWins", 3_000), (3, "draw", 1_000), (1, "whiteWins", 2_000)]);
    assert_eq!((status, answer["results"].as_array().unwrap().len()), (200, 3));
    let order: Vec<u32> = hall.book.read().unwrap().phone_queue().iter().map(|r| r.number).collect();
    assert_eq!(order, [3, 1, 2]);
    let t = hall.book.read().unwrap();
    assert_eq!(t.phone.reports.iter().map(|r| r.at).collect::<Vec<_>>(), [1_000, 2_000, 3_000]);
    // Sent again after a lost answer, nothing doubles.
    hall.upload(&[(3, "draw", 1_000)]);
    assert_eq!(hall.book.read().unwrap().phone.reports.len(), 3);
}

#[test]
fn s28_t09_the_later_entry_of_two_is_a_conflict() {
    let hall = Hall::open(|_| {});
    hall.book.0.lock().unwrap().0.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();
    let (_, answer) = hall.upload(&[(1, "blackWins", 5)]);
    assert_eq!((answer["results"][0]["taken"].as_str(), hall.result(0)), (Some("conflict"), Some(GameResult::WhiteWins)));
}

#[test]
fn t_r2_15_after_the_next_round_is_paired_the_card_says_the_round_is_over() {
    let hall = Hall::open(|_| {});
    let code = hall.code(1);
    assert_eq!(hall.say(&code, "white", "draw").1["taken"], "queued");
    {
        let t = &mut hall.book.0.lock().unwrap().0;
        for board in 0..6 {
            t.set_result(0, board, Some(GameResult::Draw)).unwrap();
        }
        t.pair_next_round().unwrap();
    }
    assert_eq!(hall.post("/phone/board", json!({ "t": code })).1["state"], "roundOver");
    assert_eq!(hall.say(&code, "black", "draw"), (409, json!({ "error": "roundOver" })));
}

#[test]
fn t_c_17_an_old_code_is_useless_after_the_round_changes_or_the_mode_ends() {
    let hall = Hall::open(|_| {});
    let code = hall.code(2);
    {
        let t = &mut hall.book.0.lock().unwrap().0;
        for board in 0..6 {
            t.set_result(0, board, Some(GameResult::Draw)).unwrap();
        }
        t.pair_next_round().unwrap();
        t.publish_round(2).unwrap();
    }
    assert_eq!(hall.say(&code, "white", "whiteWins").1["error"], "roundOver");
    assert_ne!(hall.code(2), code);
    // Switched off and on again: none of the codes of before.
    *hall.routes.phone.lock().unwrap() = Some(Arc::new(Desk::new(Box::new(hall.book.clone()))));
    assert_eq!(hall.say(&code, "white", "whiteWins"), (404, json!({ "error": "unknown" })));
}

#[test]
fn t_c_16_only_the_phone_pages_open_in_local_network_mode() {
    let hall = Hall::open(|_| {});
    assert!(hall.raw(b"GET /r HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 200"));
    for path in ["/", "/data.json", "/register", "/screen", "/screen/data.json"] {
        assert!(hall.raw(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes()).starts_with("HTTP/1.1 404"), "{path}");
    }
    assert_eq!(hall.say(&hall.code(1), "white", "draw").0, 200);
    *hall.routes.phone.lock().unwrap() = None;
    assert!(hall.raw(b"GET /r HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404"));
    assert_eq!(hall.send("/phone/test", "application/json", "{}").0, 404);
}

#[test]
fn t_c_114_a_phone_opening_the_test_page_is_counted() {
    let hall = Hall::open(|_| {});
    assert_eq!(hall.desk.devices(), 0);
    let started = std::time::Instant::now();
    assert_eq!(hall.post("/phone/test", json!({})).0, 200);
    assert_eq!(hall.desk.devices(), 1);
    hall.post("/phone/test", json!({}));
    assert_eq!(hall.desk.devices(), 1);
    assert!(started.elapsed().as_secs() < 1);
}

#[test]
fn lan_bodies_are_checked_and_limited() {
    let hall = Hall::open(|_| {});
    let code = hall.code(1);
    let good = json!({ "t": code, "side": "white", "result": "draw" }).to_string();
    // Another site can send plain text without asking; it is not read.
    assert_eq!(hall.send("/phone/report", "text/plain", &good).0, 400);
    let long = json!({ "t": code, "side": "white", "result": "draw", "key": "k".repeat(9000) }).to_string();
    // Refused unread, so the answer may be lost with the connection.
    assert_ne!(hall.send("/phone/report", "application/json", &long).0, 200);
    for bad in [
        json!({ "t": code, "side": "white", "result": "adjourned" }),
        json!({ "t": code, "side": "both", "result": "draw" }),
        json!({ "t": code, "side": "white", "result": "draw", "board": 3 }),
    ] {
        assert!(hall.post("/phone/report", bad).0 >= 400);
    }
    assert!(hall.book.read().unwrap().phone.reports.is_empty());
    let many: Vec<Value> = (0..201).map(|i| json!({ "key": i.to_string(), "round": 1, "board": 0, "white": 1, "black": 2, "result": "draw" })).collect();
    assert_eq!(hall.post("/phone/deputy/report", json!({ "code": CODE, "reports": many })).0, 400);
}

#[test]
fn lan_codes_are_random_and_guessing_is_throttled() {
    let hall = Hall::open(|_| {});
    let codes: Vec<String> = hall.desk.table_codes().unwrap().into_iter().map(|(_, c)| c).collect();
    assert!(codes.iter().all(|c| c.len() == 32 && c.chars().all(|c| c.is_ascii_hexdigit())));
    let mut unique = codes.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), codes.len());
    for _ in 0..20 {
        assert_eq!(hall.post("/phone/deputy", json!({ "code": "nobodynobody" })).0, 403);
    }
    assert_eq!(hall.post("/phone/deputy", json!({ "code": CODE })).0, 429);
    // Another phone is heard all the same.
    let other = std::net::IpAddr::from([192, 168, 1, 40]);
    let body = json!({ "code": CODE }).to_string();
    assert_eq!(hall.desk.answer("/phone/deputy", body.as_bytes(), other).0, "200 OK");
}


fn member(hall: &Hall, role: op_core::phone::crew::Role, to: u32) -> String {
    use op_core::phone::crew::Manage;
    let invite = format!("invite-{to:0>16}");
    let mut kept = hall.book.0.lock().unwrap();
    kept.0.crew_manage(Manage::Switch { on: true }).unwrap();
    let from = u32::from(to > 0);
    kept.0.crew_manage(Manage::Invite { name: "Helper".into(), role, from, to, token: invite.clone(), now: super::routes::now() }).unwrap();
    drop(kept);
    let (status, joined) = hall.post("/team/join", json!({ "invite": invite }));
    assert_eq!(status, 200, "{joined}");
    joined["key"].as_str().unwrap().to_owned()
}

#[test]
fn s31_b01_the_server_refuses_what_the_role_does_not_allow() {
    use op_core::phone::crew::Role;
    let hall = Hall::open(|_| ());
    let key = member(&hall, Role::Deputy, 3);
    let ask = |request: Value| hall.post("/team/apply", json!({ "key": key, "request": request }));
    assert_eq!(ask(json!({ "do": "pair" })), (403, json!({ "error": "chiefOnly" })));
    assert_eq!(ask(json!({ "do": "publish" })).0, 403);
    assert_eq!(ask(json!({ "do": "result", "round": 1, "board": 3, "result": "draw" })), (200, json!({ "answer": "ok" })));
    assert_eq!(ask(json!({ "do": "result", "round": 1, "board": 4, "result": "draw" })), (403, json!({ "error": "notYourBoard" })));
    assert_eq!((hall.result(2), hall.result(3)), (Some(GameResult::Draw), None));
    let view = ask(json!({ "do": "look" })).1;
    assert_eq!(view["boards"][2]["result"], "draw");
}

#[test]
fn s31_t07_t08_no_way_in_without_an_invitation() {
    use op_core::phone::crew::{Manage, Role};
    let hall = Hall::open(|_| ());
    assert_eq!(hall.post("/team/join", json!({ "invite": "invite-0000000000000000" })).0, 403);
    let key = member(&hall, Role::Viewer, 0);
    hall.book.0.lock().unwrap().0.crew_manage(Manage::Switch { on: false }).unwrap();
    assert_eq!(hall.post("/team/apply", json!({ "key": key, "request": { "do": "look" } })), (403, json!({ "error": "collabOff" })));
}

#[test]
fn s31_the_invitation_link_opens_the_members_page() {
    let hall = Hall::open(|_| {});
    let answer = hall.raw(b"GET /team HTTP/1.1\r\n\r\n");
    assert!(answer.starts_with("HTTP/1.1 200"), "{}", &answer[..40]);
    assert!(answer.contains("/team/apply"));
}
