//! Selecting on the demo project, as the review did: after Fit (which keeps the sheet clear of the open Browser card),
//! one click on a symbol selects that one symbol, and Properties shows its one device; hiding a tag keeps its device
//! selected, and a tag dragged by its grip lands at an anchor.

use crate::canvas::mouse::{doc, screen};
use crate::common::ById;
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

/// The demo opened at 1920 × 1080, on -K01's power contacts (page 2), fitted: the harness, the contacts and their
/// representation.
fn on_k01_contacts(tag: &str) -> (egui_kittest::Harness<'static, ecad_app::shell::app::App>, ecad_model::RepresentationId, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("ecad-select-demo-{tag}-{}", std::process::id()));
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
    let (rep, r) = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Contact))
        .map(|(id, r)| (id, r.clone()))
        .expect("-K01's power contacts");
    h.state_mut().show_page(r.page).unwrap();
    h.run_steps(5);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    (h, rep, dir)
}

/// -K01's tag on the sheet: its grip (where the text is anchored) and its height.
fn k01_tag(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>) -> (ecad_model::Pt, f64) {
    let model = &h.state().cad.session.doc().unwrap().model;
    model
        .iter()
        .find_map(|e| match &e.kind {
            cadcraft_engine::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER && t.value.ends_with("K01") => {
                let at = t.align_pt.unwrap_or(t.insert);
                Some((ecad_model::Pt::new(at.x, at.y), t.height))
            }
            _ => None,
        })
        .expect("-K01's tag is drawn")
}

/// Hiding -K01's tag in the Layout tab keeps -K01 selected: Properties still shows it.
#[test]
fn hiding_a_tag_keeps_its_device_selected() {
    let (mut h, rep, dir) = on_k01_contacts("hide");
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector(ecad_app::shell::state::RightTab::Layout);
    h.run_steps(5);
    let k01 = h.state().settings.inspector.device.as_ref().and_then(|x| x.component);
    assert!(k01.is_some(), "Properties shows -K01");
    h.get_by_id("ecad.inspector.text.tag.show").click();
    h.run_steps(5);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_eq!(row.value, "Hidden", "the tag is hidden on this symbol");
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), k01, "-K01 stays selected");
    assert!(!h.state().cad.session.selection().is_empty(), "the selection is kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// -K01's tag picked and dragged by its grip to the other side of the contacts lands at the anchor there: one
/// change, and the tag is drawn where it was dropped.
#[test]
fn dragging_k01s_tag_by_its_grip_moves_it_to_an_anchor() {
    let (mut h, _rep, dir) = on_k01_contacts("drag");
    let (grip, height) = k01_tag(&h);
    let before = crate::canvas::mouse::head(&mut h);
    // Pick the tag (a click on its text), then drag its grip well to the left.
    let on_text = screen(&h, grip.x - height, grip.y + height / 2.0);
    crate::common::click(&mut h, on_text);
    assert!(!h.state().cad.session.selection().is_empty(), "the click picks the tag");
    let to = ecad_model::Pt::new(grip.x - 40.0, grip.y);
    let (from, to) = (screen(&h, grip.x, grip.y), screen(&h, to.x, to.y));
    crate::common::drag(&mut h, from, to);
    h.run_steps(5);
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one change: the tag's place");
    let (moved, _) = k01_tag(&h);
    assert!(moved.x < grip.x - 10.0, "the tag is drawn on the left now: {moved:?} from {grip:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The wheel's Show or hide on -K01's picked tag hides it, and -K01's symbol is selected after it: Properties still
/// shows -K01.
#[test]
fn the_wheels_show_or_hide_on_a_tag_keeps_its_device_selected() {
    let (mut h, _rep, dir) = on_k01_contacts("wheel-hide");
    let (grip, height) = k01_tag(&h);
    let on_text = screen(&h, grip.x - height, grip.y + height / 2.0);
    crate::common::click(&mut h, on_text);
    let target = h.state_mut().target_from_selection().expect("the picked tag");
    let a = ecad_app::commands::actions::find("text.showhide").expect("the wheel's Show or hide");
    h.state_mut().run_action(a, Some(&target), None).unwrap();
    h.run_steps(5);
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), Some(k01), "-K01 stays selected");
    let _ = std::fs::remove_dir_all(&dir);
}
