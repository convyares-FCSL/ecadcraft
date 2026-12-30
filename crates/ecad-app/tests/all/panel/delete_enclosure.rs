//! Deleting an enclosure from the app (docs/user/panel-layout.md, "Delete an enclosure"), on the demo project: the question says
//! what goes and what stays. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::pages::project_panel::Action;
use ecad_app::panels::delete_enclosure::{CANCEL, DELETE, DIALOG};
use ecad_app::shell::{Tab, Workspace};
use ecad_model::{Document, PageId, PageKind};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen};
use crate::common::ById;
use crate::pages::project_panel::{doc, head, take};
use crate::pages::project_workspace::{H, harness};

pub(super) fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

fn layout_page(d: &Document) -> PageId {
    *d.page_order().iter().find(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).unwrap()
}

/// The demo with the layout page of `+CP1` shown.
pub(super) fn panel(deltas: &Deltas) -> (tempfile::TempDir, H, PageId) {
    let dir = tempfile::Builder::new().prefix("ecad delete enclosure ").tempdir().unwrap();
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let page = layout_page(&doc(&mut h));
    show(&mut h, page);
    (dir, h, page)
}

fn show(h: &mut H, page: PageId) {
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    h.run_steps(4);
}

/// Where the plate's left edge is on the screen, below its middle.
fn outline(h: &mut H, page: PageId) -> Pos2 {
    let d = doc(h);
    let e = &d.enclosures()[&d.pages()[&page].kind.enclosure().unwrap()];
    let at = ecad_model::objects::panel::FacePt::new(0.0, e.plate.height.0 * 0.4);
    let q = ecad_electrical::panel::layout::layout(&d, page, e).unwrap().to_page(ecad_model::objects::panel::Face::Plate, at).unwrap();
    screen(h, q.x, q.y)
}

fn right_click(h: &mut H, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
}

#[test]
fn the_pictures() {
    let deltas = Deltas::default();
    let (_dir, mut h, page) = panel(&deltas);
    let _ = take(&h, &deltas, "pan5-1-layout.png");
    let at = outline(&mut h, page);
    right_click(&mut h, at);
    // The wheel has faded in.
    h.run_steps(20);
    let _ = take(&h, &deltas, "pan5-2-wheel.png");
    h.key_press(Key::Escape);
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(5);
    let _ = take(&h, &deltas, "pan5-3-panels.png");
    let e = doc(&mut h).pages()[&page].kind.enclosure().unwrap();
    show(&mut h, page);
    h.state_mut().panel_action(Action::AskDeleteEnclosure(e));
    h.run_steps(4);
    let _ = take(&h, &deltas, "pan5-4-question.png");
}

fn asks(h: &H) -> bool {
    h.query_by_id(DIALOG).is_some()
}

fn says(h: &H, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

/// Delete enclosure in the panel of the ribbon's group `group`: the one that is there only while the panel is open.
fn press_ribbon(h: &mut H, group: &'static str) {
    let closed = named(h);
    h.state_mut().ribbon.open = Some(group);
    h.run_steps(3);
    let at = named(h).into_iter().find(|p| !closed.contains(p)).expect("in the group's panel");
    crate::common::click(h, at);
    h.run_steps(3);
}

/// The middles of what is named Delete enclosure, from the top of the window down.
fn named(h: &H) -> Vec<Pos2> {
    let mut all: Vec<Pos2> = h.get_all_by_label("Delete enclosure").map(|n| n.rect().center()).collect();
    all.sort_by(|a, b| a.y.total_cmp(&b.y));
    all
}

fn press_id(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// The question names the page, the devices that stay and the things that go; Cancel and Esc change nothing.
#[test]
fn the_question_counts_what_goes_and_what_stays_and_cancel_changes_nothing() {
    let (_dir, mut h, page) = panel(&Deltas::default());
    let (before, was) = (doc(&mut h), head(&mut h));
    for by_key in [false, true] {
        press_ribbon(&mut h, "This panel");
        h.run_steps(3);
        assert!(says(&h, "Delete +CP1's enclosure and its layout page?"));
        assert!(says(&h, "19 devices stay in the project, off the panel."));
        assert!(says(&h, "2 rails and 1 trunking run go."));
        if by_key {
            h.key_press(Key::Escape);
            h.run_steps(4);
        } else {
            press_id(&mut h, CANCEL);
        }
        assert!(!asks(&h), "closed");
        assert_eq!(head(&mut h), was, "nothing recorded");
    }
    assert!(doc(&mut h) == before);
    assert_eq!(h.state().panel.active, Some(page));
}

/// Delete takes the enclosure and its page in one step, the devices stay, and one undo brings everything back.
#[test]
fn delete_is_one_step_that_one_undo_takes_back() {
    let (_dir, mut h, page) = panel(&Deltas::default());
    let (before, was) = (doc(&mut h), head(&mut h));
    press_ribbon(&mut h, "This panel");
    h.run_steps(3);
    press_id(&mut h, DELETE);
    assert!(!asks(&h));
    let now = doc(&mut h);
    assert_eq!(head(&mut h), was + 1, "one step");
    assert!(now.enclosures().is_empty() && now.panel_items().is_empty() && !now.pages().contains_key(&page));
    assert_eq!(now.devices().len(), before.devices().len(), "every device stays");
    run(&mut h, "undo", json!({}));
    assert!(doc(&mut h) == before, "all of it is back");
}

/// What came from 3D goes with the enclosure, the question says so, and the same undo brings it back.
#[test]
fn undo_brings_back_what_came_from_3d() {
    let (mut p, _) = super::from_3d::Panel::linked();
    let before = doc(&mut p.h);
    let e = *before.enclosures().keys().next().unwrap();
    assert!(before.enclosures()[&e].in_3d.is_some());
    p.h.state_mut().panel_action(Action::AskDeleteEnclosure(e));
    p.h.run_steps(4);
    assert!(says(&p.h, "Its link to 3D and the pictures from 3D go too."));
    press_id(&mut p.h, DELETE);
    assert!(doc(&mut p.h).enclosures().is_empty());
    run(&mut p.h, "undo", json!({}));
    assert!(doc(&mut p.h) == before);
}

/// The right panel in Panels \u{25b8} Manage, the ribbon there, the wheel and the Delete key on the outline, and Delete on the page in the
/// Browser all ask the same question.
#[test]
fn every_way_in_asks_the_same_question() {
    let (_dir, mut h, page) = panel(&Deltas::default());
    let was = head(&mut h);
    let asked = |h: &mut H, by: &str| {
        h.run_steps(4);
        assert!(says(h, "Delete +CP1's enclosure and its layout page?"), "{by}");
        press_id(h, CANCEL);
    };
    let at = outline(&mut h, page);
    right_click(&mut h, at);
    h.run_steps(4);
    let centre = h.state().shell.tools.wheel.as_ref().expect("the outline's wheel").widget.center;
    let r = ecad_widgets::tokens::wheel::OUTER_RADIUS;
    let slot = named(&h).into_iter().find(|p| (*p - centre).length() <= r).expect("its slot");
    crate::common::click(&mut h, slot);
    asked(&mut h, "the wheel");

    crate::common::click(&mut h, at);
    h.run_steps(3);
    h.key_press(Key::Delete);
    asked(&mut h, "the Delete key on the outline");

    h.state_mut().panel_action(Action::DeletePages(vec![page]));
    asked(&mut h, "the Browser");

    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(5);
    crate::shell::on_the_demo::press_in(&mut h, "Enclosure", "Delete");
    asked(&mut h, "the ribbon");
    let right = named(&h);
    assert_eq!(right.len(), 1, "the ribbon's panel is closed: {right:?}");
    crate::common::click(&mut h, right[0]);
    asked(&mut h, "the right panel");
    assert_eq!(head(&mut h), was, "asking records nothing");
}

/// A layout page with drawing on it cannot go: the question says why and has no Delete to press.
#[test]
fn an_enclosure_that_cannot_go_says_why() {
    let (_dir, mut h, page) = panel(&Deltas::default());
    run(&mut h, "line", json!({"points": [[0, 15], [60, 15]]}));
    let was = head(&mut h);
    h.state_mut().panel_action(Action::DeletePages(vec![page]));
    h.run_steps(4);
    assert!(says(&h, "has drawing on it"));
    assert!(h.get_by_id(DELETE).accesskit_node().is_disabled());
    press_id(&mut h, CANCEL);
    assert_eq!(head(&mut h), was);
}

/// Layout pages of an enclosure picked with another page: Delete is greyed, since only one enclosure can be asked about.
#[test]
fn a_layout_page_picked_with_another_page_cannot_be_deleted_with_it() {
    let (_dir, mut h, page) = panel(&Deltas::default());
    let other = *doc(&mut h).page_order().iter().find(|p| **p != page).unwrap();
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    use ecad_app::pages::project_panel::{DELETE_PAGES, row_label};
    let delete = |h: &mut H, pages: &[PageId]| {
        h.state_mut().panel.picked.set(pages.iter().copied());
        h.run_steps(3);
        let row = h.state().panel.rows().iter().find(|r| r.id == pages[0]).map(|r| row_label(&r.number, &r.title)).unwrap();
        h.get_by_label(&row).click_secondary();
        h.run_steps(3);
        let greyed = h.get_by_label(DELETE_PAGES).accesskit_node().is_disabled();
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(3);
        greyed
    };
    assert!(delete(&mut h, &[page, other]));
    assert!(!delete(&mut h, &[other]));
    assert!(!delete(&mut h, &[page]));
}
