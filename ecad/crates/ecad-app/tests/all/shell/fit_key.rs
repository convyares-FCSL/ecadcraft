//! F on the demo project: it fits the whole sheet (frame and title block), as View ▸ Fit does, wherever the pointer
//! is, over the page or over Properties.

use crate::canvas::mouse::{doc, harness_with, screen};
use eframe::egui::{self, Key};
use egui_kittest::kittest::Queryable;
use serde_json::json;

#[test]
fn the_fit_key_fits_the_sheet_wherever_the_pointer_is() {
    let dir = std::env::temp_dir().join(format!("ecad-fit-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().shell.state.cad_chrome = false;
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let first = doc(&mut h).page_order()[0];
    h.state_mut().show_page(first).unwrap();
    h.run_steps(3);
    // The view Fit gives: where two sheet points land.
    h.state_mut().fit_sheet();
    h.run_steps(3);
    let fitted = (screen(&h, 0.0, 0.0), screen(&h, 100.0, 100.0));
    // The whole sheet is in the part no panel covers.
    let d = doc(&mut h);
    let sheet = ecad_model::document::sheet::sheet_of(&d, first);
    let clear = h.state().shell.slots.unwrap().clear().expand(1.0);
    for (x, y) in [(0.0, 0.0), (f64::from(sheet.width), f64::from(sheet.height))] {
        assert!(clear.contains(screen(&h, x, y)), "the sheet corner {x},{y} is clear of the panels: {clear:?}");
    }
    let browser = h.query_all_by_label_contains("Browser").map(|n| n.rect().right()).fold(0.0_f32, f32::max);
    assert!(screen(&h, 0.0, 0.0).x > browser, "the sheet starts right of the open Browser card");
    let right = h.state().shell.slots.unwrap().right.center();
    let page = h.state().shell.slots.unwrap().main.center();
    for (name, at) in [("over the page", page), ("over Properties", right)] {
        h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [10, 10], "p2": [40, 30]})).unwrap();
        h.run_steps(3);
        assert_ne!((screen(&h, 0.0, 0.0), screen(&h, 100.0, 100.0)), fitted, "zoomed in first");
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(1);
        h.key_press(Key::F);
        h.run_steps(3);
        let now = (screen(&h, 0.0, 0.0), screen(&h, 100.0, 100.0));
        assert!((now.0 - fitted.0).length() < 0.5 && (now.1 - fitted.1).length() < 0.5, "{name}: {now:?} is not Fit's {fitted:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
