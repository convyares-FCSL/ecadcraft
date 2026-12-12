//! Selecting on the demo project, as the review did: after Fit (which keeps the sheet clear of the open Browser card),
//! one click on a symbol selects that one symbol, and Properties shows its one device.

use crate::canvas::mouse::{doc, screen};
use eframe::egui::{self, Modifiers};

#[test]
fn one_click_on_a_symbol_selects_one_object() {
    let dir = std::env::temp_dir().join(format!("ecad-select-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut ecad_app::shell::app::App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            crate::pages::project_panel::new_app(),
        );
    h.run_steps(5);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let (coil, r) = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(id, r)| (id, r.clone()))
        .unwrap();
    h.state_mut().show_page(r.page).unwrap();
    h.run_steps(3);
    h.run_steps(5);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    // On the coil's body: halfway between its connection points (its point labels sit by the points).
    let pts: Vec<ecad_model::Pt> = ecad_model::connectivity::derive::connection_point_positions(&d, r.page)
        .into_iter()
        .filter(|(_, rep, _)| *rep == coil)
        .map(|(_, _, at)| at)
        .collect();
    assert_eq!(pts.len(), 2, "A1 and A2");
    let mid = ecad_model::Pt::new(pts[0].x + (pts[1].x - pts[0].x) * 0.5, pts[0].y + (pts[1].y - pts[0].y) * 0.5);
    let at = screen(&h, mid.x, mid.y);
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(3);
    let picked = h.state().cad.session.selection().len();
    assert_eq!(picked, 1, "one object selected");
    let shown = h.state().settings.inspector.device.as_ref().and_then(|x| x.component);
    assert_eq!(shown, Some(k01), "Properties shows -K01");
    let _ = std::fs::remove_dir_all(&dir);
}
