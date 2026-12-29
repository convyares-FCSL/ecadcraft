//! Draw and Panels each keep a page of their own on the demo project: Ctrl+6 shows a panel layout page the open project has,
//! after another project was open in the same window too, and a deleted page changes no workspace.

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::doc;
use crate::pages::project_workspace::{H, harness};
use ecad_app::pages::project_panel::Action;
use ecad_app::shell::{Tab, Workspace};
use ecad_model::{PageId, PageKind};
use eframe::egui::{Key, Modifiers};
use serde_json::json;

fn layout_page(h: &mut H) -> PageId {
    let d = doc(h);
    *d.page_order().iter().find(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).expect("a panel layout page")
}

fn open(h: &mut H, path: &str) {
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().shell_state().workspace, Workspace::Draw, "a project opens on Draw");
}

fn press(h: &mut H, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run_steps(4);
}

/// Ctrl+6 shows `page` in Panels.
fn shows(h: &mut H, page: PageId, when: &str) {
    press(h, Key::Num6);
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Panels, Some(page)), "{when}");
}

/// Both projects' panel pages, one project after the other in one window.
fn one_after_the_other(first: &str, second: &str) {
    let mut h = harness(Deltas::default());
    open(&mut h, first);
    let before = layout_page(&mut h);
    h.state_mut().show_page(before).unwrap();
    h.run_steps(3);
    press(&mut h, Key::Num1);
    shows(&mut h, before, "the first project");
    open(&mut h, second);
    let page = layout_page(&mut h);
    assert_ne!(before, page, "each project has pages of its own");
    shows(&mut h, page, "a project opened after another");
}

#[test]
fn panels_shows_the_page_of_the_project_opened_after_another() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    one_after_the_other(&crate::checks::ui::demo_file(a.path()), &crate::checks::ui::demo_file(b.path()));
}

/// The demo with its panel layout page shown in Panels.
fn on_the_panel() -> (tempfile::TempDir, H, PageId) {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Deltas::default());
    open(&mut h, &crate::checks::ui::demo_file(dir.path()));
    let page = layout_page(&mut h);
    shows(&mut h, page, "the demo's panel");
    h.state_mut().shell.state.set_tab(Tab::Layout);
    h.run_steps(3);
    (dir, h, page)
}

fn run(h: &mut H, cmd: &str, params: serde_json::Value) {
    h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(4);
}

/// The enclosure deleted with its page: Panels stays, on its empty screen, and Draw and Panels are each still a key away.
#[test]
fn panels_stays_on_its_empty_screen_when_its_page_is_deleted() {
    let (_dir, mut h, page) = on_the_panel();
    run(&mut h, "deleteenclosure", json!({"location": "+CP1"}));
    assert!(!doc(&mut h).pages().contains_key(&page));
    let empty = |h: &H, when: &str| assert_eq!((h.state().shell_state().workspace, h.state().shell.no_page), (Workspace::Panels, true), "{when}");
    empty(&h, "its page was deleted");
    press(&mut h, Key::Num1);
    assert_eq!((h.state().shell_state().workspace, h.state().shell.no_page), (Workspace::Draw, false), "Ctrl+1");
    press(&mut h, Key::Num6);
    empty(&h, "Ctrl+6 with no panel layout page");
    run(&mut h, "undo", json!({}));
    shows(&mut h, page, "its page is back");
}

/// The page Draw showed last, deleted while Panels is shown: Panels stays, and Ctrl+1 shows another page of Draw's.
#[test]
fn draw_shows_another_page_when_its_last_one_was_deleted_from_panels() {
    let (_dir, mut h, panel) = on_the_panel();
    press(&mut h, Key::Num1);
    let gone = h.state().panel.active.unwrap();
    assert_ne!(gone, panel);
    press(&mut h, Key::Num6);
    run(&mut h, "deletepage", json!({"page": gone.hex()}));
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Panels, Some(panel)), "Panels stays as it was");
    press(&mut h, Key::Num1);
    let shown = h.state().panel.active.unwrap();
    assert_eq!(h.state().shell_state().workspace, Workspace::Draw, "Ctrl+1");
    assert!(shown != gone && shown != panel, "a page of Draw's own");
}

/// A page of the other workspace picked in the Browser changes no workspace: it waits there for the person to go.
#[test]
fn a_page_picked_in_the_browser_changes_no_workspace() {
    let (_dir, mut h, panel) = on_the_panel();
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(3);
    let other = *doc(&mut h).page_order().iter().rfind(|p| **p != panel).unwrap();
    h.state_mut().panel_action(Action::Open(other));
    h.run_steps(3);
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Panels, Some(panel)), "Panels stays as it was");
    press(&mut h, Key::Num1);
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Draw, Some(other)), "Ctrl+1 shows the page picked");
    h.state_mut().panel_action(Action::Open(panel));
    h.run_steps(3);
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Draw, Some(other)), "nor from Draw");
    shows(&mut h, panel, "Ctrl+6");
    assert_eq!(h.state().shell_state().tab(), Tab::Layout, "on the page, whichever tab Panels had");
}

/// PgDn, PgUp and the bottom bar's arrows step through Draw's pages in Draw.
#[test]
fn stepping_the_pages_changes_no_workspace() {
    let (_dir, mut h, panel) = on_the_panel();
    let drawn: Vec<PageId> = doc(&mut h).page_order().iter().copied().filter(|p| *p != panel).collect();
    press(&mut h, Key::Num1);
    h.state_mut().panel_action(Action::Open(drawn[0]));
    h.run_steps(3);
    let mut seen = vec![drawn[0]];
    let mut past_the_last = 0;
    while past_the_last < 2 {
        h.state_mut().step_page(true);
        h.run_steps(2);
        assert_eq!(h.state().shell_state().workspace, Workspace::Draw);
        let page = h.state().panel.active.unwrap();
        // A report's sheets come in turn before the page after it.
        let sheets = h.state().panel.sheets();
        let more = sheets.page == Some(page) && sheets.shown + 1 < sheets.numbers.len();
        if seen.last() != Some(&page) {
            seen.push(page);
        } else if !more {
            past_the_last += 1;
        }
        assert!(seen.len() <= drawn.len(), "{seen:?}");
    }
    assert_eq!(seen, drawn, "every page of Draw's in turn, past the panel's");
}

/// A page added from the other workspace waits there; the one shown stays.
#[test]
fn a_page_added_changes_no_workspace() {
    let (_dir, mut h, panel) = on_the_panel();
    run(&mut h, "newpage", json!({"title": "Pumps"}));
    assert_eq!((h.state().shell_state().workspace, h.state().panel.active), (Workspace::Panels, Some(panel)));
    press(&mut h, Key::Num1);
    let d = doc(&mut h);
    let shown = h.state().panel.active.unwrap();
    assert_eq!((h.state().shell_state().workspace, d.pages()[&shown].title.as_str()), (Workspace::Draw, "Pumps"), "Ctrl+1 shows the page added");
}

/// Every drawn page deleted: Draw stays on its empty screen, and undo brings the page back.
#[test]
fn draw_stays_on_its_empty_screen_when_its_last_page_is_deleted() {
    let (_dir, mut h, panel) = on_the_panel();
    press(&mut h, Key::Num1);
    let drawn: Vec<String> = doc(&mut h).page_order().iter().filter(|p| **p != panel).map(|p| p.hex()).collect();
    run(&mut h, "deletepage", json!({"pages": drawn}));
    assert_eq!((h.state().shell_state().workspace, h.state().shell.no_page), (Workspace::Draw, true));
    run(&mut h, "undo", json!({}));
    assert_eq!((h.state().shell_state().workspace, h.state().shell.no_page), (Workspace::Draw, false), "undo");
}

/// One panel of two deleted: Panels stays on its empty screen, and the other panel's page opens from the Browser.
#[test]
fn the_other_panel_opens_from_the_empty_screen() {
    let (_dir, mut h, first) = on_the_panel();
    run(&mut h, "newpage", json!({"location": "+FIELD"}));
    let d = doc(&mut h);
    let other = *d.page_order().iter().find(|p| **p != first && matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).expect("a second panel");
    h.state_mut().panel_action(Action::Open(first));
    h.run_steps(3);
    run(&mut h, "deleteenclosure", json!({"location": "+CP1"}));
    assert_eq!((h.state().shell_state().workspace, h.state().shell.no_page), (Workspace::Panels, true), "one of two deleted");
    h.state_mut().panel_action(Action::Open(other));
    h.run_steps(3);
    let now = (h.state().shell_state().workspace, h.state().shell.no_page, h.state().panel.active);
    assert_eq!(now, (Workspace::Panels, false, Some(other)), "the other one, picked in the Browser");
}
