//! Panels ▸ 3D on the demo's panel layout page with nothing selected: whichever right card is open, it shows the
//! enclosure's form, as Panels ▸ Layout does (both cards were empty).

use crate::canvas::mouse::Deltas;
use crate::pages::project_workspace::{harness, project};
use ecad_app::shell::{RightTab, Tab, Workspace};
use egui_kittest::kittest::Queryable;

/// The enclosure form's size box.
const SIZE: &str = "W x H x D (mm)";

#[test]
fn panels_3d_on_a_layout_page_shows_the_enclosure_on_every_card() {
    let mut h = harness(Deltas::default());
    let dir = std::env::temp_dir().join(format!("ecad-3d-layout-card-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    project(&mut h, &dir);
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    h.run_steps(3);
    let d = crate::pages::project_panel::doc(&mut h);
    let layout = d.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })).map(|(id, _)| *id).unwrap();
    h.state_mut().show_page(layout).unwrap();
    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::ThreeD);
    h.run_steps(4);
    for tab in [RightTab::Device, RightTab::Layout] {
        h.state_mut().open_inspector(tab);
        h.run_steps(6);
        assert!(h.query_by_label(SIZE).is_some(), "{tab:?}: the enclosure's form");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
