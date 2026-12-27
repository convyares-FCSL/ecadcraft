//! The report pages as they print, on the demo (docs/user/reports.md, "Report pages in the book"): one BOM row for one
//! part, what has no part at the BOM's end, a ruled cable list, and which sheet of the report each sheet is.

use ecad_canvas::doc::EntityKind;
use ecad_electrical::checks::Kind;
use ecad_electrical::pages::generated::{Laid, TRow, kind_of, sheets_of};
use ecad_electrical::reports::Group;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{Document, GenKind, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn reports(d: &Document) -> ReportModels {
    ReportModels::build_with(d, &ecad_engine::styles::draw::LOOK)
}

fn page_of(d: &Document, kind: GenKind) -> PageId {
    *d.page_order().iter().find(|p| kind_of(d, **p) == Some(kind)).expect("the report's page")
}

/// A contactor described as `what`, bought as `part` of `manufacturer`.
fn contactor(h: &mut H, x: f64, what: &str, manufacturer: &str, part: &str) -> String {
    let c = run(h, "place", json!({"symbol": "coil", "at": [x, 60]}))["device"].as_str().unwrap().to_string();
    run(h, "setprop", json!({"device": c, "key": "description", "value": what}));
    run(h, "setlocation", json!({"device": c, "value": "+CP1"}));
    run(h, "partset", json!({"device": c, "manufacturer": manufacturer, "manufacturer_part_no": part}));
    c
}

#[test]
fn one_part_is_one_bom_row_in_upper_or_lower_case() {
    let (_tmp, mut h, _) = demo("bom-one-part");
    let lower = contactor(&mut h, 40.0, "Fan contactor", "generic", "zz-9");
    let fan = contactor(&mut h, 70.0, "Fan contactor", "Generic", "ZZ-9");
    let conveyor = contactor(&mut h, 100.0, "Conveyor contactor", "Generic", " ZZ-9 ");
    let other = contactor(&mut h, 130.0, "Fan contactor", "Other", "ZZ-9");
    // A strip's end stop bought as the same part is one more of it.
    let strip = doc(&mut h).components_tagged("-X01")[0].hex();
    run(&mut h, "setlocation", json!({"device": strip, "value": "+CP1"}));
    run(&mut h, "accessory", json!({"strip": strip, "at": "end", "items": ["end_stop"]}));
    run(&mut h, "strippart", json!({"strip": strip, "item": "end_stop", "manufacturer": "Generic", "manufacturer_part_no": "ZZ-9"}));
    let d = doc(&mut h);
    let o = reports(&d);
    for group in [Group::Location, Group::Part] {
        let same = |r: &ecad_electrical::reports::BomRow| r.manufacturer_part_no.as_deref().is_some_and(|p| p.trim().eq_ignore_ascii_case("zz-9"));
        let rows: Vec<_> = o.bom(group).into_iter().filter(same).collect();
        let hexes = |r: &ecad_electrical::reports::BomRow| r.devices.iter().map(|c| c.hex()).collect::<Vec<_>>();
        assert_eq!(rows.len(), 2, "one row for each manufacturer's part: {rows:?}");
        let shared = rows.iter().find(|r| r.manufacturer.as_deref() != Some("Other")).unwrap();
        assert!([&fan, &conveyor, &strip, &lower].iter().all(|c| hexes(shared).contains(c)) && !hexes(shared).contains(&other), "{shared:?}");
        assert_eq!(
            (shared.manufacturer.as_deref(), shared.manufacturer_part_no.as_deref()),
            (Some("Generic"), Some("ZZ-9")),
            "as most of its lines spell it"
        );
        assert!(shared.qty > rows.iter().find(|r| r.manufacturer.as_deref() == Some("Other")).unwrap().qty, "the quantities add up");
        assert_eq!(o.bom(group).len(), o.bom_count(group), "the count is the rows listed");
    }
}

#[test]
fn a_row_says_what_a_device_is_for_only_when_all_its_devices_say_it() {
    let (_tmp, mut h, _) = demo("bom-described");
    let fan = contactor(&mut h, 40.0, "Fan contactor", "Generic", "ZZ-9");
    let second = contactor(&mut h, 70.0, "Fan contactor", "Generic", "zz-9");
    // The description its row shows in each BOM, as the window and the CSV print it.
    let shown = |h: &mut H| {
        let d = doc(h);
        let o = reports(&d);
        let mut said = Vec::new();
        for (group, csv) in [(Group::Location, false), (Group::Location, true), (Group::Part, false)] {
            let t = o.bom_table_with(group, ecad_electrical::reports::BomView::of(&d), csv);
            let at = |n: &str| t.headers.iter().position(|x| *x == n).unwrap();
            let row = t.rows.iter().find(|r| r[at("Manufacturer Part No")].text.eq_ignore_ascii_case("zz-9")).unwrap();
            assert!(row[at("Description")].flag.is_none());
            said.push(row[at("Description")].text.clone());
        }
        said.dedup();
        assert_eq!(said.len(), 1, "every BOM says the same: {said:?}");
        said.remove(0)
    };
    assert_eq!(shown(&mut h), "Fan contactor");
    run(&mut h, "setprop", json!({"device": second, "key": "description", "value": "Conveyor contactor"}));
    assert_eq!(shown(&mut h), "", "it is not two fan contactors");
    run(&mut h, "partset", json!({"device": fan, "description": "Contactor 9 A"}));
    assert_eq!(shown(&mut h), "Contactor 9 A", "the part's own words");
}

#[test]
fn an_items_function_is_typed_and_shown_with_the_devices() {
    let (_tmp, mut h, _) = demo("item-function");
    let item = run(&mut h, "bomitem", json!({"description": "Cable ties", "manufacturer_part_no": "TIE-100", "function": "=PACK"}))["item"].clone();
    let shown = |h: &mut H| {
        let d = doc(h);
        let o = reports(&d);
        let t = o.bom_table_with(Group::Part, ecad_electrical::reports::BomView::of(&d), true);
        let at = |n: &str| t.headers.iter().position(|x| *x == n).unwrap();
        let row = t.rows.iter().find(|r| r[at("Manufacturer Part No")].text == "TIE-100").unwrap();
        let page = o.parts_by(&d, ecad_electrical::reports::kept::Split::Function);
        let group = page.into_iter().find(|(_, r)| r.manufacturer_part_no.as_deref() == Some("TIE-100")).unwrap().0;
        // The project's own kept models follow each edit as a fresh build does.
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let kept = p.configure(&mut t.cad.session, |p| p.reports().parts_by(&d, ecad_electrical::reports::kept::Split::Function)).unwrap();
        assert_eq!(kept, o.parts_by(&d, ecad_electrical::reports::kept::Split::Function));
        (row[at("Function")].text.clone(), group)
    };
    assert_eq!(shown(&mut h), ("=PACK".into(), Some("=PACK".into())));
    // It is the list's entry, so it follows a rename; and it is cleared like any field.
    run(&mut h, "designationedit", json!({"aspect": "function", "code": "=PACK", "to": "=PACKING"}));
    assert_eq!(shown(&mut h), ("=PACKING".into(), Some("=PACKING".into())));
    run(&mut h, "bomitem", json!({"item": item, "set": {"function": null}}));
    assert_eq!(shown(&mut h), (String::new(), None));
}

#[test]
fn the_bom_page_ends_with_what_has_no_part() {
    let (_tmp, mut h, _) = demo("bom-no-part");
    for form in ["list", "ruled"] {
        run(&mut h, "report", json!({"report": "Parts list", "form": form}));
        let d = doc(&mut h);
        let o = reports(&d);
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let laid = Laid::of(&d, page, GenKind::Report, Some(&o));
        let last = laid.rows.iter().rposition(|r| r.heading).unwrap();
        assert_eq!(laid.rows[last].cells[0], "No part chosen", "{form}");
        let under: Vec<&TRow> = laid.rows[last + 1..].iter().filter(|r| !r.marks.header).collect();
        let checks = ecad_engine::checks::all(&d, 1e-6).iter().filter(|c| c.kind == Kind::NoPart).count();
        assert!(checks > 0 && under.len() == checks, "{form}: the same as Checks lists");
        assert!(under.iter().all(|r| r.cells.iter().all(|c| c != "?")), "{form}: nothing to order, so no gap in an order");
        assert_eq!(laid.sheets.len(), sheets_of(&d, page, Some(&o)), "{form}: the sheets counted are the sheets drawn");
    }
}

#[test]
fn a_cable_list_is_ruled_and_each_sheet_says_which_it_is() {
    let (_tmp, mut h, _) = demo("cables-ruled");
    run(&mut h, "newpage", json!({"report": "Cable schedule"}));
    let sheets = |h: &mut H| {
        let d = doc(h);
        let o = reports(&d);
        let page = page_of(&d, GenKind::Report);
        let n = sheets_of(&d, page, Some(&o));
        let laid = Laid::of(&d, page, GenKind::Report, Some(&o));
        assert_eq!(laid.sheets.len(), n, "the sheets counted are the sheets drawn");
        assert!(laid.rows.iter().all(|r| r.marks.ruled) && laid.rows[0].marks.header);
        let texts: Vec<String> = ecad_engine::pages::generated::parts_of(&d, page, Some(&o))
            .into_iter()
            .filter_map(|p| match p.kind {
                EntityKind::Text(t) => Some(t.value),
                _ => None,
            })
            .collect();
        let headed = texts.iter().filter(|t| **t == laid.cols[0].0).count();
        assert!(headed >= n, "every sheet has its header row: {headed} of {n}");
        (n, texts.into_iter().filter(|t| t.starts_with("Sheet ") && t.contains(" of ")).collect::<Vec<_>>())
    };
    let (n, marks) = sheets(&mut h);
    assert!(n == 1 && marks.is_empty(), "a report of one sheet is not marked: {marks:?}");
    for i in 0..60 {
        run(
            &mut h,
            "cablenew",
            json!({"tag": format!("-W{}", 200 + i), "cable_type": "H07RN-F 4G1.5", "from": {"location": "+CP1"}, "to": {"location": "+FIELD"}}),
        );
    }
    let (n, marks) = sheets(&mut h);
    assert!(n > 1);
    assert_eq!(marks, (1..=n).map(|i| format!("Sheet {i} of {n}")).collect::<Vec<_>>());
}
