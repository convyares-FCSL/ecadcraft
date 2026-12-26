//! In the app, headless (egui_kittest): Reports ▸ BOM's Columns menu
//! writes the article column and the nested layout as project defaults; + Item takes its description on a line
//! over the list (`bomitem`) and its row reads metres; an item row has no page and its menu
//! deletes it; the inspector lists a device's part set read only. Screenshots are written when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists (never committed).

use crate::common::ById;
use std::path::PathBuf;
use std::sync::Arc;

use ecad_app::pages::project_panel;
use ecad_app::reports::panel;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc, harness_with, head, ok, shot};

type H = Harness<'static, ecad_app::shell::app::App>;

fn save(h: &H, deltas: &Deltas, name: &str) {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from) else { return };
    if std::fs::create_dir_all(&dir).is_ok() && shot(h, deltas, &dir.join(name)).is_none() {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(3);
}

/// Three contactors with an aux block line each, Reports open on the BOM.
fn fixture(deltas: Option<Deltas>) -> H {
    let mut h = harness_with(deltas);
    ok(&mut h, r#"projectprops {"location":"+CP1"}"#);
    for (x, tag) in [(60, "K03"), (90, "K04"), (120, "K05")] {
        ok(&mut h, &format!(r#"place {{"symbol":"coil","at":[{x},100],"tag":"{tag}"}}"#));
    }
    let ks: Vec<String> = ["-K03", "-K04", "-K05"].iter().map(|t| doc(&mut h).components_tagged(t)[0].hex()).collect();
    ok(
        &mut h,
        &format!(
            r#"partline {{"devices":{},"add":{{"manufacturer_part_no":"AB-1NO","manufacturer":"Generic","description":"Aux block 1NO"}}}}"#,
            serde_json::json!(ks)
        ),
    );
    h.state_mut().panel_action(project_panel::Action::Reports);
    h.run_steps(4);
    h
}

/// Where the column headed `name` is.
fn col(t: &ecad_electrical::reports::Table, name: &str) -> usize {
    t.headers.iter().position(|h| *h == name).unwrap_or_else(|| panic!("{name}: {:?}", t.headers))
}

fn table(h: &H) -> ecad_electrical::reports::Table {
    h.state().dialogs.reports.as_ref().unwrap().table().clone()
}

#[test]
fn columns_menu_writes_the_article_column_and_nested_layout() {
    let deltas: Deltas = Arc::default();
    let mut h = fixture(Some(deltas.clone()));
    let t = table(&h);
    assert!(!t.headers.contains(&"Supplier Part No"));
    let aux = t.rows.iter().find(|r| r[col(&t, "Manufacturer Part No")].text == "AB-1NO").expect("the aux block row");
    assert_eq!((aux[col(&t, "Qty")].text.as_str(), aux[col(&t, "Tags")].text.as_str()), ("3", "-K03, -K04, -K05"));
    // Columns ▸ Article number: one transaction, the column appears.
    let n = head(&mut h);
    click(&mut h, panel::COLUMNS);
    click(&mut h, panel::COLUMN_ARTICLE);
    h.run_steps(3);
    assert_eq!(head(&mut h), n + 1, "one transaction");
    ok(&mut h, r#"partfield {"manufacturer_part_no":"AB-1NO","field":"supplier_part_no","value":"A-0110"}"#);
    h.run_steps(3);
    let t = table(&h);
    assert_eq!(t.headers.last(), Some(&"Supplier Part No"));
    assert_eq!(t.rows.iter().find(|r| r[col(&t, "Manufacturer Part No")].text == "AB-1NO").unwrap()[col(&t, "Supplier Part No")].text, "A-0110");
    save(&h, &deltas, "047-reports-article.png");
    // Columns ▸ Lines under devices: each device's line under it.
    click(&mut h, panel::COLUMNS);
    click(&mut h, panel::COLUMN_NESTED);
    h.run_steps(3);
    let t = table(&h);
    let lines = t.rows.iter().filter(|r| r.iter().any(|c| c.text.contains("\u{21b3} Aux block 1NO"))).count();
    assert_eq!(lines, 3, "{:#?}", t.rows);
    save(&h, &deltas, "047-reports-nested.png");
}

#[test]
fn add_item_takes_its_description_over_the_list_and_the_row_reads_metres() {
    let mut h = fixture(None);
    let n = head(&mut h);
    // Devices ▸ Parts list's ribbon Item (the table has an Item column too): a line over the list takes the
    // description, with the keys; the command line (a developer panel) stays closed.
    {
        use egui_kittest::kittest::NodeT;
        let item =
            h.query_all_by_label("Item").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).expect("the ribbon's Item");
        item.click();
        h.run_steps(3);
    }
    assert!(!h.state().shell.state.text_panel, "the command line stays closed");
    let entry = h.get_by_id(panel::ITEM_ENTRY);
    assert!(entry.is_focused(), "the line takes the keys");
    entry.type_text("DIN rail 35x7.5");
    h.run_steps(1);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(head(&mut h), n + 1, "one transaction");
    assert!(h.query_by_id(panel::ITEM_ENTRY).is_none(), "the line closes");
    // Its quantity in metres, typed.
    let item = doc(&mut h).loose_parts().iter().find(|(_, p)| p.description() == Some("DIN rail 35x7.5")).map(|(id, _)| *id).expect("the item");
    ok(&mut h, &format!(r#"bomitem {{"item":"{}","set":{{"qty":"2","unit":"m"}}}}"#, item.hex()));
    h.run_steps(3);
    let t = table(&h);
    let i = t.rows.iter().position(|r| r[col(&t, "Description")].text == "DIN rail 35x7.5").unwrap_or_else(|| panic!("{:#?}", t.rows));
    let cell = |n: &str| t.rows[i][col(&t, n)].text.as_str();
    assert_eq!((cell("Location"), cell("Qty"), cell("Tags")), ("+CP1", "2 m", ""));
    // Its row, picked (a click inside it, off the column borders) and opened with Enter, says it is on no page; the CSV export
    // has a Unit column and a plain Qty.
    let row = h
        .query_all_by_role(eframe::egui::accesskit::Role::Row)
        .find(|n| {
            use egui_kittest::kittest::NodeT;
            n.accesskit_node().label().is_some_and(|l| l.contains("DIN rail 35x7.5"))
        })
        .expect("the item's row")
        .rect();
    let at = eframe::egui::pos2(row.left() + 24.0, row.center().y);
    crate::common::click(&mut h, at);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().note.as_deref(), Some(panel::ITEM_NO_PAGE));
    ok(&mut h, &format!("report {}", crate::common::parts_list_with(&["unit"])));
    h.run_steps(4);
    let csv = h.state().dialogs.reports.as_ref().unwrap().shown_table();
    let at = |name: &str| csv.headers.iter().position(|x| *x == name).unwrap();
    let row = csv.rows.iter().find(|r| r[at("Description")].text == "DIN rail 35x7.5").unwrap();
    assert_eq!((row[at("Qty")].text.as_str(), row[at("Unit")].text.as_str()), ("2", "m"));
}

#[test]
fn the_inspector_lists_a_devices_part_set() {
    let deltas: Deltas = Arc::default();
    let mut h = fixture(Some(deltas.clone()));
    h.state_mut().dialogs.reports = None;
    let d = doc(&mut h);
    let k03 = d.components_tagged("-K03")[0];
    ok(&mut h, &format!(r#"partset {{"device":"{}","manufacturer":"Maker","manufacturer_part_no":"CT-9A"}}"#, k03.hex()));
    ok(
        &mut h,
        &format!(
            r#"partline {{"device":"{}","kit":"Starter set","add":[{{"manufacturer_part_no":"SUP-1","description":"Suppressor"}},{{"description":"Label"}}]}}"#,
            k03.hex()
        ),
    );
    let rep = doc(&mut h).representations().iter().find(|(_, r)| r.subject == ecad_model::Subject::Device(k03)).map(|(id, _)| *id).unwrap();
    // The Project workspace's right panel shows its selected row; the inspector of the
    // page's selection is Draw's.
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(4);
    let parts = h.state().settings.inspector.parts.clone();
    assert_eq!(parts.len(), 4, "the main part and three lines: {parts:#?}");
    assert_eq!(parts[0].manufacturer_part_no.as_deref(), Some("CT-9A"));
    assert_eq!(parts[2].note.as_deref(), Some("kit Starter set"));
    assert_eq!(parts[3].manufacturer_part_no, None, "shown as ?");
    assert!(h.query_by_id(ecad_app::inspector::PARTS).is_some());
    assert!(h.query_by_id("ecad.inspector.parts.row.3").is_some());
    save(&h, &deltas, "047-inspector-parts.png");
    // A device with no part lines has no Parts section.
    let k05 = doc(&mut h).components_tagged("-K05")[0];
    ok(&mut h, &format!(r#"partline {{"device":"{}","line":1,"remove":true}}"#, k05.hex()));
    let rep = doc(&mut h).representations().iter().find(|(_, r)| r.subject == ecad_model::Subject::Device(k05)).map(|(id, _)| *id).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(4);
    assert!(h.state().settings.inspector.parts.is_empty());
    assert!(h.query_by_id(ecad_app::inspector::PARTS).is_none());
}

/// The Parts list's own Copy as CSV copies the shown rows and says so (bottom bar, screen reader).
#[test]
fn copy_as_csv_says_what_it_copied() {
    let mut h = fixture(None);
    h.get_by_label("Copy as CSV").click();
    h.run_steps(3);
    let said = ecad_widgets::live::last(&h.ctx).unwrap_or_default();
    assert!(said.ends_with("copied to the clipboard as CSV"), "{said}");
    let bar = h.state().shell.slots.expect("laid out").status;
    assert!(h.query_all_by_label(&said).any(|n| bar.contains(n.rect().center())), "shown in the bottom bar");
}
