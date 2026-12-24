//! A part the project holds is on the BOM (docs/user/reports.md, "What the BOM lists"): on a connector half that is not
//! drawn, and on a device with no tag.

use crate::common::{H, place};

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, Group};
use serde_json::{Value, json};

/// The rows that buy `pn` in each layout by location, the kept BOM equal to one built from scratch.
fn rows_of(h: &mut H, pn: &str) -> [Vec<BomRow>; 2] {
    let (kept, built) = h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
    assert_eq!(kept.check_counts(), built.check_counts());
    [false, true].map(|nested| {
        let rows = kept.bom_with(Group::Location, nested);
        assert_eq!(rows, built.bom_with(Group::Location, nested), "nested {nested}");
        rows.into_iter().filter(|r| r.part_number.as_deref() == Some(pn)).collect()
    })
}

/// Every layout buys one of `pn`, at `location`, for `tags`.
fn once(h: &mut H, pn: &str, location: Option<&str>, tags: &[&str]) {
    for (rows, nested) in rows_of(h, pn).iter().zip([false, true]) {
        assert_eq!(rows.len(), 1, "{pn}, nested {nested}: {rows:?}");
        assert_eq!((rows[0].qty.to_string().as_str(), rows[0].location.as_deref()), ("1", location), "{pn}, nested {nested}");
        // A line under its device's row shows no tag of its own.
        assert!(rows[0].line.is_some() || rows[0].tags == tags, "{pn}, nested {nested}: {:?}", rows[0].tags);
    }
}

fn part(h: &mut H, device: &str, pn: &str) {
    h.run("partset", json!({"device": device, "made_by": {"company": "Generic", "part_number": pn}})).unwrap();
}

fn connector(h: &mut H, halves: &str) -> String {
    let at = json!({"halves": halves, "family": "plain", "pins": 2, "layout": "row", "at": [100, 100]});
    let v = h.run("connector", at).unwrap();
    h.run("designationadd", json!({"aspect": "location", "code": "+CP1"})).unwrap();
    let d = v["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "tag", "value": "X10"})).unwrap();
    h.run("setlocation", json!({"device": d, "value": "+CP1"})).unwrap();
    d
}

fn checks(h: &mut H, kind: &str) -> Vec<Value> {
    let v = h.run("checks", json!({"limit": 500})).unwrap();
    v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == kind).cloned().collect()
}

#[test]
fn the_part_of_the_half_that_is_not_drawn_is_listed() {
    let mut h = H::new(0x47_01);
    let x = connector(&mut h, "plug");
    part(&mut h, "-X10.P", "PLUG-1");
    h.run("partline", json!({"device": x, "add": {"part_number": "HOOD-1", "maker": "Generic"}})).unwrap();
    // The other half alone has no part: it is what the plug goes into, and nobody is asked for one.
    assert!(checks(&mut h, "no-part").is_empty());
    part(&mut h, "-X10.S", "SOCKET-1");
    once(&mut h, "PLUG-1", Some("+CP1"), &["-X10.P"]);
    once(&mut h, "SOCKET-1", Some("+CP1"), &["-X10.S"]);
    // A line that names no half stays with the half that is drawn.
    once(&mut h, "HOOD-1", Some("+CP1"), &["-X10.P"]);
}

#[test]
fn the_parts_of_a_device_with_no_tag_are_listed() {
    let mut h = H::new(0x48_01);
    h.run("designationadd", json!({"aspect": "location", "code": "+FIELD"})).unwrap();
    let id = |v: Value| v["device"].as_str().unwrap().to_string();
    let sensor = id(place(&mut h, "prox3", (100.0, 100.0)));
    let plug = id(place(&mut h, "coil", (160.0, 100.0)));
    h.run("subpart", json!({"device": plug, "of": sensor, "name": "X01"})).unwrap();
    h.run("setlocation", json!({"device": plug, "value": "+FIELD"})).unwrap();
    part(&mut h, &plug, "PLUG-4");
    h.run("partline", json!({"device": plug, "add": {"part_number": "CLIP-1", "maker": "Generic"}})).unwrap();
    // Taken off its device it has no name of its own yet; what was bought for it still is.
    h.run("subpart", json!({"device": plug})).unwrap();
    once(&mut h, "PLUG-4", Some("+FIELD"), &[]);
    once(&mut h, "CLIP-1", Some("+FIELD"), &[]);
    // With no main part its lines are still listed.
    h.run("partset", json!({"device": plug, "remove": true})).unwrap();
    once(&mut h, "CLIP-1", Some("+FIELD"), &[]);
}
