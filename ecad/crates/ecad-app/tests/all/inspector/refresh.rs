//! The Properties panel is never stale: on the demo, after a language change and after a tag dragged on the
//! sheet it shows what a fresh build of the same selection shows.

use crate::shell::on_the_demo::demo;
use ecad_app::shell::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

/// The demo's -K01 coil.
fn coil(h: &mut H) -> ecad_model::RepresentationId {
    let d = crate::pages::project_panel::doc(h);
    let k1 = d.components_tagged("-K01")[0];
    d.representations_of(ecad_model::Subject::Device(k1))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(id, _)| id)
        .expect("-K01's coil")
}

/// Every name the Properties panel shows (its widgets' accessible names right of `left`), sorted.
pub(crate) fn names(h: &H, left: f32) -> Vec<String> {
    let mut out: Vec<String> =
        h.query_all_by_label_contains("").filter(|n| n.rect().left() >= left).filter_map(|n| n.accesskit_node().label()).collect();
    out.sort();
    out
}

/// The Properties panel's left edge: its header's.
pub(crate) fn panel_left(h: &H) -> f32 {
    h.query_by_label_contains("PROPERTIES").map(|n| n.rect().left()).unwrap_or(1500.0)
}

/// -K01's coil selected, then the language switched to French without touching the selection: the panel
/// shows the same names as a fresh build of that selection in French.
#[test]
fn the_panel_follows_a_language_change() {
    let (mut h, dir, _) = demo("refresh-lang");
    let rep = coil(&mut h);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector(ecad_app::shell::state::RightTab::Device);
    h.run_steps(6);
    let left = panel_left(&h);
    let english = names(&h, left);
    h.state_mut().language_command("ui.language fr");
    h.run_steps(6);
    let switched = names(&h, left);
    // A fresh build: nothing selected, then the coil again.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(4);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
    let fresh = names(&h, left);
    h.state_mut().language_command("ui.language en");
    assert_ne!(fresh, english, "French differs from English here, so the check means something");
    assert_eq!(switched, fresh, "after the switch the panel is what a fresh build shows");
    let _ = std::fs::remove_dir_all(&dir);
}
