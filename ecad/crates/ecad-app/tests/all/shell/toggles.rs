//! Grid, Snap, Ortho and Points on the demo project: View ▸ Display and the bottom bar's quick toggles turn them on
//! and off (the grid too, which CADCraft's own grid mode never showed), the Grid popout picks dots or lines, and
//! Points hides the connection points' rings.

use crate::canvas::mouse::harness_with;
use eframe::egui::{self, Pos2};
use egui_kittest::kittest::Queryable;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The centre of the button labelled `label`: the ribbon's (highest) or the bottom bar's (lowest).
fn button(h: &H, label: &str, lowest: bool) -> Pos2 {
    let all = h.query_all_by_label(label).map(|n| n.rect().center());
    if lowest { all.max_by(|a, b| a.y.total_cmp(&b.y)) } else { all.min_by(|a, b| a.y.total_cmp(&b.y)) }.unwrap()
}

fn click(h: &mut H, at: Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
    }
    h.run_steps(3);
}

#[test]
fn the_view_and_bottom_bar_toggles_turn_grid_snap_ortho_and_points_on_and_off() {
    let dir = std::env::temp_dir().join(format!("ecad-toggles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let at = button(&h, "View", false);
    click(&mut h, at);
    let st = |h: &H| {
        let s = &h.state().shell.state;
        (s.grid, s.grid_lines, s.points)
    };
    assert_eq!(st(&h), (true, false, true), "the grid (dots) and the points start shown");
    // The grid: off from the bottom bar, on again from View.
    let at = button(&h, "Grid", true);
    click(&mut h, at);
    assert!(!st(&h).0, "the bottom bar's Grid hides the grid");
    let at = button(&h, "Grid", false);
    click(&mut h, at);
    assert!(st(&h).0, "View ▸ Grid shows it again");
    // Its popout: lines instead of dots.
    h.get_by_label("Lines").click();
    h.run_steps(3);
    assert!(st(&h).1, "the Grid popout draws lines");
    h.get_by_label("Dots").click();
    h.run_steps(3);
    assert!(!st(&h).1, "and dots again");
    // Snap and Ortho from the bottom bar.
    let snap = h.state().cad.session.drafting_settings().snapmode;
    let at = button(&h, "Snap", true);
    click(&mut h, at);
    assert_ne!(h.state().cad.session.drafting_settings().snapmode, snap, "the bottom bar's Snap flips snapping");
    let ortho = ecad_app::shell::toggles::ortho(&h.state().cad.session.drafting_settings());
    let at = button(&h, "Ortho", true);
    click(&mut h, at);
    assert_ne!(ecad_app::shell::toggles::ortho(&h.state().cad.session.drafting_settings()), ortho, "the bottom bar's Ortho flips");
    // Points: the rings go from the page, View ▸ Points brings them back.
    let shown = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.display.show_points).unwrap()
    };
    let at = button(&h, "Points", true);
    click(&mut h, at);
    assert!(!st(&h).2 && !shown(&mut h), "the bottom bar's Points hides the rings");
    let at = button(&h, "Points", false);
    click(&mut h, at);
    assert!(st(&h).2 && shown(&mut h), "View ▸ Points shows them again");
    let _ = std::fs::remove_dir_all(&dir);
}
