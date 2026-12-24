//! MCP contract: a connection point's role through `execute`. A power supply placed from its symbol has
//! its mains points as its supply side and its other points as outputs; `pointrole` changes one in one
//! transaction by the agent (`ModifyConnectionPoint`), undone by one undo; a point the device lacks is
//! refused in words; with writes off it is refused.

use ecad_engine::agent::policy;
use ecad_model::{Document, Op, PointRole};
use serde_json::json;

use crate::common::{assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0257;

/// Each point of device `hex`: its label and role.
fn roles(doc: &Document, hex: &str) -> Vec<(String, Option<PointRole>)> {
    let c = doc.devices().keys().copied().find(|d| d.hex() == hex).expect("the device");
    doc.connection_points_of(c).map(|(_, x)| (x.label.as_ref().map(ToString::to_string).unwrap_or_default(), x.role)).collect()
}

fn is_mains(label: &str) -> bool {
    matches!(label.to_ascii_uppercase().as_str(), "L" | "L1" | "L2" | "L3" | "N" | "PE")
}

#[test]
fn a_power_supply_starts_with_its_marking_and_pointrole_changes_one_undoably() {
    let mut c = writer(SEED);
    let g = c.exec("place", json!({"symbol": "psu", "at": [60, 60]}))["device"].as_str().unwrap().to_string();
    let points = roles(&c.doc(), &g);
    assert!(points.iter().any(|(l, _)| is_mains(l)), "{points:?}");
    assert!(points.iter().any(|(l, _)| !is_mains(l)), "{points:?}");
    for (label, role) in &points {
        let want = if is_mains(label) { PointRole::Supply } else { PointRole::Output };
        assert_eq!(*role, Some(want), "{label}");
    }
    let (mains, _) = points.iter().find(|(l, _)| is_mains(l)).cloned().unwrap();

    let before = c.log().len();
    let r = c.exec("pointrole", json!({"device": g, "point": mains, "role": "output"}));
    assert_eq!(r["changed"], json!(true), "{r}");
    assert_eq!(r["role"], json!("output"), "{r}");
    let t = assert_one_by_agent(&mut c, before, "pointrole");
    assert!(matches!(t.ops.as_slice(), [Op::ModifyConnectionPoint { .. }]), "{:?}", t.ops);
    assert!(roles(&c.doc(), &g).contains(&(mains.clone(), Some(PointRole::Output))));

    // Setting what it already has records nothing.
    let before = c.log().len();
    let r = c.exec("pointrole", json!({"device": g, "point": mains, "role": "output"}));
    assert_eq!(r["changed"], json!(false), "{r}");
    assert_eq!(c.log().len(), before);

    c.exec("undo", json!({"count": 1}));
    assert!(roles(&c.doc(), &g).contains(&(mains.clone(), Some(PointRole::Supply))), "one undo restores the supply side");

    // Setting the polarity leaves the role as it is; `none` clears it; neither is refused.
    c.exec("pointrole", json!({"device": g, "point": mains, "polarity": "minus"}));
    assert!(roles(&c.doc(), &g).contains(&(mains.clone(), Some(PointRole::Supply))));
    let m = c.refused("execute", json!({"command": "pointrole", "params": {"device": g, "point": mains}}));
    assert!(m.contains("polarity"), "{m}");
    c.exec("pointrole", json!({"device": g, "point": mains, "role": "none"}));
    assert!(roles(&c.doc(), &g).contains(&(mains, None)));
}

#[test]
fn a_point_the_device_lacks_is_refused_in_words() {
    let mut c = writer(SEED);
    let g = c.exec("place", json!({"symbol": "psu", "at": [60, 60]}))["device"].as_str().unwrap().to_string();
    let m = c.refused("execute", json!({"command": "pointrole", "params": {"device": g, "point": "Q9", "role": "supply"}}));
    assert!(m.contains("no connection point Q9"), "{m}");
}

#[test]
fn a_coil_starts_with_no_role() {
    let mut c = writer(SEED);
    let k = c.exec("place", json!({"symbol": "coil", "at": [60, 60]}))["device"].as_str().unwrap().to_string();
    assert!(roles(&c.doc(), &k).iter().all(|(_, r)| r.is_none()));
}

#[test]
fn with_writes_off_pointrole_is_refused() {
    let mut c = reader();
    let m = c.refused("execute", json!({"command": "pointrole", "params": {"device": "-G1", "point": "L", "role": "supply"}}));
    assert_eq!(m, policy::WRITES_OFF);
}
