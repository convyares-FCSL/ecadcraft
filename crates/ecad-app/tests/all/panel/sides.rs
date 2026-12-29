//! The views of a panel layout page in its Properties: a tick each, one step each, what stands on a side, the last tick held, the
//! ribbon's Views opening the list, and a new page with the views ticked.

use crate::common::ById;
use crate::pages::project_panel::{doc, head, new_app};
use ecad_app::commands::ribbon::{Run, ShellRun};
use ecad_app::panels::views::{HOLES, HOLES_FROM, NEW_PAGE, VIEW};
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_model::objects::panel::{Face, FaceCorner, Shows, View};
use ecad_model::{PageId, PageKind};
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// +CP1's layout page open, a hole on the bottom, the Page card alone open.
fn page() -> (H, PageId) {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1400.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    let v = run(&mut h, "newpage", json!({"location": "+CP1"}));
    crate::common::to_panels(&mut h);
    run(&mut h, "cutout", json!({"location": "+CP1", "face": "bottom-outside", "at": [100, 100], "size": "22.5"}));
    for c in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == Card::Page;
    }
    h.run_steps(3);
    (h, PageId::parse(v["page"].as_str().unwrap()).unwrap())
}

fn shown(h: &mut H, page: PageId) -> Vec<Face> {
    match doc(h).pages()[&page].kind {
        PageKind::PanelLayout { view, .. } => view.views().unwrap().iter().filter_map(View::face).collect(),
        _ => panic!("not a panel page"),
    }
}

fn tick(h: &mut H, face: &str) {
    press(h, &format!("{VIEW}.{face}"));
}

/// Click the control with stable id `id`, scrolled to first: the form is longer than the window.
fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(4);
}

#[test]
fn a_tick_puts_a_view_on_the_page_and_takes_it_off_one_step_each() {
    let (mut h, page) = page();
    let before = head(&mut h);
    assert!(h.query_by_label("1 item \u{b7} on no page").is_some(), "the bottom has a hole no page shows");
    tick(&mut h, "bottom-outside");
    assert_eq!(shown(&mut h, page), [Face::Plate, Face::DoorOutside, Face::BottomOutside]);
    assert!(h.query_by_label("1 item \u{b7} on no page").is_none());
    tick(&mut h, "door-outside");
    tick(&mut h, "plate");
    assert_eq!(shown(&mut h, page), [Face::BottomOutside]);
    assert_eq!(head(&mut h), before + 3);
    tick(&mut h, "bottom-outside");
    assert_eq!(shown(&mut h, page), [Face::BottomOutside], "the last one stays");
    assert_eq!(head(&mut h), before + 3);
}

#[test]
fn views_on_the_ribbon_opens_the_list() {
    let (mut h, _) = page();
    h.state_mut().shell.state.card_open.open[Card::Page.index()] = false;
    h.run_steps(3);
    assert!(h.query_by_id(&format!("{VIEW}.plate")).is_none());
    h.state_mut().ribbon_run(Run::Shell(ShellRun::Views));
    h.run_steps(4);
    assert!(h.query_by_id(&format!("{VIEW}.plate")).is_some());
}

#[test]
fn a_new_page_takes_the_views_ticked_and_the_first_stays_the_overview() {
    let (mut h, first) = page();
    tick(&mut h, "right-outside");
    let want = shown(&mut h, first);
    press(&mut h, NEW_PAGE);
    let d = doc(&mut h);
    let panels: Vec<_> = d
        .pages()
        .iter()
        .filter_map(|(id, p)| match p.kind {
            PageKind::PanelLayout { view, .. } => Some((*id, view)),
            _ => None,
        })
        .collect();
    assert_eq!(panels.len(), 2);
    for (id, view) in panels {
        assert!(view.views().unwrap().iter().filter_map(View::face).eq(want.iter().copied()));
        assert_eq!(matches!(view.shows, Shows::Whole { overview: true, .. }), id == first);
    }
}

#[test]
fn a_page_of_one_view_dimensions_its_holes_from_the_corner_picked() {
    let (mut h, page) = page();
    let from = |h: &mut H| match doc(h).pages()[&page].kind {
        PageKind::PanelLayout { view, .. } => view.holes_from,
        _ => panic!("not a panel page"),
    };
    let start = head(&mut h);
    tick(&mut h, "plate");
    press(&mut h, HOLES);
    assert_eq!(from(&mut h), Some(FaceCorner::BottomLeft));
    press(&mut h, HOLES_FROM);
    h.get_by_label("Top right").click();
    h.run_steps(4);
    assert_eq!(from(&mut h), Some(FaceCorner::TopRight));
    press(&mut h, HOLES);
    assert_eq!(from(&mut h), None);
    assert_eq!(head(&mut h), start + 4, "one step each");
    // On a page of two views the tick waits for one.
    tick(&mut h, "plate");
    press(&mut h, HOLES);
    assert_eq!(from(&mut h), None);
}

/// A fitted plate is listed under the views with its drilling drawing, which is made there, opens again from there and has the corner
/// to pick; Delete on its page in the Browser takes the page, not the enclosure.
#[test]
fn a_fitted_plates_drilling_drawing_is_made_and_opened_from_the_list() {
    use ecad_app::panels::views::PLATE;
    let (mut h, page) = page();
    let v = run(&mut h, "fittedplate", json!({"location": "+CP1", "face": "bottom-outside", "at": [150, 100], "size": "200x100"}));
    let plate = v["item"].as_str().unwrap().to_string();
    let row = format!("{PLATE}.{plate}");
    assert!(h.query_by_label("Gland plate 1").is_some());
    press(&mut h, &row);
    let own = h.state().panel.active.unwrap();
    assert_ne!(own, page);
    let from = |h: &mut H| match doc(h).pages()[&own].kind {
        PageKind::PanelLayout { view, .. } => (view.plate().map(|p| p.hex().to_string()), view.holes_from),
        _ => panic!("not a panel page"),
    };
    assert_eq!(from(&mut h), (Some(plate), Some(FaceCorner::BottomLeft)));
    assert!(h.query_by_id(HOLES).is_none(), "it is always the drilling drawing");
    press(&mut h, HOLES_FROM);
    h.get_by_label("Top right").click();
    h.run_steps(4);
    assert_eq!(from(&mut h).1, Some(FaceCorner::TopRight));

    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let steps = head(&mut h);
    press(&mut h, &row);
    assert_eq!(h.state().panel.active, Some(own), "the same button opens the page there is");
    assert_eq!(head(&mut h), steps);

    let enclosures = doc(&mut h).enclosures().len();
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::DeletePages(vec![own]));
    h.run_steps(4);
    h.get_by_id(ecad_app::shell::sure::YES).click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!((d.pages().contains_key(&own), d.enclosures().len()), (false, enclosures));
}

/// The depth views are ticked in the same list; the plate to door is typed in the enclosure's Identity, and cleared by emptying it.
#[test]
fn a_depth_view_is_ticked_and_its_room_typed() {
    let (mut h, page) = page();
    let before = head(&mut h);
    tick(&mut h, "depth-left");
    let views = |h: &mut H| match doc(h).pages()[&page].kind {
        PageKind::PanelLayout { view, .. } => view.views().unwrap().iter().map(View::word).collect::<Vec<_>>(),
        _ => panic!("not a panel page"),
    };
    assert_eq!(views(&mut h), ["depth-left", "plate", "door-outside"]);
    assert_eq!(head(&mut h), before + 1);
    let room = format!("{}.room", ecad_app::workspace::detail::DETAIL_FIELD);
    for (typed, want) in [("180", Some(180.0)), ("", None)] {
        h.get_by_id(&room).focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.get_by_id(&room).type_text(typed);
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        let d = doc(&mut h);
        assert_eq!(d.enclosures().values().next().unwrap().room.map(|r| r.0), want);
    }
    // A depth view alone has no holes to dimension.
    tick(&mut h, "plate");
    tick(&mut h, "door-outside");
    press(&mut h, HOLES);
    assert!(matches!(doc(&mut h).pages()[&page].kind, PageKind::PanelLayout { view, .. } if view.holes_from.is_none()));
}

/// Depth behind is asked of a device that goes through the door, not of one on the plate.
#[test]
fn a_device_in_the_door_asks_for_its_depth_behind() {
    let (mut h, page) = page();
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [150, 100]}));
    let id = ecad_model::DeviceId::parse(k["device"].as_str().unwrap()).unwrap();
    let asks = |h: &mut H| {
        let d = doc(h);
        let of = std::collections::BTreeSet::from([id]);
        let s = ecad_electrical::properties::device_section(&d, &ecad_drawing_style::REGISTRY, None, &of, None);
        s.rows.iter().any(|r| r.key.as_str() == "behind")
    };
    assert!(!asks(&mut h));
    run(&mut h, "placefootprint", json!({"device": k["device"], "page": page.hex(), "face": "door-outside", "at": [200, 200]}));
    assert!(asks(&mut h));
    run(&mut h, "panelmove", json!({"device": k["device"], "by": [0, 0], "face": "plate"}));
    assert!(!asks(&mut h));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "mounting", "value": "wall"}));
    assert!(asks(&mut h));
}
