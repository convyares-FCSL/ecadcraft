//! The performance batch: the work the large-tier misses hid, counted.

use std::sync::atomic::Ordering;

use serde_json::json;

use crate::common::{H, id};

/// `bomcols`: a BOM page of several sheets lays its table out once per draw, not once per sheet
/// (it took 1.5 s on the large tier's 117 sheets).
#[test]
fn a_bom_page_lays_its_table_out_once_per_draw() {
    let mut h = H::new(0x53_01);
    for i in 0..95 {
        h.run("bomitem", json!({"description": format!("Item {i}"), "qty": 1})).unwrap();
    }
    let page: ecad_model::PageId = id(&h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    let (sheets, groupings) = h.cfg(|p| {
        let doc = p.ledger.document();
        let o = ecad_electrical::reports::kept::ReportModels::build_with(doc, &ecad_engine::styles::draw::LOOK);
        std::hint::black_box(ecad_engine::pages::generated::parts_of(doc, page, Some(&o)));
        (ecad_electrical::pages::generated::sheets_of(doc, page, Some(&o)), o.half_groupings.load(Ordering::Relaxed))
    });
    assert!(sheets >= 3, "the page needs several sheets, it has {sheets}");
    assert_eq!(groupings, 1, "the BOM rows were grouped {groupings} times for {sheets} sheets");
}

/// `textstyle`, `toposition`, `spagetype`: a text, wire or location style, a deleted component's
/// record and a cable's property reach no cable's references but that cable's (before, each made a
/// commit derive every reference of the project twice). A standard and any other style catalogue
/// may come to carry sheets, so they still reach every cable.
#[test]
fn ops_that_read_no_reference_touch_no_cable() {
    use ecad_model::objects::styles::{StyleLayer, StyleRecord, StyleRef};
    use ecad_model::{CableId, Device, DeviceId, Op};
    let doc = ecad_model::Document::default();
    let touched = |ops: Vec<Op>| crate::common::cables_touched(&doc, &ops);
    let style = |catalogue: ecad_model::StyleCatalogue| Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue,
        id: StyleRef::builtin("tag").unwrap(),
        before: None,
        after: Some(StyleRecord::empty(catalogue)),
    };
    for catalogue in [ecad_model::StyleCatalogue::Text, ecad_model::StyleCatalogue::Wire, ecad_model::StyleCatalogue::Location] {
        assert_eq!(touched(vec![style(catalogue)]), Some(Default::default()), "a {catalogue} style");
    }
    assert_eq!(touched(vec![style(ecad_model::StyleCatalogue::Frame)]), None, "a frame style reaches every cable");
    assert_eq!(touched(vec![Op::SetStandard { before: None, after: None }]), None, "a standard reaches every cable");
    let gone = Op::DeleteDevice { id: DeviceId(7), device: Device::default() };
    assert_eq!(touched(vec![gone]), Some(Default::default()), "a deleted component");
    let k = CableId(9);
    let mut typed_cable = ecad_model::Cable::default();
    typed_cable.properties.insert("type".into(), "5G1.5".into());
    let typed = Op::ModifyCable { id: k, before: ecad_model::Cable::default(), after: typed_cable };
    assert_eq!(touched(vec![typed]), Some([k].into()), "a cable's own property");
}

/// A cable slashed on page Supply with a reference there, and its other end on page Field:
/// (harness, cable, Supply, Field). The other end is written as `addreference` writes it
/// ([`H::reference_end`]): these tests are about the references, not the wires that would leave
/// the page through them.
fn paired_cable(seed: u64) -> (H, ecad_model::CableId, ecad_model::PageId, ecad_model::PageId) {
    let mut h = H::new(seed);
    let supply = h.first_page();
    for y in [0.0, 5.0, 10.0] {
        h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
    }
    let c1: ecad_model::CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap(), "cable");
    h.run("addreference", json!({"cable": c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    let field: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(field);
    h.reference_end(c1, field, (20.0, 5.0));
    (h, c1, supply, field)
}

/// A change of the project's standard re-traces every cable's references, and each reference's zone
/// afterwards is the one a fresh derivation gives.
#[test]
fn a_standard_change_retraces_every_cable_reference() {
    let (mut h, c1, supply, _) = paired_cable(0x53_03);
    let zone = |doc: &ecad_model::Document| {
        ecad_electrical::references::cables::all(doc)
            .into_iter()
            .filter(|r| r.cable == c1 && r.page == supply)
            .map(|r| (r.column, r.row, r.column_label, r.row_label, r.text))
            .collect::<Vec<_>>()
    };
    let before = zone(&h.doc());
    assert!(before.first().is_some_and(|z| z.0.is_some()), "the reference on Supply has a zone: {before:?}");
    h.run("standard", json!({"new": "House"})).unwrap();
    let ops = h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
    assert!(ops.iter().any(|op| matches!(op, ecad_model::Op::SetStandard { .. })), "the commit set the standard: {ops:?}");
    let doc = h.doc();
    assert_eq!(crate::common::cables_touched(&doc, &ops), None, "a standard re-traces every cable");
    let shown: Vec<_> =
        ecad_electrical::references::cables::markers_on_page(&doc, supply, &ecad_engine::styles::draw::LOOK).into_iter().map(|m| m.text).collect();
    let fresh = zone(&doc);
    assert_eq!(shown, fresh.iter().map(|z| z.4.clone()).collect::<Vec<_>>(), "the page shows the fresh zone");
    assert_eq!(fresh, before, "this standard carries no sheet, so the zone is unchanged");
}

/// `wire`, `joinwires`: a page's reference markers come from the references of the cables drawn
/// on it, and equal the markers taken from every reference of the project.
#[test]
fn a_page_s_markers_equal_those_of_every_reference() {
    let (mut h, _, supply, field) = paired_cable(0x53_02);
    let doc = h.doc();
    let every = ecad_electrical::references::cables::all(&doc);
    for page in [supply, field] {
        let markers = ecad_electrical::references::cables::markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK);
        assert!(!markers.is_empty(), "a marker on each page");
        assert_eq!(markers, ecad_electrical::references::cables::markers_from(&doc, every.clone(), page, &ecad_engine::styles::draw::LOOK));
        let on_page: Vec<_> = every.iter().filter(|r| r.page == page).cloned().collect();
        assert_eq!(ecad_electrical::references::cables::references_on_page(&doc, page), on_page);
        let items: Vec<_> = doc.items().iter().filter(|(_, i)| i.page == page).map(|(id, _)| *id).collect();
        assert_eq!(doc.items_on(page).map(|(id, _)| id).collect::<Vec<_>>(), items, "the page index lists the page's items in ID order");
    }
}

/// `addreference`, with its cores named and with all of them, and its undo: a cable of four times the cores has four times
/// the cores and lines gone through, not sixteen.
#[test]
fn continuing_a_cable_goes_through_its_cores_a_fixed_number_of_times() {
    ecad_model::document::ledger::set_verify_every(1_000_000);
    let gone_through = |cores: usize| {
        let mut h = H::new(0x53_04);
        h.first_page();
        for i in 0..cores {
            let y = 5.0 * i as f64;
            h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
        }
        let cable: ecad_model::CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 5 * cores], "tag": "C1"})).unwrap(), "cable");
        h.run("addreference", json!({"cable": cable.hex(), "direction": "to", "at": [65, 5]})).unwrap();
        let field: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
        h.activate(field);
        let lines: Vec<String> = h.doc().cables()[&cable].cores.iter().filter_map(|c| Some(c.route()?.hex())).collect();
        let counted = || ecad_model::document::doc::cable::cores_searched() + ecad_model::connectivity::wire_order::nets_walked();
        let before = counted();
        for members in [json!(lines), json!(null)] {
            let v = h
                .run(
                    "addreference",
                    json!({"cable": cable.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [60, 5], "members": members}),
                )
                .unwrap();
            assert_eq!(v["routes"].as_array().unwrap().len(), cores);
            h.run("undo", json!({})).unwrap();
        }
        counted() - before
    };
    let (few, many) = (gone_through(8), gone_through(32));
    assert!(many <= few.max(8) * 5, "{few} for 8 cores, {many} for 32");
}

/// `wire`, `undo`: an edit on a page goes through the nets drawn there a fixed number of times, not once for each line on
/// them. The net here is a rail each terminal lands on at a T, one in five through a cable's drain core; the edit is a
/// wire off the net, then one more terminal landed on it.
#[test]
fn an_edit_beside_a_large_net_goes_through_it_a_fixed_number_of_times() {
    ecad_model::document::ledger::set_verify_every(1_000_000);
    let walked = |terminals: usize| {
        let mut h = H::new(0x53_05);
        let land = |h: &mut H, i: usize| {
            let x = 10.0 * i as f64;
            h.run("place", json!({"symbol": "terminal_block", "at": [x, 0], "tag": format!("-X{}", 1 + i)})).unwrap();
            let points = if i == 0 { json!([[x, 0], [x, 20]]) } else { json!([[x, 0], [x, 20], [x - 10.0, 20]]) };
            h.run("wire", json!({"points": points})).unwrap()["wire"].clone()
        };
        for i in 0..terminals {
            let wire = land(&mut h, i);
            if i % 5 == 4 {
                let cable = h.run("cablenew", json!({"tag": format!("-W{i}"), "cores": "2"})).unwrap()["cable"].clone();
                h.run("setprop", json!({"cable": cable, "key": "drain.SH", "value": "yes"})).unwrap();
                h.run("cableadd", json!({"cable": cable, "wires": [wire], "cores": ["sh"]})).unwrap();
            }
        }
        let doc = h.doc();
        let largest = doc.connectivity().nets().map(|(_, n)| n.connection_points.len()).max();
        assert!(largest >= Some(terminals), "one net holds every terminal: {largest:?} of {terminals}");
        let mut count = |edit: &mut dyn FnMut(&mut H)| {
            let before = ecad_model::connectivity::wire_order::nets_walked();
            edit(&mut h);
            ecad_model::connectivity::wire_order::nets_walked() - before
        };
        let beside = count(&mut |h| {
            h.run("wire", json!({"points": [[-200, 0], [-200, 15]]})).unwrap();
        });
        let undone = count(&mut |h| {
            h.run("undo", json!({})).unwrap();
        });
        let landed = count(&mut |h| {
            land(h, terminals);
        });
        [beside, undone, landed]
    };
    let (few, many) = (walked(15), walked(30));
    for (what, (few, many)) in ["a wire beside the net", "its undo", "a terminal landed on the net"].iter().zip(few.iter().zip(&many)) {
        assert!(*few > 0, "{what} reads the net");
        assert!(*many * 2 <= *few * 5, "{what}: {few} for 15 terminals, {many} for 30");
    }
}
