//! The cable list and cable-type list pages on the demo (docs/user/reports.md, "Cables" and "Cable types"): the
//! columns and order the project chooses, a location named by its code and description, spare cores counted, long
//! text wrapped in its column, and a used length that sums what is known and says what is not.

use ecad_electrical::checks::{Kind, Object};
use ecad_electrical::pages::generated::{Laid, TRow};
use ecad_model::{GenKind, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// A new page of the ready-made list of the cable types.
fn types_page(h: &mut H) -> PageId {
    PageId::parse(run(h, "newpage", json!({"report": "Cable types"}))["page"].as_str().unwrap()).unwrap()
}

/// The demo's page of kind `kind`, made when it has none.
fn page(h: &mut H, kind: GenKind, word: &str) -> PageId {
    let d = doc(h);
    if let Some(p) = d.page_order().iter().find(|p| ecad_electrical::pages::generated::kind_of(&d, **p) == Some(kind)) {
        return *p;
    }
    let v = run(h, "newpage", json!({"generated": word}));
    let s = v["page"].as_str().unwrap();
    PageId(u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap())
}

/// The page's column names, laid rows, and (printed sheets, laid sheets).
fn laid(h: &mut H, page: PageId, kind: GenKind) -> (Vec<String>, Vec<TRow>, (usize, usize)) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let l = Laid::of(d, page, kind, Some(p.reports()));
        let printed = ecad_electrical::pages::generated::sheets_of(d, page, Some(p.reports()));
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows, (printed, l.sheets.len()))
    })
    .unwrap()
}

/// The index of the row whose cells hold `key`.
fn row_of(rows: &[TRow], key: &str) -> usize {
    rows.iter().position(|r| r.cells.iter().any(|c| c == key)).unwrap_or_else(|| panic!("a row with {key}"))
}

fn col(cols: &[String], name: &str) -> usize {
    cols.iter().position(|c| c == name).unwrap_or_else(|| panic!("{name} in {cols:?}"))
}

fn checks(h: &mut H) -> Vec<ecad_electrical::checks::Check> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.checks().rows().cloned().collect::<Vec<_>>()).unwrap()
}

#[test]
fn the_cable_lists_take_the_projects_columns_and_name_each_location() {
    let (_tmp, mut h, _) = demo("cable-list-columns");
    let cables = page(&mut h, GenKind::Cables, "cables");
    run(
        &mut h,
        "setdefault",
        json!({"key": "bom.cables.columns", "value": "tag, description, from_location, to_location, manufacturer, manufacturer_part_no, length"}),
    );
    let (cols, rows, _) = laid(&mut h, cables, GenKind::Cables);
    assert_eq!(cols, ["Tag", "Description", "From location", "To location", "Manufacturer", "Manufacturer Part No", "Length (m)"]);
    assert!(rows.iter().all(|r| r.cells.len() <= cols.len()), "no cell beyond the columns");
    // A location prints as its code and its description.
    run(&mut h, "designationedit", json!({"aspect": "location", "code": "+CP1", "description": "Control panel"}));
    run(&mut h, "designationedit", json!({"aspect": "location", "code": "+JB1", "description": "Junction box"}));
    let (cols, rows, _) = laid(&mut h, cables, GenKind::Cables);
    let w01 = &rows[row_of(&rows, "-W01")];
    let mut ends = [w01.cells[col(&cols, "From location")].clone(), w01.cells[col(&cols, "To location")].clone()];
    ends.sort();
    assert_eq!(ends, ["+CP1 - Control panel", "+JB1 - Junction box"]);
    // A cable not drawn yet names its planned locations the same way.
    run(&mut h, "cablenew", json!({"tag": "-W44", "from": {"location": "+CP1"}, "to": {"location": "+JB1"}}));
    let (cols, rows, _) = laid(&mut h, cables, GenKind::Cables);
    let w44 = &rows[row_of(&rows, "-W44")];
    assert_eq!(w44.cells[col(&cols, "From location")], "+CP1 - Control panel");
    assert_eq!(w44.cells[col(&cols, "To location")], "+JB1 - Junction box");

    // The cable type list is a report, whose columns are its own; a word neither list knows is refused.
    let types = types_page(&mut h);
    let columns: Vec<Value> =
        ["description", "manufacturer", "manufacturer_part_no", "used_length", "cables"].iter().map(|c| json!({"field": c})).collect();
    run(&mut h, "report", json!({"report": "Cable types", "columns": columns}));
    let (cols, _, _) = laid(&mut h, types, GenKind::Report);
    assert_eq!(cols, ["Description", "Manufacturer", "Manufacturer Part No", "Used length (m)", "Cables"]);
    let e = h.state_mut().cad.run("setdefault", json!({"key": "bom.cables.columns", "value": "tag, colour"})).unwrap_err().to_string();
    assert!(e.contains("tag, colour") || e.contains("bom.cables.columns"), "{e}");
    let e = h.state_mut().cad.run("report", json!({"report": "Cable types", "columns": [{"field": "from"}]})).unwrap_err().to_string();
    assert!(e.contains("`from`") && e.contains("used_length"), "it says which columns there are: {e}");
}

#[test]
fn spare_is_the_cores_not_used_and_blank_when_the_count_is_unknown() {
    let (_tmp, mut h, _) = demo("cable-list-spare");
    run(&mut h, "cablenew", json!({"tag": "-W40", "cores": "4G"}));
    run(&mut h, "cablenew", json!({"tag": "-W41"}));
    let cables = page(&mut h, GenKind::Cables, "cables");
    let (cols, rows, _) = laid(&mut h, cables, GenKind::Cables);
    let cell = |tag: &str, name: &str| rows[row_of(&rows, tag)].cells[col(&cols, name)].clone();
    // Four cores, none used: four spare.
    assert_eq!(cell("-W40", "Spare"), "4");
    // No core count: nothing to count from, so nothing printed (not a `?`).
    assert_eq!(cell("-W41", "Spare"), "");
    // -W01: its cores less the ones it uses.
    let n = |s: String| s.parse::<usize>().unwrap_or_else(|_| panic!("a number: {s:?}"));
    assert_eq!(n(cell("-W01", "Spare")), n(cell("-W01", "Cores")) - n(cell("-W01", "Used")));
}

#[test]
fn a_long_description_wraps_in_its_column_instead_of_being_cut() {
    let (_tmp, mut h, _) = demo("cable-list-wrap");
    // As long as a description may be (64 characters), wider than the column beside a supplier's two.
    let columns = "tag, type, description, manufacturer, manufacturer_part_no, supplier, supplier_part_no, cores, used, spare, from, to, length";
    run(&mut h, "setdefault", json!({"key": "bom.cables.columns", "value": columns}));
    let long = "Mains power cable, 3 cores with earth, 1.5 mm², 450/750 V, grey";
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"description": long}}));
    let cables = page(&mut h, GenKind::Cables, "cables");
    let (cols, rows, (printed, laid_on)) = laid(&mut h, cables, GenKind::Cables);
    let d = col(&cols, "Description");
    let at = row_of(&rows, "-W01");
    // The cable's row and the rows that carry it on hold the whole text, a line each, in its column only.
    let mut lines = vec![rows[at].cells[d].clone()];
    let mut i = at;
    while rows[i].marks.continues {
        i += 1;
        assert!(rows[i].cells.iter().enumerate().all(|(c, s)| c == d || s.is_empty()), "only the wrapped column carries on: {:?}", rows[i].cells);
        lines.push(rows[i].cells[d].clone());
    }
    assert!(lines.len() > 1, "the description wraps: {lines:?}");
    assert_eq!(lines.join(" "), long, "nothing is cut");
    assert!(lines.iter().all(|l| !l.contains('…')));
    assert_eq!(printed, laid_on, "the printed sheet count is the laid one");
}

#[test]
fn the_used_length_sums_the_known_lengths_and_says_how_many_have_none() {
    let (_tmp, mut h, _) = demo("cable-types-partial");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}}));
    run(&mut h, "cablenew", json!({"tag": "-W42", "cable_type": "H07RN-F 4G1.5"}));
    let types = types_page(&mut h);
    let (cols, rows, _) = laid(&mut h, types, GenKind::Report);
    let used = |rows: &[TRow]| rows[row_of(rows, "H07RN-F 4G1.5")].cells[col(&cols, "Used length (m)")].clone();
    assert_eq!(used(&rows), "12 + 1 without length");
    // The cable with no length is a Checks row of its own; the one with a length is not.
    let d = doc(&mut h);
    let (w01, w42) = (d.cables_tagged("-W01")[0], d.cables_tagged("-W42")[0]);
    let no_length = |h: &mut H| -> Vec<Object> { checks(h).into_iter().filter(|c| c.kind == Kind::CableNoLength).map(|c| c.object).collect() };
    let rows_now = no_length(&mut h);
    assert!(rows_now.contains(&Object::Cable(w42)) && !rows_now.contains(&Object::Cable(w01)), "{rows_now:?}");
    // Given a length, the sum is whole and the row leaves Checks.
    run(&mut h, "cableedit", json!({"cable": "-W42", "set": {"length": 3}}));
    let (_, rows, _) = laid(&mut h, types, GenKind::Report);
    assert_eq!(used(&rows), "15");
    assert!(!no_length(&mut h).contains(&Object::Cable(w42)));
}

/// In a place, the types of the cables with an end in it, wherever the other end is; the page, its export and what it says it
/// covers agree.
#[test]
fn the_cable_types_of_a_place_are_of_the_cables_with_an_end_in_it() {
    let (_tmp, mut h, _) = demo("cable-types-place");
    run(&mut h, "designationadd", json!({"aspect": "location", "code": "+CP8", "description": ""}));
    run(
        &mut h,
        "cablenew",
        json!({"tag": "-W50", "cable_type": "H07RN-F 3G1.5", "length": 4, "from": {"location": "+CP1"}, "to": {"location": "+CP8"}}),
    );
    run(&mut h, "cablenew", json!({"tag": "-W51", "length": 7, "from": {"location": "+CP8"}, "to": {"location": "+CP8"}}));
    let made = |h: &mut H, place: &str| {
        let new = json!({"new_report": {"copy": "Cable types", "where": {"location": place}}});
        PageId::parse(run(h, "newpage", new)["page"].as_str().unwrap()).unwrap()
    };
    let (cp1, cp8) = (made(&mut h, "+CP1"), made(&mut h, "+CP8"));
    let types = |h: &mut H, page| {
        let (cols, rows, _) = laid(h, page, GenKind::Report);
        rows.iter().map(|r| (r.cells[col(&cols, "Cable type")].clone(), r.cells[col(&cols, "Used length (m)")].clone())).collect::<Vec<_>>()
    };
    let of = |ty: &str, length: &str| (ty.to_string(), length.to_string());
    assert_eq!(types(&mut h, cp1), [of("H07RN-F 3G1.5", "4"), of("H07RN-F 4G1.5", "1 without length")]);
    assert_eq!(types(&mut h, cp8), [of("H07RN-F 3G1.5", "4"), of("(no type)", "7")], "a cable between two places is on both");
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let covers = ecad_electrical::pages::generated::covers(&d, cp8, Some(&o)).unwrap();
    assert!(covers.contains("+CP8 and all in it") && covers.contains("2 of 3 cable types"), "{covers}");
    let (name, table) = ecad_electrical::releases::release::page_table(&d, cp8, &o).unwrap();
    assert_eq!((name.as_ref(), table.rows.len(), table.heading(4)), ("Cable types +CP8", 2, "Used length (m)"));
    // What has no type is under a heading of its own, last, and is blank to a filter.
    let page = cp8.hex();
    run(&mut h, "report", json!({"page": page, "group": {"field": "type"}, "filter": [{"field": "type", "test": "is_blank"}]}));
    let (_, rows, _) = laid(&mut h, cp8, GenKind::Report);
    assert!(rows.len() == 2 && rows[0].heading && rows[0].cells[0] == "(no type)", "{rows:?}");
    // The wires between cabinets are of a wire list alone.
    let refused = h.state_mut().cad.run("report", json!({"page": page, "where": "between_cabinets"}));
    assert!(refused.unwrap_err().to_string().contains("Only a list of wires"));
}
