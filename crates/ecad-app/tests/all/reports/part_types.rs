//! What an accessory is, chosen on its line in both of a device's panels, and the BOM's Part type column, on the demo.

use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

use super::part_lines::{in_devices, k01_in_draw, run, type_into};
use crate::common::{ById as _, get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo};

/// The type of `-K01`'s line `n` as it is shown, in its text form.
fn stored(h: &mut H, n: usize) -> Option<String> {
    let k = doc(h).components_tagged("-K01")[0];
    ecad_electrical::reports::bom::part_rows(&doc(h), k)[n].part_type.as_ref().map(ToString::to_string)
}

/// Pick `name` on the list with the stable id `id`.
pub(super) fn pick(h: &mut H, id: &str, name: &str) {
    get_by_key(h, id).click();
    h.run_steps(4);
    let hits: Vec<_> = h.query_all_by_label(name).collect();
    hits.last().unwrap_or_else(|| panic!("{name} is offered")).click();
    h.run_steps(5);
}

#[test]
fn an_accessorys_type_is_chosen_in_both_panels_and_a_name_of_ones_own_is_saved() {
    let (_tmp, mut h, _) = demo("part-types");
    let k = k01_in_draw(&mut h);
    run(&mut h, "partline", json!({"device": k.hex(), "add": [{"manufacturer_part_no": "AB-1NO"}, {"manufacturer_part_no": "BR-24"}]}));
    h.run_steps(4);
    // The main part's type is said, not chosen.
    assert!(h.query_all_by_label("Main part").next().is_some());
    get_by_key(&h, "ecad.inspector.parts.row.1").click();
    h.run_steps(4);
    let before = head(&mut h);
    pick(&mut h, "ecad.inspector.part.1.type", "Contact block");
    assert_eq!((stored(&mut h, 1).as_deref(), head(&mut h)), (Some("contact_block"), before + 1), "one step");
    // Custom asks for the name; nothing is written until there is one.
    get_by_key(&h, "ecad.inspector.parts.row.2").click();
    h.run_steps(4);
    pick(&mut h, "ecad.inspector.part.2.type", "Custom");
    assert_eq!(stored(&mut h, 2), None);
    type_into(&mut h, "ecad.inspector.part.2.type.name", "Brake");
    assert_eq!(stored(&mut h, 2).as_deref(), Some("custom:Brake"));
    h.get_by_id("ecad.inspector.part.2.type.save_as_type").click();
    h.run_steps(5);
    assert!(!has_key(&h, "ecad.inspector.part.2.type.name"), "it is on the list now");

    // The other panel shows the same, and offers the saved name.
    in_devices(&mut h, k);
    assert!(h.query_by_id("ecad.project.detail.part.0.type").is_some());
    h.get_by_id("ecad.project.detail.part").click();
    h.run_steps(4);
    h.get_by_label("Contact block \u{b7} AB-1NO").click();
    h.run_steps(4);
    pick(&mut h, "ecad.project.detail.part.1.type", "Brake");
    assert_eq!(stored(&mut h, 1).as_deref(), Some("custom:Brake"));
    // Renamed on the list, it reads so on the panel that is open.
    run(&mut h, "setstyle", json!({"catalogue": "parttype", "name": "Brake", "rename": "Holding brake"}));
    h.run_steps(4);
    let shown = h.get_by_id("ecad.project.detail.part.1.type").accesskit_node().value();
    assert_eq!(shown.as_deref(), Some("Holding brake"));
    pick(&mut h, "ecad.project.detail.part.1.type", "Accessory");
    assert_eq!(stored(&mut h, 1), None);
}

#[test]
fn the_boms_part_type_column_is_ticked_on_and_filters() {
    use ecad_app::reports::panel;
    let (_tmp, mut h, _) = demo("part-type-column");
    run(&mut h, "partline", json!({"device": "-K01", "add": {"manufacturer_part_no": "AB-1NO", "type": "contact_block"}}));
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::Reports);
    h.run_steps(4);
    let shown = |h: &H| h.state().dialogs.reports.as_ref().unwrap().shown_table();
    assert!(!shown(&h).headers.contains(&"Part type"));
    h.get_by_id(panel::COLUMNS).click();
    h.run_steps(3);
    h.get_by_id(panel::COLUMN_PART_TYPE).click();
    h.run_steps(5);
    let table = shown(&h);
    let at = table.headers.iter().position(|x| *x == "Part type").expect("the column");
    let row = table.rows.iter().find(|r| r.iter().any(|c| c.text == "AB-1NO")).expect("the accessory's row");
    assert_eq!(row[at].text, "Contact block");
}
