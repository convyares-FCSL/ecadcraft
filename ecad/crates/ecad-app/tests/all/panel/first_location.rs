//! From a project with no locations to a panel layout page by clicks only: + Page ▸ Panel layout says there are
//! no locations yet and offers to add one, which opens Settings ▸ Project info with the location row ready to
//! type in; Enter adds it (as **+ Add**'s row does), and + Page ▸ Panel layout ▸ `+CP1` adds its page. A
//! location box is drawn by two clicks in a project with no locations.

use crate::pages::project_panel::{click, doc, head, new_app};
use ecad_app::shell::app::App;
use eframe::egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn has(h: &H, label: &str) -> bool {
    h.query_by_label(label).is_some()
}

#[test]
fn a_project_with_no_locations_reaches_a_panel_layout_page_by_clicks() {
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
    assert!(doc(&mut h).project().locations.is_empty(), "a fresh project has no locations");

    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.panel");
    assert!(has(&h, "ecad.newpage.location.new"), "the one row");
    let pk = h.state().shell.new_page.clone().expect("the picker");
    let panel = pk.rows.iter().find(|r| r.id.text() == "panel").expect("Panel layout");
    assert_eq!(panel.kinds.len(), 1);
    assert!(panel.kinds[0].label.starts_with("No locations yet"), "says why the list is empty: {}", panel.kinds[0].label);
    click(&mut h, "ecad.newpage.location.new");
    h.run_steps(4);

    // **New location…** opens Settings with the location row ready to type in.
    let head0 = head(&mut h);
    assert!(has(&h, "ecad.designation.l.new"), "the new row is open");
    h.get_by_label("ecad.designation.l.new").type_text("+CP1");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let codes = |h: &mut H| doc(h).project().locations.iter().map(|l| l.code.to_string()).collect::<Vec<_>>();
    assert_eq!(codes(&mut h), vec!["+CP1".to_string()], "added: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    assert_eq!(head(&mut h), head0 + 1);
    // **+ Add** opens the same row.
    click(&mut h, "ecad.designation.l.add");
    h.run_steps(2);
    h.get_by_label("ecad.designation.l.new").type_text("+CP2");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(codes(&mut h), vec!["+CP1".to_string(), "+CP2".to_string()]);

    h.key_press(Key::Escape);
    h.run_steps(4);
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.panel");
    click(&mut h, "ecad.newpage.location.+CP1");
    let d = doc(&mut h);
    assert!(d.pages().values().any(|p| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })), "a panel layout page");
}

/// On a schematic page of a project with no locations, Location group ▸ Location box draws a box by two clicks
/// on the canvas, and its location joins the list.
#[test]
fn a_location_box_is_drawn_by_clicks_in_a_project_with_no_locations() {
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
    let boxes = doc(&mut h).aids().len();
    h.get_by_label("Location group").hover();
    h.run_steps(3);
    h.get_by_label("Location box").click();
    h.run_steps(3);
    let prompt = |h: &H| h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert_eq!(prompt(&h), "Location for the box <+CP1>:", "the default shown once");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(prompt(&h).starts_with("Click the first corner"), "{}", prompt(&h));
    let at = |h: &H, x: f64, y: f64| h.state().cad.canvas.xf.expect("canvas laid out").to_screen(cadcraft_engine::geom::Vec2::new(x, y));
    let a = at(&h, 60.0, 60.0);
    crate::common::click(&mut h, a);
    assert_eq!(prompt(&h), "Click the other corner:");
    let b = at(&h, 160.0, 140.0);
    crate::common::click(&mut h, b);
    assert_eq!(doc(&mut h).aids().len(), boxes + 1, "the box is drawn");
    assert_eq!(doc(&mut h).project().locations.len(), 1, "its location joins the list");
}

/// In a window of 1280 × 800, **New location…** scrolls Project info to the new location row: it is on screen, focused.
#[test]
fn new_location_scrolls_the_new_row_into_view() {
    let height = 800.0;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1280.0, height))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    click(&mut h, "ecad.newpage.type.panel");
    click(&mut h, "ecad.newpage.location.new");
    h.run_steps(6);
    let row = h.get_by_label("ecad.designation.l.new").rect();
    let status = h.state().shell.slots.expect("laid out").status;
    assert!(row.min.y >= 0.0 && row.max.y <= status.top(), "the new row is on screen, above the status bar: {row:?}");
}

/// In a window of Carl's try (1456 × 760, the Locations list at the bottom of Project info), **+ Add** scrolls the
/// page so its new row is in view above Save and Cancel, as **New location…** does.
#[test]
fn add_scrolls_the_new_location_row_into_view() {
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1456.0, 760.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h.state_mut().open_settings(ecad_app::settings::Section::Project);
    h.run_steps(4);
    // Scrolled until + Add is at the bottom of the page, nothing under it in view, as Carl had it.
    let bottom = h.state().shell.slots.expect("laid out").status.top() - 60.0;
    for _ in 0..200 {
        if h.get_by_label("ecad.designation.l.add").rect().max.y <= bottom {
            break;
        }
        h.event(eframe::egui::Event::PointerMoved(eframe::egui::pos2(500.0, 400.0)));
        h.event(eframe::egui::Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -4.0),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: eframe::egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.run_steps(4);
    click(&mut h, "ecad.designation.l.add");
    h.run_steps(6);
    let row = h.get_by_label("ecad.designation.l.new").rect();
    // The page ends a margin and the Save / Cancel bar above the status bar.
    assert!(row.min.y >= 0.0 && row.max.y <= bottom, "the new row is in view: {row:?}, page bottom {bottom}");
}
