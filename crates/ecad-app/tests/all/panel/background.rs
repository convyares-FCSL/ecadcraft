//! A DXF as a page's background by clicks: the Draw tools' **Background** asks for the file and places it on the page shown, of
//! any kind; the Page card's **Background** section names the file, sets the scale and deletes it, one transaction each.

use crate::common::ById;
use crate::pages::project_panel::{click, doc, head, new_app};
use ecad_app::inspector::background::{BACKGROUND, DELETE, SCALE, SOURCE};
use ecad_app::inspector::section_name;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_model::PageId;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::sync::Arc;

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// A window with a schematic page and `+CP1`'s layout page; both.
fn window() -> (H, PageId, PageId) {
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
    let schematic = doc(&mut h).page_order()[0];
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    let layout = run(&mut h, "newpage", json!({"location": "+CP1"}));
    (h, schematic, serde_json::from_value(layout["page"].clone()).unwrap())
}

/// The next file dialog answers with `picked`; what was asked.
fn answer(h: &mut H, picked: craft_host::Picked) -> Arc<craft_host::ScriptedFiles> {
    let files = Arc::new(craft_host::ScriptedFiles::answering(vec![picked]));
    h.state_mut().files.picker = files.clone();
    files
}

/// The Draw tools' **Background**.
fn press(h: &mut H) {
    let action = ecad_app::commands::actions::find("draw.background").unwrap();
    if let Err(e) = h.state_mut().run_action(action, None, None) {
        h.state_mut().ribbon.said = Some(e.to_string());
    }
}

#[test]
fn a_dxf_is_chosen_scaled_and_deleted_on_a_schematic_and_a_layout_page() {
    let tmp = tempfile::Builder::new().prefix("ecad background ").tempdir().unwrap();
    let file = tmp.path().join("room.dxf");
    std::fs::write(&file, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n10\n20\n10\n11\n200\n21\n90\n0\nENDSEC\n0\nEOF\n").unwrap();
    let (mut h, schematic, layout) = window();
    for page in [schematic, layout] {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(5);
        let before = head(&mut h);
        let asked = answer(&mut h, craft_host::Picked::Cancelled);
        press(&mut h);
        h.run_steps(4);
        assert_eq!((asked.requests().len(), head(&mut h)), (1, before), "asked, and Cancel places nothing");

        answer(&mut h, craft_host::Picked::Paths(vec![file.clone()]));
        press(&mut h);
        h.run_steps(6);
        assert_eq!(head(&mut h), before + 1, "placing is one transaction");
        let u = doc(&mut h).underlay_on(page).expect("on the page shown").1.clone();
        assert_eq!(u.source.as_ref().map(ToString::to_string).as_deref(), file.to_str());

        // Only the Page card open, so its rows have the column's room.
        for c in Card::SELECTION {
            h.state_mut().shell.state.card_open.open[c.index()] = c == Card::Page;
        }
        h.run_steps(3);
        for id in [&section_name(BACKGROUND), SOURCE, SCALE] {
            assert!(h.query_by_id(id).is_some(), "{id}");
        }

        // A second one is refused in words, without asking for a file.
        let asked = answer(&mut h, craft_host::Picked::Cancelled);
        press(&mut h);
        h.run_steps(3);
        assert!(asked.requests().is_empty());
        assert!(h.query_all_by_label_contains("already has a background drawing").next().is_some(), "said in the window");

        click(&mut h, DELETE);
        h.run_steps(3);
        assert_eq!(head(&mut h), before + 2, "deleting is one transaction");
        assert!(doc(&mut h).underlays().is_empty() && h.query_by_id(DELETE).is_none());
    }
}
