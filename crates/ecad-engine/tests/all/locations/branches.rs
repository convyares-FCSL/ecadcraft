//! What reads a location as the place that holds what is under it: an enclosure's devices, the BOM rolled up to a level
//! of the locations, and the check of a location box inside a box of another branch.

use ecad_electrical::panel;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, Group};
use ecad_model::{DeviceId, EnclosureId};
use serde_json::{Value, json};

use crate::common::{H, id, place};
use crate::reports::consumables::bom;

/// A coil at (`x`, 100) in location `at`, 45 × 90, giving off `loss` watts.
fn device(h: &mut H, x: f64, at: &str, loss: u32) -> DeviceId {
    let v = place(h, "coil", (x, 100.0));
    let d = v["device"].as_str().unwrap().to_string();
    for (key, value) in [("location", at), ("size", "45x90x75"), ("heat_loss", &loss.to_string())] {
        h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
    }
    id(&v, "device")
}

/// The panel layout page of `at`, and its enclosure.
fn panel_page(h: &mut H, at: &str) -> (Value, EnclosureId) {
    let v = h.run("newpage", json!({"location": at})).unwrap();
    let page = id(&v, "page");
    let e = h.doc().pages()[&page].kind.enclosure().unwrap();
    (v["page"].clone(), e)
}

fn checks(h: &mut H, kind: &str) -> Vec<String> {
    let v = h.run("checks", json!({})).unwrap();
    let of = v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == kind);
    of.map(|c| c["message"].as_str().map_or_else(|| c.to_string(), str::to_string)).collect()
}

fn heat(h: &mut H, e: EnclosureId) -> f64 {
    panel::heat::budgets(&h.doc()).into_iter().find(|b| b.enclosure == e).unwrap().heat_loss
}

/// The devices a panel export of `at` holds.
fn exported(h: &mut H, at: &str) -> Vec<String> {
    let v = h.run("panelexport", json!({"location": at})).unwrap();
    v["exchange"]["devices"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap().replace("cmp-", "")).collect()
}

#[test]
fn an_enclosure_holds_the_devices_under_its_location_down_to_the_next_enclosure() {
    let mut h = H::new(0x90_0101);
    let cabinet = device(&mut h, 50.0, "+SITE+ROOM+CP1", 1);
    let door = device(&mut h, 100.0, "+SITE+ROOM+CP1+DOOR", 2);
    let boxed = device(&mut h, 150.0, "+SITE+ROOM+CP1+JB1", 4);
    let lid = device(&mut h, 200.0, "+SITE+ROOM+CP1+JB1+LID", 8);
    let field = device(&mut h, 250.0, "+SITE+ROOM", 16);
    let (page, cp1) = panel_page(&mut h, "+SITE+ROOM+CP1");
    assert_eq!(panel::devices_of(&h.doc(), cp1), [cabinet, door, boxed, lid], "with no enclosure of its own, +JB1 is in +CP1");
    let (_, jb1) = panel_page(&mut h, "+SITE+ROOM+CP1+JB1");
    let doc = h.doc();
    assert_eq!(panel::devices_of(&doc, cp1), [cabinet, door]);
    assert_eq!(panel::devices_of(&doc, jb1), [boxed, lid]);
    assert_eq!(panel::enclosure_of(&doc, field), None, "a room is in no enclosure");

    // Heat, the 3D export and the count still to place ask the same.
    assert_eq!((heat(&mut h, cp1), heat(&mut h, jb1)), (3.0, 12.0));
    assert_eq!(exported(&mut h, "+SITE+ROOM+CP1"), [cabinet.hex(), door.hex()]);
    let left = checks(&mut h, "not-in-panel");
    assert!(left.iter().any(|w| w.contains("+SITE+ROOM+CP1: 2 devices")), "{left:?}");

    // A device of the door goes on the cabinet's panel as it is, on its page unasked; one of +JB1 there is said.
    h.run("placefootprint", json!({"device": door.hex(), "at": [100, 100]})).unwrap();
    assert_eq!(ecad_electrical::locations::resolve(&h.doc(), door).value.as_deref(), Some("+SITE+ROOM+CP1+DOOR"));
    assert!(checks(&mut h, "footprint-location").is_empty());
    let v = h.run("placefootprint", json!({"device": lid.hex(), "at": [300, 100], "page": page, "location": "keep"})).unwrap();
    assert!(v["device"].is_string(), "{v}");
    assert_eq!(checks(&mut h, "footprint-location").len(), 1);

    // Moved out from under the cabinet, the door's device is no longer its.
    h.run("designationmove", json!({"aspect": "location", "from": "+SITE+ROOM+CP1+DOOR", "parent": "+SITE"})).unwrap();
    assert_eq!(panel::devices_of(&h.doc(), cp1), [cabinet]);
    assert_eq!(checks(&mut h, "footprint-location").len(), 2);
}

/// `n` terminals of part TB-1 at `location`, in packs of 10.
fn terminals(h: &mut H, location: &str, n: u32) {
    h.run("designationadd", json!({"aspect": "location", "code": location})).ok();
    let part = json!({"description": "Terminal", "manufacturer": "Generic", "manufacturer_part_no": "TB-1", "qty": n, "pack_size": "10", "location": location});
    h.run("bomitem", part).unwrap();
}

fn roll_up(h: &mut H, level: Value) {
    h.run("report", json!({"report": "Parts list", "roll_up": level})).unwrap();
}

/// The rows of part `pn`, as `(location, Qty, Order qty)`.
fn rows(h: &mut H, pn: &str) -> Vec<(String, String, String)> {
    let of = bom(h, Group::Location).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn));
    of.map(|r| (r.location.clone().unwrap_or_default(), r.qty_text(), r.order_printed().english())).collect()
}

fn listed(of: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    of.iter().map(|(a, b, c)| ((*a).into(), (*b).into(), (*c).into())).collect()
}

fn order(h: &mut H, pn: &str, order: Value) {
    let row = bom(h, Group::Location).into_iter().find(|r| r.manufacturer_part_no.as_deref() == Some(pn)).and_then(|r| r.id).unwrap();
    h.run("bomorder", json!({"row": serde_json::to_value(row).unwrap(), "order": order})).unwrap();
}

/// The kept BOM, its counts and its Checks rows equal a rebuild's, and the count is of the rows there are.
fn as_built(h: &mut H, what: &str) {
    let (kept, built) = h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
    for nested in [false, true] {
        let rows: Vec<BomRow> = kept.bom_with(Group::Location, nested);
        assert_eq!(rows, built.bom_with(Group::Location, nested), "{what}");
    }
    assert_eq!(kept.bom_count(Group::Location), kept.bom(Group::Location).len(), "{what}");
    h.checks_as_built(what);
}

#[test]
fn the_bom_rolls_up_to_a_level_with_packs_counted_once_for_the_row() {
    let mut h = H::new(0x90_0102);
    // Ten sorts after two at its own level, and what is under +R1 before +R2.
    for (at, n) in [("+S1+R1+CP1", 4), ("+S1+R1+CP2", 4), ("+S1+R1+CP10", 4), ("+S1+R2+CP1", 3), ("+S2", 1)] {
        terminals(&mut h, at, n);
    }
    let all = listed(&[
        ("+S1+R1+CP1", "4", "1 pack of 10"),
        ("+S1+R1+CP2", "4", "1 pack of 10"),
        ("+S1+R1+CP10", "4", "1 pack of 10"),
        ("+S1+R2+CP1", "3", "1 pack of 10"),
        ("+S2", "1", "1 pack of 10"),
    ]);
    let by_room = listed(&[("+S1+R1", "12", "2 packs of 10"), ("+S1+R2", "3", "1 pack of 10"), ("+S2", "1", "1 pack of 10")]);
    assert_eq!(rows(&mut h, "TB-1"), all);
    let levels = [
        (json!("1"), listed(&[("+S1", "15", "2 packs of 10"), ("+S2", "1", "1 pack of 10")])),
        (json!("2"), by_room.clone()),
        (json!("3"), all.clone()),
        (json!("8"), all.clone()),
        (json!("all"), all.clone()),
    ];
    for (level, want) in levels {
        roll_up(&mut h, level.clone());
        assert_eq!(rows(&mut h, "TB-1"), want, "level {level}");
        as_built(&mut h, &level.to_string());
    }
    // The BOM's page, its headings and the Item numbers follow; a location moved to another room is listed there.
    roll_up(&mut h, json!("2"));
    h.run("designationmove", json!({"aspect": "location", "from": "+S1+R1+CP10", "parent": "+S1+R2"})).unwrap();
    assert_eq!(rows(&mut h, "TB-1"), listed(&[("+S1+R1", "8", "1 pack of 10"), ("+S1+R2", "7", "1 pack of 10"), ("+S2", "1", "1 pack of 10")]));
    as_built(&mut h, "moved");
}

#[test]
fn a_devices_reference_is_the_item_of_the_row_it_is_gathered_on() {
    let mut h = H::new(0x90_0103);
    let parts = [("+R1+CP1", "A-1"), ("+R1+CP2", "B-2"), ("+R1+CP2", "A-1"), ("+R2+CP3", "A-1")];
    let ds: Vec<DeviceId> = parts.iter().zip([50.0, 100.0, 150.0, 200.0]).map(|((at, _), x)| device(&mut h, x, at, 1)).collect();
    for (d, (_, pn)) in ds.iter().zip(parts) {
        h.run("setprop", json!({"device": d.hex(), "key": "manufacturer_part_no", "value": pn})).unwrap();
    }
    let refs = |h: &mut H| {
        bom(h, Group::Location);
        let doc = h.doc();
        let refs = h.cfg(|p| p.reports().bom_refs(&doc));
        ds.iter().map(|d| refs[&ecad_electrical::reports::Owner::Device(*d)].clone()).collect::<Vec<_>>()
    };
    assert_eq!(refs(&mut h), ["1", "2", "3", "4"], "a row for each part of each cabinet");
    roll_up(&mut h, json!("1"));
    assert_eq!(refs(&mut h), ["1", "2", "1", "3"], "one row for the room's two");
}

#[test]
fn an_order_typed_for_a_cabinet_waits_while_its_row_is_rolled_up_and_says_so() {
    let mut h = H::new(0x90_0104);
    terminals(&mut h, "+R1+CP1", 4);
    terminals(&mut h, "+R1+CP2", 4);
    order(&mut h, "TB-1", json!("25"));
    let first = |h: &mut H| rows(h, "TB-1").remove(0);
    assert_eq!(first(&mut h).2, "25");
    roll_up(&mut h, json!("1"));
    assert_eq!(rows(&mut h, "TB-1"), listed(&[("+R1", "8", "1 pack of 10")]), "+CP1's order is not the room's");
    let said = checks(&mut h, "order-qty-changed");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("25") && said[0].contains("+R1+CP1"), "{said:?}");
    as_built(&mut h, "rolled up with an order");
    // Once the room's row has an order of its own, there is nothing left to say; each order is on its own row again after.
    order(&mut h, "TB-1", json!("50"));
    assert_eq!(first(&mut h).2, "50");
    assert!(checks(&mut h, "order-qty-changed").is_empty());
    roll_up(&mut h, json!("all"));
    assert_eq!(first(&mut h).2, "25");
    assert_eq!(checks(&mut h, "order-qty-changed").len(), 1, "the room's order has no row now");
}

#[test]
fn a_box_inside_a_box_of_another_branch_is_said_once_and_follows_the_tree() {
    let mut h = H::new(0x90_0105);
    let boxed = |h: &mut H, at: &str, (x, y): (i32, i32), size: i32| {
        h.run("locationbox", json!({"location": at, "corners": [[x, y], [x + size, y + size]]})).unwrap();
    };
    // A list of cabinets, one drawn inside another: how it is drawn is the person's.
    boxed(&mut h, "+CP1", (40, 40), 100);
    boxed(&mut h, "+FIELD", (60, 60), 20);
    assert!(checks(&mut h, "box-other-branch").is_empty());
    // A room round its cabinets is what a box is for; one round a cabinet of another room is not.
    boxed(&mut h, "+R1", (160, 40), 100);
    boxed(&mut h, "+R1+CP3", (170, 50), 20);
    boxed(&mut h, "+R2+CP4", (200, 50), 30);
    place(&mut h, "coil", (210.0, 60.0));
    let said = checks(&mut h, "box-other-branch");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("+R2+CP4") && said[0].contains("+R1"), "{said:?}");
    as_built(&mut h, "boxes");
    h.run("designationmove", json!({"aspect": "location", "from": "+R2+CP4", "parent": "+R1"})).unwrap();
    assert!(checks(&mut h, "box-other-branch").is_empty(), "moved to the room it is drawn in");
    as_built(&mut h, "boxes, moved");
}
