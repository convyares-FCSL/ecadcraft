//! A panel layout page on the demo project: a scale at which the plate would run past the sheet's border is refused,
//! naming the first scale at which it fits; rails are numbered in plate order, top to bottom; a device size from a
//! front view (no depth) is taken and the 3D export names it.

use crate::canvas::mouse::{doc, harness_with};
use serde_json::json;

#[test]
fn a_scale_at_which_the_plate_overflows_is_refused_naming_one_that_fits() {
    let dir = std::env::temp_dir().join(format!("ecad-scale-fits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let run = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, c: &str, v: serde_json::Value| h.state_mut().cad.run(c, v);
    run(&mut h, "designationadd", json!({"aspect": "location", "code": "+P1"})).unwrap();
    run(&mut h, "enclosure", json!({"location": "+P1", "plate": "560x1110", "door": "none"})).unwrap();
    let page = run(&mut h, "newpage", json!({"location": "+P1"})).unwrap()["page"].as_str().unwrap().to_string();
    let page = ecad_model::PageId::parse(&page).unwrap();
    let e = run(&mut h, "pageprops", json!({"page": page.hex(), "scale": "1:5"})).unwrap_err().to_string();
    assert!(e.contains("At 1:5 the plate does not fit") && e.contains("1:10"), "{e}");
    run(&mut h, "pageprops", json!({"page": page.hex(), "scale": "1:10"})).unwrap();
    let d = doc(&mut h);
    let ecad_model::PageKind::PanelLayout { enclosure, scale, .. } = d.pages()[&page].kind else { panic!() };
    assert_eq!(scale, ecad_model::objects::panel::Scale::S10);
    let enc = d.enclosures()[&enclosure].clone();
    assert!(ecad_electrical::panel::layout::layout(&d, page, &enc).unwrap().fits, "the plate is inside the drawing area at 1:10");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Rails are numbered in plate order, top to bottom, whatever order they were drawn in.
#[test]
fn rails_are_numbered_top_to_bottom() {
    let dir = std::env::temp_dir().join(format!("ecad-rail-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let run = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, c: &str, v: serde_json::Value| h.state_mut().cad.run(c, v);
    // A location of its own (the demo's +CP1 has a rail already).
    let before: Vec<_> = doc(&mut h).enclosures().keys().copied().collect();
    run(&mut h, "designationadd", json!({"aspect": "location", "code": "+P1"})).unwrap();
    run(&mut h, "enclosure", json!({"location": "+P1", "plate": "560x1110", "door": "none"})).unwrap();
    run(&mut h, "newpage", json!({"location": "+P1"})).unwrap();
    // Six rails drawn bottom first, then the rest out of order.
    let mut by_y = Vec::new();
    for y in [100.0_f64, 600.0, 300.0, 700.0, 200.0, 500.0] {
        let id = run(&mut h, "rail", json!({"location": "+P1", "from": [20, y], "length": 400})).unwrap()["item"].as_str().unwrap().to_string();
        by_y.push((y, id));
    }
    let d = doc(&mut h);
    let e = *d.enclosures().keys().find(|e| !before.contains(e)).unwrap();
    let names: std::collections::BTreeMap<String, String> =
        ecad_electrical::panel::checks::run_numbers(&d, e).into_iter().map(|(id, n)| (id.hex(), n)).collect();
    by_y.sort_by(|a, b| b.0.total_cmp(&a.0));
    let got: Vec<&str> = by_y.iter().map(|(_, id)| names[id].as_str()).collect();
    assert_eq!(got, ["Rail 1", "Rail 2", "Rail 3", "Rail 4", "Rail 5", "Rail 6"], "top to bottom");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A size from a front view, on the demo project: `45x90` is taken (no depth invented), the panel layout uses it,
/// Properties shows it as typed, and the 3D export names the device as having no depth.
#[test]
fn a_size_without_a_depth_is_taken_and_the_3d_export_names_it() {
    let dir = std::env::temp_dir().join(format!("ecad-size-no-depth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let run = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, c: &str, v: serde_json::Value| h.state_mut().cad.run(c, v);
    run(&mut h, "newpage", json!({"location": "+CP1"})).unwrap();
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "setprop", json!({"device": k01.hex(), "key": "size", "value": "45x90"})).unwrap();
    let d = doc(&mut h);
    let size = d.devices()[&k01].datasheet.size.unwrap();
    assert_eq!((size.width.0, size.height.0, size.depth), (45.0, 90.0, None), "no depth invented");
    let fp = ecad_electrical::panel::footprint_size(&d, k01);
    assert!(!fp.placeholder && fp.size.width.0 == 45.0 && fp.size.height.0 == 90.0, "the layout takes its front");
    let reply = run(&mut h, "panelexport", json!({"location": "+CP1"})).unwrap();
    let message = reply["message"].as_str().unwrap_or_default().to_string();
    assert!(message.contains("no depth for -K01"), "{message}");
    assert_eq!(reply["without_depth"], json!(["-K01"]), "{reply}");
    let _ = std::fs::remove_dir_all(&dir);
}
