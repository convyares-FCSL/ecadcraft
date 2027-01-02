//! A connection point's protective earth: set from its symbol when the point is made (a PE
//! terminal block, a terminal keyed `PE`, a point whose symbol says it), stored on the point, and a Checks row when the symbol
//! showing it now disagrees.

use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::json;

use crate::common::{H, id};

/// The points of device `c` by label, with whether each is a protective earth point.
fn earth(h: &mut H, c: DeviceId) -> Vec<(String, bool)> {
    let doc = h.doc();
    let mut v: Vec<(String, bool)> =
        doc.connection_points_of(c).map(|(_, p)| (p.label.as_ref().map(ToString::to_string).unwrap_or_default(), p.protective_earth)).collect();
    v.sort();
    v
}

fn mismatches(h: &mut H) -> Vec<String> {
    let all = h.run("checks", json!({"kinds": ["symbol-mismatch"], "limit": 100})).unwrap();
    all["checks"].as_array().cloned().unwrap_or_default().iter().map(|c| c["which"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn a_pe_point_is_stored_from_its_symbol_and_a_symbol_that_disagrees_is_a_check() {
    let mut h = H::new(0x00d4_0502);
    let m: DeviceId = id(&crate::common::place(&mut h, "motor3", (100.0, 100.0)), "device");
    assert_eq!(earth(&mut h, m), [("PE".into(), true), ("U1".into(), false), ("V1".into(), false), ("W1".into(), false)]);
    let x: DeviceId = id(&crate::common::place(&mut h, "terminal_block_pe", (200.0, 100.0)), "device");
    assert!(earth(&mut h, x).iter().all(|(_, pe)| *pe), "{:?}", earth(&mut h, x));
    let k: DeviceId = id(&crate::common::place(&mut h, "terminal_block", (300.0, 100.0)), "device");
    assert!(earth(&mut h, k).iter().all(|(_, pe)| !*pe), "{:?}", earth(&mut h, k));
    assert!(mismatches(&mut h).is_empty(), "{:?}", mismatches(&mut h));
    // Stored data that differs from the symbol (as a file or a merge may hold it) is flagged.
    let doc = h.doc();
    let (u1, before): (ConnectionPointId, _) =
        doc.connection_points_of(m).find(|(_, p)| p.label.as_deref() == Some("U1")).map(|(t, p)| (t, p.clone())).unwrap();
    let after = ecad_model::ConnectionPoint { protective_earth: true, ..before.clone() };
    let ops = vec![
        ecad_model::Op::RemoveConnectionPoint { id: u1, connection_point: before },
        ecad_model::Op::AddConnectionPoint { id: u1, connection_point: after },
    ];
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "hand-made", ops)).unwrap();
    let rows = mismatches(&mut h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].ends_with(":U1 is a protective earth point; its symbol draws none"), "{rows:?}");
}

/// A symbol says of each point whether it is earth, whatever its key; a new version brings that to the copies, except where a
/// point was set otherwise.
#[test]
fn a_symbol_says_which_of_its_points_are_earth() {
    let mut h = H::new(0x00d4_0503);
    let bar = |first: serde_json::Value, pe: serde_json::Value| {
        json!({
            "name": "Ground bar", "key": "ownbar",
            "graphics": [{"kind": "line", "a": [0, 0], "b": [10, 0]}],
            "points": [{"key": "1", "at": [0, 0], "earth": first}, {"key": "2", "at": [5, 0]}, {"key": "PE", "at": [10, 0], "earth": pe}],
            "slots": [{"text": "tag", "at": [-8, 0]}], "defaults": {"prefix": "XE"},
        })
    };
    let def = h.run("symbolnew", bar(json!(true), json!(false))).unwrap()["definition"].clone();
    let [a, b]: [DeviceId; 2] = [100.0, 200.0].map(|x| id(&crate::common::place(&mut h, "ownbar", (x, 100.0)), "device"));
    let said = |one: bool, pe: bool| [("1".to_string(), one), ("2".to_string(), false), ("PE".to_string(), pe)];
    let keyed = |h: &mut H, c: DeviceId| {
        let doc = h.doc();
        let mut v: Vec<(String, bool)> =
            doc.connection_points_of(c).map(|(_, p)| (p.key.as_ref().map(ToString::to_string).unwrap_or_default(), p.protective_earth)).collect();
        v.sort();
        v
    };
    assert_eq!(keyed(&mut h, a), said(true, false));
    assert!(mismatches(&mut h).is_empty(), "{:?}", mismatches(&mut h));
    // One that differs from its symbol stays as it is.
    let doc = h.doc();
    let (t, before) = doc.connection_points_of(b).find(|(_, p)| p.key.as_ref().is_some_and(|k| *k == ecad_model::PointKey::def("1"))).unwrap();
    let (before, after) = (before.clone(), ecad_model::ConnectionPoint { protective_earth: false, ..before.clone() });
    let ops = vec![
        ecad_model::Op::RemoveConnectionPoint { id: t, connection_point: before },
        ecad_model::Op::AddConnectionPoint { id: t, connection_point: after },
    ];
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "hand-made", ops)).unwrap();
    // Left out, the key says it: PE is earth and 1 is not.
    let mut edit = bar(json!(null), json!(null));
    edit["definition"] = def;
    let impact = h.run("symbolimpact", edit.clone()).unwrap().to_string();
    assert!(impact.contains("1 is not earth") && impact.contains("PE is earth"), "{impact}");
    edit["update"] = json!("all");
    assert_eq!(h.run("symboledit", edit).unwrap()["updated"], 2);
    assert_eq!(keyed(&mut h, a), said(false, true));
    assert_eq!(keyed(&mut h, b), said(false, true));
}

/// A symbol made from a device drawn in plain lines says of a point what its key does not.
#[test]
fn a_symbol_made_from_a_drawing_keeps_which_points_are_earth() {
    let mut h = H::new(0x00d4_0504);
    let page = h.first_page();
    h.run("line", json!({"points": [[100, 100], [120, 100]]})).unwrap();
    let handles: Vec<String> = h.lines_on(page).iter().map(|x| x.hex()).collect();
    let c: DeviceId = id(&h.run("convertcomponent", json!({"handles": handles})).unwrap(), "device");
    let first = h.rep_handles(page, c)[0].clone();
    for (x, label) in [(100, "1"), (110, "2"), (120, "PE")] {
        h.run("addconnectionpoint", json!({"handle": first, "at": [x, 100], "label": label})).unwrap();
    }
    // Point 1 is earth, and PE is not.
    let doc = h.doc();
    let ops = doc.connection_points_of(c).filter(|(_, p)| p.label.as_deref() != Some("2")).flat_map(|(t, p)| {
        let after = ecad_model::ConnectionPoint { protective_earth: p.label.as_deref() == Some("1"), ..p.clone() };
        [
            ecad_model::Op::RemoveConnectionPoint { id: t, connection_point: p.clone() },
            ecad_model::Op::AddConnectionPoint { id: t, connection_point: after },
        ]
    });
    let ops = ops.collect();
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "hand-made", ops)).unwrap();
    let made = json!({"device": c.hex(), "name": "Bar", "key": "madebar", "defaults": {"prefix": "XE"}, "slots": [{"text": "tag", "at": [95, 105]}]});
    let made = h.run("makesymbol", made).unwrap();
    let doc = h.doc();
    let of = |key: &str| {
        doc.definitions()[&id(&made, "definition")].connection_points.iter().find(|p| p.key == ecad_model::PointKey::def(key)).unwrap().earth
    };
    assert_eq!([of("1"), of("2"), of("PE")], [Some(true), None, Some(false)]);
}

/// Of an L/N/PE terminal the PE level is earth and the two others are not, drawn whole or a level at a time, and its strip
/// shows that level alone as PE.
#[test]
fn of_an_lnpe_terminal_the_pe_level_alone_is_earth() {
    use ecad_electrical::{reports::PageCx, reports::kept::ReportModels, terminal_strips::strip_model::Strips};
    let mut h = H::new(0x00d4_0505);
    let whole: DeviceId = id(&crate::common::place(&mut h, "terminal_block_lnpe", (100.0, 200.0)), "device");
    let apart: DeviceId = id(&crate::common::place(&mut h, "terminal_block_lnpe.1", (200.0, 200.0)), "device");
    for (symbol, x) in [("terminal_block_lnpe.2", 220), ("terminal_block_lnpe.3", 240)] {
        h.run("place", json!({"symbol": symbol, "at": [x, 200], "device": apart.hex(), "position": "1"})).unwrap();
    }
    let doc = h.doc();
    for c in [whole, apart] {
        let mut points: Vec<(String, bool)> =
            doc.connection_points_of(c).map(|(_, p)| (p.key.as_ref().map(ToString::to_string).unwrap_or_default(), p.protective_earth)).collect();
        points.sort();
        let want = [(".1.1", false), (".1.2", false), (".2.1", false), (".2.2", false), (".3.1", true), (".3.2", true)];
        assert_eq!(points, want.map(|(k, pe)| (k.to_string(), pe)));
    }
    let built = Strips::build(&doc, &ReportModels::build(&doc), &PageCx::of(&doc));
    let rows: Vec<Vec<(u32, bool)>> = built.sorted().iter().map(|s| s.rows.iter().map(|r| (r.level, r.pe)).collect()).collect();
    assert_eq!(rows, vec![vec![(1, false), (2, false), (3, true)]; 2]);
    assert!(mismatches(&mut h).is_empty(), "{:?}", mismatches(&mut h));
}
