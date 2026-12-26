//! Output sets through the commands: made, copied, renamed and removed, each change recorded alone, and printed, exported
//! and released with their own pages and settings.

use std::collections::BTreeSet;

use ecad_model::objects::output_set::LeftOut;
use ecad_model::{Op, OutputSetId, PageId};
use serde_json::{Value, json};

use super::dxf::export;
use crate::common::{H, id, place, pts};

/// Two pages, the first with a coil and a wire with its number.
fn two_pages() -> (H, PageId, PageId) {
    let mut h = H::new(0x06_01);
    let first = h.first_page();
    place(&mut h, "coil", (100.0, 150.0));
    h.points_at(&[(40.0, 60.0), (120.0, 60.0)]);
    h.run("wire", json!({"points": pts(&[(40.0, 60.0), (120.0, 60.0)]), "potential": "24V"})).unwrap();
    let second = id(&h.run("newpage", json!({"title": "Second"})).unwrap(), "page");
    (h, first, second)
}

fn make(h: &mut H, params: Value) -> OutputSetId {
    id(&h.run("outputset", params).unwrap(), "set")
}

fn last_ops(h: &mut H) -> Vec<Op> {
    h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default())
}

fn names(h: &mut H) -> Vec<String> {
    let doc = h.doc();
    ecad_electrical::releases::output_sets::in_order(&doc).iter().map(|(_, s)| s.settings.name.to_string()).collect()
}

/// The layers and texts of each file exported.
fn drawn(h: &mut H, params: Value) -> (Vec<String>, BTreeSet<String>) {
    let (_, files) = export(h, params);
    let layers = files.iter().flat_map(|(.., d)| d.model.iter().map(|e| e.common.layer.to_string())).collect();
    (files.into_iter().map(|(name, ..)| name).collect(), layers)
}

#[test]
fn a_set_is_made_copied_renamed_and_removed_and_a_tick_records_its_page_alone() {
    let (mut h, first, second) = two_pages();
    let customer = make(&mut h, json!({"name": "Customer", "watermark": true, "left_out": [{"page": first.hex()}]}));
    let copy = make(&mut h, json!({"copy": "customer"}));
    assert_eq!(names(&mut h), ["Customer", "Customer copy"]);
    let doc = h.doc();
    let (a, b) = (&doc.output_sets()[&customer], &doc.output_sets()[&copy]);
    assert!(b.settings.watermark && a.left_out == b.left_out, "a copy has its pages and settings");
    h.run("outputset", json!({"set": copy.hex(), "name": "Site"})).unwrap();

    h.run("outputset", json!({"set": "Site", "left_out": [{"page": first.hex()}, {"page": second.hex(), "sheets": [0]}]})).unwrap();
    let ops = last_ops(&mut h);
    let only = Op::SetOutputPage { id: copy, page: second, before: None, after: Some(LeftOut::Sheets([0].into())) };
    assert_eq!(ops, [only], "the page ticked, and no other");
    let head = h.head();
    assert_eq!(h.run("outputset", json!({"set": "site", "watermark": true})).unwrap()["changed"], false);
    assert_eq!(h.head(), head, "nothing changed, nothing recorded");

    let taken = h.run("outputset", json!({"set": "Site", "name": "customer"})).unwrap_err();
    assert!(taken.contains("customer"), "{taken}");
    let unknown = h.run("printbook", json!({"set": "Workshop"})).unwrap_err();
    assert!(unknown.contains("Customer") && unknown.contains("Site"), "names the sets there are: {unknown}");

    h.run("outputsetremove", json!({"set": "Site"})).unwrap();
    assert_eq!(names(&mut h), ["Customer"]);
    h.cmdline("u");
    assert_eq!(names(&mut h), ["Customer", "Site"], "one undo brings it back whole");
    assert_eq!(h.doc().output_sets()[&copy].left_out.len(), 2);
}

#[test]
fn a_set_is_exported_with_its_own_pages_watermark_and_layers() {
    let (mut h, first, second) = two_pages();
    let labels = ecad_electrical::wires::LABEL_LAYER;
    let (files, layers) = drawn(&mut h, json!({}));
    assert_eq!(files.len(), 2);
    assert!(layers.contains(labels), "the wire is labelled: {layers:?}");

    make(
        &mut h,
        json!({"name": "Customer", "watermark": true, "print_date": true, "without": ["wire_labels"], "left_out": [{"page": second.hex()}]}),
    );
    let (files, layers) = drawn(&mut h, json!({"set": "Customer"}));
    assert!(files.len() == 1 && files[0].contains(" Customer "), "its page alone, named for it: {files:?}");
    assert!(!layers.contains(labels), "{layers:?}");
    let says = |h: &mut H, params: Value, words: &str| export(h, params).1.iter().any(|(_, raw, _)| raw.contains(words));
    for words in ["DRAFT", "Printed "] {
        let (set, project) = (says(&mut h, json!({"set": "Customer"}), words), says(&mut h, json!({}), words));
        assert!(set && !project, "{words}: its own watermark and print date, not the project's");
    }
    let book = h.run("printbook", json!({"set": "Customer"})).unwrap();
    assert_eq!(book["sheets"], 1, "{book}");
    let both = h.run("printbook", json!({"set": "Customer", "scope": "all"})).unwrap();
    assert_eq!(both["sheets"], 2, "what is typed wins");

    // A page made later is in every set.
    h.run("newpage", json!({"title": "Third"})).unwrap();
    assert_eq!(h.run("printbook", json!({"set": "Customer"})).unwrap()["sheets"], 2);
    let _ = first;
}

#[test]
fn a_set_is_no_change_to_the_drawing() {
    let (mut h, first, _) = two_pages();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    h.run("issuerevision", json!({"date": "2026-11-01"})).unwrap();
    let pending = |h: &mut H| h.run("printbook", json!({})).unwrap()["notes"].to_string().contains("has changed since");
    assert!(!pending(&mut h), "as issued");
    make(&mut h, json!({"name": "Customer"}));
    h.run("outputset", json!({"set": "Customer", "left_out": [{"page": first.hex()}], "release": true})).unwrap();
    assert!(!pending(&mut h), "still as issued");
    h.run("wire", json!({"points": pts(&[(40.0, 90.0), (120.0, 90.0)])})).unwrap();
    assert!(pending(&mut h), "a wire is a change");
}
