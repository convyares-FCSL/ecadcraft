//! A cable list as cables, and a wire list on the wires that are drawn (docs/user/cables.md, docs/user/wires.md).

use ecad_model::{Cable, Document};
use serde_json::json;

use super::devices::{import, problem, state};
use crate::common::{H, id};

fn cable<'a>(doc: &'a Document, tag: &str) -> &'a Cable {
    doc.cables().values().find(|c| c.tag() == Some(tag)).unwrap_or_else(|| panic!("no {tag}"))
}

#[test]
fn a_cable_list_makes_and_changes_cables_in_one_step() {
    let mut h = H::new(0x71);
    h.run("cablenew", json!({"tag": "W1", "description": "Old words", "length": "5"})).unwrap();
    let before = h.doc();
    let list = "Cable;Description;Cores;Size (mm²);Length (m);From;To;Manufacturer;Remarks\n\
                W1;Feed pump;;;;;;;x\n\
                W2;Heater;4G;2,5;12,5;+CP1;+FIELD;Acme;x\n\
                W3;;0;;;-K1;;;x\n\
                W2;Again;;;;;;;x\n\
                W4;;5;1,5;;;;;x\n\
                W6;;BN, BK;1,5;;;;;x\n";
    let seen = import(&mut h, list, json!({"kind": "cables", "dry_run": true})).unwrap();
    assert_eq!(h.doc(), before, "a preview writes nothing");
    assert_eq!([2, 3, 4, 5].map(|r| state(&seen, r).to_string()), ["changed", "new", "new", "unread"], "{seen}");
    assert_eq!(problem(&seen, 4).0, "C", "cores that do not read are said, and the cable still comes in");
    let head = h.head();
    let done = import(&mut h, list, json!({"kind": "cables", "based_on": seen["based_on"]})).unwrap();
    assert_eq!(done["rows"], seen["rows"]);
    assert_eq!(h.head(), head + 1);
    let doc = h.doc();
    let old = cable(&doc, "-W01");
    assert_eq!(old.description().unwrap().to_string(), "Feed pump");
    assert_eq!(old.length, cable(&before, "-W01").length, "a blank cell changes nothing");
    let new = cable(&doc, "-W02");
    assert_eq!(new.offer.as_ref().unwrap().to_string(), "4G2.5", "the size goes with the cores");
    let offered = |tag: &str| cable(&doc, tag).offer.as_ref().unwrap().to_string();
    // A bare count does not say whether one is the earth, and neither does the cable; cores by name take no size.
    assert_eq!(["-W04", "-W06"].map(offered), ["5x1.5", "BN, BK"]);
    assert_eq!(problem(&seen, 7).0, "D");
    assert_eq!(new.length.unwrap().to_string(), "12.5");
    assert!(new.ends.from.location.is_some() && new.ends.to.location.is_some());
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn a_wire_list_changes_the_drawn_wires_and_makes_none() {
    let mut h = H::new(0x72);
    let at = [20.0, 60.0, 100.0, 140.0].map(|x| [x, 100.0]);
    for (at, tag) in at.iter().zip(["X1", "X2", "X3", "X4"]) {
        h.run("place", json!({"symbol": "terminal_block", "at": at, "tag": tag})).unwrap();
    }
    let wires: Vec<ecad_model::WireId> =
        [(0, 1), (2, 3)].map(|(a, b)| id(&h.run("wire", json!({"points": [at[a], at[b]]})).unwrap(), "wire")).to_vec();
    h.run("wirenumber", json!({"wire": wires[0].hex(), "value": "71"})).unwrap();
    h.run("wirenumber", json!({"wire": wires[1].hex(), "value": "72"})).unwrap();
    let doc = h.doc();
    let point = |w: ecad_model::WireId, e: usize| {
        let p = &doc.connection_points()[&doc.wires()[&w].ends[e]];
        format!("{}:{}", doc.devices()[&p.device().unwrap()].tag().unwrap().replace("-X0", "X"), p.label.as_ref().unwrap())
    };
    // The far end first, and the tags without their dash and zero, as a list may write them.
    let list = format!(
        "Wire no,From,To,Size,Colour\n73,{},{},2.5,BU\n72,,,,RD\n,{},{},1.5,\n71,X1:99,X2:99,1.5,\n",
        point(wires[0], 1),
        point(wires[0], 0),
        point(wires[0], 0),
        point(wires[1], 0),
    );
    let done = import(&mut h, &list, json!({"kind": "wires"})).unwrap();
    assert_eq!([2, 3, 4, 5].map(|r| state(&done, r).to_string()), ["changed", "changed", "unread", "unread"], "{done}");
    let after = h.doc();
    assert_eq!(after.wires().len(), doc.wires().len());
    let [a, b] = [&after.wires()[&wires[0]], &after.wires()[&wires[1]]];
    assert_eq!((a.number_text(), a.size.map(|s| s.to_string()).as_deref()), (Some("73"), Some("2.5")));
    assert_eq!((b.number_text(), b.colours.as_ref().map(ToString::to_string).as_deref()), (Some("72"), Some("RD")));
    // A number another net has is said, never given twice.
    let taken = import(&mut h, &format!("No,From,To\n72,{},{}\n", point(wires[0], 0), point(wires[0], 1)), json!({"kind": "wires"})).unwrap();
    assert!(problem(&taken, 2).1.contains("72"), "{taken}");
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), doc);
}
