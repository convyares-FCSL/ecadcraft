//! The wire list and wire types pages on the demo (docs/user/reports.md, "Wire list and wire types"): one row per wire in
//! the order a panel is wired, a core with its cable, and a wire type's estimate as the BOM counts it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::shell::Workspace;
use ecad_app::shell::state::Companion;
use ecad_electrical::pages::generated::{Laid, sheets_of};
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{Group, wire_types};
use ecad_model::{Document, GenKind, PageId, StyleRef};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

fn reports(d: &Document) -> ReportModels {
    ReportModels::build_with(d, &ecad_engine::styles::draw::LOOK)
}

fn page(h: &mut H, word: &str) -> PageId {
    let v = run(h, "newpage", json!({"generated": word}));
    PageId::parse(v["page"].as_str().unwrap()).unwrap()
}

/// The page's rows, each cell under its column's heading.
fn rows(d: &Document, page: PageId, kind: GenKind) -> Vec<BTreeMap<String, String>> {
    let laid = Laid::of(d, page, kind, Some(&reports(d)));
    assert_eq!(sheets_of(d, page, Some(&reports(d))), laid.sheets.len(), "the sheets counted are the sheets laid");
    let names: Vec<String> = laid.cols.into_iter().map(|c| c.0).collect();
    laid.rows.into_iter().map(|r| names.iter().cloned().zip(r.cells).collect()).collect()
}

/// The wire types the demo's loose wires have.
fn types_used(d: &Document) -> BTreeSet<StyleRef> {
    let o = reports(d);
    o.wires()
        .iter()
        .filter(|w| w.busbar.is_none() && d.cables_of(w.conductor).is_empty())
        .filter_map(|w| Some(w.wire_type.as_ref()?.0.clone()))
        .collect()
}

#[test]
fn the_wire_list_has_every_wire_once_device_by_device() {
    let (_tmp, mut h, _) = demo("wire-list");
    let p = page(&mut h, "wires");
    let d = doc(&mut h);
    let o = reports(&d);
    let listed = rows(&d, p, GenKind::Wires);
    let first: Vec<_> = listed.iter().filter(|r| !r["From"].is_empty()).collect();
    let numbers = |v: Vec<String>| {
        let mut v = v;
        v.sort();
        v
    };
    assert_eq!(
        numbers(first.iter().map(|r| r["Wire number"].clone()).collect()),
        numbers(o.wires().iter().filter(|w| w.busbar.is_none()).map(|w| w.wire_number.clone().unwrap_or_default()).collect()),
    );
    // The wires that start at one device stand together.
    let mut devices: Vec<&str> = first.iter().map(|r| r["From"].rsplit_once(':').map_or(r["From"].as_str(), |x| x.0)).collect();
    devices.dedup();
    assert!(devices.len() > 2, "{devices:?}");
    assert_eq!(devices.iter().collect::<BTreeSet<_>>().len(), devices.len(), "{devices:?}");
    // A core has its cable's size (`4G1.5`).
    assert!(first.iter().filter(|r| !r["Core"].is_empty()).all(|r| r["Size"] == "1.5"), "{first:?}");
    // A core names its cable and core; no other wire has a core.
    let cores = first.iter().filter(|r| !r["Core"].is_empty()).count();
    assert_eq!(cores, d.wires().keys().filter(|w| !d.cables_of(**w).is_empty()).count());
    assert!(cores > 0 && first.iter().all(|r| r["Core"].is_empty() || r["Cable"].starts_with('-')), "{first:?}");
}

#[test]
fn a_length_shows_only_once_it_is_known() {
    let (_tmp, mut h, _) = demo("wire-list-length");
    let p = page(&mut h, "wires");
    let d = doc(&mut h);
    assert!(rows(&d, p, GenKind::Wires).iter().all(|r| r["Length (m)"].is_empty()), "none is typed, and none reads 0");
    let loose = *d.wires().keys().find(|w| d.cables_of(**w).is_empty()).unwrap();
    run(&mut h, "setprop", json!({"wire": loose.hex(), "key": "length", "value": "2.5"}));
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}}));
    let d = doc(&mut h);
    let listed = rows(&d, p, GenKind::Wires);
    assert_eq!(listed.iter().filter(|r| r["Length (m)"] == "2.5").count(), 1);
    assert!(
        listed.iter().filter(|r| r["Cable"] == "-W01" && !r["Core"].is_empty()).all(|r| r["Length (m)"] == "12"),
        "a core is as long as its cable"
    );
}

/// What the BOM lists by the metre for wire, by part number, manufacturer, size and colour, beside the wire types' own.
fn bom_and_types(d: &Document) -> (BTreeMap<String, u64>, BTreeMap<String, u64>) {
    let o = reports(d);
    let mut bom = BTreeMap::new();
    for r in o.bom(Group::Part).into_iter().filter(|r| r.manufacturer_part_no.as_deref().is_some_and(|p| p.starts_with("WIRE-"))) {
        *bom.entry(r.manufacturer_part_no.unwrap()).or_default() += r.qty.0;
    }
    let mut types = BTreeMap::new();
    for r in wire_types::rows(d, o.wires()).into_iter().filter(|r| !r.manufacturer_part_no.is_empty()) {
        *types.entry(r.manufacturer_part_no).or_default() += r.estimate.map_or(0, |q| q.0);
    }
    (bom, types)
}

#[test]
fn the_wire_types_estimate_is_what_the_bom_buys() {
    let (_tmp, mut h, _) = demo("wire-types");
    let p = page(&mut h, "wire-types");
    run(&mut h, "bomsetup", json!({"wires": "in"}));
    let used = types_used(&doc(&mut h));
    for (i, id) in used.iter().enumerate() {
        let fields = json!({"manufacturer_part_no": format!("WIRE-{i}"), "manufacturer": "Generic", "allowance": 0.7 + i as f64});
        run(&mut h, "setstyle", json!({"catalogue": "wire", "id": id.text(), "fields": fields}));
    }
    let d = doc(&mut h);
    let (bom, types) = bom_and_types(&d);
    assert_eq!(bom, types);
    assert_eq!(bom.len(), used.len(), "every type is bought: {bom:?}");
    // Every wire to cut is counted once, a cable's cores not at all.
    let listed = rows(&d, p, GenKind::WireTypes);
    let counted: usize = listed.iter().filter_map(|r| r["Wires"].parse::<usize>().ok()).sum();
    let cores = d.wires().keys().filter(|w| !d.cables_of(**w).is_empty()).count();
    let runs = d.wires().values().filter(|w| w.busbar.is_some()).count();
    assert_eq!(counted, d.wires().len() - cores - runs);
    // A length typed on a wire is summed, and the wires without one are counted, never read as 0.
    assert!(listed.iter().all(|r| r["Run length (m)"] == format!("{} without length", r["Wires"])), "{listed:?}");
    let loose = *d.wires().iter().find(|(w, x)| x.busbar.is_none() && d.cables_of(**w).is_empty()).unwrap().0;
    run(&mut h, "setprop", json!({"wire": loose.hex(), "key": "length", "value": "12.5"}));
    let d = doc(&mut h);
    assert!(rows(&d, p, GenKind::WireTypes).iter().any(|r| r["Run length (m)"].starts_with("12.5")));
    let (now, types) = bom_and_types(&d);
    assert_eq!(now, types);
    assert_ne!(now, bom, "a typed length counts in place of the allowance");
}

#[test]
fn a_wire_type_with_no_allowance_has_no_estimate() {
    let (_tmp, mut h, _) = demo("wire-types-none");
    let used = types_used(&doc(&mut h));
    let id = used.first().expect("a wire type in use");
    run(&mut h, "setstyle", json!({"catalogue": "wire", "id": id.text(), "fields": {"manufacturer_part_no": "WIRE-0", "allowance": 0}}));
    let d = doc(&mut h);
    let o = reports(&d);
    let types = wire_types::rows(&d, o.wires());
    assert!(
        types.iter().any(|r| r.manufacturer_part_no == "WIRE-0") && types.iter().all(|r| r.manufacturer_part_no != "WIRE-0" || r.estimate.is_none()),
        "{types:?}"
    );
}

#[test]
fn the_reports_window_shows_the_wire_types() {
    use ecad_app::reports::panel::Tab;
    let (_tmp, mut h, _) = demo("wire-types-window");
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().shell.state.companion = Some(Companion::default());
    h.state_mut().reports_view();
    h.run_steps(4);
    let r = h.state_mut().dialogs.reports.as_mut().expect("the window");
    (r.tab, r.by_type) = (Tab::Wires, true);
    h.run_steps(3);
    let d = doc(&mut h);
    let o = reports(&d);
    let table = h.state().dialogs.reports.as_ref().unwrap().table().clone();
    assert_eq!(table, o.wire_type_table(&wire_types::rows(&d, o.wires())));
    assert!(!table.rows.is_empty());
}
