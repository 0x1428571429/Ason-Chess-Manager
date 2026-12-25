//! S32: an example event is never published. The rest of first-run guidance is
//! in the interface and tested there.

mod fx;

use fx::fx02_at;
use op_core::online::{Call, Client};

#[test]
fn s32_t05_a_sample_event_cannot_be_published() {
    let mut c = Client::default();
    let mut t = fx02_at(1);
    t.id = "sample-1".into();
    t.office.sample = true;
    c.run(&mut t, Call::Connect);
    let answer = c.run(&mut t, Call::Publish { account: "a".into(), at: 1, reason: String::new() });
    assert_eq!(answer["refused"], "sampleEvent");
    assert!(c.service.as_ref().is_some_and(|s| s.events.is_empty()));
    let export = c.run(&mut t, Call::Export { account: "a".into(), at: 1 });
    assert_eq!(export["refused"], "sampleEvent");
}

#[test]
fn s32_the_three_examples_are_built_in_with_invented_players() {
    use op_core::sample::Example;
    for chinese in [true, false] {
        let single = op_core::Tournament::example(Example::Individual, chinese).unwrap();
        assert_eq!((single.players.len(), single.rounds_planned, single.rounds.len()), (24, 7, 4));
        assert!(single.rounds[2].boards.iter().all(|b| b.result.is_some()));
        assert!(single.rounds[3].boards.iter().all(|b| b.result.is_none()));
        let teams = op_core::Tournament::example(Example::Team, chinese).unwrap();
        assert_eq!((teams.players.len(), teams.rounds_planned, teams.rounds.len()), (32, 5, 1));
        let all = op_core::Tournament::example(Example::RoundRobin, chinese).unwrap();
        assert_eq!(all.players.len(), 10);
        for t in [single, teams, all] {
            assert!(t.office.sample);
            assert!(t.name.contains(if chinese { "（示例）" } else { "(sample)" }));
            let mut names: Vec<&str> = t.players.iter().map(|p| p.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), t.players.len());
        }
    }
}
