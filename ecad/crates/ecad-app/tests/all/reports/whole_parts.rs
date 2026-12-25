//! What a part line has, set in the device's panel (docs/user/reports.md, "Part lines").

use serde_json::json;

use super::part_lines::{run, type_into};
use crate::common::{ById as _, has_key};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_model::DeviceId;

/// Project ▸ Devices with `c` picked, and its accessory `part` in the panel.
fn accessory(h: &mut H, c: DeviceId, part: &str) {
    use egui_kittest::kittest::Queryable as _;
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(c);
    h.run_steps(6);
    h.get_by_id("ecad.project.detail.part").click();
    h.run_steps(4);
    h.get_by_label(&format!("Accessory \u{b7} {part}")).click();
    h.run_steps(4);
}

#[test]
fn the_panel_makes_an_accessory_the_main_part() {
    let (_tmp, mut h, _) = demo("make-main-part");
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": k.hex(), "made_by": {"part_number": "CT-9A"}}));
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"part_number": "AB-1NO"}}));
    accessory(&mut h, k, "AB-1NO");
    h.get_by_id("ecad.project.detail.part.make_main").click();
    h.run_steps(6);
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!((d.part_number(), d.accessories[0].line.part_number()), (Some("AB-1NO"), Some("CT-9A")));
    assert!(!has_key(&h, "ecad.project.detail.part.make_main"), "the main part is shown, which is one already");
    // Its words are the part's own, over the device's.
    type_into(&mut h, "ecad.project.detail.part.0.description", "Aux block");
    let after = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!(after.description, d.description);
    assert_eq!(after.main.unwrap().description.unwrap().as_str(), "Aux block");
}
