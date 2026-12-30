//! The wire list and wire types pages on the demo (docs/user/reports.md, "Wire list and wire types"): one row per wire in
//! the order a panel is wired, a core with its cable, and a wire type's estimate as the BOM counts it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::shell::Workspace;
use ecad_app::shell::state::Companion;
use ecad_electrical::pages::generated::{Laid, sheets_of};
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{Group, wire_types};
use ecad_model::objects::report::NOT_APPLICABLE;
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
    let v = run(h, "newpage", if word == "report" { json!({"report": "Wire list"}) } else { json!({"generated": word}) });
    PageId::parse(v["page"].as_str().unwrap()).unwrap()
}

/// The page's rows, each cell under its column's heading.
fn rows(d: &Document, page: PageId, kind: GenKind) -> Vec<BTreeMap<String, String>> {
    let laid = Laid::of(d, page, kind, Some(&reports(d)));
    assert_eq!(sheets_of(d, page, Some(&reports(d))), laid.sheets.len(), "the sheets counted are the sheets laid");
    let names: Vec<String> = laid.cols.into_iter().map(|c| c.0).collect();
    laid.rows.into_iter().map(|r| names.iter().cloned().zip(r.cells).collect()).collect()
}

/// Give each size and colour of wire the demo's loose wires have a part number, `WIRE-0` and on, and each of their types the
/// `allowance`; how many there are.
fn buy(h: &mut H, allowance: f64) -> usize {
    let d = doc(h);
    let o = reports(&d);
    let mut used: BTreeMap<(StyleRef, String), BTreeSet<String>> = BTreeMap::new();
    for w in o.wires().iter().filter(|w| w.busbar.is_none() && d.cables_of(w.conductor).is_empty()) {
        let (id, _) = w.wire_type.as_ref().expect("a wire type");
        used.entry((id.clone(), w.cross_section.clone().unwrap())).or_default().insert(w.colour.clone().unwrap());
    }
    let mut n = 0;
    for ((id, size), colours) in used {
        run(h, "setstyle", json!({"catalogue": "wire", "id": id.text(), "fields": {"manufacturer": "Generic", "allowance": allowance}}));
        let colours: Vec<Value> = colours.iter().zip(n..).map(|(c, i)| json!({"colour": c, "manufacturer_part_no": format!("WIRE-{i}")})).collect();
        n += colours.len();
        run(h, "wiresize", json!({"wire_type": id.text(), "size": size, "colours": colours}));
    }
    n
}

#[test]
fn the_wire_list_has_every_wire_once_device_by_device() {
    let (_tmp, mut h, _) = demo("wire-list");
    let p = page(&mut h, "report");
    let d = doc(&mut h);
    let o = reports(&d);
    let listed = rows(&d, p, GenKind::Report);
    let first: Vec<_> = listed.iter().filter(|r| !r["From"].is_empty()).collect();
    let numbers = |v: Vec<String>| {
        let mut v = v;
        v.sort();
        v
    };
    // A core the project does not number has none to miss.
    let missing = |due: bool| if due { String::new() } else { NOT_APPLICABLE.to_string() };
    assert_eq!(
        numbers(first.iter().map(|r| r["Wire number"].clone()).collect()),
        numbers(o.wires().iter().filter(|w| w.busbar.is_none()).map(|w| w.wire_number.clone().unwrap_or_else(|| missing(w.takes_number))).collect()),
    );
    // The wires that start at one device stand together.
    let mut devices: Vec<&str> = first.iter().map(|r| r["From"].rsplit_once(':').map_or(r["From"].as_str(), |x| x.0)).collect();
    devices.dedup();
    assert!(devices.len() > 2, "{devices:?}");
    assert_eq!(devices.iter().collect::<BTreeSet<_>>().len(), devices.len(), "{devices:?}");
    // A core has its cable's size (`4G1.5`).
    let is_core = |r: &BTreeMap<String, String>| r["Core"] != NOT_APPLICABLE;
    assert!(first.iter().filter(|r| is_core(r)).all(|r| r["Size"] == "1.5"), "{first:?}");
    // A core names its cable and core; to any other wire they do not apply.
    let cores = first.iter().filter(|r| is_core(r)).count();
    assert_eq!(cores, d.wires().keys().filter(|w| !d.cables_of(**w).is_empty()).count());
    assert!(
        cores > 0
            && first.iter().all(|r| if is_core(r) { !r["Core"].is_empty() && r["Cable"].starts_with("-W") } else { r["Cable"] == NOT_APPLICABLE }),
        "{first:?}"
    );
}

#[test]
fn a_length_shows_only_once_it_is_known() {
    let (_tmp, mut h, _) = demo("wire-list-length");
    let p = page(&mut h, "report");
    let d = doc(&mut h);
    assert!(rows(&d, p, GenKind::Report).iter().all(|r| r["Length (m)"].is_empty()), "none is typed, and none reads 0");
    let loose = *d.wires().keys().find(|w| d.cables_of(**w).is_empty()).unwrap();
    run(&mut h, "setprop", json!({"wire": loose.hex(), "key": "length", "value": "2.5"}));
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}}));
    let d = doc(&mut h);
    let listed = rows(&d, p, GenKind::Report);
    assert_eq!(listed.iter().filter(|r| r["Length (m)"] == "2.5").count(), 1);
    assert!(
        listed.iter().filter(|r| r["Cable"] == "-W01" && r["Core"] != NOT_APPLICABLE).all(|r| r["Length (m)"] == "12"),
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
    let p = report_page(&mut h, "Wire types");
    run(&mut h, "bomsetup", json!({"wires": "in"}));
    let used = buy(&mut h, 0.7);
    let d = doc(&mut h);
    let (bom, types) = bom_and_types(&d);
    assert_eq!(bom, types);
    assert!(used > 1);
    assert_eq!(bom.len(), used, "every size and colour is bought: {bom:?}");
    // Every wire to cut is counted once, a cable's cores not at all.
    let listed = rows(&d, p, GenKind::Report);
    let counted: usize = listed.iter().filter_map(|r| r["Wires"].parse::<usize>().ok()).sum();
    let cores = d.wires().keys().filter(|w| !d.cables_of(**w).is_empty()).count();
    let runs = d.wires().values().filter(|w| w.busbar.is_some()).count();
    assert_eq!(counted, d.wires().len() - cores - runs);
    // A length typed on a wire is summed, and the wires without one are counted, never read as 0.
    assert!(listed.iter().all(|r| r["Run length (m)"] == format!("{} without length", r["Wires"])), "{listed:?}");
    let loose = *d.wires().iter().find(|(w, x)| x.busbar.is_none() && d.cables_of(**w).is_empty()).unwrap().0;
    run(&mut h, "setprop", json!({"wire": loose.hex(), "key": "length", "value": "12.5"}));
    let d = doc(&mut h);
    assert!(rows(&d, p, GenKind::Report).iter().any(|r| r["Run length (m)"].starts_with("12.5")));
    let (now, types) = bom_and_types(&d);
    assert_eq!(now, types);
    assert_ne!(now, bom, "a typed length counts in place of the allowance");
}

#[test]
fn a_wire_type_with_no_allowance_has_no_estimate() {
    let (_tmp, mut h, _) = demo("wire-types-none");
    buy(&mut h, 0.0);
    let d = doc(&mut h);
    let o = reports(&d);
    let types = wire_types::rows(&d, o.wires());
    assert!(types.iter().any(|r| r.manufacturer_part_no == "WIRE-0") && types.iter().all(|r| r.estimate.is_none()), "{types:?}");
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

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The demo with its panel's lamps and buttons in a second cabinet, so that some of its wires run between the two.
fn two_cabinets(tag: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    for d in ["-S01", "-S02", "-H01", "-H02"] {
        run(&mut h, "setlocation", json!({"device": d, "value": "+CP2"}));
    }
    for l in ["+CP1", "+CP2"] {
        run(&mut h, "enclosure", json!({"location": l, "plate": "560x1110"}));
    }
    (tmp, h)
}

/// Prints page `page` as `name` for a person to look at (only when `ECAD_TESTER_SHOTS` names a folder).
fn picture(h: &mut H, page: PageId, name: &str) {
    let Some(dir) = crate::pages::project_panel::shots() else { return };
    let number = ecad_electrical::references::cables::page_number(&doc(h), page);
    run(h, "printbook", json!({"scope": {"pages": number}, "path": dir.join(name).to_string_lossy()}));
}

fn report_page(h: &mut H, report: &str) -> PageId {
    PageId::parse(text(&run(h, "newpage", json!({"report": report}))["page"])).unwrap()
}

#[test]
fn a_cabinets_list_and_the_list_between_cabinets_share_no_wire() {
    let (_tmp, mut h) = two_cabinets("two-cabinets");
    run(&mut h, "report", json!({"report": "Wire list", "where": {"location": "+CP1"}, "group": {"field": "from_device"}}));
    let cabinet = report_page(&mut h, "Wire list");
    let between = report_page(&mut h, "Wires between cabinets");
    picture(&mut h, cabinet, "wire-list-cp1.pdf");
    picture(&mut h, between, "wires-between-cabinets.pdf");
    // Together with the wires inside +CP2 they are every wire but those of the field.
    let wires = |h: &mut H, report: &str| -> Vec<(String, String, String)> {
        let rows = run(h, "wirelist", json!({"report": report, "limit": 100}))["rows"].clone();
        let row = |r: &Value| (text(&r["from_location"]).to_string(), text(&r["to_location"]).to_string(), text(&r["wire"]).to_string());
        rows.as_array().unwrap().iter().map(row).collect()
    };
    let (inside, crossing) = (wires(&mut h, "Wire list"), wires(&mut h, "Wires between cabinets"));
    assert!(!inside.is_empty() && inside.iter().all(|(a, b, _)| a == "+CP1" && b == "+CP1"), "{inside:?}");
    assert!(!crossing.is_empty() && crossing.iter().all(|(a, b, _)| a != b && [a, b].iter().all(|l| l.starts_with("+CP"))), "{crossing:?}");
    let d = doc(&mut h);
    assert!(d.wires().keys().filter(|w| !d.cables_of(**w).is_empty()).all(|w| crossing.iter().all(|(.., x)| *x != w.hex())), "no core");
    // A page says what it covers, and has a heading for each device.
    let o = reports(&d);
    let all = o.wires().iter().filter(|w| w.busbar.is_none()).count();
    let covers = ecad_electrical::pages::generated::covers(&d, cabinet, Some(&o)).unwrap();
    assert_eq!(covers, format!("+CP1 and all in it. {} of {all} wires", inside.len()));
    // The title block has the one location a report is of, and none for a list between two.
    let location = |h: &mut H, page: PageId| text(&run(h, "pageprops", json!({"page": page.hex()}))["location_shown"]).to_string();
    assert_eq!((location(&mut h, cabinet), location(&mut h, between)), ("+CP1".to_string(), String::new()));
    let laid = Laid::of(&d, cabinet, GenKind::Report, Some(&o));
    let headings: Vec<&str> = laid.rows.iter().filter(|r| r.heading).map(|r| r.cells[0].as_str()).collect();
    assert!(headings.len() > 2 && headings.is_sorted() && headings.iter().all(|t| t.starts_with('-')), "{headings:?}");
    assert!(laid.sheets.len() < headings.len(), "short devices share a sheet");
    run(&mut h, "report", json!({"report": "Wire list", "group": {"field": "from_device", "new_sheet": true}}));
    let d = doc(&mut h);
    assert_eq!(sheets_of(&d, cabinet, Some(&reports(&d))), headings.len(), "each device on a sheet of its own");
}

/// The page, its export, the file a release writes and `wirelist` are one list: the report's columns, rows and order.
#[test]
fn the_page_its_export_and_the_release_have_the_reports_columns_and_rows() {
    use ecad_electrical::releases::release;
    let (_tmp, mut h, _) = demo("one-list");
    let page = report_page(&mut h, "Wire list");
    run(
        &mut h,
        "report",
        json!({
            "report": "Wire list",
            "columns": [{"field": "wire_number"}, {"field": "to", "heading": "Goes to"}, {"field": "cross_section"}],
            "filter": [{"field": "cross_section", "test": {"is": "0.50"}}],
            "sort": [{"field": "wire_number", "descending": true}]
        }),
    );
    let d = doc(&mut h);
    let o = reports(&d);
    let (name, exported) = release::page_table(&d, page, &o).unwrap();
    assert_eq!(name, "Wire list");
    let released = release::LISTS.iter().find(|s| s.id == "wires").and_then(|s| s.table(&d, &o)).unwrap();
    assert_eq!(released, exported);
    let shown = Laid::of(&d, page, GenKind::Report, Some(&o));
    assert_eq!(shown.cols.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Wire number", "Goes to", "Size"]);
    let numbers: Vec<String> = shown.rows.iter().map(|r| r.cells[0].clone()).collect();
    assert_eq!(numbers, exported.rows.iter().map(|r| r[0].text.clone()).collect::<Vec<_>>());
    assert!(numbers.len() > 3 && shown.rows.iter().all(|r| r.cells[2] == "0.5"), "a size is compared as a number: {numbers:?}");
    assert!(numbers.first() > numbers.last(), "{numbers:?}");
    let answered = run(&mut h, "wirelist", json!({"report": "Wire list", "limit": 100}));
    let answered: Vec<&str> = answered["rows"].as_array().unwrap().iter().map(|r| text(&r["wire_number"])).collect();
    assert_eq!(answered, numbers);
}

/// A report removed leaves its page, which says so; one ECAD ships is as shipped again.
#[test]
fn a_page_whose_report_is_gone_says_so() {
    let (_tmp, mut h, _) = demo("report-gone");
    run(&mut h, "report", json!({"name": "Loom 1"}));
    let page = report_page(&mut h, "Loom 1");
    assert_eq!(doc(&mut h).pages()[&page].title.to_string(), "Loom 1");
    run(&mut h, "reportremove", json!({"report": "Loom 1"}));
    let d = doc(&mut h);
    let laid = Laid::of(&d, page, GenKind::Report, Some(&reports(&d)));
    assert_eq!(laid.rows.len(), 1);
    assert_eq!(laid.rows[0].cells[0], "The report this page shows is no longer in the project.");
    run(&mut h, "report", json!({"report": "Wire list", "no_group": true, "sort": []}));
    assert_eq!(doc(&mut h).reports().len(), 1);
    run(&mut h, "reportremove", json!({"report": "Wire list"}));
    assert!(doc(&mut h).reports().is_empty());
}

/// The wires between cabinets are offered once there are any.
#[test]
fn wires_between_cabinets_are_offered_once_there_are_any() {
    let offered = |h: &mut H| {
        let d = doc(h);
        reports(&d).offered(&d).into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    let (_tmp, mut h) = two_cabinets("offered");
    let two = offered(&mut h);
    assert!(two.iter().any(|n| n == "Wires between cabinets"), "{two:?}");
    for d in ["-S01", "-S02", "-H01", "-H02"] {
        run(&mut h, "setlocation", json!({"device": d, "value": "+CP1"}));
    }
    let one = offered(&mut h);
    assert_eq!(one, two.into_iter().filter(|n| n != "Wires between cabinets").collect::<Vec<_>>(), "the others are always offered");
}

/// In a place, the wire types count the wires with both ends in it, and `wiretypes`, the export and the page have the same rows.
#[test]
fn the_wire_types_of_a_place_count_the_wires_with_both_ends_in_it() {
    let (_tmp, mut h) = two_cabinets("wire-types-place");
    run(&mut h, "report", json!({"name": "CP1 wire", "copy": "Wire types", "where": {"location": "+CP1"}}));
    let page = report_page(&mut h, "CP1 wire");
    let d = doc(&mut h);
    let o = reports(&d);
    let count = |rows: &[BTreeMap<String, String>]| rows.iter().filter_map(|r| r["Wires"].parse::<usize>().ok()).sum::<usize>();
    let listed = rows(&d, page, GenKind::Report);
    let inside = |w: &&ecad_electrical::reports::WireRow| [&w.from, &w.to].iter().all(|e| e.location.as_deref() == Some("+CP1"));
    let loose = |w: &&ecad_electrical::reports::WireRow| w.busbar.is_none() && d.cables_of(w.conductor).is_empty();
    let wires = o.wires();
    assert_eq!(count(&listed), wires.iter().copied().filter(loose).filter(inside).count());
    assert!(count(&listed) > 0 && count(&listed) < wires.iter().copied().filter(loose).count());
    let answered = run(&mut h, "wiretypes", json!({"report": "CP1 wire", "limit": 100}));
    let answered = answered["rows"].as_array().unwrap().clone();
    assert_eq!(answered.len(), listed.len());
    assert_eq!(answered.iter().map(|r| r["wire_ids"].as_array().unwrap().len()).sum::<usize>(), count(&listed));
    let (_, exported) = ecad_electrical::releases::release::page_table(&d, page, &o).unwrap();
    assert_eq!(
        exported.rows.iter().map(|r| r[0].text.clone()).collect::<Vec<_>>(),
        listed.iter().map(|r| r["Wire type"].clone()).collect::<Vec<_>>()
    );
}

/// Two cables between the terminals of two strips, their screens on the same two terminals: the wire list and the cable schedule have
/// each core and each screen, with its own ends (docs/user/cables.md, "Cables side by side").
#[test]
fn two_cables_side_by_side_have_all_their_rows() {
    let (_tmp, mut h, _) = demo("side-by-side");
    let h = &mut h;
    let drawing = PageId::parse(text(&run(h, "newpage", json!({"title": "Side by side"}))["page"])).unwrap();
    run(h, "openpage", json!({"page": drawing.hex()}));
    // Three terminals on each strip; the clamps that face the other strip.
    let mut clamps: Vec<Vec<[f64; 2]>> = Vec::new();
    for (tag, location, y, below) in [("X93", "+CP1", 200.0, true), ("X94", "+JB1", 100.0, false)] {
        let mut facing = Vec::new();
        for x in [100.0, 120.0, 160.0] {
            let before = doc(h);
            run(h, "place", json!({"symbol": "terminal_block", "at": [x, y], "tag": tag}));
            let d = doc(h);
            let new = d.connection_points().keys().filter(|t| !before.connection_points().contains_key(*t));
            let mut at: Vec<_> =
                new.filter_map(|t| ecad_model::connectivity::derive::connection_point_position(&d, drawing, *t)).map(|p| [p.x, p.y]).collect();
            at.sort_by(|a, b| a[1].total_cmp(&b[1]));
            facing.push(if below { at[0] } else { at[at.len() - 1] });
        }
        let d = doc(h);
        let strip = d.devices().iter().find(|(_, x)| x.tag_shown().is_some_and(|t| t.contains(tag))).unwrap().0.hex();
        run(h, "setprop", json!({"device": strip, "key": "location", "value": location}));
        clamps.push(facing);
    }
    let (top, foot) = (clamps[0].clone(), clamps[1].clone());
    for i in 0..3 {
        run(h, "wire", json!({"points": [top[i], foot[i]]}));
    }
    let (a, b) = (top[1], foot[1]);
    run(h, "wire", json!({"points": [a, [a[0], 180.0], [145.0, 180.0], [145.0, 120.0], [b[0], 120.0], b]}));
    for (tag, from, to) in [("-W93", 95, 125), ("-W94", 140, 165)] {
        let cable = run(h, "cablenew", json!({"tag": tag, "cores": "1"}))["cable"].clone();
        run(h, "cableedit", json!({"cable": cable, "set": {"shield": "overall"}}));
        run(h, "setprop", json!({"cable": cable, "key": "drain.SLD", "value": "yes"}));
        run(h, "cableslash", json!({"from": [from, 150], "to": [to, 150], "cable": cable}));
    }
    let list = page(h, "report");
    run(h, "report", json!({"page": list.hex(), "filter": [{"field": "cable", "test": {"contains": "W9"}}]}));
    let schedule = report_page(h, "Cable schedule");
    picture(h, drawing, "side-by-side-drawing.pdf");
    picture(h, list, "side-by-side-wire-list.pdf");
    picture(h, schedule, "side-by-side-cable-schedule.pdf");
    let d = doc(h);
    let rows_of = |page| rows(&d, page, GenKind::Report).into_iter().map(|r| format!("{r:?}")).collect::<Vec<_>>();
    let (wires, cables) = (rows_of(list), rows_of(schedule));
    for tag in ["W93", "W94"] {
        let named = |all: &[String]| all.iter().filter(|r| r.contains(tag) && r.contains("-X93") && r.contains("-X94")).cloned().collect::<Vec<_>>();
        assert_eq!((named(&wires).len(), named(&cables).len()), (2, 1), "{tag}: {wires:?} {cables:?}");
        assert_eq!(named(&wires).iter().filter(|r| r.contains("X93:2") && r.contains("X94:2")).count(), 1, "{tag}: {wires:?}");
    }
}
