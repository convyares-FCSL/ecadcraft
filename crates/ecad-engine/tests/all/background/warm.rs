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

/// Whenever the build of the list was started and whenever it is put in, it says what one built afterwards says: here the
/// row of a motor on a supply of another voltage.
#[test]
fn a_list_put_in_between_any_two_edits_has_every_row() {
    for (start, put_in) in (0..=4).flat_map(|i| (i..=4).map(move |j| (i, j))) {
        let what = format!("started before edit {start}, put in before edit {put_in}");
        let mut h = H::new(0x0051);
        let before = |h: &mut H, step: usize| {
            if step == start {
                h.cfg(|p| p.pump_checks());
                assert!(h.cfg(|p| p.warm.wait(WAIT)));
            }
            // An edit that builds the views again drops the build under way, and the next one starts here.
            if step == put_in && !h.cfg(|p| p.pump_checks()) {
                assert!(h.cfg(|p| p.warm.wait(WAIT)));
                assert!(h.cfg(|p| p.pump_checks()), "{what}");
            }
        };
        before(&mut h, 0);
        let mut table = h.run("wiresettings", json!({})).unwrap()["potentials"].clone();
        for row in table.as_array_mut().unwrap() {
            if row["name"] == json!("L1") {
                row["supply"] = json!("400/230 V 3~ 50 Hz");
            }
        }
        h.run("wiresettings", json!({"potentials": table})).unwrap();
        before(&mut h, 1);
        let m: ecad_model::DeviceId = crate::common::id(&crate::common::place(&mut h, "motor3", (100.0, 100.0)), "device");
        before(&mut h, 2);
        let doc = h.doc();
        let at = ecad_model::connectivity::derive::connection_point_positions(&doc, doc.page_order()[0])
            .into_iter()
            .find(|(t, _, _)| doc.connection_points().get(t).is_some_and(|x| x.device() == Some(m) && !x.protective_earth))
            .map(|(_, _, p)| p)
            .unwrap();
        h.points_at(&[(at.x, at.y + 40.0)]);
        h.run("wire", json!({"points": [[at.x, at.y], [at.x, at.y + 40.0]], "potential": "L1"})).unwrap();
        before(&mut h, 3);
        h.run("setprop", json!({"device": m.hex(), "key": "rating.voltage", "value": "230 V"})).unwrap();
        before(&mut h, 4);
        let rows = h.run("checks", json!({"kinds": ["supply-mismatch"]})).unwrap()["total"].clone();
        assert_eq!(rows, json!(1), "{what}");
        h.checks_as_built(&what);
    }
}
