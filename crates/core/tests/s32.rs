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
    let answer = c.run(&mut t, Call::Publish { account: "a".into(), at: 1 });
    assert_eq!(answer["refused"], "sampleEvent");
    assert!(c.service.as_ref().is_some_and(|s| s.events.is_empty()));
    let export = c.run(&mut t, Call::Export { account: "a".into(), at: 1 });
    assert_eq!(export["refused"], "sampleEvent");
}
