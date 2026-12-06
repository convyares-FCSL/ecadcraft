//! A drawing from 3D by clicks: the panel layout page's **3D layout** section exports `+CP1` to a typed path and
//! places the drawing that comes back (with its map beside it) on a page of its own; there the **Drawing from
//! 3D** section shows its status as a pill and turns the crop off in one transaction. Each action's message reads
//! whole under the section of its page: the export's wraps, placing's shows on the new page, a reload's on its
//! page.

use crate::pages::project_panel::{click, doc, head, new_app};
use ecad_app::inspector::section_name;
use ecad_app::inspector::underlay_page::{CROP, EXPORT, EXPORT_GO, EXPORT_PATH, EXPORT_RESULT, PLACE, PLACE_PATH, RELOAD, RESULT, STATUS, UNDERLAY};
use ecad_app::shell::app::App;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// Replace the text of the field named `label`.
fn type_into(h: &mut H, label: &str, text: &str) {
    h.get_by_label(label).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.get_by_label(label).type_text(text);
    h.run_steps(2);
}

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
}

#[test]
fn the_panel_is_exported_and_its_drawing_placed_and_cropped_by_clicks() {
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    let device = k["device"].as_str().unwrap().to_string();
    run(&mut h, "setprop", json!({"device": device, "key": "location", "value": "+CP1"}));
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    h.run_steps(3);
    assert!(h.query_by_label(&section_name(EXPORT)).is_some(), "the 3D layout section");

    let dir = std::env::temp_dir().join(format!("ecad underlay ui {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let exchange = dir.join("+CP1.panel.json");
    type_into(&mut h, EXPORT_PATH, exchange.to_str().unwrap());
    let before = head(&mut h);
    click(&mut h, EXPORT_GO);
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "exporting records nothing");
    // The message names the file's whole path: it wraps rather than being cut off.
    let r = h.get_by_label(EXPORT_RESULT).rect();
    assert!(r.height() >= 2.0 * ecad_widgets::tokens::ui_type::SMALL.line - 1.0, "the export's message wraps: {r:?}");
    let x: Value = serde_json::from_slice(&std::fs::read(&exchange).expect("the file is written")).unwrap();

    let dxf = dir.join("+CP1.dxf");
    std::fs::write(
        &dxf,
        format!(
            "0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n",
            line("VISIBLE", (10.0, 10.0), (200.0, 10.0)),
            line("HIDDEN", (20.0, 20.0), (60.0, 20.0))
        ),
    )
    .unwrap();
    let map = json!({
        "format": "ecad.panel-drawing", "version": 1,
        "built_from": x["fingerprint"], "enclosure": x["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297], "drawing_area": [[5, 5], [150, 200]]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": [
            {"id": format!("cmp-{device}"), "tag": "-K01", "outline": [[20, 20], [60, 20], [60, 80], [20, 80]]}]}]
    });
    std::fs::write(dir.join("+CP1.map.json"), map.to_string()).unwrap();
    type_into(&mut h, PLACE_PATH, dxf.to_str().unwrap());
    click(&mut h, PLACE);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "placing is one transaction");
    let d = doc(&mut h);
    let u = d.underlays().values().next().expect("an underlay").clone();
    assert_eq!(h.state().panel.active, Some(u.page), "its page is opened");
    assert!(u.crop);

    h.run_steps(3);
    assert!(h.query_by_label(&section_name(UNDERLAY)).is_some(), "the Drawing from 3D section");
    assert_eq!(h.get_by_label(STATUS).accesskit_node().description(), Some("ok".to_string()), "its status is a pill, ok when current");
    assert!(h.query_by_label(RESULT).is_some(), "placing's message shows on the new page");
    assert!(h.query_by_label(EXPORT_RESULT).is_none(), "the export's stays on the panel layout page");
    click(&mut h, RELOAD);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1, "an unchanged reload records nothing");
    assert!(h.query_by_label(RESULT).is_some(), "and says so");
    click(&mut h, CROP);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 2, "the crop is one transaction");
    assert!(!doc(&mut h).underlays().values().next().unwrap().crop);
    let _ = std::fs::remove_dir_all(dir);
}
