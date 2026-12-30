//! BOM completeness. Part lines, items and article numbers through `partline`, `bomitem`, `partfield`
//! and `setprop`; the flat and nested layouts; the Checks rows; the update map (the kept model
//! equals a rebuild after every step); hostile input; save and reopen.

use std::path::PathBuf;

use crate::common::{H, id};

use ecad_canvas::Session;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::DeviceId;
use serde_json::{Value, json};
use {ecad_electrical::reports::BomView, ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};

/// The fixture: contactors -K03…-K06, an 8-way fuse bank -F01, a strip -X05 with six positions
/// (fuse positions 1, 5 and 6), project location +CP1, every device set to +CP1.
struct F {
    h: H,
    k: Vec<DeviceId>,
    f01: DeviceId,
    x05: DeviceId,
}

fn place(h: &mut H, params: Value) -> DeviceId {
    id(&h.run("place", params).unwrap(), "device")
}

fn fixture(seed: u64) -> F {
    let mut h = H::new(seed);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let mut k = Vec::new();
    for (i, tag) in ["K03", "K04", "K05", "K06"].iter().enumerate() {
        let c = place(&mut h, json!({"symbol": "coil", "at": [40.0 + 30.0 * i as f64, 150], "tag": tag}));
        h.run(
            "partset",
            json!({"device": c.hex(), "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "supplier": "Shop", "supplier_part_no": "S-1"}),
        )
        .unwrap();
        h.run("setprop", json!({"device": c.hex(), "key": "description", "value": "Contactor"})).unwrap();
        k.push(c);
    }
    let f01 = place(&mut h, json!({"symbol": "fusebank8", "at": [100, 60], "tag": "F01"}));
    let x05 = place(&mut h, json!({"symbol": "terminal_block_fuse", "at": [250, 200], "tag": "X05"}));
    for (i, sym) in ["terminal_block", "terminal_block", "terminal_block", "terminal_block_fuse", "terminal_block_fuse"].iter().enumerate() {
        place(&mut h, json!({"symbol": sym, "at": [270.0 + 20.0 * i as f64, 200], "device": x05.hex()}));
    }
    // The project's location only proposes; the devices store +CP1.
    let all: Vec<String> = k.iter().chain([&f01, &x05]).map(|c| c.hex()).collect();
    h.run("setlocation", json!({"devices": all, "value": "+CP1"})).unwrap();
    F { h, k, f01, x05 }
}

fn bom(h: &mut H, params: Value) -> Vec<Value> {
    h.run("bom", params).unwrap()["rows"].as_array().unwrap().clone()
}

fn row<'a>(rows: &'a [Value], pn: &str) -> &'a Value {
    rows.iter().find(|r| r["manufacturer_part_no"] == pn).unwrap_or_else(|| panic!("no row {pn}: {rows:#?}"))
}

fn checks(h: &mut H, kind: &str) -> Vec<Value> {
    let v = h.run("checks", json!({})).unwrap();
    v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default().into_iter().filter(|r| r["kind"] == kind).collect()
}

/// The kept model equals a fresh build in every layout (the update map left nothing behind).
fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    for article in [false, true] {
        for nested in [false, true] {
            let v = BomView {
                article,
                part_type: article,
                datasheet: article,
                link: article,
                ratings: vec!["current", "power"],
                user: kept.view.user.clone(),
                nested,
                setup: kept.view.setup,
            };
            for g in [Group::Location, Group::Part] {
                assert_eq!(kept.bom_table_with(g, v.clone(), false), built.bom_table_with(g, v.clone(), false), "{g:?} {v:?}");
                assert_eq!(kept.bom_table_with(g, v.clone(), true), built.bom_table_with(g, v.clone(), true), "{g:?} {v:?} csv");
            }
        }
    }
    assert_eq!(kept.bom_count(Group::Location), built.bom_count(Group::Location));
    let doc = h.doc();
    let listed = |o: &ReportModels| o.listed(&doc, ecad_model::objects::report::PARTS_LIST).unwrap();
    assert_eq!(listed(&kept).table, listed(&built).table);
    h.checks_as_built("BOM");
}

fn hexes(cs: &[DeviceId]) -> Vec<String> {
    cs.iter().map(|c| c.hex()).collect()
}

/// With no part lines, items or article numbers, one row per device; `qty` numbers, `unit` each, no
/// article field.
#[test]
fn a_plain_bom_reads_as_before_with_a_unit() {
    let mut f = fixture(0x47_01);
    let rows = bom(&mut f.h, json!({}));
    let r = row(&rows, "CT-9A");
    assert_eq!(r["qty"], 4);
    assert_eq!(r["unit"], "each");
    assert!(r.get("supplier_part_no").is_none(), "{r}");
    assert_eq!(r["tags"], "-K03, -K04, -K05, -K06");
    same_as_built(&mut f.h);
}

/// Two items of one part in one location add up in metres; the location is the project's; each is
/// one transaction; undo takes the second away.
#[test]
fn items_add_up_in_metres_and_undo() {
    let mut f = fixture(0x47_02);
    let head = f.h.head();
    let v = f.h.run("bomitem", json!({"description": "Slotted trunking 50x75", "qty": 3.6, "unit": "m", "manufacturer_part_no": "TR-5075"})).unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert!(v["message"].as_str().unwrap().contains("3.6 m"), "{v}");
    f.h.run("bomitem", json!({"description": "Slotted trunking 50x75", "qty": "2", "unit": "m", "manufacturer_part_no": "TR-5075"})).unwrap();
    assert_eq!(f.h.head(), head + 2);
    let rows = bom(&mut f.h, json!({}));
    let r = row(&rows, "TR-5075");
    assert_eq!(r["qty"], json!(5.6));
    assert_eq!(r["unit"], "m");
    assert_eq!(r["location"], "+CP1");
    assert_eq!(r["tags"], "");
    assert_eq!(r["entries"].as_array().unwrap().len(), 2);
    assert!(r["entries"][0]["item"].is_string(), "an item is named by its loose part's id: {r}");
    // The window shows metres in Qty; items after the tagged rows of their location.
    let t = f.h.cfg(|p| p.reports().bom_table(Group::Location));
    let last = t.rows.iter().position(|c| c[6].text == "TR-5075").unwrap();
    assert_eq!(t.rows[last][1].text, "5.6 m");
    assert!(t.rows.iter().position(|c| c[3].text.contains("-K03")).unwrap() < last);
    same_as_built(&mut f.h);
    f.h.cmdline("u");
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(row(&rows, "TR-5075")["qty"], json!(3.6));
    same_as_built(&mut f.h);
    // Pieces and metres of one part never add up.
    f.h.run("bomitem", json!({"description": "Slotted trunking 50x75", "qty": 2, "manufacturer_part_no": "TR-5075"})).unwrap();
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(rows.iter().filter(|r| r["manufacturer_part_no"] == "TR-5075").count(), 2);
    same_as_built(&mut f.h);
}

/// An item is a loose part, not a device: device commands do not reach it; edit and delete are one
/// transaction each.
#[test]
fn items_refuse_tags_and_lines_and_edit_and_delete() {
    let mut f = fixture(0x47_03);
    let item: ecad_model::LoosePartId = id(&f.h.run("bomitem", json!({"description": "DIN rail 35x7.5", "qty": 2, "unit": "m"})).unwrap(), "item");
    let head = f.h.head();
    for (key, value) in [("tag", json!("X9")), ("part.1.manufacturer", json!("Generic"))] {
        assert!(f.h.run("setprop", json!({"device": item.hex(), "key": key, "value": value})).is_err(), "{key}: no such device");
    }
    assert!(f.h.run("partline", json!({"device": item.hex(), "add": {"manufacturer_part_no": "X"}})).is_err());
    assert_eq!(f.h.head(), head, "nothing written");
    // The quantity follows the item's unit: 0.5 m is fine, 0.5 pieces is not.
    f.h.run("bomitem", json!({"item": item.hex(), "set": {"qty": "0.5"}})).unwrap();
    let e = f.h.run("bomitem", json!({"item": item.hex(), "set": {"unit": "each"}})).unwrap_err();
    assert!(e.contains("whole"), "{e}");
    f.h.run("bomitem", json!({"item": item.hex(), "set": {"qty": 3, "unit": "each", "location": "CP2"}})).unwrap();
    assert_eq!(f.h.head(), head + 2);
    let rows = bom(&mut f.h, json!({}));
    let r = rows.iter().find(|r| r["description"] == "DIN rail 35x7.5").unwrap();
    assert_eq!((r["qty"].clone(), r["unit"].clone(), r["location"].clone()), (json!(3), json!("each"), json!("+CP2")));
    same_as_built(&mut f.h);
    f.h.run("bomitem", json!({"item": item.hex(), "delete": true})).unwrap();
    assert!(!f.h.doc().loose_parts().contains_key(&item));
    assert!(bom(&mut f.h, json!({})).iter().all(|r| r["description"] != "DIN rail 35x7.5"));
    same_as_built(&mut f.h);
    f.h.cmdline("u");
    assert!(f.h.doc().loose_parts().contains_key(&item));
    same_as_built(&mut f.h);
}

/// The same line on four contactors in one transaction is one row of four.
#[test]
fn one_line_on_four_devices_is_one_row() {
    let mut f = fixture(0x47_04);
    let head = f.h.head();
    let v =
        f.h.run(
            "partline",
            json!({"devices": hexes(&f.k), "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": "Aux block 1NO"}}),
        )
        .unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(v["devices"].as_array().unwrap().len(), 4);
    let label = f.h.p(|p| p.ledger.log().last().map(|t| t.label.clone())).unwrap();
    assert_eq!(label, "Add part line");
    let rows = bom(&mut f.h, json!({}));
    let r = row(&rows, "AB-1NO");
    assert_eq!(r["qty"], 4);
    assert_eq!(r["tags"], "-K03, -K04, -K05, -K06");
    assert_eq!(r["location"], "+CP1");
    // By part too.
    let rows = bom(&mut f.h, json!({"group": "part"}));
    assert_eq!(row(&rows, "AB-1NO")["locations"], "+CP1 \u{d7}4");
    same_as_built(&mut f.h);
    // `setprop part.1.qty` is the same as `partline set`.
    f.h.run("setprop", json!({"device": f.k[0].hex(), "key": "part.1.qty", "value": "2"})).unwrap();
    assert_eq!(row(&bom(&mut f.h, json!({})), "AB-1NO")["qty"], 5);
    f.h.run("partline", json!({"device": f.k[0].hex(), "line": 1, "set": {"qty": null}})).unwrap();
    assert_eq!(row(&bom(&mut f.h, json!({})), "AB-1NO")["qty"], 4);
    // Remove takes every key of the line.
    f.h.run("partline", json!({"device": f.k[3].hex(), "line": 1, "remove": true})).unwrap();
    assert!(f.h.doc().devices()[&f.k[3]].accessories.is_empty());
    assert_eq!(row(&bom(&mut f.h, json!({})), "AB-1NO")["tags"], "-K03, -K04, -K05");
    same_as_built(&mut f.h);
    // A device's own part merges with another device's line of that part.
    f.h.run("partset", json!({"device": f.k[3].hex(), "manufacturer": "Generic", "manufacturer_part_no": "AB-1NO"})).unwrap();
    f.h.run("setprop", json!({"device": f.k[3].hex(), "key": "description", "value": "Aux block 1NO"})).unwrap();
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(row(&rows, "AB-1NO")["qty"], 4);
    same_as_built(&mut f.h);
}

/// A fuse insert line for three fuses; uncovered fuses counted once any insert is listed; a fuse
/// the bank lacks is refused in words.
#[test]
fn fuse_inserts_count_per_fuse_and_uncovered_fuses_are_checked() {
    let mut f = fixture(0x47_05);
    assert!(checks(&mut f.h, "fuse-no-insert").is_empty(), "not nagged before any insert is listed");
    let head = f.h.head();
    let e = f.h.run("partline", json!({"device": f.f01.hex(), "add": {"manufacturer_part_no": "FU-5T", "for": "13"}})).unwrap_err();
    assert!(e.contains("-F01 has no fuse 13. Its fuses are 1-8."), "{e}");
    let e = f.h.run("partline", json!({"device": f.k[0].hex(), "add": {"manufacturer_part_no": "FU-5T", "for": "1"}})).unwrap_err();
    assert!(e.contains("-K03 has nothing to name with for"), "{e}");
    assert_eq!(f.h.head(), head, "nothing written");
    f.h.run("partline", json!({"device": f.f01.hex(), "add": {"manufacturer_part_no": "FU-5T", "description": "Fuse 5A T 5x20", "for": "1,2,4"}}))
        .unwrap();
    let rows = bom(&mut f.h, json!({}));
    let r = row(&rows, "FU-5T");
    assert_eq!(r["qty"], 3);
    assert_eq!(r["tags"], "-F01:1, -F01:2, -F01:4");
    assert_eq!(r["entries"][0]["sub"], json!(["1", "2", "4"]));
    let c = checks(&mut f.h, "fuse-no-insert");
    // -F01's other five, and -X05's fuse positions.
    let x05_fuses = f.h.p(|p| {
        let d = p.ledger.document();
        ecad_electrical::terminal_strips::terminal_blocks::positions(d, f.x05)
            .iter()
            .filter(|p| p.ty.key == ecad_electrical::symbols::StarterKey::TerminalBlockFuse)
            .count()
    });
    assert_eq!(x05_fuses, 3, "fixture: three fuse positions");
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["which"], "8 fuses have no insert");
    same_as_built(&mut f.h);
    // A strip's line names its positions; a position the strip lacks is refused.
    let head = f.h.head();
    let e = f.h.run("partline", json!({"device": f.x05.hex(), "add": {"manufacturer_part_no": "FU-6T", "for": "9"}})).unwrap_err();
    assert!(e.contains("-X05 has no position 9."), "{e}");
    assert_eq!(f.h.head(), head);
    f.h.run("partline", json!({"device": f.x05.hex(), "add": {"manufacturer_part_no": "FU-6T", "description": "Fuse 6A T 5x20", "for": "1, 5-6"}}))
        .unwrap();
    let r = row(&bom(&mut f.h, json!({})), "FU-6T").clone();
    assert_eq!((r["qty"].clone(), r["tags"].clone()), (json!(3), json!("-X05:1, -X05:5, -X05:6")));
    assert_eq!(checks(&mut f.h, "fuse-no-insert")[0]["which"], "5 fuses have no insert", "-X05's fuse positions are covered");
    // Without `for` a line is of the strip as a whole.
    f.h.run("partline", json!({"device": f.x05.hex(), "add": {"manufacturer_part_no": "MK-1", "description": "Marker set"}})).unwrap();
    let r = row(&bom(&mut f.h, json!({})), "MK-1").clone();
    assert_eq!((r["qty"].clone(), r["tags"].clone()), (json!(1), json!("-X05")));
    same_as_built(&mut f.h);
    // `partfield` reaches a strip's terminal part as well as the fuse bank's line.
    f.h.run(
        "partset",
        json!({"device": f.x05.hex(), "manufacturer": "Maker", "manufacturer_part_no": "FU-5T", "supplier": "Shop", "supplier_part_no": "S-0"}),
    )
    .unwrap();
    assert!(bom(&mut f.h, json!({})).iter().any(|r| r["manufacturer_part_no"] == "FU-5T" && r["tags"] == "-X05"), "the strip's terminals use it");
    let v = f.h.run("partfield", json!({"manufacturer_part_no": "FU-5T", "field": "supplier_part_no", "value": "A-0400"})).unwrap();
    assert_eq!(v["message"], "Set Supplier Part No A-0400 on 2 parts (1 line, 1 strip part).", "{v}");
    assert_eq!(f.h.doc().devices()[&f.x05].get("supplier_part_no"), Some("A-0400"));
    same_as_built(&mut f.h);
}

/// Renumbering a strip's terminals rewrites the `for` of its part lines in the same transaction;
/// nothing goes missing; `u` restores it.
#[test]
fn renumbering_a_strip_keeps_its_part_lines_for() {
    let mut f = fixture(0x47_0a);
    f.h.run("partline", json!({"device": f.x05.hex(), "add": {"manufacturer_part_no": "FU-6T", "description": "Fuse 6A T 5x20", "for": "1, 5-6"}}))
        .unwrap();
    let for_of = |h: &mut H| ecad_electrical::reports::accessories::as_keys(&h.doc().devices()[&f.x05].accessories).get("part.1.for").cloned();
    let pv = f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 3, "preview": true})).unwrap();
    assert!(pv["accessories"].to_string().contains("-X05: part line 1 for 1, 5-6 \u{2192} 3, 7-8"), "{pv}");
    let head = f.h.head();
    f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 3})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(for_of(&mut f.h).as_deref(), Some("3, 7-8"));
    assert_eq!(row(&bom(&mut f.h, json!({})), "FU-6T")["tags"], "-X05:3, -X05:7, -X05:8");
    assert!(checks(&mut f.h, "part-for-missing").is_empty());
    same_as_built(&mut f.h);
    f.h.cmdline("u");
    assert_eq!(for_of(&mut f.h).as_deref(), Some("1, 5-6"));
    same_as_built(&mut f.h);
}

/// Strip parts take article numbers at the level their part number comes from; `partfield` writes
/// there; the project's never shows on a strip's own part number, and a strip part with no part number
/// takes the project's order code with its other blank fields.
#[test]
fn strip_parts_take_order_codes_from_their_part_numbers_level_or_inherit_when_blank() {
    let mut f = fixture(0x47_0e);
    f.h.run("report", crate::common::parts_list_with(&["supplier", "supplier_part_no"])).unwrap();
    let part = |h: &mut H, p: Value| {
        h.run("strippart", p).unwrap();
    };
    f.h.run(
        "partset",
        json!({"device": f.x05.hex(), "manufacturer": "Maker", "manufacturer_part_no": "TB-4", "supplier": "Shop", "supplier_part_no": "A-0200"}),
    )
    .unwrap();
    f.h.run("accessory", json!({"strip": f.x05.hex(), "at": "end", "items": ["end_plate"]})).unwrap();
    let x06 = place(&mut f.h, json!({"symbol": "terminal_block", "at": [250, 260], "tag": "X06"}));
    place(&mut f.h, json!({"symbol": "terminal_block", "at": [270, 260], "device": x06.hex()}));
    f.h.run("accessory", json!({"strip": x06.hex(), "at": "end", "items": ["end_plate"]})).unwrap();
    part(&mut f.h, json!({"strip": x06.hex(), "item": "end_plate", "manufacturer_part_no": "EP-2"}));
    part(&mut f.h, json!({"project": true, "item": "end_plate", "manufacturer_part_no": "EP-1", "supplier_part_no": "A-0201"}));
    part(&mut f.h, json!({"project": true, "item": "terminal_block", "supplier_part_no": "A-0299"}));
    let rows = bom(&mut f.h, json!({}));
    let tb = rows.iter().find(|r| r["manufacturer_part_no"] == "TB-4").unwrap();
    assert_eq!(tb["supplier_part_no"], "A-0200", "the strip's own terminal part: {tb}");
    assert_eq!(row(&rows, "EP-1")["supplier_part_no"], "A-0201", "the project's end plate");
    assert_eq!(row(&rows, "EP-2")["supplier_part_no"], "", "a strip's own end plate never shows the project's");
    // A terminal part with no part number takes every blank field of the project's, its order code too; a terminal
    // part with a part number of its own never does.
    let takes: Vec<&Value> = rows.iter().filter(|r| r["supplier_part_no"] == "A-0299").collect();
    assert!(!takes.is_empty() && takes.iter().all(|r| r["manufacturer_part_no"].is_null()), "{takes:?}");
    same_as_built(&mut f.h);
    // The strip's own order code, a jumper bar's own part.
    part(&mut f.h, json!({"strip": x06.hex(), "item": "end_plate", "supplier_part_no": "A-0202"}));
    f.h.run("jumperbar", json!({"strip": f.x05.hex(), "positions": "2-3"})).unwrap();
    part(&mut f.h, json!({"strip": f.x05.hex(), "jumper_bar": 1, "manufacturer_part_no": "JB-1", "supplier_part_no": "A-0300"}));
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(row(&rows, "EP-2")["supplier_part_no"], "A-0202");
    assert_eq!(row(&rows, "JB-1")["supplier_part_no"], "A-0300");
    let e = f.h.run("strippart", json!({"strip": f.x05.hex(), "jumper_bar": 1, "supplier_part_no": "x".repeat(65)})).unwrap_err();
    assert!(e.contains("at most 64 characters"), "{e}");
    // A terminal type's order code is checked as every other, at both levels.
    let head = f.h.head();
    let e = f.h.run("strippart", json!({"strip": f.x05.hex(), "item": "terminal_block_fuse", "supplier_part_no": "x".repeat(65)})).unwrap_err();
    assert!(e.contains("at most 64 characters"), "{e}");
    let e = f.h.run("strippart", json!({"project": true, "item": "terminal_block_fuse", "supplier_part_no": "x".repeat(65)})).unwrap_err();
    assert!(e.contains("at most 64 characters"), "{e}");
    assert_eq!(f.h.head(), head, "nothing written");
    part(&mut f.h, json!({"strip": f.x05.hex(), "item": "terminal_block_fuse", "manufacturer_part_no": "FU-9", "supplier_part_no": " A-0500 "}));
    assert_eq!(row(&bom(&mut f.h, json!({})), "FU-9")["supplier_part_no"], "A-0500", "trimmed");
    same_as_built(&mut f.h);
    // `partfield` writes where each part number lives: the project's default, a strip's own line.
    let head = f.h.head();
    let v = f.h.run("partfield", json!({"manufacturer_part_no": "EP-1", "field": "supplier_part_no", "value": "A-0210"})).unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert_eq!(v["message"], "Set Supplier Part No A-0210 on 1 part (1 strip part).", "{v}");
    let project = f.h.run("strippart", json!({"project": true, "item": "end_plate"})).unwrap();
    assert_eq!(project["supplier_part_no"], "A-0210", "{project}");
    f.h.run("partfield", json!({"manufacturer_part_no": "jb-1", "field": "supplier_part_no", "value": "A-0310"})).unwrap();
    let own = f.h.run("strippart", json!({"strip": f.x05.hex(), "jumper_bar": 1})).unwrap();
    assert_eq!(own["supplier_part_no"], "A-0310", "{own}");
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(row(&rows, "EP-1")["supplier_part_no"], "A-0210");
    assert_eq!(row(&rows, "JB-1")["supplier_part_no"], "A-0310");
    same_as_built(&mut f.h);
}

/// The article column off by default, on by the registry; `partfield` sets every entry of a part; two
/// article numbers leave the cell `?`, flagged with who has which, and are fixed in one
/// transaction.
#[test]
fn article_numbers_column_command_and_conflict() {
    let tmp = tempfile::Builder::new().prefix("ecad-047-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut f = fixture(0x47_06);
    f.h.run(
        "partline",
        json!({"devices": hexes(&f.k), "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": "Aux block 1NO"}}),
    )
    .unwrap();
    let rows = bom(&mut f.h, json!({}));
    assert!(row(&rows, "AB-1NO").get("supplier_part_no").is_none());
    // `columns` shows it for one call without writing anything.
    let head = f.h.head();
    assert_eq!(row(&bom(&mut f.h, json!({"columns": ["supplier_part_no"]})), "AB-1NO")["supplier_part_no"], "");
    assert_eq!(f.h.head(), head);
    f.h.run("report", crate::common::parts_list_with(&["supplier", "supplier_part_no"])).unwrap();
    let head = f.h.head();
    let v = f.h.run("partfield", json!({"manufacturer_part_no": "ab-1no", "field": "supplier_part_no", "value": "A-0110"})).unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert_eq!(v["message"], "Set Supplier Part No A-0110 on 4 parts (4 lines).");
    assert_eq!(row(&bom(&mut f.h, json!({})), "AB-1NO")["supplier_part_no"], "A-0110");
    let t = f.h.cfg(|p| p.reports().bom_table(Group::Location));
    assert_eq!(t.headers.last(), Some(&"Supplier Part No"));
    same_as_built(&mut f.h);
    // A second value on one entry: flagged, checked, fixed.
    f.h.run("setprop", json!({"device": f.k[2].hex(), "key": "part.1.supplier_part_no", "value": "A-0111"})).unwrap();
    let r = row(&bom(&mut f.h, json!({})), "AB-1NO").clone();
    assert_eq!(r["supplier_part_no"], Value::Null, "flagged cells read null: {r}");
    assert!(r["flags"].as_array().unwrap().contains(&json!("supplier_part_no")));
    let t = f.h.cfg(|p| p.reports().bom_table(Group::Location));
    let cell = t.rows.iter().find(|c| c[6].text == "AB-1NO").unwrap()[8].clone();
    assert_eq!(cell.text, "?", "a value only when all agree");
    assert_eq!(cell.flag.as_deref(), Some("Supplier Part No differs: A-0110 (-K03, -K04, -K06), A-0111 (-K05)."));
    let c = checks(&mut f.h, "article-conflict");
    assert_eq!(c.len(), 1);
    assert_eq!(c[0]["which"], "AB-1NO has two supplier part numbers: A-0110 (3), A-0111 (1)");
    assert_eq!(c[0]["severity"], "warning");
    same_as_built(&mut f.h);
    let fixes = f.h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let fix = p.checks().sorted(&doc).into_iter().find(|c| c.kind == ecad_electrical::checks::Kind::ArticleConflict).and_then(|c| c.fix).unwrap();
        ecad_electrical::reports::accessory_fix_commands(&doc, p.derived().plc(&doc), fix)
    });
    assert_eq!(fixes.len(), 1);
    assert_eq!(fixes[0].0, "Use A-0110 for all");
    let head = f.h.head();
    f.h.run(fixes[0].1, fixes[0].2.clone()).unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert!(checks(&mut f.h, "article-conflict").is_empty());
    assert_eq!(row(&bom(&mut f.h, json!({})), "AB-1NO")["supplier_part_no"], "A-0110");
    // A device's own article number, an item's; nothing matches: refused.
    f.h.run("bomitem", json!({"description": "Contactor spare", "manufacturer_part_no": "CT-9A", "manufacturer": "Generic"})).unwrap();
    let v =
        f.h.run("partfield", json!({"manufacturer_part_no": "CT-9A", "manufacturer": "generic", "field": "supplier_part_no", "value": "A-0102"}))
            .unwrap();
    assert_eq!(v["message"], "Set Supplier Part No A-0102 on 5 parts (4 devices, 1 item).");
    let e = f.h.run("partfield", json!({"manufacturer_part_no": "NOPE", "field": "supplier_part_no", "value": "A"})).unwrap_err();
    assert!(e.contains("No part NOPE in this project."), "{e}");
    // The CSV has the column; off again, it has none.
    let path = dir.join("bom.csv");
    f.h.run("bom", json!({"path": path.to_string_lossy()})).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with(
            "\u{feff}Item,Location,Function,Qty,Order qty,Unit,Pack size,Tags,Description,Manufacturer,Manufacturer Part No,Supplier,Supplier Part No,Consumable,Stock length,Cut lengths\r\n"
        ),
        "{text}"
    );
    f.h.run("report", crate::common::parts_list_with(&[])).unwrap();
    f.h.run("bom", json!({"path": path.to_string_lossy()})).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with(
            "\u{feff}Item,Location,Function,Qty,Order qty,Unit,Pack size,Tags,Description,Manufacturer,Manufacturer Part No,Consumable,Stock length,Cut lengths\r\n"
        ),
        "{text}"
    );
    same_as_built(&mut f.h);
}

/// A kit is one transaction; the nested layout lists a device's lines under it, unmerged, with `↳`
/// and the kit; By part ignores it; the BOM page's sheet count follows.
#[test]
fn kits_and_the_nested_layout() {
    let mut f = fixture(0x47_08);
    let head = f.h.head();
    let v =
        f.h.run(
            "partline",
            json!({"device": f.k[0].hex(), "kit": "Starter set", "add": [
                {"manufacturer_part_no": "SUP-1", "manufacturer": "Generic", "description": "Suppressor"},
                {"manufacturer_part_no": "LBL-1", "manufacturer": "Generic", "description": "Label", "qty": 2},
            ]}),
        )
        .unwrap();
    assert_eq!(f.h.head(), head + 1);
    assert_eq!(v["lines"], json!([1, 2]));
    let label = f.h.p(|p| p.ledger.log().last().map(|t| t.label.clone())).unwrap();
    assert_eq!(label, "Add kit Starter set: -K03");
    let props = ecad_electrical::reports::accessories::as_keys(&f.h.doc().devices()[&f.k[0]].accessories);
    assert_eq!(props.get("part.2.kit").map(String::as_str), Some("Starter set"));
    // The other contactors take the same suppressor line, so flat merges it.
    f.h.run(
        "partline",
        json!({"devices": hexes(&f.k[1..]), "add": {"manufacturer_part_no": "SUP-1", "manufacturer": "Generic", "description": "Suppressor"}}),
    )
    .unwrap();
    assert_eq!(row(&bom(&mut f.h, json!({})), "SUP-1")["qty"], 4);
    same_as_built(&mut f.h);
    let flat_rows = bom(&mut f.h, json!({})).len();
    f.h.run("setdefault", json!({"key": "bom.lines", "level": "project", "value": "nested"})).unwrap();
    let t = f.h.cfg(|p| p.reports().bom_table(Group::Location));
    let texts: Vec<String> = t.rows.iter().map(|c| format!("{}|{}|{}", c[1].text, c[2].text, c[3].text)).collect();
    let k03 = texts.iter().position(|t| t.contains("|-K03|")).unwrap_or_else(|| panic!("{texts:#?}"));
    assert_eq!(texts[k03 + 1], "1||  \u{21b3} Suppressor (kit: Starter set)", "{texts:#?}");
    assert_eq!(texts[k03 + 2], "2||  \u{21b3} Label (kit: Starter set)", "{texts:#?}");
    let rows = bom(&mut f.h, json!({}));
    assert!(rows.len() > flat_rows);
    assert!(rows.iter().any(|r| r["line"] == "2" && r["kit"] == "Starter set"), "{rows:#?}");
    // By part stays flat.
    assert_eq!(row(&bom(&mut f.h, json!({"group": "part"})), "SUP-1")["qty"], 4);
    let count = f.h.cfg(|p| p.reports().bom_count(Group::Location));
    assert_eq!(count, t.rows.len());
    same_as_built(&mut f.h);
}

/// A `for` name the device stopped having is kept, counted 0, checked and removed by the fix.
#[test]
fn missing_for_names_are_checked_and_fixed() {
    let mut f = fixture(0x47_09);
    f.h.run("partline", json!({"device": f.f01.hex(), "add": {"manufacturer_part_no": "FU-5T", "for": "1,7,8"}})).unwrap();
    // A file made elsewhere: a name the bank lacks.
    f.h.cfg(|p| {
        let c = f.f01;
        let before = p.ledger.document().devices()[&c].clone();
        let mut after = before.clone();
        after.accessories[0].applies_to = vec!["1".parse().unwrap(), "9".parse().unwrap()];
        p.ledger.commit(ecad_model::Author::User, "a file made elsewhere", vec![ecad_model::Op::ModifyDevice { id: c, before, after }]).unwrap();
    });
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(row(&rows, "FU-5T")["qty"], 1);
    let c = checks(&mut f.h, "part-for-missing");
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0]["which"], "-F01 line 1 names fuse 9, which -F01 does not have");
    let fixes = f.h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let fix = p.checks().sorted(&doc).into_iter().find(|c| c.kind == ecad_electrical::checks::Kind::PartForMissing).and_then(|c| c.fix).unwrap();
        ecad_electrical::reports::accessory_fix_commands(&doc, p.derived().plc(&doc), fix)
    });
    assert_eq!(fixes[0].0, "Remove 9");
    f.h.run(fixes[0].1, fixes[0].2.clone()).unwrap();
    assert_eq!(
        ecad_electrical::reports::accessories::as_keys(&f.h.doc().devices()[&f.f01].accessories).get("part.1.for").map(String::as_str),
        Some("1")
    );
    assert!(checks(&mut f.h, "part-for-missing").is_empty());
}

/// One part on several lines is a repeat only when the lines serve the same thing: inserts for other fuses are not.
#[test]
fn a_part_on_lines_for_other_fuses_is_no_repeat() {
    let mut f = fixture(0x47_0c);
    let bank = f.f01.hex();
    f.h.run("partline", json!({"device": bank, "add": {"manufacturer_part_no": "FU-5T", "for": "1"}})).unwrap();
    f.h.run("partline", json!({"device": bank, "add": {"manufacturer_part_no": "FU-5T", "for": "2"}})).unwrap();
    assert!(checks(&mut f.h, "part-twice").is_empty());
    let warnings = f.h.cfg(|p| p.checks().counts().1);
    f.h.run("partline", json!({"device": bank, "add": {"manufacturer_part_no": "FU-5T", "for": "2"}})).unwrap();
    assert_eq!(checks(&mut f.h, "part-twice").len(), 1);
    assert_eq!(f.h.cfg(|p| p.checks().counts().1), warnings + 1, "the badge counts it");
    same_as_built(&mut f.h);
}

/// A new BOM item takes the unit the project sets.
#[test]
fn a_new_bom_item_takes_the_projects_unit() {
    let mut f = fixture(0x47_0b);
    f.h.run("setdefault", json!({"key": "bom.item.unit", "level": "project", "value": "m"})).unwrap();
    f.h.run("bomitem", json!({"description": "Cable tray", "qty": "1.5"})).unwrap();
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(rows.iter().find(|r| r["description"] == "Cable tray").unwrap()["unit"], "m");
    same_as_built(&mut f.h);
}

/// Hostile values are refused in words, never a panic, and write nothing.
#[test]
fn hostile_values_are_refused_in_words() {
    let mut f = fixture(0x47_0c);
    let k = f.k[0].hex();
    let head = f.h.head();
    let long = "x".repeat(10_000);
    for q in [json!("NaN"), json!(-1), json!(1e308), json!("0.0001"), json!(long), json!("1.5")] {
        let e = f.h.run("partline", json!({"device": k, "add": {"manufacturer_part_no": "P", "qty": q}})).unwrap_err();
        assert!(!e.is_empty());
        let e = f.h.run("bomitem", json!({"description": "D", "qty": q})).unwrap_err();
        assert!(!e.is_empty());
    }
    let e = f.h.run("partline", json!({"device": f.f01.hex(), "add": {"manufacturer_part_no": "P", "for": "1-99999"}})).unwrap_err();
    assert!(e.contains("at most 999"), "{e}");
    for key in ["part.0.manufacturer", "part.007.manufacturer", "part.100.manufacturer", "part.1.colour"] {
        let e = f.h.run("setprop", json!({"device": k, "key": key, "value": "X"})).unwrap_err();
        assert!(e.contains("is not a part line key"), "{key}: {e}");
    }
    for bad in [json!({"devices": [k], "add": []}), json!({"device": k, "add": {"nope": 1}}), json!({"device": k, "line": 0, "remove": true})] {
        assert!(f.h.run("partline", bad).is_err());
    }
    let many: Vec<Value> = (0..21).map(|i| json!({"manufacturer_part_no": format!("P{i}")})).collect();
    assert!(f.h.run("partline", json!({"device": k, "add": many})).unwrap_err().contains("At most 20"));
    assert!(f.h.run("bomitem", json!({"description": long})).is_err());
    assert!(f.h.run("partfield", json!({"manufacturer_part_no": "CT-9A", "field": "supplier_part_no", "value": "x".repeat(65)})).is_err());
    assert_eq!(f.h.head(), head, "nothing written");
    // 99 lines, then the 100th is refused with the way on.
    for _ in 0..4 {
        let add: Vec<Value> = (0..20).map(|i| json!({"manufacturer_part_no": format!("P{i}")})).collect();
        f.h.run("partline", json!({"device": k, "add": add})).unwrap();
    }
    let add: Vec<Value> = (0..19).map(|i| json!({"manufacturer_part_no": format!("Q{i}")})).collect();
    f.h.run("partline", json!({"device": k, "add": add})).unwrap();
    let e = f.h.run("partline", json!({"device": k, "add": {"manufacturer_part_no": "R"}})).unwrap_err();
    assert!(e.contains("-K03 has 99 part lines; remove one first."), "{e}");
    same_as_built(&mut f.h);
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Items, lines, kits, `for`, article numbers and the two report settings survive save and reopen.
#[test]
fn everything_survives_save_and_reopen() {
    let mut f = fixture(0x47_0d);
    f.h.cfg(|p| p.storage.persistence = Persistence::File);
    f.h.run("partline", json!({"device": f.k[0].hex(), "kit": "Starter set", "add": [{"manufacturer_part_no": "SUP-1"}, {"manufacturer_part_no": "LBL-1", "qty": 2}]}))
        .unwrap();
    f.h.run("partline", json!({"device": f.f01.hex(), "add": {"manufacturer_part_no": "FU-5T", "for": "1,2,4", "supplier_part_no": "A-0400"}}))
        .unwrap();
    f.h.run("bomitem", json!({"description": "DIN rail", "qty": 2.5, "unit": "m", "supplier_part_no": "A-0301"})).unwrap();
    f.h.run("report", crate::common::parts_list_with(&["supplier", "supplier_part_no"])).unwrap();
    f.h.run("setdefault", json!({"key": "bom.lines", "level": "project", "value": "nested"})).unwrap();
    let before = bom(&mut f.h, json!({}));
    let dir = TempDir(std::env::temp_dir().join(format!("ecad-047-reopen-{}", ecad_store::disk::unique())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("bom047").display().to_string();
    f.h.run("saveas", json!({"path": path})).unwrap();
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &format!("{path}.ecadproj"), 0x47_0d).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let after = bom(&mut h, json!({}));
    let strip = |v: &[Value]| -> Vec<Value> {
        v.iter()
            .map(|r| {
                let mut r = r.clone();
                r.as_object_mut().unwrap().remove("devices");
                r.as_object_mut().unwrap().remove("entries");
                r
            })
            .collect()
    };
    assert_eq!(strip(&after), strip(&before));
    assert!(after.iter().any(|r| r["supplier_part_no"] == "A-0301" && r["qty"] == json!(2.5)));
}

/// The BOM-by-location page shows Qty with its unit, the columns ticked for it, and nested
/// lines indented; its sheet count follows the layout from kept counts.
#[test]
fn the_bom_page_shows_units_articles_and_nested_lines() {
    let mut f = fixture(0x47_0e);
    let page: ecad_model::PageId = id(&f.h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    f.h.run("bomitem", json!({"description": "DIN rail", "qty": 2.5, "unit": "m", "supplier_part_no": "A-0301"})).unwrap();
    f.h.run("partline", json!({"device": f.k[0].hex(), "kit": "Starter set", "add": {"manufacturer_part_no": "SUP-1", "description": "Suppressor"}}))
        .unwrap();
    let texts = |h: &mut H| -> Vec<String> {
        h.cfg(|p| {
            let o = p.reports().clone();
            ecad_engine::pages::generated::parts_of(p.ledger.document(), page, Some(&o))
                .into_iter()
                .filter_map(|p| match p.kind {
                    ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
                    _ => None,
                })
                .collect()
        })
    };
    let t = texts(&mut f.h);
    assert!(t.contains(&"2.5 m".to_string()), "{t:?}");
    assert!(!t.contains(&"Supplier Part No".to_string()) && !t.contains(&"A-0301".to_string()), "{t:?}");
    f.h.run(
        "report",
        json!({"report": "Parts list", "columns": [{"field": "tags"}, {"field": "description"}, {"field": "supplier_part_no"}, {"field": "qty"}]}),
    )
    .unwrap();
    let t = texts(&mut f.h);
    assert!(t.contains(&"Supplier Part No".to_string()) && t.contains(&"A-0301".to_string()), "{t:?}");
    f.h.run("setdefault", json!({"key": "bom.lines", "level": "project", "value": "nested"})).unwrap();
    let t = texts(&mut f.h);
    assert!(t.iter().any(|x| x.contains("\u{21b3} Suppressor (kit: Starter set)")), "{t:?}");
    same_as_built(&mut f.h);
}

/// An item's quantity is typed, so a value that does not read cannot be stored. A fractional count
/// of pieces written straight through an op (as a merge would) breaks invariant I26 and is not
/// committed; the item is unchanged.
#[test]
fn an_item_value_that_does_not_parse_is_checked() {
    let mut f = fixture(0x47_0f);
    let item: ecad_model::LoosePartId = id(&f.h.run("bomitem", json!({"description": "Cable tray", "qty": 2})).unwrap(), "item");
    let refused = f.h.cfg(|p| {
        let before = p.ledger.document().loose_parts()[&item].clone();
        let mut after = before.clone();
        after.part.qty = Some(ecad_model::objects::loose_part::Qty(3600));
        p.ledger.commit(ecad_model::Author::User, "a merge", vec![ecad_model::Op::ModifyLoosePart { id: item, before, after }]).is_err()
    });
    assert!(refused, "3.6 pieces is not committed");
    let rows = bom(&mut f.h, json!({}));
    let r = rows.iter().find(|r| r["description"] == "Cable tray").unwrap();
    assert_eq!((r["qty"].clone(), r["unit"].clone()), (json!(2), json!("each")));
    // Metres take the same quantity.
    f.h.s.execute("bomitem", &json!({"item": item.hex(), "set": {"unit": "m", "qty": "3.6"}})).unwrap();
    let rows = bom(&mut f.h, json!({}));
    assert_eq!(rows.iter().find(|r| r["description"] == "Cable tray").unwrap()["qty"], json!(3.6));
}

/// Rating columns: off by default, `columns: ["rating.<word>"]` for one call, the parts list's own
/// for the project; a row shows a value only when all its devices have it, else `?` flagged with
/// who has which, as the article number does; a word that is no rating field is refused.
#[test]
fn rating_columns_follow_the_article_column() {
    let mut h = H::new(0x00d4_0410);
    let ms: Vec<DeviceId> = [(60.0, 100.0), (160.0, 100.0)].iter().map(|at| id(&crate::common::place(&mut h, "motor3", *at), "device")).collect();
    for m in &ms {
        h.run("partset", json!({"device": m.hex(), "manufacturer": "Maker", "manufacturer_part_no": "M-7K5"})).unwrap();
        h.run("setprop", json!({"device": m.hex(), "key": "rating.current", "value": "15.2 A"})).unwrap();
    }
    h.run("setprop", json!({"device": ms[0].hex(), "key": "rating.power", "value": "7.5 kW"})).unwrap();
    let rows = bom(&mut h, json!({}));
    assert!(row(&rows, "M-7K5").get("rating.current").is_none(), "off by default");
    let head = h.head();
    let rows = bom(&mut h, json!({"columns": ["rating.current", "rating.power"]}));
    assert_eq!((row(&rows, "M-7K5")["rating.current"].clone(), row(&rows, "M-7K5")["rating.power"].clone()), (json!("15.2 A"), Value::Null));
    assert_eq!(h.head(), head, "a call's columns write nothing");
    // A device without the value disagrees too; the flag names who has which.
    let t = h.cfg(|p| {
        p.reports().bom_table_with(Group::Location, BomView { article: false, ratings: vec!["power"], nested: false, ..BomView::default() }, false)
    });
    let cell = t.rows.iter().find(|c| c.iter().any(|x| x.text == "M-7K5")).and_then(|c| c.last()).unwrap().clone();
    assert_eq!((cell.text.as_str(), cell.flag.as_deref()), ("?", Some("Rated power differs: 7.5 kW (-M01), none (-M02).")));
    // Two values: flagged.
    h.run("setprop", json!({"device": ms[1].hex(), "key": "rating.current", "value": "16 A"})).unwrap();
    let r = row(&bom(&mut h, json!({"columns": ["rating.current"]})), "M-7K5").clone();
    assert_eq!(r["rating.current"], Value::Null, "flagged cells read null: {r}");
    assert!(r["flags"].as_array().unwrap().contains(&json!("rating.current")), "{r}");
    // The project's setting.
    h.run("report", crate::common::parts_list_with(&["rating_current"])).unwrap();
    let t = h.cfg(|p| p.reports().bom_table(Group::Location));
    assert_eq!(t.headers.last(), Some(&"Rated current"));
    same_as_built(&mut h);
    for bad in [json!({"columns": ["rating.torque"]}), json!({"columns": ["rating.current", "rating.current"]})] {
        assert!(h.run("bom", bad.clone()).is_err(), "{bad}");
    }
    assert!(h.run("report", crate::common::parts_list_with(&["rating_current", "rating_torque"])).is_err());
}

/// A user field is a column of the BOM once it is ticked, one for each name: every type's field of that name fills it. The
/// cable report has its own ticks. A rename keeps the tick; no name, no column.
#[test]
fn user_fields_are_columns_of_the_bom_and_the_cable_report() {
    let mut h = H::new(0x00d4_0411);
    let ms: Vec<DeviceId> = [(60.0, 100.0), (160.0, 100.0)].iter().map(|at| id(&crate::common::place(&mut h, "motor3", *at), "device")).collect();
    for (m, code) in ms.iter().zip(["C200", "C100"]) {
        h.run("partset", json!({"device": m.hex(), "manufacturer": "Maker", "manufacturer_part_no": "M-7K5"})).unwrap();
        h.run("setprop", json!({"device": m.hex(), "key": "user.1", "value": code})).unwrap();
    }
    h.run("bomitem", json!({"description": "Sealant", "manufacturer_part_no": "SEAL", "user": {"3": "C300"}})).unwrap();
    let k = h.run("cablenew", json!({"tag": "-W1"})).unwrap();
    h.run("setprop", json!({"cable": k["cable"], "key": "user.2", "value": "Drum 7"})).unwrap();
    for (field, name) in [("device.user_1", "Cost code"), ("item.user_3", "cost code"), ("cable.user_2", "Drum")] {
        h.run("fieldrule", json!({"field": field, "name": name})).unwrap();
    }
    assert!(row(&bom(&mut h, json!({})), "SEAL").get("device.user_1").is_none(), "off by default");
    let rows = bom(&mut h, json!({"columns": ["user.cost code"]}));
    let said = |rows: &[Value], pn: &str| row(rows, pn)["device.user_1"].clone();
    assert_eq!((said(&rows, "M-7K5"), said(&rows, "SEAL")), (json!("C100, C200"), json!("C300")));
    assert!(h.run("bom", json!({"columns": ["user.Cost centre"]})).is_err());

    h.run("report", crate::common::parts_list_with(&["device.user_1", "item.user_3"])).unwrap();
    h.run("fieldrule", json!({"field": "device.user_1", "name": "Cost centre"})).unwrap();
    h.run("fieldrule", json!({"field": "item.user_3", "name": "Cost centre"})).unwrap();
    let headings = |t: &ecad_electrical::reports::Table| (0..t.headers.len()).map(|i| t.heading(i).to_string()).collect::<Vec<_>>();
    let t = h.cfg(|p| p.reports().bom_table(Group::Location));
    assert_eq!(headings(&t).iter().filter(|x| *x == "Cost centre").count(), 1, "one column for one name");
    let t = h.cfg(|p| p.reports().cable_table());
    let at = headings(&t).iter().position(|x| x == "Drum").unwrap();
    assert_eq!(t.rows[0][at].text, "Drum 7");
    same_as_built(&mut h);
    h.run("fieldrule", json!({"field": "cable.user_2", "name": ""})).unwrap();
    let t = h.cfg(|p| p.reports().cable_table());
    assert!(!t.headers.contains(&"cable.user_2"), "no name, no column");
    assert!(h.run("report", crate::common::parts_list_with(&["Cost centre"])).is_err());
}

/// How many `pn` the BOM lists, in all rows: `(qty, unit)` of each.
fn listed(h: &mut H, pn: &str) -> Vec<(String, String)> {
    let word = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    bom(h, json!({})).iter().filter(|r| r["manufacturer_part_no"] == pn).map(|r| (word(&r["qty"]), word(&r["unit"]))).collect()
}

/// A connector is bought whether or not it is on a page yet, as every other device is: its halves' parts are listed
/// before it is drawn, for a copy as for the one it was made from, and one with no part is named in Checks.
#[test]
fn a_connector_not_drawn_yet_is_bought_too() {
    let mut h = H::new(0xb0_1001);
    let x = h.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [60, 60]})).unwrap();
    let x = id(&x, "device");
    for (half, pn) in [("S", "SOCKET-2"), ("P", "PLUG-2")] {
        let tag = ecad_electrical::devices::tags::tag_shown_of(&h.doc(), x).unwrap();
        h.run("partset", json!({"device": format!("{tag}.{half}"), "manufacturer": "Generic", "manufacturer_part_no": pn})).unwrap();
    }
    h.run("ecadduplicate", json!({"device": x.hex()})).unwrap();
    for pn in ["SOCKET-2", "PLUG-2"] {
        assert_eq!(listed(&mut h, pn), [("2".to_string(), "each".to_string())], "{pn}: the one drawn and its copy");
    }
    same_as_built(&mut h);
    let copy = h.doc().devices().keys().copied().find(|c| *c != x).unwrap();
    let tag = ecad_electrical::devices::tags::tag_shown_of(&h.doc(), copy).unwrap();
    for half in ["S", "P"] {
        h.run("partset", json!({"device": format!("{tag}.{half}"), "remove": true})).unwrap();
    }
    assert_eq!(listed(&mut h, "PLUG-2"), [("1".to_string(), "each".to_string())]);
    assert!(checks(&mut h, "no-part").iter().any(|r| r.to_string().contains(&tag)), "a copy with nothing bought is named in Checks");
}

/// A location's new code is on the BOM at once, also for what is there only because its device or its project is.
#[test]
fn a_renamed_location_is_on_every_row_that_is_there() {
    let mut h = H::new(0xb0_1002);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let k = place(&mut h, json!({"symbol": "coil", "at": [40, 60]}));
    let sub = place(&mut h, json!({"symbol": "lamp", "at": [80, 60]}));
    h.run("subpart", json!({"device": sub.hex(), "of": k.hex(), "name": "H1"})).unwrap();
    h.run("partset", json!({"device": sub.hex(), "manufacturer": "Generic", "manufacturer_part_no": "LAMP"})).unwrap();
    h.run("bomitem", json!({"manufacturer_part_no": "LABELS", "qty": 2})).unwrap();
    // The BOM is read, so it is kept from here on.
    assert_eq!(row(&bom(&mut h, json!({})), "LAMP")["location"], "+CP1");
    h.run("designationedit", json!({"aspect": "location", "tag": "+CP1", "to": "+CP9"})).unwrap();
    for pn in ["LAMP", "LABELS"] {
        assert_eq!(row(&bom(&mut h, json!({})), pn)["location"], "+CP9", "{pn}");
    }
    same_as_built(&mut h);
}

/// Nested, a connector's part line is at its half's location, as in the flat layout, also where the connector's own
/// part is somewhere else.
#[test]
fn a_nested_line_of_a_half_elsewhere_is_listed_where_the_half_is() {
    let mut h = H::new(0xb0_1003);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let x = id(&h.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [60, 60]})).unwrap(), "device");
    let tag = ecad_electrical::devices::tags::tag_shown_of(&h.doc(), x).unwrap();
    h.run("setlocation", json!({"device": x.hex(), "value": "+CP1"})).unwrap();
    h.run("setlocation", json!({"device": format!("{tag}.P"), "value": "+FIELD"})).unwrap();
    h.run("partset", json!({"device": x.hex(), "manufacturer": "Generic", "manufacturer_part_no": "PAIR"})).unwrap();
    for (half, pn) in [("S", "SEAL"), ("P", "HOOD")] {
        h.run("partline", json!({"device": format!("{tag}.{half}"), "add": {"manufacturer_part_no": pn}})).unwrap();
    }
    for nested in [false, true] {
        h.cfg(|p| {
            let rows = p.reports().bom_with(Group::Location, nested);
            for (pn, at) in [("PAIR", "+CP1"), ("SEAL", "+CP1"), ("HOOD", "+FIELD")] {
                let found: Vec<_> = rows.iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn)).map(|r| r.location.as_deref()).collect();
                assert_eq!(found, [Some(at)], "{pn}, nested {nested}");
            }
        });
    }
}

/// One part number in upper and lower case is one part in every layout: a row of two connector halves says that only one
/// of them has a supplier, and jumper bars are cut from one bar.
#[test]
fn a_part_number_in_two_cases_is_one_part() {
    let F { mut h, x05, .. } = fixture(0xb0_1007);
    let x = id(&h.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [60, 60]})).unwrap(), "device");
    let tag = ecad_electrical::devices::tags::tag_shown_of(&h.doc(), x).unwrap();
    h.run("partset", json!({"device": format!("{tag}.S"), "manufacturer": "Generic", "manufacturer_part_no": "HALF-1", "supplier": "Shop", "supplier_part_no": "S-1"}))
        .unwrap();
    h.run("partset", json!({"device": format!("{tag}.P"), "manufacturer": "GENERIC", "manufacturer_part_no": "half-1"})).unwrap();
    for (n, positions, pn) in [(1, "1-2", "BAR-1"), (2, "4-5", "bar-1")] {
        h.run("jumperbar", json!({"strip": x05.hex(), "positions": positions})).unwrap();
        h.run("strippart", json!({"strip": x05.hex(), "jumper_bar": n, "manufacturer_part_no": pn})).unwrap();
    }
    h.cfg(|p| {
        for nested in [false, true] {
            let rows = p.reports().bom_with(Group::Location, nested);
            let of = |pn: &str| -> Vec<_> {
                rows.iter().filter(|r| r.manufacturer_part_no.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(pn))).collect()
            };
            let [half] = of("HALF-1")[..] else { panic!("one row, nested {nested}: {rows:#?}") };
            assert_eq!((half.qty.to_string().as_str(), half.tags.len()), ("2", 2));
            let differ = |v: &Option<ecad_electrical::reports::Agreed>| matches!(v, Some(ecad_electrical::reports::Agreed::Differ(_)));
            assert!(differ(&half.supplier) && differ(&half.article), "nested {nested}: {half:#?}");
            let [bar] = of("BAR-1")[..] else { panic!("one row, nested {nested}: {rows:#?}") };
            assert_eq!(bar.qty.to_string(), "1", "two short bars are cut from one, nested {nested}");
        }
    });
}

/// A strip's parts are bought by the same rule as every other part: a manufacturer, manufacturer part number, supplier
/// or supplier part number each names something to buy.
#[test]
fn a_strip_part_known_only_by_its_supplier_or_its_maker_is_listed() {
    let F { mut h, x05, .. } = fixture(0xb0_1004);
    h.run("accessory", json!({"strip": x05.hex(), "at": "start", "items": ["end_stop"]})).unwrap();
    h.run("accessory", json!({"strip": x05.hex(), "at": ["1", "2", "3"], "items": ["marker"], "on": true})).unwrap();
    h.run("jumperbar", json!({"strip": x05.hex(), "positions": "2-3"})).unwrap();
    for (item, part) in [
        ("end_stop", json!({"supplier": "Stop shop"})),
        ("marker", json!({"manufacturer": "Marker maker"})),
        ("jumper_bar", json!({"supplier": "Jumper shop"})),
    ] {
        let mut p = json!({"strip": x05.hex(), "item": item});
        p.as_object_mut().unwrap().extend(part.as_object().unwrap().clone());
        h.run("strippart", p).unwrap();
    }
    let rows = h.cfg(|p| p.reports().bom_with(Group::Location, false));
    let qty = |accessory: &str| {
        rows.iter().filter(|r| r.accessory.as_ref().is_some_and(|a| a.to_string() == accessory)).map(|r| r.qty.to_string()).collect::<Vec<_>>()
    };
    assert_eq!((qty("end_stop"), qty("marker"), qty("jumper_bar")), (vec!["1".into()], vec!["3".into()], vec!["1".into()]), "{rows:#?}");
}

/// Two rails of two manufacturers, with no part number yet, are two things to buy: neither is added to the other's row.
#[test]
fn rails_of_two_makers_are_two_rows() {
    let mut h = H::new(0xb0_1006);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1"})).unwrap();
    for (y, length, manufacturer) in [(100, 300, "Acme"), (200, 200, "Bolt"), (300, 100, "Acme")] {
        h.run("rail", json!({"location": "+CP1", "from": [20, y], "length": length, "manufacturer": manufacturer})).unwrap();
    }
    let rows = h.cfg(|p| p.reports().bom_with(Group::Location, false));
    let mut rails: Vec<_> = rows.iter().filter(|r| r.metres).map(|r| (r.manufacturer.as_deref().unwrap_or("?"), r.qty.to_string())).collect();
    rails.sort();
    assert_eq!(rails, [("Acme", "0.4".to_string()), ("Bolt", "0.2".to_string())]);
}
