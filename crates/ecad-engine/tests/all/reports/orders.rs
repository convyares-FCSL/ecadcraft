//! What the BOM buys as the person set it up (docs/user/reports.md, "How it is bought"): the Order qty in whole packs
//! of one size, counted per row of the BOM as it is grouped; an order typed, kept while the design changes; and which wires
//! and cables are listed. The kept report model equals a rebuild after every step.

use super::consumables::bom;
use crate::common::{H, close_all, id, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

use ecad_electrical::reports::{BomRow, Group};
use ecad_model::objects::bom::Section;
use ecad_model::{CableId, WireId};
use serde_json::{Value, json};

/// `n` terminals of part TB-1 at `location`, sold singly and in packs of 5 and 10.
fn terminals(h: &mut H, location: &str, n: u32) -> String {
    h.run("designationadd", json!({"aspect": "location", "tag": location})).ok();
    let part = json!({"description": "Terminal", "manufacturer": "Generic", "manufacturer_part_no": "TB-1", "qty": n, "pack_size": "1, 5, 10", "location": location});
    h.run("bomitem", part).unwrap()["item"].as_str().unwrap().to_string()
}

/// The rows of part `pn`, as `(location, Qty, Order qty)`; by part, the location is left empty.
fn rows(h: &mut H, g: Group, pn: &str) -> Vec<(String, String, String)> {
    let of = bom(h, g).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn));
    let whose = |r: &BomRow| r.location.clone().filter(|_| g == Group::Location).unwrap_or_default();
    of.map(|r| (whose(&r), r.qty_text(), r.order_printed().english())).collect()
}

/// The row of part `pn` as a command names it.
fn row_id(h: &mut H, g: Group, pn: &str) -> Value {
    let row = bom(h, g).into_iter().find(|r| r.manufacturer_part_no.as_deref() == Some(pn)).expect("the part's row");
    serde_json::to_value(row.id.expect("a row with a number is known")).unwrap()
}

fn order(h: &mut H, row: &Value, order: Value) {
    h.run("bomorder", json!({"row": row, "order": order})).unwrap();
}

/// The Checks rows about an order whose Qty changed.
fn changed(h: &mut H) -> Vec<String> {
    let v = h.run("checks", json!({})).unwrap();
    let of = v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == "order-qty-changed");
    of.map(|c| c["message"].as_str().map_or_else(|| c.to_string(), str::to_string)).collect()
}

fn three(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}

/// Row TB-1's Order qty by location, and the lines its cell offers.
fn offered(h: &mut H) -> (String, Vec<String>) {
    let row = bom(h, Group::Location).into_iter().find(|r| r.manufacturer_part_no.as_deref() == Some("TB-1")).expect("the part's row");
    (row.order_printed().english(), row.order_choices().into_iter().map(|(_, words)| words).collect())
}

fn sold_in(h: &mut H, item: &str, pack_size: Value) {
    h.run("bomitem", json!({"item": item, "set": {"pack_size": pack_size}})).unwrap();
}

#[test]
fn a_row_is_ordered_in_whole_packs_of_the_smallest_size_it_comes_in() {
    let mut h = H::new(0x25_01);
    let item = terminals(&mut h, "+CP1", 12);
    let lines = |of: &[&str]| of.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(offered(&mut h), ("12".into(), lines(&["12 each", "3 packs of 5", "2 packs of 10"])), "sold singly: the Qty");
    sold_in(&mut h, &item, json!("10, 5"));
    assert_eq!(offered(&mut h), ("3 packs of 5".into(), lines(&["3 packs of 5", "2 packs of 10"])));
    sold_in(&mut h, &item, json!("100"));
    assert_eq!(offered(&mut h), ("1 pack of 100".into(), lines(&["1 pack of 100"])));
    sold_in(&mut h, &item, Value::Null);
    assert_eq!(offered(&mut h), ("12".into(), lines(&["12 each"])), "no size known");
    // By location each panel's packs are its own; by part they are counted for both together. Qty is what is needed.
    sold_in(&mut h, &item, json!("10"));
    terminals(&mut h, "+CP2", 4);
    h.run("bomitem", json!({"item": item, "set": {"qty": 4}})).unwrap();
    let row = row_id(&mut h, Group::Part, "TB-1");
    order(&mut h, &row, json!("packs of 10"));
    assert_eq!(rows(&mut h, Group::Part, "TB-1"), [three("", "8", "1 pack of 10")]);
    assert_eq!(rows(&mut h, Group::Location, "TB-1"), [three("+CP1", "4", "1 pack of 10"), three("+CP2", "4", "4")]);
}

#[test]
fn a_length_is_ordered_in_whole_reels() {
    let mut h = H::new(0x25_08);
    let part = json!({"description": "Wire", "manufacturer_part_no": "TB-1", "qty": "130.5", "unit": "m", "pack_size": "25, 100"});
    let item = h.run("bomitem", part).unwrap()["item"].as_str().unwrap().to_string();
    assert_eq!(offered(&mut h), ("6 \u{d7} 25 m".into(), vec!["6 \u{d7} 25 m".into(), "2 \u{d7} 100 m".into()]));
    let row = row_id(&mut h, Group::Location, "TB-1");
    order(&mut h, &row, json!("2 x 100 m"));
    h.run("bomitem", json!({"item": item, "set": {"qty": 201}})).unwrap();
    assert_eq!(offered(&mut h).0, "3 \u{d7} 100 m");
    order(&mut h, &row, json!("210"));
    assert_eq!(offered(&mut h).0, "210 m", "a number is the person's own order");
}

#[test]
fn a_size_picked_is_counted_again_when_the_qty_changes() {
    let mut h = H::new(0x25_09);
    let item = terminals(&mut h, "+CP1", 12);
    let row = row_id(&mut h, Group::Location, "TB-1");
    let qty = |h: &mut H, n: u32| h.run("bomitem", json!({"item": item, "set": {"qty": n}})).unwrap();
    // The size alone, or the line as it is offered.
    for text in ["packs of 5", "3 packs of 5"] {
        order(&mut h, &row, json!(text));
        assert_eq!(offered(&mut h).0, "3 packs of 5", "{text}");
        qty(&mut h, 21);
        assert_eq!((offered(&mut h).0.as_str(), changed(&mut h).len()), ("5 packs of 5", 0), "{text}");
        qty(&mut h, 12);
        order(&mut h, &row, Value::Null);
        assert_eq!(offered(&mut h).0, "12", "cleared: the smallest size again");
    }
    // A size the part no longer comes in is not ordered; it counts again when the part does.
    order(&mut h, &row, json!("packs of 5"));
    sold_in(&mut h, &item, json!("10, 20"));
    assert_eq!(offered(&mut h).0, "2 packs of 10");
    sold_in(&mut h, &item, json!("1, 5"));
    assert_eq!(offered(&mut h).0, "3 packs of 5");
    // Another number of packs than the Qty takes is the person's own order.
    order(&mut h, &row, json!("4 packs of 5"));
    qty(&mut h, 21);
    assert_eq!((offered(&mut h).0.as_str(), changed(&mut h).len()), ("4 packs of 5 (typed for 12)", 1));
    // Gone from the BOM, a size picked says nothing.
    order(&mut h, &row, json!("packs of 5"));
    h.run("bomitem", json!({"item": item, "delete": true})).unwrap();
    bom(&mut h, Group::Location);
    assert!(changed(&mut h).is_empty());
}

#[test]
fn an_order_typed_is_kept_when_the_design_changes_and_says_so() {
    let mut h = H::new(0x25_02);
    let item = terminals(&mut h, "+CP1", 8);
    let row = row_id(&mut h, Group::Location, "TB-1");
    order(&mut h, &row, json!("14"));
    assert_eq!(rows(&mut h, Group::Location, "TB-1"), [three("+CP1", "8", "14")]);
    assert!(changed(&mut h).is_empty());
    // Typed for one location, it says nothing about the whole project's row.
    assert_eq!(rows(&mut h, Group::Part, "TB-1"), [three("", "8", "8")]);

    h.run("bomitem", json!({"item": item, "set": {"qty": 12}})).unwrap();
    assert_eq!(rows(&mut h, Group::Location, "TB-1"), [three("+CP1", "12", "14 (typed for 8)")]);
    assert_eq!(changed(&mut h).len(), 1);
    h.cmdline("u");
    assert!(changed(&mut h).is_empty(), "undone, the Qty is the one it was typed for");
    h.cmdline("redo");
    // Typed again for the new Qty; then cleared, it is worked out again.
    order(&mut h, &row, json!("14"));
    assert_eq!(rows(&mut h, Group::Location, "TB-1")[0].2, "14");
    order(&mut h, &row, Value::Null);
    assert_eq!(rows(&mut h, Group::Location, "TB-1")[0].2, "12");
    h.cmdline("u");
    assert_eq!(rows(&mut h, Group::Location, "TB-1")[0].2, "14", "undo of the clearing");

    // A renamed location keeps its rows; a part gone from the BOM is said, not forgotten in silence.
    h.run("designationedit", json!({"aspect": "location", "tag": "+CP1", "to": "+CP7"})).unwrap();
    assert_eq!(rows(&mut h, Group::Location, "TB-1"), [three("+CP7", "12", "14")]);
    h.run("bomitem", json!({"item": item, "delete": true})).unwrap();
    bom(&mut h, Group::Location);
    assert_eq!(changed(&mut h).len(), 1);
}

#[test]
fn typed_orders_survive_saving_and_a_merge() {
    let d = TempDir::new("bom-orders");
    let (mut h, path) = saved(&d, 0x25);
    terminals(&mut h, "+CP1", 8);
    raw(&mut h, "bomitem", json!({"description": "Label tape", "manufacturer_part_no": "TAPE-9", "location": "+CP1"})).unwrap();
    let (tb, tape) = (row_id(&mut h, Group::Location, "TB-1"), row_id(&mut h, Group::Location, "TAPE-9"));
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    raw(&mut h, "bomorder", json!({"row": tb, "order": "packs of 10"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    raw(&mut h, "bomorder", json!({"row": tape, "order": "2 rolls"})).unwrap();
    let r = raw(&mut h, "merge", json!({"from": "S"})).unwrap();
    assert_eq!(r["merged"], json!(true), "orders on two rows are no conflict: {r}");
    let orders = h.doc().bom_orders().clone();
    assert_eq!(orders.len(), 2);

    // Both typed the same row: a person chooses.
    raw(&mut h, "branch", json!({"name": "T"})).unwrap();
    raw(&mut h, "bomorder", json!({"row": tb, "order": "9"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    raw(&mut h, "bomorder", json!({"row": tb, "order": "packs of 5"})).unwrap();
    let pv = raw(&mut h, "merge", json!({"from": "T", "preview": true})).unwrap();
    assert_eq!(pv["conflicts"].as_array().map(Vec::len), Some(1), "{pv}");
    raw(&mut h, "qsave", Value::Null).unwrap();
    close_all(&mut h.s);
    drop(h);
    verify(&path);

    let mut h = reopen(&path, 0x26);
    assert_eq!(rows(&mut h, Group::Location, "TB-1")[0].2, "2 packs of 5");
    assert_eq!(rows(&mut h, Group::Location, "TAPE-9")[0].2, "2 rolls");
}

/// Sets fields of the wire or cable type called `name`.
fn set_type(h: &mut H, catalogue: &str, name: &str, fields: Value) {
    let v = h.run("styles", json!({"catalogue": catalogue})).unwrap();
    let id = v["styles"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name}: {v}"))["id"].clone();
    h.run("setstyle", json!({"catalogue": catalogue, "id": id, "fields": fields})).unwrap();
}

/// The rows of the Wires and cables, as `(tags, Qty, description)`.
fn supply(h: &mut H) -> Vec<(String, String, String)> {
    let of = bom(h, Group::Location).into_iter().filter(|r: &BomRow| r.section == Section::WiresAndCables);
    of.map(|r| (r.tags.join(", "), r.qty_text(), r.description.clone().unwrap_or_default())).collect()
}

fn tags(h: &mut H) -> Vec<String> {
    supply(h).into_iter().map(|r| r.0).collect()
}

/// Two cables of type LIYY, -W01 12 m long and -W02 of no known length, and three wires of a type that is bought, the first
/// 2.5 m long.
fn wired(h: &mut H) -> (Vec<CableId>, Vec<WireId>) {
    let fields = json!({"manufacturer_part_no": "LIYY-2", "manufacturer": "Generic", "description": "Control cable"});
    h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "LIYY", "fields": fields})).unwrap();
    let cables = [("-W01", json!(12)), ("-W02", Value::Null)]
        .map(|(tag, length)| id(&h.run("cablenew", json!({"tag": tag, "cable_type": "LIYY", "length": length})).unwrap(), "cable"));
    h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Shop wire", "fields": {"allowance": 1.5}})).unwrap();
    let colours = json!([{"colour": "BU", "manufacturer_part_no": "H05-1"}]);
    h.run("wiresize", json!({"wire_type": "Shop wire", "size": "1", "colours": colours})).unwrap();
    let wires: Vec<WireId> = (0..3)
        .map(|i| {
            let y = 20.0 + 10.0 * f64::from(i);
            h.points_at(&[(20.0, y), (80.0, y)]);
            let w: WireId = id(&h.run("wire", json!({"points": [[20.0, y], [80.0, y]]})).unwrap(), "wire");
            h.run("wiretype", json!({"wire": w, "value": "Shop wire"})).unwrap();
            for (key, value) in [("size", "1"), ("colours", "BU")] {
                h.run("setprop", json!({"wire": w, "key": key, "value": value})).unwrap();
            }
            w
        })
        .collect();
    h.run("setprop", json!({"wire": wires[0], "key": "length", "value": "2.5"})).unwrap();
    (cables.to_vec(), wires)
}

#[test]
fn the_bom_lists_the_premade_cables_until_it_is_set_up_otherwise() {
    let mut h = H::new(0x25_03);
    let (cables, _) = wired(&mut h);
    assert!(supply(&mut h).is_empty(), "no wire, and no cable cut from a reel");
    h.run("cableedit", json!({"cable": cables[0], "set": {"supplied": "premade"}})).unwrap();
    assert_eq!(supply(&mut h), [three("-W01", "1", "Control cable")], "a premade cable is one piece");
    h.run("bomsetup", json!({"cables": "none"})).unwrap();
    assert!(supply(&mut h).is_empty());
    h.run("bomsetup", json!({"cables": "all"})).unwrap();
    h.run("cableedit", json!({"cable": cables[0], "set": {"supplied": null}})).unwrap();
    assert_eq!(supply(&mut h), [three("-W01, -W02", "12 m", "Control cable (1 of 2 without length)")], "the length known, and what is not");
}

#[test]
fn a_cables_own_tick_wins_over_its_types_and_the_types_over_the_setup() {
    let mut h = H::new(0x25_04);
    let (cables, _) = wired(&mut h);
    set_type(&mut h, "cable", "LIYY", json!({"on_bom": "yes"}));
    assert_eq!(tags(&mut h), ["-W01, -W02"], "the type's tick, though the setup lists premade cables only");
    h.run("cableedit", json!({"cable": cables[0], "set": {"on_bom": false}})).unwrap();
    assert_eq!(tags(&mut h), ["-W02"]);
    set_type(&mut h, "cable", "LIYY", json!({"on_bom": "no"}));
    h.run("bomsetup", json!({"cables": "all"})).unwrap();
    assert!(tags(&mut h).is_empty());
    h.run("cableedit", json!({"cable": cables[0], "set": {"on_bom": true}})).unwrap();
    assert_eq!(tags(&mut h), ["-W01"]);
    h.run("cableedit", json!({"cable": cables[0], "set": {"on_bom": null}})).unwrap();
    assert!(tags(&mut h).is_empty(), "as its type says again");
}

#[test]
fn wire_is_listed_by_its_typed_lengths_and_says_what_is_estimated() {
    let mut h = H::new(0x25_05);
    let (_, wires) = wired(&mut h);
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    let (_, qty, said) = supply(&mut h).remove(0);
    assert_eq!(qty, "5.5 m", "2.5 m typed and two at 1.5 m");
    assert!(said.contains("3 wires, 2 estimated"), "{said}");
    for w in &wires {
        h.run("setprop", json!({"wire": w, "key": "length", "value": "2.2"})).unwrap();
    }
    let (_, qty, said) = supply(&mut h).remove(0);
    assert_eq!((qty.as_str(), said.contains("estimate")), ("6.6 m", false), "every length is known: {said}");
    // With no length known there is no figure, and an order can be typed all the same.
    set_type(&mut h, "wire", "Shop wire", json!({"allowance": null}));
    for w in &wires {
        h.run("setprop", json!({"wire": w, "key": "length", "value": ""})).unwrap();
    }
    assert_eq!(rows(&mut h, Group::Location, "H05-1"), [three("", "", "")]);
    let row = row_id(&mut h, Group::Location, "H05-1");
    order(&mut h, &row, json!("1 x 25 m reel"));
    assert_eq!(rows(&mut h, Group::Part, "H05-1")[0].2, "1 x 25 m reel", "wire is the whole project's, however the BOM is grouped");
    // The type's own tick is over the setup, and the setup leaving wire out is no change of the design.
    h.run("bomsetup", json!({"wires": "out"})).unwrap();
    assert!(supply(&mut h).is_empty() && changed(&mut h).is_empty());
    set_type(&mut h, "wire", "Shop wire", json!({"on_bom": "yes"}));
    assert_eq!(supply(&mut h).len(), 1);
}

/// The company's setup is the project's until the project has its own.
#[test]
fn the_company_standard_holds_the_setup() {
    let mut h = H::new(0x25_06);
    h.run("standard", json!({"new": "Company"})).unwrap();
    h.run("bomsetup", json!({"cables": "all", "level": "standard"})).unwrap();
    let setup = |h: &mut H| h.run("bomsetup", json!({})).unwrap()["cables"].clone();
    assert_eq!(setup(&mut h), "all");
    h.run("bomsetup", json!({"cables": "none"})).unwrap();
    assert_eq!(setup(&mut h), "none");
    h.run("bomsetup", json!({"cables": null})).unwrap();
    assert_eq!(setup(&mut h), "all", "the company's again");
}

/// Something left out of the BOM is on no row, and nobody asks for its part.
#[test]
fn a_device_left_out_of_the_bom_is_asked_for_nothing() {
    let mut h = H::new(0x25_07);
    let d = crate::common::place(&mut h, "coil", (100.0, 100.0))["device"].as_str().unwrap().to_string();
    let no_part = |h: &mut H| {
        bom(h, Group::Location);
        h.run("checks", json!({})).unwrap()["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == "no-part").count()
    };
    assert_eq!(no_part(&mut h), 1);
    h.run("partset", json!({"device": d, "on_bom": "left_out"})).unwrap();
    assert_eq!(no_part(&mut h), 0);
    h.run("partset", json!({"device": d, "manufacturer": "Generic", "manufacturer_part_no": "CT-9"})).unwrap();
    assert!(bom(&mut h, Group::Part).iter().all(|r| r.manufacturer_part_no.as_deref() != Some("CT-9")));
    h.run("partset", json!({"device": d, "on_bom": null})).unwrap();
    assert!(bom(&mut h, Group::Part).iter().any(|r| r.manufacturer_part_no.as_deref() == Some("CT-9")));
}
