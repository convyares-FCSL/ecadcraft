//! A BOM lists what is bought (docs/user/reports.md, "What the BOM lists"), on the demo: a device, connector half,
//! enclosure, rail, trunking run or busbar with no part has no row to order: it is named at the page's end and is a Checks row instead; a device's row
//! reads its part's own description; the ruled page's columns are the project's list, in its order; a strip's jumper
//! bars count the bars bought, not the links.

use ecad_electrical::checks::{Fix, Kind, Object};
use ecad_electrical::pages::generated::TRow;
use ecad_electrical::reports::Owner;
use serde_json::{Value, json};

use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The ruled BOM page's laid rows and column names.
fn laid(h: &mut H) -> (Vec<String>, Vec<TRow>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let l = ecad_electrical::pages::generated::Laid::of(d, page, ecad_model::GenKind::Report, Some(p.reports()));
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows)
    })
    .unwrap()
}

/// The part rows (ruled, not a header): what is bought, above what has no part.
fn part_rows(rows: &[TRow]) -> Vec<&TRow> {
    ruled(rows.split(no_part).next().unwrap_or_default())
}

/// The rows of what has no part, at the page's end.
fn unbought_rows(rows: &[TRow]) -> Vec<&TRow> {
    ruled(rows.split(no_part).nth(1).unwrap_or_default())
}

fn no_part(r: &TRow) -> bool {
    r.heading && r.cells.first().is_some_and(|c| c == "No part chosen")
}

fn ruled(rows: &[TRow]) -> Vec<&TRow> {
    rows.iter().filter(|r| r.marks.ruled && !r.marks.header && r.cells.iter().any(|c| !c.is_empty())).collect()
}

fn checks(h: &mut H) -> Vec<ecad_electrical::checks::Check> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.checks().rows().cloned().collect::<Vec<_>>()).unwrap()
}

fn device(h: &mut H, tag: &str) -> ecad_model::DeviceId {
    crate::pages::project_panel::doc(h).components_tagged(tag)[0]
}

#[test]
fn a_device_with_no_part_is_a_checks_row_and_not_a_bom_row() {
    let (_tmp, mut h, _) = demo("bom-bought");
    run(&mut h, "report", json!({"report": "Parts list", "form": "ruled"}));
    let s01 = device(&mut h, "-S01");
    let (cols, rows) = laid(&mut h);
    let col = |n: &str| cols.iter().position(|c| c == n).unwrap();
    let parts = part_rows(&rows);
    let tag_of = |r: &TRow| r.cells[col("Tags")].clone();
    assert!(!parts.iter().any(|r| tag_of(r) == "-S01"), "-S01 has no part: no BOM row");
    assert!(unbought_rows(&rows).iter().any(|r| tag_of(r) == "-S01"), "the page names it at its end");
    for r in &parts {
        let (manufacturer, number) = (&r.cells[col("Manufacturer")], &r.cells[col("Manufacturer Part No")]);
        assert!(manufacturer != "?" || number != "?", "every row names something bought: {:?}", r.cells);
    }
    // Checks names it, with a way to choose its part.
    let row = checks(&mut h).into_iter().find(|c| c.kind == Kind::NoPart && c.object == Object::Device(s01)).expect("a no-part row for -S01");
    assert_eq!(row.fix, Some(Fix::ChoosePart(Owner::Device(s01))));

    // Given a part with a description of its own, -S01 has a row, and it reads the part's words, not its function.
    run(
        &mut h,
        "partset",
        json!({"device": s01.hex(), "manufacturer": "Generic", "manufacturer_part_no": "PB-22-NO", "description": "Pushbutton, 22 mm, 1 NO"}),
    );
    let (cols, rows) = laid(&mut h);
    let col = |n: &str| cols.iter().position(|c| c == n).unwrap();
    let parts = part_rows(&rows);
    let s = parts.iter().find(|r| tag_of(r) == "-S01").expect("-S01's row once it has a part");
    assert_eq!(s.cells[col("Description")], "Pushbutton, 22 mm, 1 NO");
    assert!(!unbought_rows(&rows).iter().any(|r| tag_of(r) == "-S01"), "and it leaves the page's end");
    assert!(!checks(&mut h).iter().any(|c| c.kind == Kind::NoPart && c.object == Object::Device(s01)), "the row leaves Checks");
}

#[test]
fn the_ruled_bom_page_takes_the_projects_columns_in_its_order() {
    let (_tmp, mut h, _) = demo("bom-columns");
    run(&mut h, "report", json!({"report": "Parts list", "form": "ruled"}));
    run(
        &mut h,
        "report",
        json!({"report": "Parts list", "columns": [{"field": "tags"}, {"field": "description"}, {"field": "manufacturer"}, {"field": "manufacturer_part_no"}, {"field": "supplier_part_no"}, {"field": "qty"}]}),
    );
    let (cols, rows) = laid(&mut h);
    assert_eq!(cols, ["Tags", "Description", "Manufacturer", "Manufacturer Part No", "Supplier Part No", "Qty"]);
    assert!(part_rows(&rows).iter().all(|r| r.cells.len() <= cols.len()), "no cell beyond the columns");
    // Another order, and a word the list does not know is refused.
    run(&mut h, "report", json!({"report": "Parts list", "columns": [{"field": "qty"}, {"field": "tags"}, {"field": "description"}]}));
    assert_eq!(laid(&mut h).0, ["Qty", "Tags", "Description"]);
    let e = h
        .state_mut()
        .cad
        .run("report", json!({"report": "Parts list", "columns": [{"field": "tags"}, {"field": "colour"}]}))
        .unwrap_err()
        .to_string();
    assert!(e.contains("colour") && e.contains("manufacturer_part_no"), "the word, and the columns there are: {e}");
}

#[test]
fn jumper_links_that_meet_are_bought_as_whole_bars() {
    let (_tmp, mut h, _) = demo("bom-bars");
    let x02 = device(&mut h, "-X02").hex();
    run(&mut h, "strip", json!({"strip": x02, "offer": "24"}));
    run(
        &mut h,
        "strippart",
        json!({"strip": x02, "item": "jumper_bar", "manufacturer_part_no": "JB-10", "manufacturer": "Generic", "description": "Jumper bar, 10-way"}),
    );
    // Nineteen links, 1-2 to 19-20, on one level: one run of 20 positions, two 10-way bars.
    for n in 1..20 {
        run(&mut h, "jumperbar", json!({"strip": x02, "positions": format!("{n}-{}", n + 1)}));
    }
    let bom = run(&mut h, "bom", json!({"limit": 500})).to_string();
    let rows: Value = serde_json::from_str(&bom).unwrap();
    let qty = rows["rows"]
        .as_array()
        .and_then(|a| a.iter().find(|r| r.to_string().contains("JB-10")))
        .map(|r| r["qty"].clone())
        .unwrap_or_else(|| panic!("a jumper bar row in {bom}"));
    assert!(qty == json!(2) || qty == json!("2"), "20 positions joined end to end are 2 bars of 10, not 19 links: {qty}");
}

#[test]
fn a_panel_item_with_no_part_is_a_checks_row_and_not_a_bom_row() {
    let (_tmp, mut h, _) = demo("bom-panel-bought");
    run(&mut h, "report", json!({"report": "Parts list", "form": "ruled"}));
    let (enc, rail) = {
        let d = crate::pages::project_panel::doc(&mut h);
        let enc = *d.enclosures().keys().next().expect("+CP1's enclosure");
        let rail = d.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, _)| *id).expect("the demo's rail");
        (enc, rail)
    };
    let described = |h: &mut H, words: &str| {
        let (cols, rows) = laid(h);
        let col = cols.iter().position(|c| c == "Description").unwrap();
        part_rows(&rows).iter().any(|r| r.cells[col].starts_with(words))
    };
    assert!(!described(&mut h, "DIN rail"), "the demo's rail has no part: no BOM row");
    assert!(!described(&mut h, "Enclosure"), "the demo's enclosure has no part: no BOM row");
    let no_part = |h: &mut H, o: Object| checks(h).into_iter().find(|c| c.kind == Kind::NoPart && c.object == o);
    let row = no_part(&mut h, Object::PanelItem(rail)).expect("a no-part row for the rail");
    assert_eq!(row.fix, Some(Fix::ChoosePart(Owner::PanelItem(rail))));
    assert!(row.page.is_some(), "the row goes to the enclosure's panel page");
    let row = no_part(&mut h, Object::Enclosure(enc)).expect("a no-part row for the enclosure");
    assert_eq!(row.fix, Some(Fix::ChoosePart(Owner::Enclosure(enc))));

    // Given a part, the rail is on the BOM and leaves Checks.
    run(&mut h, "rail", json!({"item": rail.hex(), "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic"}));
    assert!(described(&mut h, "DIN rail"), "the rail's row once it has a part");
    assert!(no_part(&mut h, Object::PanelItem(rail)).is_none(), "the rail leaves Checks");
    assert!(no_part(&mut h, Object::Enclosure(enc)).is_some(), "the enclosure, still with no part, stays");
}

#[test]
fn a_catalogue_description_longer_than_a_part_number_is_kept_whole() {
    let (_tmp, mut h, _) = demo("bom-long-description");
    // Longer than a part number may be (64), as a catalogue's descriptions are.
    let long = |what: &str| format!("{what}, {}", "screw terminal, grey, rated 800 V 24 A, for 35 mm rail, ".repeat(3)).trim_end().to_string();
    let (main, extra, strip, item) = (long("Contactor"), long("Auxiliary block"), long("Jumper bar"), long("Cable ties"));
    let x02 = device(&mut h, "-X02").hex();
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "description": main}));
    let k = device(&mut h, "-K01").hex();
    run(&mut h, "partline", json!({"device": k, "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": extra}}));
    run(
        &mut h,
        "strippart",
        json!({"strip": x02, "item": "jumper_bar", "manufacturer_part_no": "JB-10", "manufacturer": "Generic", "description": strip}),
    );
    run(&mut h, "jumperbar", json!({"strip": x02, "positions": "1-2"}));
    run(&mut h, "bomitem", json!({"qty": 2, "manufacturer_part_no": "TIE-100", "manufacturer": "Generic", "description": item}));
    let bom = run(&mut h, "bom", json!({"limit": 500}));
    let printed: Vec<&str> = bom["rows"].as_array().unwrap().iter().filter_map(|r| r["description"].as_str()).collect();
    for want in [&main, &extra, &strip, &item] {
        assert!(want.chars().count() > 64);
        assert!(printed.contains(&want.as_str()), "{want:?} whole on the BOM: {printed:#?}");
    }
    // Past the limit is refused, never cut.
    let e = h.state_mut().cad.run("partset", json!({"device": "-K01", "description": "x".repeat(256)})).unwrap_err().to_string();
    assert!(e.contains("255"), "{e}");
}
