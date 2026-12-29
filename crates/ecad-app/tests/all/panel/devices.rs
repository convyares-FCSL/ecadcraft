//! On a panel layout page the Devices panel starts with **Not in panel yet** and **No location**, each row with
//! its size or `size?`; a click on a row starts placing that device, and a placed device leaves the group.

use crate::common::ById;
use crate::pages::project_panel::{click, new_app};
use ecad_app::devices::panel::{NO_LOCATION_GROUP, NOT_IN_PANEL_GROUP};
use ecad_app::pages::project_panel;
use ecad_app::shell::app::App;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn shell() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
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
    h
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// A device of `location` (none: unset), with `size` when given.
fn device(h: &mut H, y: f64, location: Option<&str>, size: Option<&str>) -> String {
    let v = run(h, "place", json!({"symbol": "coil", "at": [100, y]}));
    let d = v["device"].as_str().unwrap().to_string();
    if let Some(l) = location {
        run(h, "setprop", json!({"device": d, "key": "location", "value": l}));
    }
    if let Some(s) = size {
        run(h, "setprop", json!({"device": d, "key": "size", "value": s}));
    }
    d
}

#[test]
fn a_panel_layout_page_lists_what_is_still_to_place_and_a_row_starts_placing_it() {
    let mut h = shell();
    let sized = device(&mut h, 100.0, Some("+CP1"), Some("45x90x75"));
    device(&mut h, 140.0, Some("+CP1"), None);
    device(&mut h, 180.0, None, Some("22x45x60"));
    let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().unwrap().to_string();
    crate::common::to_panels(&mut h);
    click(&mut h, project_panel::DEVICES_TAB);
    h.run_steps(3);
    let g = h.state().panel.devices.panel.clone().expect("the panel layout page's groups");
    assert_eq!(g.code, "+CP1");
    let sizes: Vec<Option<&str>> = g.to_place.iter().map(|(_, s)| s.as_deref()).collect();
    assert_eq!(sizes, [Some("45 \u{d7} 90"), None], "tag order, the size or none");
    assert_eq!(g.no_location.len(), 1);
    assert_eq!(g.no_location[0].1.as_deref(), Some("22 \u{d7} 45"));
    assert!(h.query_by_id(NOT_IN_PANEL_GROUP).is_some() && h.query_by_id(NO_LOCATION_GROUP).is_some(), "both groups");

    // A row click starts placing that device.
    h.get_all_by_label_contains("Place Device").next().expect("a row").click();
    h.run_steps(3);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase()).as_deref(), Some("placefootprint"));
    let log = h.state().cad.session.log.clone();
    assert!(!log.iter().rev().take(2).any(|l| l.starts_with("No device")), "{log:?}");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);

    // Placed, it leaves the group.
    run(&mut h, "placefootprint", json!({"device": sized, "page": page, "face": "plate", "at": [100, 300]}));
    let g = h.state().panel.devices.panel.clone().unwrap();
    assert_eq!(g.to_place.len(), 1, "one left");

    // On a schematic page, in Draw, there are no panel groups.
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(4);
    let first = crate::pages::project_panel::doc(&mut h).page_order()[0];
    assert_eq!(h.state().panel.active, Some(first));
    assert!(h.state().panel.devices.panel.is_none());
    assert!(h.query_by_id(NOT_IN_PANEL_GROUP).is_none());
}
