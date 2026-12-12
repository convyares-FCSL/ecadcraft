//! A device's footprint placed on +CP1's layout page of the demo project is clicked like any drawing: the click
//! selects the footprint and Properties names its device; its wheel's Move moves it along its rail.

use crate::canvas::mouse::{doc, harness_with, screen};
use crate::checks::ui::demo_file;
use ecad_model::objects::panel::PanelPlacement;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// The footprint of `rep` as it sits now.
fn placement(h: &mut H, rep: ecad_model::RepresentationId) -> PanelPlacement {
    let d = doc(h);
    *d.representations()[&rep].form.footprint().expect("a footprint")
}

#[test]
fn a_placed_footprint_on_the_demo_is_clicked_selected_and_moved_along_its_rail() {
    let dir = std::env::temp_dir().join(format!("ecad-footprint-select-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "setprop", json!({"device": k01.hex(), "key": "size", "value": "45x90x75"}));
    let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().unwrap().to_string();
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [100, 300], "length": 300}))["item"].as_str().unwrap().to_string();
    run(&mut h, "placefootprint", json!({"device": k01.hex(), "page": page, "at": [200, 300], "rail": rail}));
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let rep = doc(&mut h)
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.form.footprint().is_some())
        .map(|(id, _)| id)
        .expect("the footprint");
    let before = placement(&mut h, rep);

    // A click on its middle selects it, and Properties names -K01.
    let on_page = |h: &mut H, dx: f64| {
        let d = doc(h);
        let page = ecad_model::PageId::parse(&page).unwrap();
        let enc = d.enclosures().values().next().expect("+CP1's enclosure").clone();
        let at = ecad_model::objects::panel::FacePt { x: ecad_model::geometry::units::Mm(before.at.x.0 + dx), ..before.at };
        let p = ecad_electrical::panel::layout::layout(&d, page, &enc).and_then(|l| l.to_page(before.face, at)).expect("on the page");
        screen(h, p.x, p.y)
    };
    let at = on_page(&mut h, 0.0);
    crate::common::click(&mut h, at);
    h.run_steps(4);
    assert!(!h.state().cad.session.selection().is_empty(), "the click selects the footprint");
    let rows: Vec<(String, String)> = {
        let p = h.state().props.lock().unwrap();
        p.view.sections.iter().flat_map(|s| s.rows.iter()).map(|r| (r.key.to_string(), r.value.clone())).collect()
    };
    assert!(rows.iter().any(|(k, v)| k == "tag" && v == "-K01"), "Properties names the device: {rows:?}");

    // Its wheel's Move: a base point on it, then a point 50 mm to the right; it moves along its rail, still on it.
    let to = on_page(&mut h, 50.0);
    // As a key or Ctrl+K runs it: on the object the selection names.
    let target = h.state_mut().target_from_selection();
    assert_eq!(target.as_ref().map(|t| t.kind), Some(ecad_electrical::devices::kinds::ObjectKind::Footprint), "the selection names the footprint");
    h.state_mut().run_action(ecad_app::commands::actions::find("panel.move").expect("the footprint's Move"), target.as_ref(), None).unwrap();
    h.run_steps(3);
    crate::common::click(&mut h, at);
    h.run_steps(3);
    crate::common::click(&mut h, to);
    h.run_steps(4);
    let after = placement(&mut h, rep);
    assert_eq!(after.rail, before.rail, "still on its rail");
    assert!((after.at.x.0 - before.at.x.0).abs() > 1.0, "moved along the rail: {before:?} → {after:?}");

    // The demo's terminal strip -X01, with a pitch, is as wide as its positions at that pitch.
    let x01 = doc(&mut h).components_tagged("-X01")[0];
    run(&mut h, "setprop", json!({"device": x01.hex(), "key": "size", "value": "5.2x60x45"}));
    run(&mut h, "setprop", json!({"device": x01.hex(), "key": "pitch", "value": "5.2"}));
    let d = doc(&mut h);
    let n = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, x01).len();
    let w = ecad_electrical::panel::footprint_size(&d, x01).size.width.0;
    assert!(n >= 3 && (w - n as f64 * 5.2).abs() < 1e-9, "{n} positions × 5.2: {w}");
    let _ = std::fs::remove_dir_all(&dir);
}
