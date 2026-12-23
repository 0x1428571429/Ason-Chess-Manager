//! The whole way through, starting from the very text the registration page writes
//! (docs/register.html): register, pay, check in, pair, enter results, publish.

use op_core::{Card, Form, GameResult, Question, System, Tournament};

fn pasted(name: &str, id: u64, reference: &str, answers: &str) -> String {
    let answers = format!("\"{}\"", answers.replace('"', "\"\""));
    format!(
        "name,rating,fide id,title,federation,birth,sex,club,contact,answers,reference,form\n\
         \"{name}\",1500,{id},,CHN,2015-03-02,f,Knights,'+86 100,{answers},{reference},1"
    )
}

#[test]
fn from_registration_to_published_results() {
    let mut t = Tournament::new("冬季公开赛", System::Swiss, 3);
    let form = Form {
        fee: "100".into(),
        pay_link: "https://paypal.me/example/100".into(),
        pay_note: "Bank: 123".into(),
        venue: "上海市体育馆".into(),
        map_link: "javascript:alert(1)".into(),
        questions: vec![Question { label: "Note".into(), ..Question::default() }],
        ..Form::default()
    };
    t.set_form(form, Card::default());
    assert_eq!(t.form.map_link, "", "only web addresses become links");

    let answers = r#"{"Note":"one; two, \"three\""}"#;
    t.add_text(&pasted("王小明", 11, "OPAB12", answers)).unwrap();
    assert!(t.players.is_empty(), "a registration waits for the arbiter");
    let first = &t.registrations[0];
    assert_eq!((first.name.as_str(), first.contact.as_str(), first.reference.as_str()), ("王小明", "+86 100", "OPAB12"));
    assert_eq!(first.answers["Note"], "one; two, \"three\"");

    // Several messages pasted together, one of them a repeat of an entry.
    let more = format!("{}\n{}\n{}", pasted("Li, Wei", 12, "OPCD34", "{}"), pasted("Zhang, An", 13, "OPEF56", "{}"), pasted("王小明", 11, "OPAB12", answers));
    t.add_text(&more).unwrap();
    assert_eq!(t.registrations.len(), 3);
    while !t.registrations.is_empty() {
        t.decide_registration(0, true).unwrap();
    }

    assert_eq!(t.mark_paid("2026-12-23  +100.00  opab12 thanks\nOPEF56, 100\nOPZZ99"), 2);
    for p in &t.players {
        assert_eq!(p.paid, p.name != "Li, Wei", "{}", p.name);
    }

    t.players[0].present = true;
    t.players[1].present = true;
    t.bench_absent().unwrap();
    t.pair_next_round().unwrap();
    assert_eq!(t.rounds[0].boards.len(), 1);
    t.set_result(0, 0, Some(GameResult::WhiteWins)).unwrap();

    let page = t.results_page();
    assert!(page.contains("王小明"));
    assert!(!page.contains("+86") && !page.contains("OPAB12"), "private details stay private");
}
