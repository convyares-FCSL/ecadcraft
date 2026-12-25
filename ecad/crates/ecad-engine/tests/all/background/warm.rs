//! The Checks list's first build and the report models are worked out on the background pool, on copies. What changes while
//! the Checks list is built is caught up with; report models of a state the project left are never put in.

use std::time::Duration;

use serde_json::json;

use crate::common::H;

const WAIT: Duration = Duration::from_secs(30);

#[test]
fn edits_made_while_the_checks_list_is_first_built_are_on_it() {
    let mut h = H::new(48);
    assert!(!h.cfg(|p| p.pump_checks()), "the build is only started");
    assert!(h.p(|p| p.kept_checks().is_none()));
    // Two commits and an undo land while it runs.
    h.run("place", json!({"at": [100, 0], "rotation": 90})).unwrap();
    h.run("place", json!({"at": [150, 0], "rotation": 0})).unwrap();
    h.cmdline("u");
    assert!(h.cfg(|p| p.warm.wait(WAIT)));
    assert!(h.cfg(|p| p.pump_checks()), "it is put in, not built again");
    assert_eq!(h.p(|p| p.warm.dropped()), 0);
    assert!(h.p(|p| p.kept_checks().is_some()));
    h.checks_as_built("what changed meanwhile");
    h.run("place", json!({"at": [200, 0], "rotation": 0})).unwrap();
    h.checks_as_built("a later edit");
}

#[test]
fn report_models_of_a_state_the_project_left_are_dropped() {
    let mut h = H::new(49);
    assert!(!h.cfg(|p| p.pump_reports()), "the build is only started");
    h.run("place", json!({"at": [100, 0], "rotation": 90})).unwrap();
    assert!(h.cfg(|p| p.warm.wait(WAIT)));
    assert!(!h.cfg(|p| p.pump_reports()), "the old result is dropped and the build starts again");
    assert_eq!(h.p(|p| p.warm.dropped()), 1);
    assert!(h.p(|p| p.last_reports().is_none()), "the old result was not put in");
    assert!(h.cfg(|p| p.warm.wait(WAIT)));
    assert!(h.cfg(|p| p.pump_reports()));
    assert_eq!(h.p(|p| p.warm.dropped()), 1, "nothing more dropped");
}
