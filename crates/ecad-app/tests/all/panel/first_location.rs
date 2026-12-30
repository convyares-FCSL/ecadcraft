//! From a project with no locations to a panel layout page by clicks only: New page's Panel layout says there are
//! no locations yet and offers to add one, which opens Devices ▸ Structure with the entry line ready to type in;
//! Enter adds it (as the ribbon's Add ▸ Location does), and New page, Panel layout, `+CP1` adds its page. A
//! location box is drawn by two clicks in a project with no locations.

use crate::common::ById;
use crate::pages::new_page_on_the_demo::{create, pick};
use crate::pages::project_panel::{click, doc, head, new_app};
use ecad_app::pages::new_page;
use ecad_app::shell::app::App;
use ecad_electrical::locations::designations::{Aspect, entries};
use eframe::egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn has(h: &H, label: &str) -> bool {
    crate::common::has_key(h, label)
}

/// Devices ▸ Structure's entry line, where a new tag is typed.
const ENTRY: &str = "ecad.structure.entry";

#[test]
fn a_project_with_no_locations_reaches_a_panel_layout_page_by_clicks() {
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
    assert!(doc(&mut h).project().locations.is_empty(), "a fresh project has no locations");

    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    pick(&mut h, new_page::TYPE, "Panel layout");
    assert!(!has(&h, new_page::LOCATION) && h.query_by_label_contains("No locations yet").is_some(), "says why there is no list");
    let head0 = head(&mut h);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(h.state().dialogs.new_page.is_some() && head(&mut h) == head0, "no page without a location");
    click(&mut h, new_page::NEW_LOCATION);
    h.run_steps(4);

    // **New location…** opens Devices ▸ Structure with the entry line ready to type in.
    let head0 = head(&mut h);
    assert!(h.state().structure_shown() && has(&h, ENTRY), "the entry line is open");
    h.get_by_id(ENTRY).type_text("+CP1");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let tags = |h: &mut H| entries(&doc(h), Aspect::Location).into_iter().map(|l| l.designation).collect::<Vec<_>>();
    assert_eq!(tags(&mut h), vec!["+CP1".to_string()], "added: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    assert_eq!(head(&mut h), head0 + 1);
    // The ribbon's Add ▸ Location opens the same line.
    click(&mut h, "Location");
    h.run_steps(2);
    h.get_by_id(ENTRY).type_text("+CP2");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(tags(&mut h), vec!["+CP1".to_string(), "+CP2".to_string()]);

    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(4);
    click(&mut h, ecad_app::shell::status_bar::ADD_PAGE);
    pick(&mut h, new_page::TYPE, "Panel layout");
    assert_eq!(h.state().dialogs.new_page.as_ref().map(|b| b.locations[b.location].tag.as_str()), Some("+CP1"));
    create(&mut h);
    let d = doc(&mut h);
    assert!(d.pages().values().any(|p| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })), "a panel layout page");
}

/// On a schematic page of a project with no locations, Location group ▸ Location box draws a box by two clicks
/// on the canvas, and its location joins the list.
#[test]
fn a_location_box_is_drawn_by_clicks_in_a_project_with_no_locations() {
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
    let boxes = doc(&mut h).aids().len();
    h.get_by_label("Location (L)").click();
    h.run_steps(3);
    let prompt = |h: &H| h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert!(prompt(&h).starts_with("Click the first corner"), "{}", prompt(&h));
    // What the box marks can be typed before it is drawn.
    h.state_mut().cad.session.cmdline("+CP1").expect("a designation is taken");
    h.run_steps(3);
    assert!(prompt(&h).starts_with("Click the first corner"), "{}", prompt(&h));
    let at = |h: &H, x: f64, y: f64| h.state().cad.canvas.xf.expect("canvas laid out").to_screen(ecad_canvas::geom::Vec2::new(x, y));
    let a = at(&h, 60.0, 60.0);
    crate::common::click(&mut h, a);
    assert_eq!(prompt(&h), "Click the other corner:");
    let b = at(&h, 160.0, 140.0);
    crate::common::click(&mut h, b);
    assert_eq!(doc(&mut h).aids().len(), boxes + 1, "the box is drawn");
    assert_eq!(doc(&mut h).project().locations.len(), 1, "its location joins the list");
}

/// In a window of 1280 × 800, **New location…** shows Structure's entry line on screen, focused.
#[test]
fn new_location_scrolls_the_new_row_into_view() {
    let height = 800.0;
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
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
    pick(&mut h, new_page::TYPE, "Panel layout");
    click(&mut h, new_page::NEW_LOCATION);
    h.run_steps(6);
    let entry = h.get_by_id(ENTRY);
    let row = entry.rect();
    assert!(entry.is_focused(), "focused");
    let status = h.state().shell.slots.expect("laid out").status;
    assert!(row.min.y >= 0.0 && row.max.y <= status.top(), "the entry line is on screen, above the status bar: {row:?}");
}

/// In a short window (1456 × 760), the ribbon's Add ▸ Location opens Structure's entry line in view above the
/// status bar, focused, as **New location…** does.
#[test]
fn add_location_opens_the_entry_line_in_view() {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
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
    h.state_mut().open_structure(None);
    h.run_steps(4);
    click(&mut h, "Location");
    h.run_steps(6);
    let entry = h.get_by_id(ENTRY);
    let row = entry.rect();
    assert!(entry.is_focused(), "focused");
    let bottom = h.state().shell.slots.expect("laid out").status.top();
    assert!(row.min.y >= 0.0 && row.max.y <= bottom, "the entry line is in view: {row:?}, bar at {bottom}");
}

/// A panel layout page's title block shows its enclosure's location, not the project's default; and Panels'
/// Layout page column names the page at once, without a reload.
#[test]
fn a_layout_page_shows_its_own_location_and_panels_names_it_at_once() {
    use ecad_electrical::locations::designations::{self, Aspect};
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
    let run = |h: &mut H, cmd: &str, v: serde_json::Value| {
        let r = h.state_mut().cad.run(cmd, v).unwrap();
        h.run_steps(3);
        r
    };
    run(&mut h, "designationadd", serde_json::json!({"aspect": "location", "tag": "+CP1"}));
    run(&mut h, "projectprops", serde_json::json!({"location": "+CP1"}));
    let k = run(&mut h, "place", serde_json::json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", serde_json::json!({"device": k["device"], "key": "location", "value": "+FIELD"}));
    // Panels ▸ Manage open first, so its copy is there before the page is made.
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::PanelsManager);
    h.run_steps(4);
    let page = run(&mut h, "newpage", serde_json::json!({"location": "+FIELD"}))["page"].as_str().unwrap().to_string();
    let page = ecad_model::PageId::parse(&page).unwrap();
    let d = doc(&mut h);
    let shown = designations::shown_text(&d, Aspect::Location, designations::inherited_key(&d, page, Aspect::Location).as_deref());
    assert_eq!(shown, "+FIELD", "the layout page's title block location");
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::PanelsManager);
    h.run_steps(4);
    let number = h.state().shell.panels.layout_page_of("+FIELD");
    assert!(number.as_deref().is_some_and(|n| !n.is_empty()), "the Layout page column names the page: {number:?}");
}
