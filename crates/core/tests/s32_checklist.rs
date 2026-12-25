//! S32 T-C-117: what is ticked stays with the event.

use std::collections::BTreeSet;

use op_core::checklist::Checklist;
use op_core::{System, Tournament};

#[test]
fn s32_t_c_117_the_ticks_are_kept_in_the_event_and_an_untouched_one_is_written_as_before() {
    let mut t = Tournament::new("Club Open", System::Swiss, 5);
    assert!(!serde_json::to_string(&t).unwrap().contains("checklist"));
    let kept = Checklist {
        ticked: BTreeSet::from(["devices".to_owned()]),
        late_minutes: Some(30),
        printed: BTreeSet::from(["scoresheets".to_owned()]),
    };
    t.set_checklist(kept.clone());
    let again: Tournament = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    assert_eq!(again.checklist, kept);
}
