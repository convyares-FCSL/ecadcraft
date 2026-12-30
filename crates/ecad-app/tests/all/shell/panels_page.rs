//! A page opens where the person is, on the demo project: a panel layout page in Draw and a drawn page in Panels, with the
//! tools that do not apply greyed. Ctrl+1 and Ctrl+6 show a page of the workspace's own, also after another project was open
//! in the same window.

use super::on_the_demo::button;
use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::doc;
use crate::pages::project_workspace::{H, harness};
use ecad_app::pages::project_panel::Action;
use ecad_app::shell::{Tab, Workspace};
use ecad_model::{PageId, PageKind};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT;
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
    one_after_the_other(&crate::checks::ui::demo_file(a.path()), &crate::checks::ui::built_demo(b.path()));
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

fn at(h: &H) -> (Workspace, Tab, Option<PageId>, bool) {
    let s = h.state().shell_state();
    (s.workspace, s.tab(), h.state().panel.active, h.state().shell.no_page)
}

fn pick(h: &mut H, page: PageId) {
    h.state_mut().panel_action(Action::Open(page));
    h.run_steps(4);
}

/// A page picked in the Browser is opened in the workspace the person is in, whatever its kind; the workspace's own key
/// shows a page of its own, the last one opened.
#[test]
fn a_page_picked_in_the_browser_opens_where_the_person_is() {
    let (_dir, mut h, panel) = on_the_panel();
    let drawn = *doc(&mut h).page_order().iter().rfind(|p| **p != panel).unwrap();
    pick(&mut h, drawn);
    assert_eq!(at(&h), (Workspace::Panels, Tab::Layout, Some(drawn), false), "a drawn page, in Panels");
    h.state_mut().shell.state.set_tab(Tab::View);
    h.run_steps(3);
    assert_eq!(at(&h), (Workspace::Panels, Tab::View, Some(drawn), false), "and on its other tab with the page");
    press(&mut h, Key::Num1);
    assert_eq!(at(&h), (Workspace::Draw, Tab::Page, Some(drawn), false), "Ctrl+1 shows the page picked");
    pick(&mut h, panel);
    assert_eq!(at(&h), (Workspace::Draw, Tab::Page, Some(panel), false), "the panel's page, in Draw");
    shows(&mut h, panel, "Ctrl+6");
    h.state_mut().go_back(false);
    h.run_steps(4);
    assert_eq!(at(&h), (Workspace::Draw, Tab::Page, Some(panel), false), "back to it in Draw");
    press(&mut h, Key::Num1);
    assert_eq!(at(&h), (Workspace::Draw, Tab::Page, Some(drawn), false), "Ctrl+1 names Draw: its own page");
}

/// Panels ▸ Manage shows no page: one picked in the bottom bar or the Browser is shown in 2D Layout. 3D shows it itself.
#[test]
fn a_page_picked_on_a_tab_of_panels_that_shows_none_opens_in_layout() {
    let (_dir, mut h, panel) = on_the_panel();
    let drawn = *doc(&mut h).page_order().iter().rfind(|p| **p != panel).unwrap();
    for (tab, shown) in [(Tab::PanelsManager, Tab::Layout), (Tab::ThreeD, Tab::ThreeD)] {
        for page in [drawn, panel] {
            h.state_mut().shell.state.set_tab(tab);
            h.run_steps(3);
            pick(&mut h, page);
            assert_eq!(at(&h), (Workspace::Panels, shown, Some(page), false), "from {tab:?}");
        }
    }
}

/// Panels opens on 2D Layout, and a window stored on any of its tabs, by the name it was stored under, opens on the tab
/// that has its place.
#[test]
fn a_window_left_on_a_tab_of_panels_opens_on_the_one_in_its_place() {
    use ecad_app::shell::state::ShellState;
    let names: Vec<&str> = Workspace::Panels.tabs().iter().map(|t| t.label()).collect();
    assert_eq!(names, ["2D Layout", "3D", "Manage", "View"]);
    let mut kept = ShellState { workspace: Workspace::Panels, ..ShellState::default() };
    assert_eq!(kept.tab(), Tab::Layout);
    kept.set_tab(Tab::View);
    let stored = kept.to_stored();
    for (old, label) in [("PanelsManager", "Manage"), ("Layout", "2D Layout"), ("ThreeD", "3D")] {
        let mut v: serde_json::Value = serde_json::from_str(&stored).unwrap();
        v["tabs"]["Panels"] = json!(old);
        let state = ShellState::from_stored(Some(&v.to_string())).0;
        assert_eq!((state.workspace, state.tab().label()), (Workspace::Panels, label), "{old}");
    }
}

fn greyed(h: &H, label: &str) -> bool {
    button(h, label).accesskit_node().is_disabled()
}

/// Draw's tools stay in the ribbon on a panel layout page: those about symbols, wires and cables are greyed, and the rest
/// work. The same in Panels on a drawn page.
#[test]
fn the_tools_that_do_not_apply_are_greyed_on_a_page_of_the_other_kind() {
    let (_dir, mut h, panel) = on_the_panel();
    let mounted = ["Rail (I)", "Trunking (U)", "From list", "BOM ref"];
    assert!(mounted.iter().all(|l| !greyed(&h, l)), "on the panel, in Panels");
    let drawn = doc(&mut h).page_order()[0];
    press(&mut h, Key::Num1);
    pick(&mut h, drawn);
    let wired = ["Wire (W)", "Cable (C)", "Device (A)", "Terminal (N)", "Location (L)"];
    let device = wired.iter().filter(|l| greyed(&h, l)).collect::<Vec<_>>();
    assert!(device.is_empty(), "on a drawn page, in Draw: {device:?}");
    pick(&mut h, panel);
    let still: Vec<_> = wired.iter().filter(|l| !greyed(&h, l)).collect();
    assert!(still.is_empty(), "on the panel, in Draw: {still:?}");
    assert!(!greyed(&h, "Text (T)") && !greyed(&h, "Move (M)"));
    press(&mut h, Key::Num6);
    pick(&mut h, drawn);
    let still: Vec<_> = mounted.iter().filter(|l| !greyed(&h, l)).collect();
    assert!(still.is_empty(), "on a drawn page, in Panels: {still:?}");
    assert!(!greyed(&h, "Text (T)"));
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
    // From the panel's page opened here, the step goes on from its place in the book.
    let order = doc(&mut h).page_order().to_vec();
    let place = order.iter().position(|p| *p == panel).unwrap();
    pick(&mut h, panel);
    h.state_mut().step_page(false);
    h.run_steps(3);
    assert_eq!(at(&h), (Workspace::Draw, Tab::Page, place.checked_sub(1).map(|i| order[i]).or(Some(panel)), false));
}

/// A page added is opened where the person is, and taking it back shows the one before.
#[test]
fn a_page_added_changes_no_workspace() {
    let (_dir, mut h, panel) = on_the_panel();
    run(&mut h, "newpage", json!({"title": "Pumps"}));
    let shown = h.state().panel.active.unwrap();
    assert_eq!(doc(&mut h).pages()[&shown].title.as_str(), "Pumps");
    assert_eq!(at(&h), (Workspace::Panels, Tab::Layout, Some(shown), false));
    run(&mut h, "undo", json!({}));
    assert_eq!(at(&h), (Workspace::Panels, Tab::Layout, Some(panel), false), "undo");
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
