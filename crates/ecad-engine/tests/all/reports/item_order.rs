//! The order a person gives the parts list (docs/user/reports.md, "An order of your own"): Item numbers typed, groups named,
//! what waits, and one move of one part among two thousand recorded as one change.

use super::consumables::bom;
use crate::common::{H, close_all, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

use ecad_electrical::reports::kept::RowsOf;
use ecad_electrical::reports::{BomRow, Group, Owner};
use ecad_model::Op;
use ecad_model::objects::report::{PARTS_LIST, PURCHASE_LIST, PartColumn};
use serde_json::{Value, json};

fn item(h: &mut H, pn: &str) -> String {
    let p = json!({"description": format!("Part {pn}"), "manufacturer": "Generic", "manufacturer_part_no": pn});
    h.run("bomitem", p).unwrap()["item"].as_str().unwrap().to_string()
}

fn name(r: &BomRow) -> String {
    r.manufacturer_part_no.clone().or(r.description.clone()).unwrap_or_default()
}

/// The part `pn` as a command names it.
fn row(h: &mut H, pn: &str) -> Value {
    let r = bom(h, Group::Part).into_iter().find(|r| name(r) == pn).unwrap_or_else(|| panic!("no {pn}"));
    serde_json::to_value(r.id.unwrap()).unwrap()
}

fn place(h: &mut H, pn: &str, to: Value) -> Result<Value, String> {
    let mut p = json!({"row": row(h, pn)});
    p.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
    h.run("bomplace", p).map_err(|e| e.to_string())
}

/// The parts list grouped by `by`: each heading, then its rows as `number part`.
fn list(h: &mut H, id: ecad_model::ReportId, by: Option<PartColumn>) -> Vec<String> {
    let doc = h.doc();
    let l = h.cfg(|p| p.reports().parts_on_screen(&doc, id, Some(by))).unwrap();
    let RowsOf::Parts(columns, rows) = &l.of else { panic!() };
    let item = columns.iter().position(|c| *c == PartColumn::Item).unwrap();
    let mut out = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        out.extend(l.headings.iter().filter(|(at, _)| *at == i).map(|(_, c)| format!("[{}]", c.text)));
        out.push(format!("{} {}", l.table.rows[i][item].text, name(r)));
    }
    out
}

fn mine(h: &mut H) -> Vec<String> {
    list(h, PARTS_LIST, Some(PartColumn::ItemGroup))
}

#[test]
fn parts_stand_in_the_groups_a_person_names_and_new_ones_wait() {
    let mut h = H::new(0x90_01);
    for pn in ["A-1", "B-1", "C-1", "D-1"] {
        item(&mut h, pn);
    }
    h.run("bomitem", json!({"description": "Runtime licence"})).unwrap();
    h.run("bomitem", json!({"description": "Cable ties", "on_bom": "consumables"})).unwrap();
    let before = list(&mut h, PARTS_LIST, Some(PartColumn::Location));
    let doc = h.doc();
    h.run("bomgroup", json!({"name": "DC"})).unwrap();
    h.run("bomgroup", json!({"name": "Enclosure"})).unwrap();
    assert_eq!(mine(&mut h), ["[Consumables]", "1 Cable ties", "[Not grouped]", "2 A-1", "3 B-1", "4 C-1", "5 D-1", "6 Runtime licence"]);
    h.run("bomgroup", json!({"group": "enclosure", "to": 1})).unwrap();
    place(&mut h, "Runtime licence", json!({"group": "DC"})).unwrap();
    place(&mut h, "C-1", json!({"group": "Enclosure"})).unwrap();
    place(&mut h, "A-1", json!({"group": "DC"})).unwrap();
    let grouped = ["[Enclosure]", "1 C-1", "[DC]", "2 Runtime licence", "3 A-1", "[Consumables]", "4 Cable ties", "[Not grouped]", "5 B-1", "6 D-1"];
    assert_eq!(mine(&mut h), grouped);
    // One number for a part, on both lists, however they are grouped and with the rows after it.
    let plain = ["1 C-1", "2 Runtime licence", "3 A-1", "5 B-1", "6 D-1", "[Consumables]", "4 Cable ties"];
    assert_eq!(list(&mut h, PURCHASE_LIST, None), plain);
    assert_eq!(list(&mut h, PARTS_LIST, None), plain);
    // A new part waits, and changes no other.
    item(&mut h, "BB-1");
    assert_eq!(mine(&mut h)[8..], ["5 B-1", "6 BB-1", "7 D-1"]);
    h.run("undo", json!({})).unwrap();

    // A number typed: it joins the group of the part that has the number now.
    place(&mut h, "D-1", json!({"item": 2})).unwrap();
    assert_eq!(mine(&mut h)[..6], ["[Enclosure]", "1 C-1", "[DC]", "2 D-1", "3 Runtime licence", "4 A-1"]);
    place(&mut h, "D-1", json!({"item": 4})).unwrap();
    assert_eq!(mine(&mut h)[2..6], ["[DC]", "2 Runtime licence", "3 A-1", "4 D-1"], "down as well as up");
    let head = h.head();
    assert_eq!(place(&mut h, "D-1", json!({"item": 4})).unwrap()["changed"], false);
    assert_eq!(h.head(), head, "it stands there");
    place(&mut h, "B-1", json!({"item": 5})).unwrap_err();
    place(&mut h, "B-1", json!({"item": 1, "group": "DC"})).unwrap_err();
    place(&mut h, "B-1", json!({"group": "AC"})).unwrap_err();
    // Several at once keep their order.
    let two = json!([row(&mut h, "D-1"), row(&mut h, "B-1")]);
    h.run("bomplace", json!({"row": two, "item": 1})).unwrap();
    assert_eq!(mine(&mut h)[..4], ["[Enclosure]", "1 D-1", "2 B-1", "3 C-1"]);

    // It waits again; the group goes and its parts wait.
    place(&mut h, "D-1", json!({"group": null})).unwrap();
    assert_eq!(mine(&mut h).last().unwrap(), "6 D-1");
    h.run("bomgroup", json!({"group": "DC", "name": "Enclosure"})).unwrap_err();
    h.run("bomgroup", json!({"group": "DC", "name": "24 V DC"})).unwrap();
    h.run("bomgroup", json!({"group": "Enclosure", "delete": true})).unwrap();
    let left = ["[24 V DC]", "1 Runtime licence", "2 A-1", "[Consumables]", "3 Cable ties", "[Not grouped]", "4 B-1", "5 C-1", "6 D-1"];
    assert_eq!(mine(&mut h), left);
    // A consumable stands in a group as any part does.
    place(&mut h, "Cable ties", json!({"item": 1})).unwrap();
    assert_eq!(mine(&mut h)[..2], ["[24 V DC]", "1 Cable ties"]);

    let undone = (0..60).find(|_| {
        let there = h.doc() == doc;
        if !there {
            h.run("undo", json!({})).unwrap();
        }
        there
    });
    assert!(undone.is_some(), "every step is undone");
    assert_eq!(list(&mut h, PARTS_LIST, Some(PartColumn::Location)), before, "with no order of one's own the list numbers itself");
}

#[test]
fn a_part_keeps_its_place_when_it_is_renamed() {
    let mut h = H::new(0x90_02);
    for pn in ["A-1", "B-1", "C-1"] {
        item(&mut h, pn);
    }
    h.run("bomgroup", json!({"name": "PLC"})).unwrap();
    place(&mut h, "C-1", json!({"group": "PLC"})).unwrap();
    h.run("partfield", json!({"manufacturer_part_no": "C-1", "field": "manufacturer_part_no", "value": "C-2"})).unwrap();
    assert_eq!(mine(&mut h)[..2], ["[PLC]", "1 C-2"]);
    let one = row(&mut h, "C-2");
    h.run("bought", json!({"row": one, "by": "m"})).unwrap();
    assert_eq!(mine(&mut h)[..2], ["[PLC]", "1 C-2"]);
    let of = h.doc().loose_parts().iter().find(|(_, p)| p.part.manufacturer_part_no() == Some("C-2")).map(|(id, _)| id.hex()).unwrap();
    h.run("bomitem", json!({"item": of, "set": {"manufacturer_part_no": "C-3"}})).unwrap();
    assert_eq!(mine(&mut h)[..2], ["[PLC]", "1 C-3"]);
    assert_eq!(h.doc().bom_places().len(), 1, "the old name leaves no place behind");
}

#[test]
fn the_order_survives_saving_and_a_merge() {
    let d = TempDir::new("item-order");
    let (mut h, path) = saved(&d, 0x90_05);
    for pn in ["A-1", "B-1", "C-1"] {
        raw(&mut h, "bomitem", json!({"description": pn, "manufacturer": "Generic", "manufacturer_part_no": pn})).unwrap();
    }
    let rows = ["A-1", "B-1", "C-1"].map(|pn| row(&mut h, pn));
    let [a, b, c] = &rows;
    let mut run = |id: &str, p: Value| raw(&mut h, id, p).unwrap();
    run("bomgroup", json!({"name": "AC"}));
    run("bomgroup", json!({"name": "DC"}));
    run("branch", json!({"name": "S"}));
    run("bomplace", json!({"row": a, "group": "DC"}));
    run("bomplace", json!({"row": b, "group": "DC"}));
    run("bomplace", json!({"row": c, "group": "AC"}));
    run("switchbranch", json!({"branch": "main"}));
    // Both sides placed B-1: the branch merged into keeps its own, and nothing is asked. AC is gone here, so C-1 waits.
    run("bomplace", json!({"row": b, "item": 1}));
    run("bomgroup", json!({"group": "AC", "delete": true}));
    let r = run("merge", json!({"from": "S"}));
    assert_eq!(r["merged"], json!(true), "{r}");
    let order = mine(&mut h);
    assert_eq!(order[..3], ["[DC]", "1 A-1", "[Not grouped]"]);
    assert!(h.doc().bom_places().values().all(|p| p.group.is_none_or(|g| h.doc().bom_groups().contains_key(&g))));
    raw(&mut h, "qsave", Value::Null).unwrap();
    let doc = h.doc();
    close_all(&mut h.s);
    drop(h);
    verify(&path);
    let mut h = reopen(&path, 0x90_06);
    assert!(h.doc() == doc);
    assert_eq!(mine(&mut h), order);
}

/// docs/user/reports.md, "An order of your own": the panel's BOM labels follow.
#[test]
fn the_bom_ref_of_a_device_follows_the_order() {
    let mut h = H::new(0x90_03);
    for (i, pn) in ["CT-1", "CT-2", "CT-3"].into_iter().enumerate() {
        let tag = format!("K{}", i + 1);
        h.run("place", json!({"symbol": "coil", "at": [40 + 40 * i, 150], "tag": tag})).unwrap();
        h.run("partset", json!({"device": tag, "manufacturer": "Generic", "manufacturer_part_no": pn})).unwrap();
    }
    let refs = |h: &mut H| {
        let doc = h.doc();
        let refs = h.cfg(|p| p.reports().bom_refs(&doc));
        let mut out: Vec<String> = doc
            .devices()
            .iter()
            .map(|(id, d)| format!("{} {}", d.main.as_ref().unwrap().manufacturer_part_no().unwrap(), refs[&Owner::Device(*id)]))
            .collect();
        out.sort();
        out
    };
    assert_eq!(refs(&mut h), ["CT-1 1", "CT-2 2", "CT-3 3"]);
    place(&mut h, "CT-3", json!({"item": 1})).unwrap();
    assert_eq!(refs(&mut h), ["CT-1 2", "CT-2 3", "CT-3 1"]);
}

#[test]
fn one_part_moved_among_two_thousand_is_one_change() {
    let mut h = H::new(0x90_04);
    let ops: Vec<Op> = (0..2000_u128)
        .map(|i| {
            let p = ecad_model::objects::loose_part::LoosePart::new(format!("Part {i}").parse().unwrap(), ecad_model::objects::loose_part::Qty::ONE);
            Op::CreateLoosePart { id: ecad_model::LoosePartId(0x9000 + i), part: p }
        })
        .collect();
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "Items", ops)).unwrap();
    let recorded = |h: &mut H| h.cfg(|p| p.ledger.log().last().unwrap().ops.clone());
    let doc = h.doc();
    let listed = h.cfg(|p| p.reports().parts_on_screen(&doc, PARTS_LIST, Some(None))).unwrap();
    let RowsOf::Parts(_, rows) = &listed.of else { panic!() };
    let put = |h: &mut H, pn: &str, to: Value| {
        let mut p = json!({"row": rows.iter().find(|r| name(r) == pn).unwrap().id.clone().unwrap()});
        p.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
        h.run("bomplace", p).unwrap();
        assert!(matches!(recorded(h).as_slice(), [Op::SetBomPlace { .. }]), "one part, one record: {:?}", recorded(h));
    };
    put(&mut h, "Part 1500", json!({"item": 3}));
    // Again to the same number: still one.
    put(&mut h, "Part 100", json!({"item": 3}));
    h.run("bomgroup", json!({"name": "AC"})).unwrap();
    put(&mut h, "Part 7", json!({"group": "AC"}));
    let now = mine(&mut h);
    assert_eq!(now[..7], ["[AC]", "1 Part 7", "[Not grouped]", "2 Part 0", "3 Part 1", "4 Part 100", "5 Part 1500"]);
    assert_eq!(now[2001..], ["2000 Part 1999"]);
}
