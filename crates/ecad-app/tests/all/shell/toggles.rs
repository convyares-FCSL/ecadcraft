//! Grid, Snap, Ortho and Points on the demo project: View ▸ Display and the bottom bar's quick toggles turn them on
//! and off (the grid too, which the page view's own grid mode never showed), the Grid popout picks dots or lines, and
//! Points shows the connection points' rings.

use crate::canvas::mouse::harness_with;
use eframe::egui::{self, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::screen;
use crate::common::ById;
use crate::shell::on_the_demo::demo;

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
    let tmp = tempfile::Builder::new().prefix("ecad-toggles-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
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
        (s.grid, s.grid_lines, s.points_shown)
    };
    assert_eq!(st(&h), (true, false, false), "the grid (dots) starts shown, the points hidden");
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
    assert!(st(&h).2 && shown(&mut h), "the bottom bar's Points shows the rings");
    let at = button(&h, "Points", false);
    click(&mut h, at);
    assert!(!st(&h).2 && !shown(&mut h), "View ▸ Points hides them again");
}

/// With the points hidden, the one under the pointer still has its ring, and all have while a tool that lands on them runs.
#[test]
fn a_hidden_point_shows_under_the_pointer_and_while_a_tool_needs_it() {
    let (_t, mut h, _) = demo("points-hidden");
    let v = h.state_mut().cad.run("newpage", serde_json::json!({"type": "schematic", "title": "Points"})).unwrap();
    h.state_mut().show_page(ecad_model::PageId::parse(v["page"].as_str().unwrap()).unwrap()).unwrap();
    h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [100, 150]})).unwrap();
    h.run_steps(4);
    let rings = |h: &H| {
        let marks = h.state().cad.session.owner_overlay();
        marks.into_iter().filter(|m| m.shape == ecad_canvas::ext::MarkShape::Ring).map(|m| m.at).collect::<Vec<_>>()
    };
    let rest = |h: &mut H, x: f64, y: f64| {
        let at = screen(h, x, y);
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(3);
    };
    rest(&mut h, 200.0, 200.0);
    assert!(rings(&h).is_empty(), "hidden to start with");
    h.state_mut().cad.session.start("line").unwrap();
    h.run_steps(2);
    assert!(rings(&h).is_empty(), "a line needs none");
    h.state_mut().cad.session.cancel();
    h.state_mut().cad.session.start("wire").unwrap();
    h.run_steps(2);
    let all = rings(&h);
    assert_eq!(all.len(), 2, "a wire lands on them: {all:?}");
    h.state_mut().cad.session.cancel();
    rest(&mut h, all[0].x, all[0].y);
    assert_eq!(rings(&h), [all[0]], "the one under the pointer");
}

/// A wired point's dot is hidden with its ring.
#[test]
fn the_dots_of_wired_points_are_hidden_with_the_points() {
    let (_t, mut h, _) = demo("dots-hidden");
    let page = crate::pages::project_panel::doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.event(egui::Event::PointerMoved(egui::pos2(960.0, 20.0)));
    h.run_steps(4);
    let green = ecad_model::palette::marker::WIRE_END_ATTACHED_PX;
    let dots = |h: &H| {
        let marks = h.state().cad.session.owner_overlay();
        marks.iter().filter(|m| m.shape == ecad_canvas::ext::MarkShape::Dot && m.size == green).count()
    };
    assert_eq!(dots(&h), 0, "hidden to start with");
    h.state_mut().shell.state.points_shown = true;
    h.run_steps(3);
    assert!(dots(&h) > 5, "Points shows them");
}

/// The page's snap and grid spacing.
fn spacings(h: &H) -> (f64, f64) {
    let s = h.state().cad.session.drafting_settings();
    (s.snapunit.x, s.gridunit.x)
}

/// Snap to grid is one choice: there is one spacing then, typed, slid or picked from either menu. With a spacing of its own
/// Snap leaves the grid alone.
#[test]
fn snap_goes_to_the_grid_or_has_its_own_spacing_typed_slid_or_picked() {
    let deltas = crate::canvas::mouse::Deltas::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let picture = |h: &H, name: &str| crate::pages::project_panel::take(h, &deltas, name);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::View);
    h.run_steps(3);
    let on = |h: &H, label: &str| h.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    let open = |h: &mut H, toggle: &str| {
        h.event(egui::Event::PointerMoved(egui::pos2(900.0, 700.0)));
        h.run_steps(3);
        let at = button(h, toggle, false);
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(4);
    };
    let write = |h: &mut H, id: &str, text: &str| {
        let at = h.get_by_id(id).rect().center();
        click(h, at);
        let all = egui::Modifiers { ctrl: true, command: true, ..egui::Modifiers::NONE };
        h.key_press_modifiers(all, egui::Key::A);
        h.run_steps(1);
        h.event(egui::Event::Text(text.into()));
        h.run_steps(2);
    };
    let head = |h: &mut H| crate::canvas::mouse::head(h);
    let before = head(&mut h);
    open(&mut h, "Snap");
    assert!(on(&h, "Snap to grid"), "a page starts on it");
    let _ = picture(&h, "1-snap-to-grid.png");
    // Typed: the menu stays while the box has the keyboard, wherever the pointer goes.
    write(&mut h, "ecad.toggles.snap_spacing", "7.5");
    h.event(egui::Event::PointerMoved(egui::pos2(900.0, 700.0)));
    h.run_steps(4);
    assert!(h.query_by_label("Snap settings").is_some(), "it stays while it is typed in");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(spacings(&h), (7.5, 0.0), "one spacing, the grid follows");
    // From Grid's menu it is the same spacing. Slid: a step of 2.5 mm.
    open(&mut h, "Grid");
    assert_eq!(h.get_by_id("ecad.toggles.grid_spacing").value().as_deref(), Some("7.5"));
    let _ = picture(&h, "2-grid.png");
    h.get_by_id("ecad.toggles.grid_spacing.slider").focus();
    h.run_steps(2);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(spacings(&h), (10.0, 0.0));
    // Its own spacing: the grid keeps the one it had.
    open(&mut h, "Snap");
    h.get_by_label("Own spacing").click();
    h.run_steps(3);
    h.get_by_label("2.5").click();
    h.run_steps(3);
    assert_eq!(spacings(&h), (2.5, 10.0));
    let _ = picture(&h, "3-own-spacing.png");
    h.get_by_label("Snap to grid").click();
    h.run_steps(3);
    assert_eq!(spacings(&h), (10.0, 0.0), "back on the grid");
    assert_eq!(head(&mut h), before, "how a page is drawn on is no change of the project");
}

/// The menus of Snap, Grid and Ortho hold every choice, with its margin, in every language.
#[test]
fn the_menus_of_the_toggles_are_as_wide_as_their_choices() {
    let tmp = tempfile::Builder::new().prefix("ecad-toggle-menus-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::View);
    for language in ["en", "fr", "de"] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(4);
        let words = |english: &str| ecad_app::text::scope(language, || ecad_app::text::label(english).to_string());
        for (toggle, title) in [("Snap", "Snap settings"), ("Grid", ecad_app::shell::toggles::GRID), ("Ortho", ecad_app::shell::toggles::ORTHO)] {
            let at = button(&h, &words(toggle), false);
            h.event(egui::Event::PointerMoved(at));
            h.run_steps(4);
            let menu = h.get_by_label(&words(title)).rect();
            let inside = |r: egui::Rect| r.min.y > menu.min.y && r.max.y < menu.max.y && r.min.x > menu.min.x && r.min.x < menu.max.x;
            let all = [egui::accesskit::Role::Button, egui::accesskit::Role::Link].into_iter().flat_map(|role| h.query_all_by_role(role));
            let held: Vec<_> = all.filter(|n| inside(n.rect())).map(|n| (n.accesskit_node().label(), n.rect())).collect();
            assert!(held.len() >= 3, "{language} {toggle}: {held:?}");
            for (choice, r) in held {
                assert!(r.max.x + 4.0 <= menu.max.x, "{language} {toggle}: {choice:?} {r:?} in {menu:?}");
            }
            h.event(egui::Event::PointerMoved(egui::pos2(900.0, 700.0)));
            h.run_steps(4);
        }
    }
}
