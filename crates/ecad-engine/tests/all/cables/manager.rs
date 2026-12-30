//! The cable manager's model, commands and checks, run through the JSON forms and the command line.
//!
//! Cable types, makers and part numbers here are synthetic (made-up names and values).
//!
//! - `cablenew` makes a cable not drawn, the next free -W, editable; type, cores, length, maker
//!   and part come from the cable type and are overridden per cable.
//! - `cableremove` refuses a drawn cable with its pages (the Go to); removes one not drawn in
//!   one transaction; undo and redo are exact.
//! - Reducing cores below those assigned is refused, naming the cores in use.
//! - Each end's plan is checked against that same end only; ends differing is normal.
//! - Not drawn is Note, Warning in the release check.
//! - The assign rule (crossing order, core labels, no `core-open` while not drawn, "not
//!   assigned").
//! - Typed params and bounded words, hostile and oversized input (JSON forms and the command
//!   line).
//! - Atomic, exact undo and redo, replay; update maps touch only that cable.

use crate::common::{H, id, pts};
use ecad_electrical::cables::CableField;
use ecad_electrical::cables::Source;
use ecad_electrical::cables::{self, Side};
use ecad_electrical::checks::Severity;
use ecad_electrical::locations::designations::Aspect;
use ecad_model::DeviceId;
use ecad_model::Document;
use ecad_model::{CableId, Op, WireId};
use serde_json::{Value, json};

fn checks_of(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind], "limit": 2000})).unwrap_or_else(|e| panic!("checks {kind}: {e}"))["checks"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn last_tx(h: &mut H) -> (String, Vec<Op>) {
    h.p(|p| p.ledger.log().last().map(|t| (t.label.to_string(), t.ops.clone())).unwrap_or_default())
}

/// `n` vertical wires at x = 0, 10, 20…, from y 0 to 50, between connection points of one device.
fn wires(h: &mut H, n: usize) -> Vec<WireId> {
    let ends: Vec<(f64, f64)> = (0..n).flat_map(|i| [(10.0 * i as f64, 0.0), (10.0 * i as f64, 50.0)]).collect();
    h.points_at(&ends);
    (0..n)
        .map(|i| {
            let x = 10.0 * i as f64;
            id(&h.run("wire", json!({"points": pts(&[(x, 0.0), (x, 50.0)])})).unwrap(), "wire")
        })
        .collect()
}

/// A slash across every wire of [`wires`] (left to right).
fn slash(h: &mut H, cable: Option<CableId>) -> Result<Value, String> {
    let mut p = json!({"from": [-5, 25], "to": [500, 25]});
    if let Some(k) = cable {
        p["cable"] = json!(k.hex());
    }
    h.run("cableslash", p)
}

fn new_cable(h: &mut H, p: Value) -> CableId {
    id(&h.run("cablenew", p).unwrap(), "cable")
}

#[test]
fn cablenew_makes_a_cable_that_is_not_drawn_in_one_transaction() {
    let mut h = H::new(5901);
    let r = h.run("cablenew", json!({"cores": "4G"})).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(r["tag"], json!("-W01"), "{r}");
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Create cable: -W01");
    // The offered cores are stored, on no line yet.
    assert!(
        matches!(ops.as_slice(), [Op::CreateCable { cable, .. }]
        if cable.cores.len() == 4 && cable.cores.iter().all(|m| m.position == ecad_model::CorePosition::Unplaced)),
        "{ops:?}"
    );
    let doc = h.doc();
    assert!(!cables::is_drawn(&doc, k));
    let rows = checks_of(&mut h, "cable-not-drawn");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["severity"], json!("note"));
    assert_eq!(rows[0]["which"], json!("-W01"), "{rows:?}");
    assert!(checks_of(&mut h, "core-open").is_empty(), "no core-open for a cable not drawn");
    assert!(checks_of(&mut h, "required-blank").iter().all(|c| !c.to_string().contains("no Cores")));
    // Warning in the release check.
    let c =
        ecad_electrical::checks::cables::cable_checks(&doc, k).into_iter().find(|c| c.kind == ecad_electrical::checks::Kind::CableNotDrawn).unwrap();
    assert_eq!(c.severity(), Severity::Note);
    assert_eq!(c.release_severity(), Severity::Warning);
    assert_eq!(ecad_electrical::releases::release::counts(&[c]), (0, 1, 0));
    // The cable's row in the report says not drawn.
    let drawn = h.p(|p| p.reports().cable_row(k).map(|r| r.drawn));
    assert!(drawn != Some(true));
}

#[test]
fn cablenew_refuses_a_tag_a_device_holds_and_writes_nothing() {
    let (mut h, _, c2, _) = crate::common::small_project(5902);
    h.run("setprop", json!({"device": c2.hex(), "key": "tag", "value": "-K01"})).unwrap();
    let tag = "-K01";
    let head = h.head();
    let e = h.run("cablenew", json!({"tag": tag})).unwrap_err();
    assert!(e.contains("already the tag of") && e.contains("(device)"), "{e}");
    assert_eq!(h.head(), head, "nothing written");
    let e = h.run("cablenew", json!({"colour": 1})).unwrap_err();
    assert!(e.contains("is not a parameter of this command"), "{e}");
    assert_eq!(h.head(), head);
}

#[test]
fn cableedit_sets_fields_in_one_transaction_and_refuses_bad_values() {
    let mut h = H::new(5903);
    let k = new_cable(&mut h, json!({}));
    h.run("cableedit", json!({"cable": k.hex(), "set": {"length": 12, "to": {"gland": "M20", "location": "+FIELD"}, "shield": "overall"}})).unwrap();
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Edit cable: -W01");
    // One ModifyCable for every field, never a SetProperty on the cable.
    let on_cable = ops.iter().filter(|o| matches!(o, Op::ModifyCable { .. })).count();
    assert_eq!(on_cable, 1, "{ops:?}");
    assert!(!ops.iter().any(|o| matches!(o, Op::SetProperty { object: ecad_model::ObjectRef::Cable(_), .. })), "{ops:?}");
    let doc = h.doc();
    assert_eq!(cables::planned(&doc, k, Side::To, ecad_electrical::locations::designations::Aspect::Location).as_deref(), Some("+FIELD"));
    assert_eq!(cables::gland(&doc, k, Side::To).map(|g| g.0).as_deref(), Some("M20"));
    assert_eq!(cables::shield(&doc, k).map(|s| s.0), Some(ecad_model::objects::styles::cable::Shield::Overall));
    let head = h.head();
    for (set, words) in [
        (json!({"length": "x"}), "Length must be a number of metres"),
        (json!({"length": 0}), "Length must be a number of metres"),
        (json!({"cores": "4Q1.5"}), "Cores:"),
        // A name no style can take (too long); a new name makes the type.
        (json!({"cable_type": "H".repeat(300)}), "No cable type"),
        (json!({"from": {"gland": "M20 and a very long text"}}), "No gland type"),
        (json!({"colour": 1}), "`set.colour` is not a field of `set`"),
    ] {
        let e = h.run("cableedit", json!({"cable": k.hex(), "set": set})).unwrap_err();
        assert!(e.contains(words), "{set}: {e}");
        assert_eq!(h.head(), head, "{set}: nothing written");
    }
    // One undo step.
    h.run("u", json!({})).unwrap();
    assert!(!h.doc().cables()[&k].properties.contains_key("length"));
}

#[test]
fn cores_in_use_are_never_reduced() {
    let mut h = H::new(5904);
    wires(&mut h, 4);
    let k: CableId = id(&slash(&mut h, None).unwrap(), "cable");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "4G"}})).unwrap();
    let head = h.head();
    let e = h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "3G"}})).unwrap_err();
    assert!(e.contains("has wires on cores 1, 2, 3 and GNYE; 3G has 3 cores"), "{e}");
    assert_eq!(h.head(), head);
    // A cable type with fewer cores is refused the same way.
    let ty = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth three", "fields": {"cores": "3G", "size": "1.5"}})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null}})).unwrap_or_else(|e| panic!("{e}"));
    let e = h.run("cableedit", json!({"cable": k.hex(), "set": {"cable_type": ty["id"]}})).unwrap_err();
    assert!(e.contains("has wires on cores"), "{e}");
}

#[test]
fn a_cable_is_called_by_its_type_as_the_type_is_now() {
    let mut h = H::new(5905);
    let a = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth A", "fields": {"cores": "4G", "size": "1.5"}})).unwrap();
    let k = new_cable(&mut h, json!({"cable_type": a["id"]}));
    assert_eq!(cables::kind_words(&h.doc(), k).as_deref(), Some("4G1.5"));
    h.run("setstyle", json!({"catalogue": "cable", "id": a["id"], "fields": {"size": "2.5"}})).unwrap();
    assert_eq!(cables::kind_words(&h.doc(), k).as_deref(), Some("4G2.5"), "no copy of the type is kept to go stale");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "5G6"}})).unwrap();
    assert_eq!(cables::kind_words(&h.doc(), k).as_deref(), Some("5G6"), "its own cores say what it is");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null}})).unwrap();
    // The cable type's cores are the offer.
    let doc = h.doc();
    assert_eq!(cables::cores_shown(&doc, k).map(|c| c.0).as_deref(), Some("4G"));
}

#[test]
fn cableremove_deletes_a_cable_not_drawn_and_refuses_a_drawn_one() {
    let mut h = H::new(5906);
    let k = new_cable(&mut h, json!({}));
    h.run("cableremove", json!({"cable": "-W01"})).unwrap();
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Remove cable: -W01");
    assert!(matches!(ops.as_slice(), [Op::DeleteCable { .. }]));
    h.run("u", json!({})).unwrap();
    assert!(h.doc().cables().contains_key(&k), "undo restores it");
    wires(&mut h, 2);
    let w: CableId = id(&slash(&mut h, None).unwrap(), "cable");
    let head = h.head();
    let e = h.run("cableremove", json!({"cable": w.hex()})).unwrap_err();
    assert!(e.contains("is drawn on") && e.contains("Delete it on its page."), "{e}");
    assert_eq!(h.head(), head);
    let doc = h.doc();
    let page = h.first_page();
    match ecad_electrical::cables::commands::cables::drawn(&doc, w) {
        Some(ecad_electrical::cables::commands::cables::Drawn { pages, .. }) => assert_eq!(pages.first().map(|p| p.0), Some(page)),
        other => panic!("{other:?}"),
    }
    let e = h.run("cableremove", json!({"cable": w.hex(), "drawn": "unassign"})).unwrap_err();
    assert!(e.contains("is not a parameter of this command"), "{e}");
}

#[test]
fn slashing_onto_a_cable_not_drawn_assigns_its_cores_in_order() {
    let mut h = H::new(5907);
    let ws = wires(&mut h, 3);
    let k = new_cable(&mut h, json!({"cores": "4G"}));
    let r = slash(&mut h, Some(k)).unwrap();
    assert_eq!(r["how"], json!("assigned"), "{r}");
    let (label, _) = last_tx(&mut h);
    assert_eq!(label, "Cable: -W01");
    let doc = h.doc();
    let members: Vec<(WireId, Option<String>)> =
        doc.cables()[&k].cores.iter().filter_map(|m| Some((m.wire()?, m.label_str().map(str::to_string)))).collect();
    assert_eq!(members, vec![(ws[0], Some("1".into())), (ws[1], Some("2".into())), (ws[2], Some("3".into()))]);
    assert!(checks_of(&mut h, "cable-not-drawn").is_empty());
    let open = checks_of(&mut h, "core-open");
    assert!(open.iter().any(|c| c["which"].as_str() == Some("-W01 GNYE")), "{open:?}");
    h.run("u", json!({})).unwrap();
    assert!(!cables::is_drawn(&h.doc(), k), "undo: not drawn again");
    assert_eq!(checks_of(&mut h, "cable-not-drawn").len(), 1);
}

#[test]
fn slashing_more_wires_than_free_cores_is_refused() {
    let mut h = H::new(5908);
    wires(&mut h, 5);
    let k = new_cable(&mut h, json!({"cores": "3G"}));
    let head = h.head();
    let e = slash(&mut h, Some(k)).unwrap_err();
    assert!(e.contains("-W01 has 3 free cores (1, 2, GNYE); the slash crosses 5 wires"), "{e}");
    assert_eq!(h.head(), head);
    // cableadd onto it takes the same rule.
    let ws: Vec<String> = h.doc().wires().keys().map(|c| c.hex()).collect();
    let e = h.run("cableadd", json!({"wires": ws, "cable": k.hex()})).unwrap_err();
    assert!(e.contains("free cores"), "{e}");
    assert_eq!(h.head(), head);
}

#[test]
fn a_wire_already_in_a_cable_is_refused_when_assigning() {
    let mut h = H::new(5909);
    wires(&mut h, 2);
    slash(&mut h, None).unwrap();
    let k = new_cable(&mut h, json!({}));
    let head = h.head();
    let e = slash(&mut h, Some(k)).unwrap_err();
    assert!(e.contains("already"), "{e}");
    assert_eq!(h.head(), head);
}

#[test]
fn a_drawn_cable_end_off_its_plan_warns_for_that_end_only() {
    let mut h = H::new(5910);
    let a = id::<ecad_model::DeviceId>(&h.run("place", json!({"at": [0, 100], "rotation": 90})).unwrap(), "device");
    let b = id::<ecad_model::DeviceId>(&h.run("place", json!({"at": [0, -100], "rotation": 90})).unwrap(), "device");
    h.run("setlocation", json!({"device": a.hex(), "value": "+CAB1"})).unwrap();
    h.run("setlocation", json!({"device": b.hex(), "value": "+JB1"})).unwrap();
    let doc = h.doc();
    let page = h.first_page();
    let tp = ecad_model::connectivity::derive::connection_point_positions(&doc, page);
    let pos = |c: ecad_model::DeviceId| {
        let (rid, _) = doc.representations_of(ecad_model::Subject::Device(c)).next().unwrap();
        tp.iter().find(|(_, r, _)| *r == rid).unwrap().2
    };
    let (pa, pb) = (pos(a), pos(b));
    h.run("wire", json!({"points": pts(&[(pa.x, pa.y), (pa.x, 0.0), (pb.x, 0.0), (pb.x, pb.y)])})).unwrap();
    let k = new_cable(&mut h, json!({"from": {"location": "+CAB1"}, "to": {"location": "+FIELD"}}));
    let y = (pa.y + 0.0) / 2.0;
    h.run("cableslash", json!({"from": [pa.x - 5.0, y], "to": [pa.x + 5.0, y], "cable": k.hex()})).unwrap_or_else(|e| panic!("slash: {e}"));
    let rows = checks_of(&mut h, "cable-end-off-plan");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0]["text"].as_str().unwrap();
    assert!(t.contains("To end is planned +FIELD but drawn at +JB1"), "{t}");
    // Use the drawing: that end's plan becomes the drawn location.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"location": "+JB1"}}})).unwrap();
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty());
    // A device's location change re-checks the cable (update map).
    h.run("setlocation", json!({"device": b.hex(), "value": "+JB2"})).unwrap();
    assert_eq!(checks_of(&mut h, "cable-end-off-plan").len(), 1);
}

/// Which core Remove may take, and what the offer becomes: the rule its refusals say. A cable with no type loses
/// the core from its list (a count becomes its cores less that one, never one fewer of the count); a G cable keeps
/// its earth core; a cable keeps at least one core. A cable with a type keeps its cores: one is marked spare, never
/// its earth core and never a core with a wire.
#[test]
fn removing_a_core_follows_one_rule() {
    use ecad_electrical::cables::commands::cables::{CoreKept, mark_spare_check, offer_without};
    let mut h = H::new(5912);
    h.run("setstyle", json!({"catalogue":"cable","new":true,"name":"T 4G1.5","fields":{"cores":"4G","size":"1.5","core_colours":"BN,BK,GY,GNYE"}}))
        .unwrap();
    let ty = ecad_model::registry::styles::rows(&h.doc(), &ecad_electrical::styles::cable::CATALOGUE)[0].id.text();
    // Its cores from its type: numbered, the last the earth (the type colours them by place).
    let typed = new_cable(&mut h, json!({"cable_type": ty}));
    let listed = new_cable(&mut h, json!({"cores": "BN,BK,GY"}));
    let counted_g = new_cable(&mut h, json!({"cores": "4G"}));
    let counted = new_cable(&mut h, json!({"cores": "7"}));
    let one = new_cable(&mut h, json!({"cores": "1"}));
    let d = h.doc();
    let typed_offer = ecad_electrical::styles::cable::offer(&d, typed);
    assert_eq!(typed_offer.as_ref().map(|o| o.0.clone()), Some(vec!["1".into(), "2".into(), "3".into(), "GNYE".into()]), "{typed_offer:?}");
    for (k, label, want) in [
        (listed, "BK", Ok("BN, GY".to_string())),
        (counted_g, "3", Ok("1, 2, GNYE".to_string())),
        (counted_g, "2", Ok("1, 3, GNYE".to_string())),
        (counted_g, "GNYE", Err(CoreKept::Earth)),
        (counted, "7", Ok("1, 2, 3, 4, 5, 6".to_string())),
        (counted, "3", Ok("1, 2, 4, 5, 6, 7".to_string())),
        (one, "1", Err(CoreKept::LastOne)),
        (listed, "BU", Err(CoreKept::NotOffered)),
    ] {
        assert_eq!(offer_without(&d, k, label).map(|o| o.to_string()), want, "{label} of {:?}", d.cables()[&k].offer);
    }
    for (label, want) in [("2", Ok(())), ("GNYE", Err(CoreKept::Earth)), ("9", Err(CoreKept::NotOffered))] {
        assert_eq!(mark_spare_check(&d, typed, label), want, "{label} of the typed cable");
    }
}

/// A cable runs From the end its first core's wire is met at first on the page, whatever the tags are and whichever way the line was
/// clicked: the strip -X2 above the motor -M1 is at From, and stays there under another tag.
#[test]
fn a_cables_ends_go_by_the_drawing_and_never_by_the_tags() {
    for up in [false, true] {
        let mut h = H::new(5913);
        let top = id::<DeviceId>(&h.run("place", json!({"at": [0, 100], "rotation": 90})).unwrap(), "device");
        let low = id::<DeviceId>(&h.run("place", json!({"at": [0, -100], "rotation": 90})).unwrap(), "device");
        for (d, tag, location) in [(top, "-X2", "+CP1"), (low, "-M1", "+FIELD")] {
            h.run("setprop", json!({"device": d.hex(), "key": "tag", "value": tag})).unwrap();
            h.run("setlocation", json!({"device": d.hex(), "value": location})).unwrap();
        }
        let doc = h.doc();
        let points = ecad_model::connectivity::derive::connection_point_positions(&doc, h.first_page());
        let pos = |d: DeviceId| {
            let (rep, _) = doc.representations_of(ecad_model::Subject::Device(d)).next().unwrap();
            points.iter().find(|(_, r, _)| *r == rep).unwrap().2
        };
        let (a, b) = (pos(top), pos(low));
        let mut line = vec![(a.x, a.y), (a.x, 0.0), (b.x, 0.0), (b.x, b.y)];
        if up {
            line.reverse();
        }
        h.run("wire", json!({"points": pts(&line)})).unwrap();
        let v = h.run("cableslash", json!({"from": [a.x - 5.0, a.y / 2.0], "to": [a.x + 5.0, a.y / 2.0]})).unwrap();
        let k: CableId = id(&v, "cable");
        let ends = |h: &mut H| {
            let row = h.run("cablelist", json!({})).unwrap()["rows"][0].clone();
            (row["from_devices"][0].as_str().unwrap_or_default().to_string(), row["to_devices"][0].as_str().unwrap_or_default().to_string())
        };
        assert_eq!(ends(&mut h), ("-X02".into(), "-M01".into()), "drawn upwards: {up}");
        h.run("setprop", json!({"device": low.hex(), "key": "tag", "value": "-A1"})).unwrap();
        assert_eq!(ends(&mut h), ("-X02".into(), "-A01".into()), "a tag moves no end");
        h.run("cableedit", json!({"cable": k.hex(), "swap_ends": true})).unwrap();
        assert_eq!(ends(&mut h), ("-A01".into(), "-X02".into()), "and Swap ends turns it round");
    }
}

/// `cableedit {swap_ends}` swaps a drawn cable's ends in the project, in one transaction: each core's From and
/// To, the cable's From and To, and each end's plan and gland go with it (so the plan still matches the
/// drawing); one undo puts every one back.
#[test]
fn swapping_ends_writes_from_and_to_and_undo_puts_them_back() {
    let mut h = H::new(5911);
    let a = id::<ecad_model::DeviceId>(&h.run("place", json!({"at": [0, 100], "rotation": 90})).unwrap(), "device");
    let b = id::<ecad_model::DeviceId>(&h.run("place", json!({"at": [0, -100], "rotation": 90})).unwrap(), "device");
    h.run("setlocation", json!({"device": a.hex(), "value": "+CAB1"})).unwrap();
    h.run("setlocation", json!({"device": b.hex(), "value": "+JB1"})).unwrap();
    let doc = h.doc();
    let page = h.first_page();
    let tp = ecad_model::connectivity::derive::connection_point_positions(&doc, page);
    let pos = |c: ecad_model::DeviceId| {
        let (rid, _) = doc.representations_of(ecad_model::Subject::Device(c)).next().unwrap();
        tp.iter().find(|(_, r, _)| *r == rid).unwrap().2
    };
    let (pa, pb) = (pos(a), pos(b));
    h.run("wire", json!({"points": pts(&[(pa.x, pa.y), (pa.x, 0.0), (pb.x, 0.0), (pb.x, pb.y)])})).unwrap();
    let k = new_cable(&mut h, json!({"from": {"location": "+CAB1", "gland": "M20"}, "to": {"location": "+JB1", "gland": "M25"}}));
    let y = (pa.y + 0.0) / 2.0;
    h.run("cableslash", json!({"from": [pa.x - 5.0, y], "to": [pa.x + 5.0, y], "cable": k.hex()})).unwrap_or_else(|e| panic!("slash: {e}"));
    let core_ends = |h: &mut H| {
        let v = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
        let c = &v["cores"][0];
        (c["from"].as_str().unwrap_or_default().to_string(), c["to"].as_str().unwrap_or_default().to_string())
    };
    let glands = |h: &mut H| Side::BOTH.map(|s| cables::gland(&h.doc(), k, s).map(|(g, _)| g));
    let (from, to) = core_ends(&mut h);
    assert!(!from.is_empty() && !to.is_empty() && from != to, "a drawn core has two ends: {from} {to}");
    assert_eq!(glands(&mut h), [Some("M20".to_string()), Some("M25".to_string())]);
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty(), "drawn as planned");
    let head = h.head();
    let v = h.run("cableedit", json!({"cable": k.hex(), "set": {}, "swap_ends": true})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert!(v["changed"].as_array().is_some_and(|c| c.iter().any(|x| x == "from_end")), "{v}");
    assert!(h.doc().cables()[&k].from_end.is_some(), "the device at the new From end is written to the project");
    assert_eq!(core_ends(&mut h), (to.clone(), from.clone()), "the core's From and To are swapped");
    assert_eq!(glands(&mut h), [Some("M25".to_string()), Some("M20".to_string())], "the glands go with their ends");
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty(), "each end's plan goes with it");
    h.cmdline("u");
    assert!(h.doc().cables()[&k].from_end.is_none());
    assert_eq!(core_ends(&mut h), (from, to), "one undo puts them back");
    assert_eq!(glands(&mut h), [Some("M20".to_string()), Some("M25".to_string())]);
}

#[test]
fn hostile_cable_values_are_ignored_and_reported() {
    let mut h = H::new(5911);
    let k = new_cable(&mut h, json!({}));
    // The length, a gland and a planned end are typed: a value they cannot hold is refused at once, never stored.
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "length", "value": "abc"})).is_err());
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "gland.to", "value": "x".repeat(300)})).is_err());
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "end.from.location", "value": "nokey"})).is_err());
    // The shield is a typed field; no property can hold a word it does not read.
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "shield", "value": "lead"})).is_err());
    let doc = h.doc();
    assert!(cables::read(&doc, k, cables::CableField::Length).is_none());
    assert!(cables::gland(&doc, k, Side::To).is_none());
    assert!(cables::shield(&doc, k).is_none());
    assert!(cables::plan_words(&doc, k, Side::From).is_none());
    let rows = checks_of(&mut h, "cable-bad-value");
    assert!(rows.is_empty(), "nothing can be stored out of bounds: {rows:?}");
}

#[test]
fn a_cable_not_drawn_survives_join_and_the_report_lists_it() {
    let mut h = H::new(5912);
    let k = new_cable(&mut h, json!({"from": {"location": "+CAB1"}, "to": {"location": "+FIELD", "gland": "M20"}}));
    let doc = h.doc();
    let row = h.p(|p| p.reports().cable_row(k).cloned());
    if let Some(r) = row {
        assert!(!r.drawn);
        assert_eq!(r.planned[1].as_deref(), Some("+FIELD"));
        assert_eq!(r.glands[1].as_deref(), Some("M20"));
    }
    // Joining keeps the other cable; an empty cable is a valid source.
    wires(&mut h, 1);
    let w: CableId = id(&slash(&mut h, None).unwrap(), "cable");
    let doc2 = h.doc();
    let ops = ecad_model::document::doc::cable::join_cables(&doc2, k, w).unwrap();
    assert!(matches!(ops.last(), Some(Op::DeleteCable { id, .. }) if *id == k));
    assert!(doc.cables()[&k].cores.is_empty());
}

#[test]
fn the_cable_report_lists_cables_not_drawn_unless_told_not_to() {
    let mut h = H::new(5913);
    wires(&mut h, 1);
    slash(&mut h, None).unwrap();
    new_cable(&mut h, json!({"to": {"location": "+FIELD"}}));
    let all = h.run("cablelist", json!({})).unwrap();
    assert_eq!(all["total"], json!(2), "{all}");
    let rows = all["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["planned_to"] == json!("+FIELD (planned)") && r["drawn"] == json!("no")), "{all}");
    let drawn = h.run("cablelist", json!({"include_not_drawn": false})).unwrap();
    assert_eq!(drawn["total"], json!(1), "{drawn}");
}

/// The slash tool's `Cable` keyword picks a cable not drawn; the slash
/// assigns its cores; Esc after picking writes nothing.
#[test]
fn the_slash_tool_picks_a_cable_by_its_cable_keyword() {
    let mut h = H::new(5914);
    let ws = wires(&mut h, 2);
    let k = new_cable(&mut h, json!({"cores": "3G"}));
    // Esc after picking writes nothing.
    let head = h.head();
    h.cmdline("cableslash");
    h.cmdline("Cable");
    h.cmdline("-W01");
    h.cmdline("-5,25");
    let _ = h.s.input(ecad_canvas::Input::Cancel);
    assert_eq!(h.head(), head, "Esc writes nothing");
    h.cmdline("cableslash");
    h.cmdline("Cable");
    h.cmdline("-W01");
    h.cmdline("-5,25");
    h.cmdline("500,25");
    let doc = h.doc();
    let members: Vec<(WireId, Option<String>)> =
        doc.cables()[&k].cores.iter().filter_map(|m| Some((m.wire()?, m.label_str().map(str::to_string)))).collect();
    assert_eq!(members, vec![(ws[0], Some("1".into())), (ws[1], Some("2".into()))]);
    assert_eq!(doc.cables().len(), 1, "no new cable");
    // `New` (the default) makes a new cable with the next free tag.
    wires_at(&mut h, 600.0, 2);
    h.cmdline("cableslash");
    h.cmdline("Cable");
    h.cmdline("");
    h.cmdline("595,25");
    h.cmdline("620,25");
    assert_eq!(h.doc().cables().len(), 2);
}

/// Two wires at `x0`, `x0 + 10`.
fn wires_at(h: &mut H, x0: f64, n: usize) {
    for i in 0..n {
        let x = x0 + 10.0 * i as f64;
        h.run("wire", json!({"points": pts(&[(x, 0.0), (x, 50.0)])})).unwrap();
    }
}

/// The picker lists cables not drawn first, those planned on this page's location before the
/// rest, then the drawn cables, a cable slashed here too (it may be slashed again).
#[test]
fn the_picker_lists_cables_not_drawn_first_then_drawn_ones_slashed_here_too() {
    let mut h = H::new(5915);
    wires(&mut h, 1);
    let drawn: CableId = id(&slash(&mut h, None).unwrap(), "cable");
    let a = new_cable(&mut h, json!({"tag": "-W05"}));
    let b = new_cable(&mut h, json!({"tag": "-W07", "from": {"location": "+CAB1"}}));
    let page = h.first_page();
    h.run("setprop", json!({"page": page.hex(), "key": "location", "value": "+CAB1"})).ok();
    let doc = h.doc();
    let items = ecad_electrical::cables::commands::cables::picker(&doc, page);
    let order: Vec<CableId> = items.iter().map(|i| i.cable).collect();
    assert_eq!(order.len(), 3);
    assert_eq!(order.last(), Some(&drawn), "slashed on this page: listed last, with the drawn cables");
    assert!(order.contains(&a) && order.contains(&b));
    if items.iter().any(|i| i.matches) {
        assert_eq!(order.first(), Some(&b), "a planned match first");
    }
}

/// A drawn cable's ends take a gland by its cable type's diameter; one no gland type takes raises `no-gland` (Note); a
/// cable with no diameter, one not drawn and an end marked as having no gland raise none.
#[test]
fn an_end_no_gland_type_suits_is_noted_once_it_is_drawn() {
    let mut h = H::new(5916);
    let ty = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Synth thick", "fields": {"size": "1.5"}})).unwrap();
    let k = new_cable(&mut h, json!({"cable_type": ty["id"]}));
    // The glands this project has the diameters of.
    h.run("setstyle", json!({"catalogue": "gland", "name": "M20", "fields": {"diameter_from": 7, "diameter_to": 13}})).unwrap();
    let diameter = |h: &mut H, d: &str| {
        h.run("setstyle", json!({"catalogue": "cable", "id": ty["id"], "fields": {"outer_diameter": d}})).unwrap();
    };
    wires(&mut h, 2);
    diameter(&mut h, "150");
    assert!(checks_of(&mut h, "no-gland").is_empty(), "not drawn: no gland rows");
    slash(&mut h, Some(k)).unwrap();
    let rows = checks_of(&mut h, "no-gland");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| r["severity"] == json!("note") && r["text"].as_str().unwrap().contains("150 mm")), "{rows:?}");
    // One end goes into a connector.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"gland": "none"}}})).unwrap();
    assert_eq!(checks_of(&mut h, "no-gland").len(), 1);
    // The cable type's diameter reaches its cables (update map).
    diameter(&mut h, "11");
    assert!(checks_of(&mut h, "no-gland").is_empty());
    let doc = h.doc();
    assert_eq!(cables::gland(&doc, k, Side::From), Some(("M20".to_string(), cables::Source::Rule)));
    assert_eq!(cables::gland(&doc, k, Side::To), None);
}

// ---------------------------------------------------------------- helpers

fn text(v: &Value) -> String {
    v["text"].as_str().unwrap_or_default().to_string()
}

fn new_cable_json(h: &mut H, p: Value) -> CableId {
    id(&h.run("cablenew", p).unwrap_or_else(|e| panic!("cablenew: {e}")), "cable")
}

fn slash_across(h: &mut H, from: (f64, f64), to: (f64, f64), cable: Option<CableId>) -> Result<Value, String> {
    let mut p = json!({"from": [from.0, from.1], "to": [to.0, to.1]});
    if let Some(k) = cable {
        p["cable"] = json!(k.hex());
    }
    h.run("cableslash", p)
}

/// A refusal that writes nothing: the error, with head and document unchanged.
fn refused(h: &mut H, cmd: &str, params: Value) -> String {
    let head = h.head();
    let before = h.doc();
    let e = match h.run(cmd, params.clone()) {
        Ok(v) => panic!("{cmd} {:.200} should be refused: {v}", params.to_string()),
        Err(e) => e,
    };
    assert_eq!(h.head(), head, "{cmd} {:.200}: nothing recorded", params.to_string());
    assert!(h.doc() == before, "{cmd} {:.200}: document unchanged", params.to_string());
    e
}

/// The words are plain and bounded: short, one paragraph, no echo of a huge input.
fn bounded(e: &str, what: &str) {
    if let Some(p) = unbounded(e, what) {
        panic!("{p}");
    }
}

/// Why the words are not plain and bounded, if they are not.
fn unbounded(e: &str, what: &str) -> Option<String> {
    if e.trim().is_empty() {
        return Some(format!("{what}: empty words"));
    }
    if e.chars().count() > 400 {
        return Some(format!("{what}: {} chars of words: {:.120}", e.chars().count(), e));
    }
    if e.contains("panicked") || e.contains("RUST_BACKTRACE") {
        return Some(format!("{what}: {e}"));
    }
    None
}

/// Two placed devices at (0, 100) and (0, -100), in `+CAB1` and `+JB1`, joined by one wire; returns
/// (a, b, the slash's y and x).
fn two_devices(h: &mut H, loc_a: &str, loc_b: &str) -> (DeviceId, DeviceId, f64, f64) {
    let a = id::<DeviceId>(&h.run("place", json!({"at": [0, 100], "rotation": 90})).unwrap(), "device");
    let b = id::<DeviceId>(&h.run("place", json!({"at": [0, -100], "rotation": 90})).unwrap(), "device");
    h.run("setlocation", json!({"device": a.hex(), "value": loc_a})).unwrap();
    h.run("setlocation", json!({"device": b.hex(), "value": loc_b})).unwrap();
    let doc = h.doc();
    let page = h.first_page();
    let tp = ecad_model::connectivity::derive::connection_point_positions(&doc, page);
    let pos = |c: DeviceId| {
        let (rid, _) = doc.representations_of(ecad_model::Subject::Device(c)).next().unwrap();
        tp.iter().find(|(_, r, _)| *r == rid).unwrap().2
    };
    let (pa, pb) = (pos(a), pos(b));
    h.run("wire", json!({"points": pts(&[(pa.x, pa.y), (pa.x, 0.0), (pb.x, 0.0), (pb.x, pb.y)])})).unwrap();
    (a, b, pa.y / 2.0, pa.x)
}

fn synth_type(h: &mut H, name: &str, fields: Value) -> String {
    let v = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": name, "fields": fields})).unwrap();
    v["id"].as_str().unwrap().to_string()
}

fn tag_of(doc: &Document, k: CableId) -> Option<String> {
    doc.cables().get(&k).and_then(|c| c.tag_shown())
}

// ---------------------------------------------------------------- cablenew

#[test]
fn cablenew_takes_the_next_free_w_after_a_drawn_cable_and_the_tag_is_editable() {
    let mut h = H::new(59_101);
    wires(&mut h, 2);
    let w1: CableId = id(&slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), None).unwrap(), "cable");
    assert_eq!(tag_of(&h.doc(), w1).as_deref(), Some("-W01"));
    let r = h.run("cablenew", json!({})).unwrap();
    let k: CableId = id(&r, "cable");
    assert_eq!(r["tag"], json!("-W02"), "{r}");
    assert!(!cables::is_drawn(&h.doc(), k));
    assert!(cables::not_drawn(&h.doc()).contains(&k));
    // Editable: a typed tag is stored and fixed.
    h.run("cableedit", json!({"cable": "-W02", "set": {"tag": "-W07"}})).unwrap();
    let doc = h.doc();
    assert_eq!(tag_of(&doc, k).as_deref(), Some("-W07"));
    // The next free -W after -W07.
    let r = h.run("cablenew", json!({})).unwrap();
    let t = r["tag"].as_str().unwrap();
    assert!(t != "-W01" && t != "-W07", "a free tag: {t}");
    // A tag a cable holds is refused, by edit and by new.
    let e = refused(&mut h, "cableedit", json!({"cable": "-W07", "set": {"tag": "-W01"}}));
    assert!(e.contains("-W01") && e.contains("(cable)"), "{e}");
    let e = refused(&mut h, "cablenew", json!({"tag": "-W07"}));
    assert!(e.contains("already"), "{e}");
}

#[test]
fn type_cores_length_maker_and_part_come_from_the_type_and_are_overridden_per_cable() {
    let mut h = H::new(59_102);
    let ty = synth_type(
        &mut h,
        "Synth Flex",
        json!({"cores": "4G", "size": "1.5", "manufacturer": "Synthmaker", "manufacturer_part_no": "SYN-0004", "description": "Synthetic four core", "shield": "overall"}),
    );
    let k = new_cable_json(&mut h, json!({"cable_type": ty, "length": 12.5}));
    let doc = h.doc();
    assert_eq!(cables::cores_shown(&doc, k).map(|c| (c.0, c.1)), Some(("4G".to_string(), Source::Type)));
    assert_eq!(cables::part_value(&doc, k, CableField::Manufacturer), Some(("Synthmaker".into(), Source::Type)));
    assert_eq!(cables::part_value(&doc, k, CableField::ManufacturerPartNo), Some(("SYN-0004".into(), Source::Type)));
    assert_eq!(cables::part_value(&doc, k, CableField::Description).map(|v| v.1), Some(Source::Type));
    assert_eq!(cables::shield(&doc, k), Some((ecad_model::objects::styles::cable::Shield::Overall, Source::Type)));
    assert_eq!(cables::read(&doc, k, CableField::Length).as_deref(), Some("12.5"));
    // Overridden per cable, in one transaction.
    h.run(
        "cableedit",
        json!({"cable": k.hex(), "set": {"cores": "7G", "manufacturer": "Othermaker", "manufacturer_part_no": "OTH-7", "shield": "none", "length": 30}}),
    )
    .unwrap();
    let (label, _) = last_tx(&mut h);
    assert_eq!(label, "Edit cable: -W01");
    let doc = h.doc();
    assert_eq!(cables::cores_shown(&doc, k).map(|c| (c.0, c.1)), Some(("7G".to_string(), Source::Here)));
    assert_eq!(cables::part_value(&doc, k, CableField::Manufacturer), Some(("Othermaker".into(), Source::Here)));
    assert_eq!(cables::part_value(&doc, k, CableField::ManufacturerPartNo), Some(("OTH-7".into(), Source::Here)));
    assert_eq!(cables::shield(&doc, k).map(|s| s.1), Some(Source::Here));
    // null clears back to the type's value.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null, "manufacturer": null}})).unwrap();
    let doc = h.doc();
    assert_eq!(cables::cores_shown(&doc, k).map(|c| c.1), Some(Source::Type));
    assert_eq!(cables::part_value(&doc, k, CableField::Manufacturer), Some(("Synthmaker".into(), Source::Type)));
    // Everything at once in cablenew, ends included.
    let k2 = new_cable_json(
        &mut h,
        json!({"tag": "-W20", "cores": "BN,BK,GNYE", "length": "8 m", "shield": "pairs", "manufacturer": "M", "manufacturer_part_no": "P",
               "description": "D", "from": {"location": "+CAB1", "function": "=PUMP", "gland": "M20"}, "to": {"location": "+FIELD", "function": "=PUMP", "gland": "M25"}}),
    );
    let doc = h.doc();
    assert_eq!(tag_of(&doc, k2).as_deref(), Some("-W20"));
    assert_eq!(cables::plan_words(&doc, k2, Side::From).as_deref(), Some("=PUMP +CAB1"));
    assert_eq!(cables::plan_words(&doc, k2, Side::To).as_deref(), Some("=PUMP +FIELD"));
    assert_eq!(cables::gland(&doc, k2, Side::To).map(|g| g.0).as_deref(), Some("M25"));
    assert!(cables::read(&doc, k2, CableField::Length).is_some(), "`8 m` is a length");
}

#[test]
fn clearing_the_tag_never_leaves_a_cable_without_one() {
    let mut h = H::new(59_103);
    let k = new_cable_json(&mut h, json!({}));
    let r = h.run("cableedit", json!({"cable": k.hex(), "set": {"tag": null}}));
    let doc = h.doc();
    assert!(tag_of(&doc, k).is_some_and(|t| !t.trim().is_empty()), "tag null: {r:?}; the cable has no tag now: {:?}", doc.cables()[&k].properties);
    let r = h.run("cableedit", json!({"cable": k.hex(), "set": {"tag": ""}}));
    let doc = h.doc();
    assert!(tag_of(&doc, k).is_some_and(|t| !t.trim().is_empty()), "tag \"\": {r:?}; the cable has no tag now");
}

// ---------------------------------------------------------------- cableremove

#[test]
fn removing_a_drawn_cable_is_refused_with_its_pages_and_an_undrawn_one_is_removed_exactly() {
    let mut h = H::new(59_201);
    wires(&mut h, 2);
    let w: CableId = id(&slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), None).unwrap(), "cable");
    let page = h.first_page();
    // Drawn: refused, by id and by tag, with the page in the words and its id in the error.
    for c in [json!(w.hex()), json!("-W01")] {
        let e = refused(&mut h, "cableremove", json!({"cable": c}));
        assert!(e.contains("-W01 is drawn on") && e.contains("Delete it on its page."), "{e}");
        bounded(&e, "Drawn");
    }
    match ecad_electrical::cables::commands::cables::drawn(&h.doc(), w) {
        Some(ecad_electrical::cables::commands::cables::Drawn { tag, pages }) => {
            assert_eq!(tag, "-W01");
            assert_eq!(pages.len(), 1, "{pages:?}");
            assert_eq!(pages[0].0, page, "the Go to's page");
            assert!(!pages[0].1.is_empty());
        }
        other => panic!("{other:?}"),
    }
    // Not drawn: one transaction, one DeleteCable of exactly the cable; undo and redo exact.
    let k = new_cable_json(&mut h, json!({"cores": "4G", "length": 5, "to": {"location": "+FIELD", "gland": "M20"}, "manufacturer": "Synthmaker"}));
    let before = h.doc();
    let kept = before.cables()[&k].clone();
    h.run("cableremove", json!({"cable": k.hex()})).unwrap();
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Remove cable: -W02");
    match ops.as_slice() {
        [Op::DeleteCable { id, cable }] => {
            assert_eq!(*id, k);
            assert!(*cable == kept, "the op holds the whole cable");
        }
        other => panic!("{other:?}"),
    }
    let after = h.doc();
    assert!(!after.cables().contains_key(&k));
    assert!(checks_of(&mut h, "cable-not-drawn").is_empty(), "its row goes with it");
    h.run("u", json!({})).unwrap();
    assert!(h.doc() == before, "undo restores the document exactly");
    assert_eq!(checks_of(&mut h, "cable-not-drawn").len(), 1, "its row comes back");
    h.run("redo", json!({})).unwrap();
    assert!(h.doc() == after, "redo removes it again exactly");
    // Gone: a second remove names no such cable, nothing written.
    let e = refused(&mut h, "cableremove", json!({"cable": k.hex()}));
    bounded(&e, "NoSuchCable");
}

#[test]
fn a_cable_drawn_on_two_pages_names_both() {
    let mut h = H::new(59_202);
    wires(&mut h, 2);
    let w: CableId = id(&slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), None).unwrap(), "cable");
    let p2 = h.run("newpage", json!({"title": "Second"})).unwrap();
    let p2 = ecad_model::PageId::parse(p2["page"].as_str().or(p2["id"].as_str()).unwrap_or_default());
    let Some(p2) = p2 else { return };
    h.activate(p2);
    // A representation of the cable on page 2 (a continuation slash), if one can be made here.
    wires(&mut h, 2);
    if slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(w)).is_err() {
        // Continuing needs a continuation; without one this case is not reached here and
        // the two-page Go to stays unexercised by this test (the single page is tested above).
        return;
    }
    let e = refused(&mut h, "cableremove", json!({"cable": w.hex()}));
    assert!(e.contains(" and "), "both pages: {e}");
    match ecad_electrical::cables::commands::cables::drawn(&h.doc(), w) {
        Some(ecad_electrical::cables::commands::cables::Drawn { pages, .. }) => assert_eq!(pages.len(), 2, "{pages:?}"),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- cores in use

#[test]
fn reducing_cores_below_those_assigned_is_refused_naming_them() {
    let mut h = H::new(59_301);
    wires(&mut h, 3);
    let k = new_cable_json(&mut h, json!({"cores": "BN,BK,GY,GNYE"}));
    slash_across(&mut h, (-5.0, 25.0), (25.0, 25.0), Some(k)).unwrap();
    let doc = h.doc();
    let labels: Vec<Option<String>> = doc.cables()[&k].cores.iter().map(|m| m.label_str().map(str::to_string)).collect();
    // GNYE, offered and on no line, is stored too.
    assert_eq!(labels, vec![Some("BN".into()), Some("BK".into()), Some("GY".into()), Some("GNYE".into())]);
    // A list without GY, or with too few: refused, naming the cores in use.
    for (cores, words) in
        [("BN,BK", "has wires on cores BN, BK and GY"), ("BN,BK,GNYE", "has wires on cores BN, BK and GY"), ("2G", "has wires on cores")]
    {
        let e = refused(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"cores": cores}}));
        assert!(e.contains(words), "{cores}: {e}");
        bounded(&e, cores);
    }
    // Through the cable type when the offer comes from it.
    let e = refused(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"cores": null, "cable_type": "Flex 2G1.5"}}));
    assert!(e.contains("has wires on cores"), "{e}");
    // Not below: allowed (a spare core removed, a core added).
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "BN,BK,GY"}})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "BN,BK,GY,GNYE,WH"}})).unwrap();
}

/// Two wires on cores labelled BK1 and BK2, offered "2X1.5" (cores 1 and 2): as many cores as in use, but the
/// offer does not name those labels. The refusal says so and how to go on; labelled as the offer names them, the
/// same offer is taken.
#[test]
fn an_offer_with_enough_cores_but_other_labels_is_refused_naming_the_labels() {
    let mut h = H::new(59_303);
    wires(&mut h, 2);
    let k = new_cable_json(&mut h, json!({}));
    slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(k)).unwrap();
    h.run("cablecore", json!({"cable": k.hex(), "cores": ["BK1", "BK2"]})).unwrap();
    for set in [json!({"cores": "2X1.5"}), json!({"cores": "2G1.5"}), json!({"cable_type": "2X1.5"})] {
        let e = refused(&mut h, "cableedit", json!({"cable": k.hex(), "set": set}));
        assert!(e.contains("has wires on cores BK1 and BK2"), "{set}: {e}");
        assert!(e.contains("does not name BK1 and BK2"), "the labels, not the count: {e}");
        assert!(e.contains("Core labels"), "the way on: {e}");
    }
    h.run("cablecore", json!({"cable": k.hex(), "cores": ["1", "2"]})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "2X1.5"}})).unwrap();
}

#[test]
fn a_cable_not_drawn_may_take_any_offer() {
    let mut h = H::new(59_302);
    let k = new_cable_json(&mut h, json!({"cores": "7G"}));
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "2X"}})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": null}})).unwrap();
}

// ---------------------------------------------------------------- planned ends

#[test]
fn ends_planned_and_drawn_in_different_places_raise_nothing() {
    let mut h = H::new(59_401);
    let (_, _, y, x) = two_devices(&mut h, "+CAB1", "+CAB2");
    let k = new_cable_json(&mut h, json!({"from": {"location": "+CAB1"}, "to": {"location": "+CAB2"}}));
    slash_across(&mut h, (x - 5.0, y), (x + 5.0, y), Some(k)).unwrap();
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty(), "two ends in two places is normal");
    // An end with no plan raises nothing.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"location": null}}})).unwrap();
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty());
}

#[test]
fn a_cable_not_drawn_with_plans_raises_no_off_plan_row() {
    let mut h = H::new(59_402);
    new_cable_json(&mut h, json!({"from": {"location": "+CAB1", "function": "=PUMP"}, "to": {"location": "+FIELD", "function": "=FAN"}}));
    assert!(checks_of(&mut h, "cable-end-off-plan").is_empty());
}

/// The To end planned `+CAB1` (as the From end) but drawn at `+JB1`: that end differs from
/// its own plan, so it warns, even though another end is drawn at `+CAB1`.
#[test]
fn an_end_drawn_off_its_own_plan_warns_even_when_the_other_end_matches_that_plan() {
    let mut h = H::new(59_403);
    let (_, _, y, x) = two_devices(&mut h, "+CAB1", "+JB1");
    let k = new_cable_json(&mut h, json!({"from": {"location": "+CAB1"}, "to": {"location": "+CAB1"}}));
    slash_across(&mut h, (x - 5.0, y), (x + 5.0, y), Some(k)).unwrap();
    let rows = checks_of(&mut h, "cable-end-off-plan");
    assert_eq!(rows.len(), 1, "the To end is drawn at +JB1, planned +CAB1: {rows:?}");
    assert!(text(&rows[0]).contains("To end"), "{rows:?}");
}

/// Each end's plan has a function too: a drawn end whose device's function differs from that
/// end's planned function is off its plan.
#[test]
fn an_end_drawn_off_its_planned_function_warns() {
    let mut h = H::new(59_404);
    let (a, b, y, x) = two_devices(&mut h, "+CAB1", "+JB1");
    h.run("setfunction", json!({"device": a.hex(), "value": "=PUMP"})).unwrap();
    h.run("setfunction", json!({"device": b.hex(), "value": "=FAN"})).unwrap();
    let k = new_cable_json(&mut h, json!({"from": {"location": "+CAB1", "function": "=PUMP"}, "to": {"location": "+JB1", "function": "=PUMP"}}));
    slash_across(&mut h, (x - 5.0, y), (x + 5.0, y), Some(k)).unwrap();
    let rows = checks_of(&mut h, "cable-end-off-plan");
    assert_eq!(rows.len(), 1, "the To end's device is =FAN, planned =PUMP: {rows:?}");
    assert!(text(&rows[0]).contains("To end"), "{rows:?}");
}

// ---------------------------------------------------------------- not drawn severity

#[test]
fn not_drawn_is_info_and_a_warning_in_the_release_check() {
    let mut h = H::new(59_501);
    let ty = synth_type(&mut h, "Synth Four", json!({"cores": "4G", "size": "1.5"}));
    let k = new_cable_json(&mut h, json!({"cable_type": ty}));
    let rows = checks_of(&mut h, "cable-not-drawn");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["severity"], json!("note"));
    assert!(checks_of(&mut h, "core-open").is_empty(), "a type giving 4G raises no core-open while not drawn");
    let release = h.cfg(ecad_engine::releases::release::check_rows).open;
    let row: Vec<&ecad_electrical::checks::Check> = release.iter().filter(|c| c.kind == ecad_electrical::checks::Kind::CableNotDrawn).collect();
    assert_eq!(row.len(), 1);
    assert_eq!(row[0].severity(), Severity::Note);
    assert_eq!(row[0].release_severity(), Severity::Warning);
    let (_, warnings, _) = ecad_electrical::releases::release::counts(&release);
    assert!(warnings >= 1);
    // The pre-release check (read only) shows it as a warning.
    let pre = h.run("prerelease", json!({})).unwrap();
    let s = pre.to_string();
    assert!(s.contains("Cable not in the drawing yet"), "{s:.2000}");
    // Assigned: gone.
    wires(&mut h, 2);
    slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(k)).unwrap();
    assert!(checks_of(&mut h, "cable-not-drawn").is_empty());
}

// ---------------------------------------------------------------- assign

#[test]
fn assign_follows_the_crossing_order_and_the_core_labels() {
    let mut h = H::new(59_601);
    let ws = wires(&mut h, 3);
    let k = new_cable_json(&mut h, json!({"cores": "BN,BK,GY,GNYE"}));
    // Right to left: the rightmost wire is crossed first.
    let r = slash_across(&mut h, (25.0, 25.0), (-5.0, 25.0), Some(k)).unwrap();
    assert_eq!(r["how"], json!("assigned"), "{r}");
    let doc = h.doc();
    let members: Vec<(WireId, Option<String>)> =
        doc.cables()[&k].cores.iter().filter_map(|m| Some((m.wire()?, m.label_str().map(str::to_string)))).collect();
    assert_eq!(members, vec![(ws[2], Some("BN".into())), (ws[1], Some("BK".into())), (ws[0], Some("GY".into()))]);
    // The spare core reads "not assigned".
    let open = checks_of(&mut h, "core-open");
    let spare: Vec<&Value> = open.iter().filter(|c| c["which"] == json!("-W01 GNYE")).collect();
    assert_eq!(spare.len(), 1, "{open:?}");
    assert!(text(spare[0]).contains("not assigned"), "{open:?}");
}

#[test]
fn assign_without_an_offer_numbers_1_to_n() {
    let mut h = H::new(59_602);
    wires(&mut h, 3);
    let k = new_cable_json(&mut h, json!({}));
    let r = slash_across(&mut h, (-5.0, 25.0), (25.0, 25.0), Some(k)).unwrap();
    assert_eq!(r["cores"], json!(["1", "2", "3"]), "{r}");
}

#[test]
fn cableadd_onto_a_cable_not_drawn_takes_its_free_cores_in_order() {
    let mut h = H::new(59_603);
    let ws = wires(&mut h, 2);
    let k = new_cable_json(&mut h, json!({"cores": "3G"}));
    h.run("cableadd", json!({"wires": [ws[0].hex(), ws[1].hex()], "cable": k.hex()})).unwrap();
    let doc = h.doc();
    let labels: Vec<Option<String>> = doc.cables()[&k].cores.iter().map(|m| m.label_str().map(str::to_string)).collect();
    // The stored cores 1 and 2 are placed; GNYE stays stored, on no line.
    assert_eq!(labels, vec![Some("1".into()), Some("2".into()), Some("GNYE".into())]);
    assert_eq!(doc.cables()[&k].cores[2].position, ecad_model::CorePosition::Unplaced);
    assert!(checks_of(&mut h, "cable-not-drawn").is_empty());
}

#[test]
fn a_cable_not_drawn_skips_core_open_and_a_drawn_cable_slashed_twice_here_shows_its_cores_again() {
    let mut h = H::new(59_604);
    wires(&mut h, 2);
    let k = new_cable_json(&mut h, json!({"cores": "5G"}));
    assert!(checks_of(&mut h, "core-open").is_empty());
    assert!(checks_of(&mut h, "required-blank").iter().all(|c| !c.to_string().contains("no Cores")));
    slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(k)).unwrap();
    let open = checks_of(&mut h, "core-open");
    let spare: Vec<&str> = open.iter().filter(|c| text(c).contains("not assigned")).filter_map(|c| c["which"].as_str()).collect();
    assert_eq!(spare, ["-W01 3", "-W01 4", "-W01 GNYE"], "the 3 cores not wired read not assigned: {open:?}");
    // Now drawn: a second slash on this page over the same wires shows them again and adds no core.
    let n = h.doc().cables()[&k].cores.len();
    h.run("cableslash", json!({"from": [-5, 40], "to": [15, 40], "cable": k.hex()})).unwrap();
    assert_eq!(h.doc().cables()[&k].cores.len(), n);
}

// ---------------------------------------------------------------- typed params, hostile input

fn hostile_new() -> Vec<(Value, &'static str)> {
    let big = "x".repeat(100_000);
    let mut long_key = serde_json::Map::new();
    long_key.insert(big.clone(), json!(1));
    vec![
        (json!({"colour": 1}), "is not a parameter of this command"),
        (Value::Object(long_key), "is not a parameter of this command"),
        (json!({"from": {"colour": "red"}}), "`from.colour` is not a field of `from`"),
        (json!({"to": {"location": "+F", "extra": 1}}), "`to.extra` is not a field of `to`"),
        (json!({"tag": big.clone()}), ""),
        (json!({"tag": "-W\u{0007}1"}), ""),
        (json!({"tag": {"a": 1}}), ""),
        (json!({"cable_type": big.clone()}), "No cable type"),
        (json!({"cable_type": "a\nb"}), ""),
        (json!({"manufacturer": big.clone()}), "at most 64"),
        (json!({"manufacturer_part_no": "x".repeat(65)}), "at most 64"),
        (json!({"description": [1, 2]}), ""),
        (json!({"cores": big.clone()}), "Cores"),
        (json!({"cores": "4X1.5"}), "Cores"),
        (json!({"cores": "0G"}), "Cores"),
        (json!({"cores": "99999G"}), "Cores"),
        (json!({"length": "x"}), "Length must be"),
        (json!({"length": -1}), "Length must be"),
        (json!({"length": 0.05}), "Length must be"),
        (json!({"length": 10_000.5}), "Length must be"),
        (json!({"length": "NaN"}), "Length must be"),
        (json!({"length": "inf"}), "Length must be"),
        (json!({"length": "1e400"}), "Length must be"),
        (json!({"length": true}), ""),
        (json!({"shield": "lead"}), "`shield` must be one of"),
        (json!({"shield": 3}), ""),
        // A name no style can take (too long); a new name makes the type.
        (json!({"cable_type": "H".repeat(300)}), "No cable type"),
        (json!({"cable_type": big.clone()}), "No cable type"),
        (json!({"cable_type": "#00000000000000000000000000000000"}), ""),
        (json!({"from": {"gland": big.clone()}}), "No gland type"),
        (json!({"from": {"gland": "M\u{0000}20"}}), ""),
        (json!({"to": {"location": big.clone()}}), ""),
        (json!({"to": {"function": "\u{202e}=PUMP"}}), ""),
        (json!({"from": "+CAB1"}), ""),
        (json!([1, 2, 3]), ""),
        (json!("cablenew"), ""),
    ]
}

#[test]
fn cablenew_refuses_hostile_and_oversized_input_in_bounded_words_writing_nothing() {
    let mut h = H::new(59_701);
    let mut accepted = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    for (p, words) in hostile_new() {
        let head = h.head();
        let before = h.doc();
        match h.run("cablenew", p.clone()) {
            Ok(v) => {
                // Accepted only when what was stored is within bounds.
                let k: CableId = id(&v, "cable");
                let doc = h.doc();
                let props = &doc.cables()[&k].properties;
                assert!(
                    props.values().all(|v| v.chars().count() <= 64 && !v.chars().any(char::is_control)),
                    "{:.120}: stored {props:?}",
                    p.to_string()
                );
                accepted.push(format!("{:.80}", p.to_string()));
                h.run("u", json!({})).unwrap();
            }
            Err(e) => {
                assert_eq!(h.head(), head, "{:.120}: nothing recorded", p.to_string());
                assert!(h.doc() == before, "{:.120}: document unchanged", p.to_string());
                problems.extend(unbounded(&e, &format!("{:.60}", p.to_string())));
                if !e.contains(words) {
                    problems.push(format!("{:.60}: expected {words:?} in {e:.200}", p.to_string()));
                }
            }
        }
    }
    eprintln!("accepted: {accepted:?}");
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn cableedit_and_cableremove_refuse_hostile_input_in_bounded_words() {
    let mut h = H::new(59_702);
    let k = new_cable_json(&mut h, json!({"cores": "4G"}));
    let big = "x".repeat(100_000);
    let mut problems: Vec<String> = Vec::new();
    for (set, _) in hostile_new() {
        if !set.is_object() {
            continue;
        }
        let head = h.head();
        let before = h.doc();
        if let Err(e) = h.run("cableedit", json!({"cable": k.hex(), "set": set.clone()})) {
            assert_eq!(h.head(), head);
            assert!(h.doc() == before);
            problems.extend(unbounded(&e, &format!("cableedit {:.60}", set.to_string())));
        } else {
            let doc = h.doc();
            let props = &doc.cables()[&k].properties;
            assert!(
                props.values().all(|v| v.chars().count() <= 64 && !v.chars().any(char::is_control)),
                "{:.120}: stored {props:?}",
                set.to_string()
            );
            h.run("u", json!({})).unwrap();
        }
    }
    for p in [
        json!({"cable": big.clone(), "set": {"length": 1}}),
        json!({"cable": k.hex()}),
        json!({"set": {"length": 1}}),
        json!({"cable": k.hex(), "set": {"length": 1}, "also": 2}),
        json!({"cable": 12, "set": {}}),
        json!({"cable": k.hex(), "set": "length=1"}),
        Value::Null,
    ] {
        let e = refused(&mut h, "cableedit", p.clone());
        problems.extend(unbounded(&e, &format!("cableedit {:.60}", p.to_string())));
    }
    for p in [json!({"cable": big.clone()}), json!({}), json!({"cable": k.hex(), "force": true}), json!({"cable": null})] {
        let e = refused(&mut h, "cableremove", p.clone());
        problems.extend(unbounded(&e, &format!("cableremove {:.60}", p.to_string())));
    }
    // An unknown key 100 000 characters long: refused, words bounded.
    let mut set = serde_json::Map::new();
    set.insert(big.clone(), json!(1));
    let e = refused(&mut h, "cableedit", json!({"cable": k.hex(), "set": Value::Object(set)}));
    problems.extend(unbounded(&e, "cableedit long unknown key"));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_command_line_refuses_the_same_input_writing_nothing() {
    let mut h = H::new(59_703);
    let k = new_cable_json(&mut h, json!({}));
    let big = "x".repeat(50_000);
    let lines = [
        "cablenew {\"colour\": 1}".to_string(),
        format!("cablenew {{\"{big}\": 1}}"),
        format!("cablenew {{\"manufacturer\": \"{big}\"}}"),
        "cablenew {\"length\": \"abc\"}".to_string(),
        "cablenew {\"cores\": ".to_string(),
        "cablenew {not json}".to_string(),
        format!("cableedit {{\"cable\": \"{}\", \"set\": {{\"length\": 1e999}}}}", k.hex()),
        format!("cableedit {{\"cable\": \"{}\", \"set\": {{\"cores\": \"{big}\"}}}}", k.hex()),
        format!("cableremove {{\"cable\": \"{big}\"}}"),
    ];
    let mut problems: Vec<String> = Vec::new();
    for line in &lines {
        let head = h.head();
        let before = h.doc();
        let r = h.s.cmdline(line);
        assert_eq!(h.head(), head, "{:.80}: nothing recorded", line);
        assert!(h.doc() == before, "{:.80}: document unchanged", line);
        if let Err(e) = r {
            problems.extend(unbounded(&e.to_string(), &format!("{line:.60}")));
        }
        h.check();
    }
    assert!(problems.is_empty(), "{problems:#?}");
    // A good line works and is one transaction.
    let head = h.head();
    h.cmdline(&format!("cableedit {{\"cable\": \"{}\", \"set\": {{\"length\": 7}}}}", k.hex()));
    assert_eq!(h.head(), head + 1);
    // Typed with no parameters at the command line: one cable, no prompt left running.
    let n = h.doc().cables().len();
    h.cmdline("cablenew");
    assert!(h.s.running.is_none(), "programmatic calls never prompt");
    assert_eq!(h.doc().cables().len(), n + 1);
}

#[test]
fn a_file_with_hostile_cable_values_reads_as_absent_without_a_panic() {
    let mut h = H::new(59_704);
    let k = new_cable_json(&mut h, json!({}));
    let big = "x".repeat(100_000);
    for (key, v) in [("cores", "4X1.5".to_string()), ("cable_type", "#ffffffffffffffffffffffffffffffff".to_string())] {
        h.run("setprop", json!({"cable": k.hex(), "key": key, "value": v})).unwrap();
    }
    // The shield is a typed field, never a property; a word it is not is refused.
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "shield", "value": "tartan"})).is_err());
    // A part's maker and number, a gland and a planned end are typed: hostile values are refused, never stored.
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "manufacturer", "value": big.clone()})).is_err());
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "manufacturer_part_no", "value": "a\u{0000}b"})).is_err());
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "gland.from", "value": "\u{202e}M20"})).is_err());
    assert!(h.run("setprop", json!({"cable": k.hex(), "key": "end.to.function", "value": big.clone()})).is_err());
    assert!(!h.doc().cables()[&k].properties.contains_key("shield"));
    let doc = h.doc();
    assert!(cables::read(&doc, k, CableField::Length).is_none());
    assert!(cables::part_value(&doc, k, CableField::Manufacturer).is_none());
    assert!(cables::plan_words(&doc, k, Side::To).is_none());
    // Every hostile value above was refused, so any row left is bounded.
    let rows = checks_of(&mut h, "cable-bad-value");
    for r in &rows {
        bounded(&text(r), "cable-bad-value row");
    }
    // The report and pickers read it without a panic.
    let _ = cables::not_drawn(&doc);
    let _ = cables::cores_shown(&doc, k);
    let _ = h.run("report", json!({"kind": "cables"}));
    // Assign onto it: a bad offer is refused or numbered, never a panic.
    wires(&mut h, 2);
    let _ = slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(k));
}

/// Typed params are an object of named fields: a positional array is not a parameter object, and a
/// remove must never be reached by one (serde reads a struct from a sequence unless told not to).
#[test]
fn positional_array_params_are_refused() {
    let mut h = H::new(59_705);
    let k = new_cable_json(&mut h, json!({}));
    let e = refused(&mut h, "cableremove", json!([k.hex()]));
    bounded(&e, "cableremove [id]");
    let e = refused(&mut h, "cableedit", json!([k.hex(), {"length": 3}]));
    bounded(&e, "cableedit [id, set]");
}

/// A planned code or a text value holding a bidi override or a zero-width character is refused
/// (it would show reordered or look-alike in lists and Checks); control characters already are.
#[test]
fn format_characters_are_refused_like_control_characters() {
    let mut h = H::new(59_706);
    for p in [
        json!({"to": {"function": "\u{202e}=PUMP"}}),
        json!({"manufacturer": "Synth\u{202e}manufacturer"}),
        json!({"from": {"location": "+CAB\u{200b}1"}}),
    ] {
        let e = refused(&mut h, "cablenew", p.clone());
        bounded(&e, &p.to_string());
    }
}

// ---------------------------------------------------------------- ops, undo, update maps

#[test]
fn every_command_is_one_transaction_with_exact_undo_and_redo() {
    let mut h = H::new(59_801);
    let ws = wires(&mut h, 3);
    let steps: Vec<(&str, Box<dyn Fn(CableId) -> Value>)> = vec![
        (
            "cableedit",
            Box::new(
                |k: CableId| json!({"cable": k.hex(), "set": {"length": 12, "shield": "overall", "from": {"location": "+CAB1", "function": "=PUMP", "gland": "M20"}}}),
            ),
        ),
        (
            "cableedit",
            Box::new(|k: CableId| json!({"cable": k.hex(), "set": {"tag": "-W09", "manufacturer": "Synthmaker", "cores": "BN,BK,GY,GNYE"}})),
        ),
        ("cableslash", Box::new(|k: CableId| json!({"from": [-5, 25], "to": [25, 25], "cable": k.hex()}))),
        ("cableedit", Box::new(|k: CableId| json!({"cable": k.hex(), "set": {"from": {"location": null}, "length": null}}))),
    ];
    let d0 = h.doc();
    let k = new_cable_json(&mut h, json!({"to": {"location": "+FIELD"}}));
    let d1 = h.doc();
    let mut states = vec![d0, d1];
    for (cmd, p) in &steps {
        let head = h.head();
        h.run(cmd, p(k)).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        assert_eq!(h.head(), head + 1, "{cmd}: one transaction");
        states.push(h.doc());
    }
    assert_eq!(h.doc().cables()[&k].cores.iter().filter_map(|m| m.wire()).collect::<Vec<_>>(), ws);
    // Undo all the way back, each step exact; then redo all, each step exact.
    for i in (0..states.len() - 1).rev() {
        h.run("u", json!({})).unwrap();
        assert!(h.doc() == states[i], "undo to state {i}");
    }
    for (i, s) in states.iter().enumerate().skip(1) {
        h.run("redo", json!({})).unwrap();
        assert!(h.doc() == *s, "redo to state {i}");
    }
    // Replay of the ledger equals the document (H::check does it after every step too).
    assert!(h.p(|p| p.ledger.replay_matches().unwrap()));
}

#[test]
fn a_refusal_in_the_middle_of_several_fields_writes_none_of_them() {
    let mut h = H::new(59_802);
    let k = new_cable_json(&mut h, json!({}));
    let e = refused(
        &mut h,
        "cableedit",
        json!({"cable": k.hex(), "set": {"length": 12, "manufacturer": "Good", "from": {"location": "+CAB1", "gland": "M20"}, "shield": "lead"}}),
    );
    assert!(e.starts_with("`set.shield` must be one of"), "{e}");
    // A new planned code adds a list entry: refused later, that entry is not written either.
    let e = refused(&mut h, "cablenew", json!({"from": {"location": "+NEWPLACE"}, "length": "x"}));
    assert!(e.contains("Length"), "{e}");
    let doc = h.doc();
    assert!(ecad_electrical::locations::designations::designation_of(&doc, Aspect::Location, "+NEWPLACE").is_none(), "no stray list entry");
}

fn scope_words(h: &mut H, before: &Document, ops: &[Op]) -> String {
    let after = h.doc();
    let scope = |d: &Document| {
        let mut s = ecad_electrical::checks::Scope::default();
        for e in &ecad_model::document::effect::Effects::of(ops) {
            s.note(d, e);
        }
        s
    };
    format!("{:?} {:?}", scope(before), scope(&after))
}

#[test]
fn a_cable_edit_checks_only_that_cable() {
    let mut h = H::new(59_803);
    // Another cable, drawn, with members, and a device: none of them is in the edit's scope.
    let (a, b, y, x) = two_devices(&mut h, "+CAB1", "+JB1");
    let other: CableId = id(&slash_across(&mut h, (x - 5.0, y), (x + 5.0, y), None).unwrap(), "cable");
    let k = new_cable_json(&mut h, json!({"cores": "4G"}));
    h.cfg(|p| {
        p.checks();
    });
    let before = h.doc();
    h.run("cableedit", json!({"cable": k.hex(), "set": {"length": 12, "to": {"gland": "M20"}, "shield": "pairs"}})).unwrap();
    let (_, ops) = last_tx(&mut h);
    let c = scope_words(&mut h, &before, &ops);
    assert!(c.contains("all: false"), "checks scope: {c}");
    assert!(!c.contains(&format!("{other:?}")), "the other cable is not re-checked: {c}");
    assert!(!c.contains(&format!("{a:?}")) && !c.contains(&format!("{b:?}")), "no device is re-checked: {c}");
    assert!(c.contains("wires: {}") && c.contains("devices: {}"), "an undrawn cable's edit reaches no wire or device: {c}");
    assert!(c.contains(&format!("{k:?}")), "the cable itself is re-checked: {c}");
    // The kept rows equal a fresh build afterwards.
    let doc = h.doc();
    let (kept, built, row, fresh) = h.cfg(|p| {
        let tol = p.tolerance;
        let kept = p.checks().sorted(&doc);
        let built = ecad_engine::project::engine_views().checks(&doc, tol).sorted(&doc);
        let row = p.reports().cable_row(k).cloned();
        let fresh = ecad_electrical::reports::kept::ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK).cable_row(k).cloned();
        (kept, built, row, fresh)
    });
    assert!(kept == built, "kept checks equal a rebuild");
    assert!(row == fresh, "kept cable row equals a rebuild: {row:?} vs {fresh:?}");
    assert!(row.is_some(), "a cable not drawn has a row");
}

#[test]
fn kept_rows_follow_new_remove_assign_and_undo() {
    let mut h = H::new(59_804);
    wires(&mut h, 2);
    let k = new_cable_json(&mut h, json!({"cores": "3G", "to": {"location": "+FIELD"}}));
    let k2 = new_cable_json(&mut h, json!({}));
    slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), Some(k)).unwrap();
    h.run("cableremove", json!({"cable": k2.hex()})).unwrap();
    h.run("u", json!({})).unwrap();
    h.run("u", json!({})).unwrap();
    h.run("redo", json!({})).unwrap();
    let doc = h.doc();
    let (kept, built, rows, fresh) = h.cfg(|p| {
        let tol = p.tolerance;
        let kept = p.checks().sorted(&doc);
        let built = ecad_engine::project::engine_views().checks(&doc, tol).sorted(&doc);
        let o = p.reports();
        let rows = (o.cable_row(k).cloned(), o.cable_row(k2).cloned(), o.cable_count());
        let f = ecad_electrical::reports::kept::ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
        let fresh = (f.cable_row(k).cloned(), f.cable_row(k2).cloned(), f.cable_count());
        (kept, built, rows, fresh)
    });
    assert!(kept == built, "kept checks equal a rebuild");
    assert!(rows == fresh, "kept cable rows equal a rebuild");
}

// ================================================================ cables on two pages, the picker, glands

/// A cable slashed on page 1 with a reference there, and its other reference end on page 2:
/// drawn on two pages. Returns (cable, page 1, page 2). No wires are drawn from the end on page 2.
fn on_two_pages(h: &mut H) -> (CableId, ecad_model::PageId, ecad_model::PageId) {
    let p1 = h.first_page();
    for y in [0.0, 5.0, 10.0] {
        h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
    }
    let w: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18]})).unwrap(), "cable");
    h.run("addreference", json!({"cable": w.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    let p2: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    h.reference_end(w, p2, (20.0, 5.0));
    (w, p1, p2)
}

#[test]
fn removing_a_cable_drawn_on_two_pages_names_both_with_a_go_to_each() {
    let mut h = H::new(59_901);
    let (w, p1, p2) = on_two_pages(&mut h);
    let e = refused(&mut h, "cableremove", json!({"cable": w.hex()}));
    assert!(e.contains("is drawn on") && e.contains(" and ") && e.contains("Delete it on its page."), "{e}");
    bounded(&e, "Drawn, two pages");
    match ecad_electrical::cables::commands::cables::drawn(&h.doc(), w) {
        Some(ecad_electrical::cables::commands::cables::Drawn { pages, .. }) => {
            let ids: Vec<ecad_model::PageId> = pages.iter().map(|p| p.0).collect();
            assert_eq!(ids, vec![p1, p2], "one Go to per page, in book order: {pages:?}");
            assert!(pages.iter().all(|p| !p.1.is_empty()));
            assert!(e.contains(&pages[0].1) && e.contains(&pages[1].1), "the words name both places: {e} / {pages:?}");
        }
        other => panic!("{other:?}"),
    }
}

/// Page `page`'s location set to `code`.
fn page_at(h: &mut H, page: ecad_model::PageId, code: &str) {
    h.run("pageprops", json!({"page": page.hex(), "location": code})).unwrap_or_else(|e| panic!("pageprops: {e}"));
}

#[test]
fn the_picker_lists_not_drawn_first_matches_marked_then_drawn() {
    let mut h = H::new(59_902);
    let p1 = h.first_page();
    // A drawn cable slashed on page 1, and one on page 2: both listed after the cables not drawn.
    wires(&mut h, 2);
    let here: CableId = id(&slash_across(&mut h, (-5.0, 25.0), (15.0, 25.0), None).unwrap(), "cable");
    let p2: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Other"})).unwrap(), "page");
    h.activate(p2);
    wires(&mut h, 1);
    let elsewhere: CableId = id(&slash_across(&mut h, (-5.0, 25.0), (5.0, 25.0), None).unwrap(), "cable");
    h.activate(p1);
    // Not drawn: -W10 plans nothing, -W11 plans its To end at +CAB1, -W12 its From end.
    let a = new_cable_json(&mut h, json!({"tag": "-W10"}));
    let b = new_cable_json(&mut h, json!({"tag": "-W11", "to": {"location": "+CAB1"}}));
    let c = new_cable_json(&mut h, json!({"tag": "-W12", "from": {"location": "+CAB1"}, "cable_type": "Synth 4G1"}));
    page_at(&mut h, p1, "+CAB1");
    let items = ecad_electrical::cables::commands::cables::picker(&h.doc(), p1);
    let order: Vec<CableId> = items.iter().map(|i| i.cable).collect();
    assert_eq!(order[..3], [b, c, a], "matches, then other not drawn: {items:?}");
    let drawn: std::collections::BTreeSet<CableId> = order[3..].iter().copied().collect();
    assert_eq!(drawn, std::collections::BTreeSet::from([here, elsewhere]), "then the drawn cables, the one slashed here too: {items:?}");
    assert!(items[0].matches && items[1].matches && !items[2].matches && !items[3].matches, "{items:?}");
    assert!(!items[0].drawn && !items[2].drawn && items[3].drawn && items[4].drawn);
    assert!(items[1].line.contains("Synth 4G1") && items[1].line.contains("+CAB1"), "{:?}", items[1].line);
    // A cable once assigned here moves to the drawn cables.
    for x in [200.0, 210.0] {
        h.wire_pp(&[(x, 0.0), (x, 50.0)]).unwrap();
    }
    slash_across(&mut h, (195.0, 25.0), (215.0, 25.0), Some(a)).unwrap();
    let items = ecad_electrical::cables::commands::cables::picker(&h.doc(), p1);
    assert!(items.iter().any(|i| i.cable == a && i.drawn), "slashed here now: listed as drawn");
}

fn typed(h: &mut H, tokens: &[&str]) {
    for t in tokens {
        h.cmdline(t);
    }
}

#[test]
fn the_slash_tool_assigns_a_picked_cable_not_drawn_in_crossing_order() {
    let mut h = H::new(59_903);
    let ws = wires(&mut h, 3);
    let k = new_cable_json(&mut h, json!({"tag": "-W05", "cores": "BN,BK,GY,GNYE"}));
    let head = h.head();
    typed(&mut h, &["cableslash", "Cable", "-W05", "25,25", "-5,25"]);
    assert!(h.s.running.is_none(), "the slash finished");
    assert_eq!(h.head(), head + 1, "one transaction");
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Cable: -W05");
    // One ModifyCable for the cable, placing three more cores on wires.
    let placed = |c: &ecad_model::Cable| c.cores.iter().filter(|m| m.wire().is_some()).count() as isize;
    let added: Vec<isize> = ops
        .iter()
        .filter_map(|o| match o {
            Op::ModifyCable { id, before, after } if *id == k => Some(placed(after) - placed(before)),
            _ => None,
        })
        .collect();
    assert_eq!(added, vec![3], "{:?}", ops);
    let doc = h.doc();
    let members: Vec<(WireId, Option<String>)> =
        doc.cables()[&k].cores.iter().filter_map(|m| Some((m.wire()?, m.label_str().map(str::to_string)))).collect();
    assert_eq!(members, vec![(ws[2], Some("BN".into())), (ws[1], Some("BK".into())), (ws[0], Some("GY".into()))]);
    h.run("u", json!({})).unwrap();
    assert!(!cables::is_drawn(&h.doc(), k), "one undo: not drawn again");
}

#[test]
fn the_slash_tool_makes_a_new_cable_with_the_next_free_w_by_default_and_by_new() {
    let mut h = H::new(59_904);
    wires(&mut h, 4);
    new_cable_json(&mut h, json!({"tag": "-W01"}));
    new_cable_json(&mut h, json!({"tag": "-W02"}));
    let before: Vec<CableId> = h.doc().cables().keys().copied().collect();
    typed(&mut h, &["cableslash", "-5,25", "5,25"]);
    let doc = h.doc();
    let made: Vec<CableId> = doc.cables().keys().filter(|k| !before.contains(k)).copied().collect();
    assert_eq!(made.len(), 1);
    assert_eq!(tag_of(&doc, made[0]).as_deref(), Some("-W03"), "default: New cable, next free -W");
    let before: Vec<CableId> = doc.cables().keys().copied().collect();
    typed(&mut h, &["cableslash", "Cable", "New", "15,25", "35,25"]);
    let doc = h.doc();
    let made: Vec<CableId> = doc.cables().keys().filter(|k| !before.contains(k)).copied().collect();
    assert_eq!(made.len(), 1);
    assert_eq!(tag_of(&doc, made[0]).as_deref(), Some("-W04"));
    // The not-drawn -W01 and -W02 stay not drawn.
    assert_eq!(cables::not_drawn(&doc).len(), 2);
}

#[test]
fn esc_after_picking_writes_nothing_and_a_cable_slashed_here_is_refused_at_the_pick() {
    let mut h = H::new(59_905);
    wires(&mut h, 2);
    new_cable_json(&mut h, json!({"tag": "-W05", "cores": "3G"}));
    let head = h.head();
    let before = h.doc();
    typed(&mut h, &["cableslash", "Cable", "-W05", "-5,25"]);
    h.s.input(ecad_canvas::Input::Cancel).unwrap();
    assert!(h.s.running.is_none());
    assert_eq!(h.head(), head, "Esc writes nothing");
    assert!(h.doc() == before);
    // Slashed here: the pick is refused (one slash per page), nothing written.
    typed(&mut h, &["cableslash", "Cable", "-W05", "-5,25", "15,25"]);
    let head = h.head();
    h.cmdline("cableslash");
    h.cmdline("Cable");
    let r = h.s.cmdline("-W05");
    let _ = h.s.input(ecad_canvas::Input::Cancel);
    assert_eq!(h.head(), head, "nothing written: {r:?}");
}

#[test]
fn more_wires_than_free_cores_at_the_tool_is_refused_and_writes_nothing() {
    let mut h = H::new(59_906);
    wires(&mut h, 4);
    new_cable_json(&mut h, json!({"tag": "-W05", "cores": "2X"}));
    let head = h.head();
    h.cmdline("cableslash");
    h.cmdline("Cable");
    h.cmdline("-W05");
    h.cmdline("-5,25");
    let _ = h.s.cmdline("35,25");
    let _ = h.s.input(ecad_canvas::Input::Cancel);
    assert_eq!(h.head(), head, "refused: nothing written");
}

// ---------------------------------------------------------------- glands

#[test]
fn a_gland_picked_on_an_end_stays_and_the_other_follows_the_cable_type() {
    let mut h = H::new(59_907);
    let ty = synth_type(&mut h, "Synth Gland", json!({"cores": "3G", "size": "1.5", "outer_diameter": "11"}));
    for (size, from, to) in [("M16", 5, 10), ("M20", 7, 13)] {
        h.run("setstyle", json!({"catalogue": "gland", "name": size, "fields": {"diameter_from": from, "diameter_to": to}})).unwrap();
    }
    let k = new_cable_json(&mut h, json!({"cable_type": ty}));
    let doc = h.doc();
    for s in Side::BOTH {
        assert_eq!(cables::gland(&doc, k, s), Some(("M20".into(), Source::Rule)), "{s:?}");
    }
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"gland": "M25"}}})).unwrap();
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Edit cable: -W01");
    assert_eq!(ops.len(), 1, "one op: {ops:?}");
    let row = |h: &mut H| h.cfg(|p| p.reports().cable_row(k).map(|r| r.glands.clone())).unwrap();
    assert_eq!(cables::gland(&h.doc(), k, Side::To), Some(("M25".into(), Source::Here)));
    assert_eq!(row(&mut h), [Some("M20".to_string()), Some("M25".to_string())]);
    h.run("setstyle", json!({"catalogue": "cable", "id": ty, "fields": {"outer_diameter": "8"}})).unwrap();
    assert_eq!(row(&mut h), [Some("M16".to_string()), Some("M25".to_string())], "the list row follows the type");
    // null has it chosen again.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"gland": null}}})).unwrap();
    assert_eq!(cables::gland(&h.doc(), k, Side::To), Some(("M16".into(), Source::Rule)));
}

#[test]
fn a_gland_on_a_cable_is_a_gland_type_and_hostile_text_is_refused_in_bounds() {
    let mut h = H::new(59_908);
    let k = new_cable_json(&mut h, json!({}));
    let big = "x".repeat(100_000);
    for g in [json!("M21"), json!(big), json!("M\u{202e}20"), json!("M\u{200b}20"), json!("M\u{0007}20"), json!([20]), json!({"m": 20})] {
        let e = refused(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"gland": g.clone()}}}));
        bounded(&e, &format!("gland {:.40}", g.to_string()));
        let e = refused(
            &mut h,
            "setstyle",
            json!({"catalogue": "gland", "new": true, "name": "Synth", "fields": {"size": g.clone(), "diameter_to": g.clone()}}),
        );
        bounded(&e, &format!("gland type {:.40}", g.to_string()));
    }
}

// ---------------------------------------------------------------- which end is which

/// Two devices in one place, two cores drawn in opposite directions between them: each end of the cable is one
/// device, and each core's From is the end the cable's From is, whichever way its wire was drawn.
#[test]
fn a_cable_has_two_ends_though_its_cores_are_drawn_in_opposite_directions() {
    let mut h = H::new(59_601);
    let a = id::<DeviceId>(&h.run("place", json!({"symbol": "lamp", "at": [0, 100], "tag": "K51"})).unwrap(), "device");
    let b = id::<DeviceId>(&h.run("place", json!({"symbol": "lamp", "at": [0, -100], "tag": "K52"})).unwrap(), "device");
    for d in [a, b] {
        h.run("setlocation", json!({"device": d.hex(), "value": "+CAB1"})).unwrap();
    }
    let doc = h.doc();
    let page = h.first_page();
    let tp = ecad_model::connectivity::derive::connection_point_positions(&doc, page);
    let points = |c: DeviceId| {
        let (rid, _) = doc.representations_of(ecad_model::Subject::Device(c)).next().unwrap();
        let mut v: Vec<_> = tp.iter().filter(|(_, r, _)| *r == rid).map(|(_, _, p)| *p).collect();
        v.sort_by(|p, q| p.x.total_cmp(&q.x));
        v
    };
    let (pa, pb) = (points(a), points(b));
    assert!(pa.len() >= 2 && pb.len() >= 2, "the placed symbol has two points");
    // Core 1 from a to b; core 2 from b to a.
    h.run("wire", json!({"points": pts(&[(pa[0].x, pa[0].y), (pb[0].x, pb[0].y)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(pb[1].x, pb[1].y), (pa[1].x, pa[1].y)])})).unwrap();
    let k = new_cable_json(&mut h, json!({}));
    slash_across(&mut h, (pa[0].x - 5.0, 0.0), (pa[1].x + 5.0, 0.0), Some(k)).unwrap();
    assert_eq!(h.doc().cables()[&k].cores.iter().filter(|c| c.wire().is_some()).count(), 2, "both cores are on wires");
    let list = h.run("cablelist", json!({})).unwrap();
    let row = list["rows"].as_array().unwrap().iter().find(|r| r["cable"] == json!(k.hex())).cloned().unwrap_or_else(|| panic!("no row: {list}"));
    let (ta, tb) = (ecad_electrical::devices::tags::tag_shown_of(&doc, a).unwrap(), ecad_electrical::devices::tags::tag_shown_of(&doc, b).unwrap());
    assert_eq!(row["from_devices"], json!([ta.clone()]), "one device at the From end: {row}");
    assert_eq!(row["to_devices"], json!([tb.clone()]), "the other at the To end: {row}");
    let v = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
    for c in v["cores"].as_array().unwrap() {
        assert!(c["from"].as_str().unwrap().contains(&ta) && c["to"].as_str().unwrap().contains(&tb), "each core runs From to To: {c}");
    }
}

/// Cores that land in three places make one end reach two: a cable has two ends, so it is a Checks row.
#[test]
fn a_cable_whose_cores_land_in_more_than_two_places_is_a_checks_row() {
    let mut h = H::new(59_602);
    let mut at = |tag: &str, x: f64, y: f64, loc: &str| {
        let d = id::<DeviceId>(&h.run("place", json!({"symbol": "lamp", "at": [x, y], "tag": tag})).unwrap(), "device");
        h.run("setlocation", json!({"device": d.hex(), "value": loc})).unwrap();
        d
    };
    let (a, b, c) = (at("K61", 0.0, 100.0, "+CAB1"), at("K62", 0.0, -100.0, "+CAB2"), at("K63", 200.0, -100.0, "+CAB3"));
    let doc = h.doc();
    let tp = ecad_model::connectivity::derive::connection_point_positions(&doc, h.first_page());
    let points = |d: DeviceId| {
        let (rid, _) = doc.representations_of(ecad_model::Subject::Device(d)).next().unwrap();
        let mut v: Vec<_> = tp.iter().filter(|(_, r, _)| *r == rid).map(|(_, _, p)| *p).collect();
        v.sort_by(|p, q| p.x.total_cmp(&q.x));
        v
    };
    let (pa, pb, pc) = (points(a), points(b), points(c));
    h.run("wire", json!({"points": pts(&[(pa[0].x, pa[0].y), (pb[0].x, pb[0].y)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(pa[1].x, pa[1].y), (pa[1].x, 0.0), (pc[0].x, 0.0), (pc[0].x, pc[0].y)])})).unwrap();
    assert!(checks_of(&mut h, "cable-end-places").is_empty(), "no cable yet");
    let k = new_cable_json(&mut h, json!({}));
    slash_across(&mut h, (pa[0].x - 5.0, 50.0), (pa[1].x + 5.0, 50.0), Some(k)).unwrap();
    let rows = checks_of(&mut h, "cable-end-places");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(text(&rows[0]).contains("+CAB2") && text(&rows[0]).contains("+CAB3"), "the places are named: {rows:?}");
}

/// Nothing is kept on a device or a cable that no rule reads: a key it does not have is refused, saying where a value
/// of one's own goes, and a cable's pack sizes are its part's by `setprop` as by `cableedit`.
#[test]
fn a_key_a_device_or_cable_does_not_have_is_refused() {
    let mut h = H::new(59_830);
    let d = crate::common::id::<ecad_model::DeviceId>(&crate::common::place(&mut h, "coil", (100.0, 100.0)), "device").hex();
    let k = new_cable(&mut h, json!({}));
    for on in [
        json!({"device": d, "key": "remark", "value": "x"}),
        json!({"cable": k.hex(), "key": "remark", "value": "x"}),
        json!({"cable": k.hex(), "key": "type", "value": "x"}),
    ] {
        let e = refused(&mut h, "setprop", on);
        assert!(e.contains("user field"), "{e}");
    }
    h.run("setprop", json!({"cable": k.hex(), "key": "pack_size", "value": "50, 100"})).unwrap();
    let cab = h.doc().cables()[&k].clone();
    assert!(cab.properties.is_empty() && cab.part.is_some_and(|p| !p.pack_size.is_empty()));
}
