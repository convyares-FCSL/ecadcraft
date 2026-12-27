//! The cable-type and fuse lists, revision dates and a cover drawn on, on the demo (docs/user/reports.md, "Cable types"
//! and "Fuses"; docs/user/pages.md, "The cover"): what each list holds, what a fuse supplies typed or worked out (and
//! marked so), a revision's checked date, and that a cover keeps what is drawn on it while a report page refuses it.

use ecad_electrical::pages::generated::{Laid, TRow};
use ecad_model::{DeviceId, GenKind, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(id, p).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

fn page(h: &mut H, params: Value) -> PageId {
    let p = PageId(id(&run(h, "newpage", params).unwrap(), "page"));
    h.state_mut().show_page(p).unwrap();
    h.run_steps(2);
    p
}

/// Report page `page`'s column names and laid rows.
fn laid(h: &mut H, page: PageId, kind: GenKind) -> (Vec<String>, Vec<TRow>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let l = Laid::of(p.ledger.document(), page, kind, Some(p.reports()));
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows)
    })
    .unwrap()
}

/// The cell of column `col` in the row whose cells hold `key`.
fn cell(cols: &[String], rows: &[TRow], key: &str, col: &str) -> String {
    let at = cols.iter().position(|c| c == col).unwrap_or_else(|| panic!("{col} in {cols:?}"));
    let row = rows.iter().find(|r| r.cells.iter().any(|c| c == key)).unwrap_or_else(|| panic!("a row with {key}"));
    row.cells[at].clone()
}

#[test]
fn the_cable_type_list_counts_the_demo_cable_by_its_type() {
    let (_tmp, mut h, _) = demo("lists-types");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}})).unwrap();
    let rows = ecad_electrical::reports::cable_types::rows(&doc(&mut h), doc(&mut h).cables().keys().copied());
    let typed = rows.iter().find(|r| r.cable_type.is_some()).expect("-W01's type has a row");
    assert_eq!(typed.cables.len(), 1);
    assert!(typed.length > 11.0 && typed.without_length == 0, "its typed length is summed: {typed:?}");
}

#[test]
fn the_cable_type_page_names_each_type_and_counts_a_cable_with_no_length() {
    let (_tmp, mut h, _) = demo("lists-type-names");
    run(&mut h, "setstyle", json!({"catalogue": "cable", "name": "H07RN-F 4G1.5", "fields": {"description": "Rubber flex, 4 core"}})).unwrap();
    let p = page(&mut h, json!({"report": "Cable types"}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    // The type by its name and description, never its stored id.
    assert_eq!(cell(&cols, &rows, "H07RN-F 4G1.5", "Description"), "Rubber flex, 4 core");
    // -W01 has no typed length: it is counted as without one, never summed as 0.
    assert_eq!(cell(&cols, &rows, "H07RN-F 4G1.5", "Used length (m)"), "1 without length");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}})).unwrap();
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    assert_eq!(cell(&cols, &rows, "H07RN-F 4G1.5", "Used length (m)"), "12");
}

#[test]
fn a_fuse_says_what_it_supplies_typed_or_marked_as_worked_out() {
    let (_tmp, mut h, _) = demo("lists-fuses");
    page(&mut h, json!({"title": "Fuses drawn"}));
    let bank = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap(), "device"));
    run(&mut h, "setprop", json!({"device": bank.hex(), "key": "serves.1", "value": "Control circuit"})).unwrap();
    let rows = ecad_electrical::reports::fuses::rows(&doc(&mut h));
    let mine: Vec<_> = rows.iter().filter(|r| r.device == bank).collect();
    assert_eq!(mine.len(), 4, "one row per output");
    assert!(mine[0].supplies == "Control circuit" && !mine[0].derived, "{:?}", mine[0]);
    // An output with nothing typed is never shown as typed text.
    assert!(mine[1..].iter().all(|r| r.supplies.is_empty() || (r.derived && r.supplies.starts_with("(feeds"))), "{mine:?}");
    // An output the bank lacks is refused; nothing written.
    assert!(run(&mut h, "setprop", json!({"device": bank.hex(), "key": "serves.9", "value": "x"})).is_err());
}

/// Where terminal `label` of starter symbol `key` placed at `at` (no rotation) sits on the page.
fn pin(key: &str, label: &str, at: [f64; 2]) -> [f64; 2] {
    let s = ecad_electrical::symbols::catalogue::by_key(key).unwrap();
    let t = s.definition().unwrap().connection_points.iter().find(|t| t.key == label).unwrap_or_else(|| panic!("{key} {label}"));
    [at[0] + t.at.x, at[1] + t.at.y]
}

#[test]
fn a_fuse_with_nothing_typed_names_the_loads_wired_after_it() {
    let (_tmp, mut h, _) = demo("lists-fuses-fed");
    page(&mut h, json!({"title": "Fuses wired"}));
    let bank = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap(), "device"));
    run(&mut h, "place", json!({"symbol": "lamp", "at": [200, 120], "tag": "H20"})).unwrap();
    let fuse = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fuse", "at": [300, 200], "tag": "F21"})).unwrap(), "device"));
    run(&mut h, "place", json!({"symbol": "lamp", "at": [300, 120], "tag": "H21"})).unwrap();
    // Output 2 of -F20 to -H20, and -F21's load side to -H21; nothing typed on either.
    let (from, to) = (pin("fusebank4", "2", [100.0, 200.0]), pin("lamp", "X1", [200.0, 120.0]));
    run(&mut h, "wire", json!({"points": [from, [from[0], 160.0], [to[0], 160.0], to]})).unwrap();
    let (from, to) = (pin("fuse", "2", [300.0, 200.0]), pin("lamp", "X1", [300.0, 120.0]));
    run(&mut h, "wire", json!({"points": [from, to]})).unwrap();
    let rows = ecad_electrical::reports::fuses::rows(&doc(&mut h));
    let two = rows.iter().find(|r| r.device == bank && r.fuse.ends_with(":2")).expect("-F20:2");
    assert!(two.derived && two.supplies.contains("-H20"), "{two:?}");
    let one = rows.iter().find(|r| r.device == fuse).expect("-F21");
    assert!(one.derived && one.supplies.contains("-H21"), "{one:?}");
}

#[test]
fn a_single_fuse_says_what_it_supplies_by_serves_never_by_its_description() {
    let (_tmp, mut h, _) = demo("lists-fuse-serves");
    page(&mut h, json!({"title": "Fuse typed"}));
    let fuse = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fuse", "at": [300, 200], "tag": "F22"})).unwrap(), "device"));
    run(&mut h, "setprop", json!({"device": fuse.hex(), "key": "description", "value": "Glass fuse"})).unwrap();
    let row = |h: &mut H| ecad_electrical::reports::fuses::rows(&doc(h)).into_iter().find(|r| r.device == fuse).expect("-F22");
    assert!(row(&mut h).supplies != "Glass fuse", "a description is what the fuse is, not what it supplies");
    run(&mut h, "setprop", json!({"device": fuse.hex(), "key": "serves", "value": "Panel lights"})).unwrap();
    let typed = row(&mut h);
    assert!(typed.supplies == "Panel lights" && !typed.derived, "{typed:?}");
    run(&mut h, "setprop", json!({"device": fuse.hex(), "key": "serves", "value": ""})).unwrap();
    assert!(row(&mut h).supplies != "Panel lights", "an empty value clears it");
}

#[test]
fn the_fuse_page_describes_each_output_in_a_description_column() {
    let (_tmp, mut h, _) = demo("lists-fuse-page");
    page(&mut h, json!({"title": "Fuses drawn"}));
    let bank = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap(), "device"));
    run(&mut h, "setprop", json!({"device": bank.hex(), "key": "serves.1", "value": "PLC supply"})).unwrap();
    let p = page(&mut h, json!({"report": "Fuses"}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    // A drawing pack's fuse list calls what an output supplies its description.
    assert_eq!(cell(&cols, &rows, "-F20:1", "Description"), "PLC supply");
}

/// In a place, the fuses of the devices there and under it; the first column numbers the rows as listed, whatever their order,
/// and the export has the page's rows.
#[test]
fn the_fuses_of_a_place_are_numbered_in_the_order_listed() {
    let (_tmp, mut h, _) = demo("lists-fuse-place");
    page(&mut h, json!({"title": "Fuses placed"}));
    for (x, tag, at) in [(100, "F31", "+CP1"), (150, "F32", "+CP1"), (200, "F33", "+FIELD")] {
        run(&mut h, "place", json!({"symbol": "fuse", "at": [x, 200], "tag": tag})).unwrap();
        run(&mut h, "setlocation", json!({"device": format!("-{tag}"), "value": at})).unwrap();
        run(&mut h, "setprop", json!({"device": format!("-{tag}"), "key": "serves", "value": format!("Load {tag}")})).unwrap();
    }
    let columns = json!([{"field": "item"}, {"field": "fuse"}, {"field": "description"}]);
    let sort = json!([{"field": "description", "descending": true}]);
    let filter = json!([{"field": "description", "test": {"contains": "Load"}}]);
    let new = json!({"copy": "Fuses", "where": {"location": "+CP1"}, "columns": columns, "sort": sort, "filter": filter});
    let p = page(&mut h, json!({"new_report": new}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    assert_eq!(cols, ["Item", "Fuse", "Description"]);
    let cells: Vec<Vec<String>> = rows.into_iter().map(|r| r.cells).collect();
    assert_eq!(cells, [["1", "-F32", "Load F32"], ["2", "-F31", "Load F31"]]);
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let (_, exported) = ecad_electrical::releases::release::page_table(&d, p, &o).unwrap();
    assert_eq!(exported.rows.iter().map(|r| r.iter().map(|c| c.text.clone()).collect::<Vec<_>>()).collect::<Vec<_>>(), cells);
}

/// The fuse page's Type column is what the fuse insert is (its part line's description); the rating has a column
/// of its own.
#[test]
fn the_fuse_page_types_a_fuse_by_its_part_description_and_rates_it_apart() {
    let (_tmp, mut h, _) = demo("lists-fuse-type");
    page(&mut h, json!({"title": "Fuses typed"}));
    let fuse = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fuse", "at": [300, 200], "tag": "F23"})).unwrap(), "device"));
    run(&mut h, "setprop", json!({"device": fuse.hex(), "key": "rating", "value": "5 A"})).unwrap();
    run(&mut h, "partset", json!({"device": "-F23", "description": "Glass fuse link", "manufacturer": "Links"})).unwrap();
    let rating = ecad_electrical::reports::fuses::rows(&doc(&mut h)).into_iter().find(|r| r.device == fuse).expect("-F23").rating;
    assert!(!rating.is_empty(), "the fuse has a rating to tell apart from its type");
    let p = page(&mut h, json!({"report": "Fuses"}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    let ty = cell(&cols, &rows, "-F23", "Device type");
    assert_eq!(ty, "Glass fuse link", "Type reads the part line's description");
    assert_eq!(cell(&cols, &rows, "-F23", "Manufacturer"), "Links");
    assert!(ty != rating, "the type is not the rating");
    assert_eq!(cell(&cols, &rows, "-F23", "Rating"), rating, "the rating has its own column");
}

/// A fuse bank's output is typed by its own insert (the part line whose `for` names it), never by the bank's part;
/// the location prints with its description.
#[test]
fn a_bank_output_takes_its_insert_s_type_and_part_and_the_location_shows_its_description() {
    let (_tmp, mut h, _) = demo("lists-fuse-insert");
    page(&mut h, json!({"title": "Fuses inserts"}));
    let bank = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap(), "device"));
    run(
        &mut h,
        "partset",
        json!({"device": "-F20", "description": "Fuse bank with LEDs", "manufacturer": "Banks", "manufacturer_part_no": "BANK-1"}),
    )
    .unwrap();
    run(
        &mut h,
        "partline",
        json!({"device": bank.hex(), "add": {"description": "5 A cartridge fuse", "manufacturer": "Inserts", "manufacturer_part_no": "INS-5", "for": "1,2"}}),
    )
    .unwrap();
    run(&mut h, "partline", json!({"device": bank.hex(), "add": {"description": "2 A cartridge fuse", "manufacturer_part_no": "INS-2", "for": "3"}}))
        .unwrap();
    run(&mut h, "designationadd", json!({"aspect": "location", "tag": "+CP9", "description": "Control Panel"})).unwrap();
    run(&mut h, "setlocation", json!({"device": bank.hex(), "value": "+CP9"})).unwrap();
    run(&mut h, "setprop", json!({"device": bank.hex(), "key": "mark.2", "value": "F02"})).unwrap();
    assert!(run(&mut h, "setprop", json!({"device": bank.hex(), "key": "mark.9", "value": "F09"})).is_err(), "an output the bank lacks");
    let p = page(&mut h, json!({"report": "Fuses"}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    assert_eq!(cell(&cols, &rows, "-F20 F02", "Device type"), "5 A cartridge fuse", "an output with its own designation is named by it");
    assert_eq!(cell(&cols, &rows, "-F20:1", "Device type"), "5 A cartridge fuse");
    assert_eq!(cell(&cols, &rows, "-F20:1", "Manufacturer Part No"), "INS-5");
    assert_eq!(cell(&cols, &rows, "-F20:1", "Manufacturer"), "Inserts");
    assert_eq!(cell(&cols, &rows, "-F20:4", "Manufacturer"), "", "not the bank's");
    assert_eq!(cell(&cols, &rows, "-F20:3", "Manufacturer Part No"), "INS-2");
    assert_eq!(cell(&cols, &rows, "-F20:4", "Manufacturer Part No"), "", "an output with no insert shows no part, not the bank's");
    assert_eq!(cell(&cols, &rows, "-F20:1", "Location"), "+CP9 - Control Panel");
}

/// Rows of check `kind`.
fn rows_of(h: &mut H, kind: &str) -> Vec<Value> {
    run(h, "checks", json!({"kinds": [kind], "limit": 500})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
}

/// The required-blank row for items' descriptions, if any.
fn items_undescribed(h: &mut H) -> Vec<Value> {
    rows_of(h, "required-blank").into_iter().filter(|r| r.to_string().contains("item") && r.to_string().contains("no Description")).collect()
}

#[test]
fn a_placed_device_stores_no_description_yet_its_bom_row_has_its_name() {
    let (_tmp, mut h, _) = demo("lists-unseeded");
    page(&mut h, json!({"title": "Unseeded"}));
    let before = rows_of(&mut h, "required-blank");
    let lamp = DeviceId(id(&run(&mut h, "place", json!({"symbol": "lamp", "at": [200, 120], "tag": "H30"})).unwrap(), "device"));
    let d = doc(&mut h);
    assert!(d.devices()[&lamp].description.is_none(), "placing stores no description: the symbol's name is no typed data");
    // Lists and hover still name it, from its symbol, when shown.
    let shown = ecad_electrical::devices::tags::description(&d, lamp);
    assert!(!shown.is_empty() && shown != "no description", "{shown}");
    // Checks name the missing part.
    assert_ne!(rows_of(&mut h, "required-blank"), before, "the part-less device is counted");
    assert!(rows_of(&mut h, "no-part").iter().any(|r| r.to_string().contains("H30")), "and named in a no-part row");
    // Once it has a part with no words of its own, its BOM row is named the same way.
    run(&mut h, "partset", json!({"device": lamp.hex(), "manufacturer": "Generic", "manufacturer_part_no": "LAMP-24"})).unwrap();
    let bom = run(&mut h, "bom", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default();
    let row = bom.iter().find(|r| r["tags"].as_str().unwrap_or_default().split([',', ' ']).any(|t| t.trim() == "-H30")).expect("-H30 row");
    assert_eq!(row["description"].as_str(), Some(shown.as_str()), "{row}");
}

#[test]
fn an_item_is_stored_without_a_description_and_checks_name_the_gap() {
    let (_tmp, mut h, _) = demo("lists-blank-item");
    assert!(items_undescribed(&mut h).is_empty(), "the demo's items are described");
    let item = run(&mut h, "bomitem", json!({"qty": 2, "manufacturer_part_no": "TIE-100"})).unwrap()["item"].as_str().unwrap().to_string();
    let rows = items_undescribed(&mut h);
    assert_eq!(rows.len(), 1, "one count row: {rows:?}");
    assert!(rows[0].to_string().contains("1 item has no Description"), "{rows:?}");
    run(&mut h, "bomitem", json!({"item": item, "set": {"description": "Cable ties"}})).unwrap();
    assert!(items_undescribed(&mut h).is_empty(), "typed: the row goes");
    // Blank clears it again; the item stays.
    run(&mut h, "bomitem", json!({"item": item, "set": {"description": ""}})).unwrap();
    assert_eq!(items_undescribed(&mut h).len(), 1);
    assert_eq!(doc(&mut h).loose_parts().values().filter(|p| p.description().is_none()).count(), 1);
}

#[test]
fn an_enclosure_part_is_a_part_line_and_clears_by_half() {
    let (_tmp, mut h, _) = demo("lists-enclosure-part");
    run(&mut h, "enclosure", json!({"location": "+CP1", "manufacturer_part_no": "NSY-86", "manufacturer": "Maker", "supplier_part_no": "S-1"}))
        .unwrap();
    let part = |h: &mut H| doc(h).enclosures().values().next().expect("the enclosure").part.clone();
    let p = part(&mut h);
    assert_eq!((p.manufacturer(), p.manufacturer_part_no(), p.supplier_part_no()), (Some("Maker"), Some("NSY-86"), Some("S-1")));
    // The supplier's code cleared: that half goes, the maker's stays.
    run(&mut h, "enclosure", json!({"location": "+CP1", "supplier_part_no": ""})).unwrap();
    let p = part(&mut h);
    assert!(p.supplier.is_none() && p.supplier_part_no.is_none() && p.manufacturer_part_no() == Some("NSY-86"), "{p:?}");
}

#[test]
fn a_revision_keeps_its_checked_date() {
    let (_tmp, mut h, _) = demo("lists-revision");
    run(&mut h, "revision", json!({"description": "Pump starter added", "fields": {"checked_date": "2026-03-11"}})).unwrap();
    let d = doc(&mut h);
    let pending = ecad_electrical::releases::revisions::pending(&d).expect("the pending row");
    assert_eq!(pending.get("checked_date"), "2026-03-11");
    assert!(d.project().revisions.iter().any(|r| r.checked_date.is_some()), "stored as a date, not a custom field");
    assert!(run(&mut h, "revision", json!({"fields": {"approved_date": "11 March"}})).is_err(), "only YYYY-MM-DD is a date");
}

#[test]
fn a_cover_keeps_what_is_drawn_on_it_and_a_report_page_refuses_it() {
    let (_tmp, mut h, _) = demo("lists-cover");
    let cover = page(&mut h, json!({"generated": "cover"}));
    run(&mut h, "line", json!({"points": [[50, 100], [80, 100]]})).unwrap();
    assert!(doc(&mut h).items_on(cover).count() > 0, "the line drawn on the cover is kept");
    page(&mut h, json!({"report": "Fuses"}));
    assert!(run(&mut h, "line", json!({"points": [[50, 100], [80, 100]]})).is_err(), "a report page is generated");
}

#[test]
fn a_cable_type_names_its_supplier_for_the_lists() {
    let (_tmp, mut h, _) = demo("lists-supplier");
    // -W01's cable type gives it a supplier; a cable's own supplier wins over its type's.
    run(
        &mut h,
        "setstyle",
        json!({"catalogue": "cable", "name": "H07RN-F 4G1.5", "fields": {"supplier": "Cable Shop", "supplier_part_no": "CS-4G15"}}),
    )
    .unwrap();
    let d = doc(&mut h);
    let w01 = d.cables_tagged("-W01")[0];
    assert_eq!(ecad_electrical::cables::supplier_of(&d, w01), ("Cable Shop".into(), "CS-4G15".into()));
    let rows = ecad_electrical::reports::cable_types::rows(&d, d.cables().keys().copied());
    assert!(rows.iter().any(|r| r.supplier.0 == ["Cable Shop"] && r.supplier_part.0 == ["CS-4G15"]), "{rows:?}");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"supplier": "Local Wholesale"}})).unwrap();
    assert_eq!(ecad_electrical::cables::supplier_of(&doc(&mut h), w01).0, "Local Wholesale");
}

/// A contents page that does not fit one sheet continues on a second: every line of the book is on some sheet, and
/// the sheet count the book prints is the count the table is laid on.
#[test]
fn the_contents_continue_on_a_second_sheet_when_the_book_outgrows_one() {
    let (_tmp, mut h, _) = demo("lists-contents-overflow");
    let c = page(&mut h, json!({"generated": "contents"}));
    let per = |h: &mut H| {
        let d = doc(h);
        ecad_electrical::pages::generated::rows_per_sheet(&d, c)
    };
    let per = per(&mut h);
    let lines = |h: &mut H| laid(h, c, GenKind::Contents).1.len();
    while lines(&mut h) <= per {
        page(&mut h, json!({"title": "Filler"}));
    }
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let (printed, laid_on, rows) = p
        .read(&mut t.cad.session, |p, _| {
            let d = p.ledger.document();
            let l = Laid::of(d, c, GenKind::Contents, Some(p.reports()));
            (ecad_electrical::pages::generated::sheets_of(d, c, Some(p.reports())), l.sheets.len(), l.rows.len())
        })
        .unwrap();
    assert!(printed >= 2, "{rows} lines at {per} a sheet print on {printed} sheet(s)");
    assert_eq!(printed, laid_on, "the printed sheet count is the laid one");
}

/// The cable list names a cable's type by its cable type, shows its part line's description, manufacturer and
/// reference, and gives an undrawn cable the ends it was planned with.
#[test]
fn the_cable_list_names_the_type_the_part_and_the_planned_ends_of_an_undrawn_cable() {
    let (_tmp, mut h, _) = demo("lists-cable-list");
    run(&mut h, "cablenew", json!({"tag": "-W40", "cores": "4G", "cable_type": "YSLY-JZ 7G1.5", "manufacturer": "Maker", "manufacturer_part_no": "REF-9", "description": "Control cable", "from": {"location": "+CAB1"}, "to": {"location": "+FIELD"}})).unwrap();
    let p = page(&mut h, json!({"report": "Cable schedule"}));
    let (cols, rows) = laid(&mut h, p, GenKind::Report);
    assert_eq!(cell(&cols, &rows, "-W40", "Cable type"), "YSLY-JZ 7G1.5", "the cable type is the Cable type");
    assert_eq!(cell(&cols, &rows, "-W40", "Description"), "Control cable");
    assert_eq!(cell(&cols, &rows, "-W40", "Manufacturer"), "Maker");
    assert_eq!(cell(&cols, &rows, "-W40", "Manufacturer Part No"), "REF-9");
    assert!(cell(&cols, &rows, "-W40", "From").contains("+CAB1"), "an undrawn cable's From is its planned end");
    assert!(cell(&cols, &rows, "-W40", "To").contains("+FIELD"));
}
