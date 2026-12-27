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
use eframe::egui::vec2;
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
    run(&mut h, "cutout", json!({"location": "+CP1", "face": "bottom-outside", "at": [100, 100], "size": "22.5"}));
    for c in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == Card::Page;
    }
    h.run_steps(3);
    (h, PageId::parse(v["page"].as_str().unwrap()).unwrap())
}

fn shown(h: &mut H, page: PageId) -> Vec<Face> {
    match doc(h).pages()[&page].kind {
        PageKind::PanelLayout { view, .. } => view.views().unwrap().iter().map(View::face).collect(),
        _ => panic!("not a panel page"),
    }
}

fn tick(h: &mut H, face: &str) {
    h.get_by_id(&format!("{VIEW}.{face}")).click();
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
    h.get_by_id(NEW_PAGE).click();
    h.run_steps(6);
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
        assert!(view.views().unwrap().iter().map(View::face).eq(want.iter().copied()));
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
    h.get_by_id(HOLES).click();
    h.run_steps(4);
    assert_eq!(from(&mut h), Some(FaceCorner::BottomLeft));
    h.get_by_id(HOLES_FROM).click();
    h.run_steps(4);
    h.get_by_label("Top right").click();
    h.run_steps(4);
    assert_eq!(from(&mut h), Some(FaceCorner::TopRight));
    h.get_by_id(HOLES).click();
    h.run_steps(4);
    assert_eq!(from(&mut h), None);
    assert_eq!(head(&mut h), start + 4, "one step each");
    // On a page of two views the tick waits for one.
    tick(&mut h, "plate");
    h.get_by_id(HOLES).click();
    h.run_steps(4);
    assert_eq!(from(&mut h), None);
}
