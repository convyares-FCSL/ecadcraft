//! The page while it is not on the screen, on the demo project: it takes no keys, and no command waits on it unseen.

use super::on_the_demo::{H, demo};
use crate::common::running;
use ecad_app::shell::{Tab, Workspace};
use eframe::egui::{self, Key, Modifiers};
use serde_json::json;

fn pick_a_coil(h: &mut H) {
    let rep = crate::inspector::tabs::coil(h);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(4);
    assert!(!h.state().cad.session.selection().is_empty());
}

fn go(h: &mut H, w: Workspace, tab: Tab) {
    h.state_mut().choose_workspace(w);
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(4);
}

fn start(h: &mut H, id: &str) {
    h.state_mut().cad.start(id);
    h.run_steps(3);
    assert_eq!(running(h).as_deref(), Some(id));
}

/// Ctrl+C, Ctrl+V and Ctrl+D with a symbol selected on the page start nothing in Library, Release or Panels ▸ Manage, and an
/// edit there is taken at once.
#[test]
fn the_page_takes_no_keys_while_it_is_hidden() {
    let (_tmp, mut h, _) = demo("hidden-keys");
    pick_a_coil(&mut h);
    let places = [(Workspace::Library, Tab::Symbols), (Workspace::Release, Tab::Publish), (Workspace::Panels, Tab::PanelsManager)];
    for (w, tab) in places {
        pick_a_coil(&mut h);
        go(&mut h, w, tab);
        if w == Workspace::Panels {
            let all = h.state().cad.session.state().unwrap().doc.clone();
            let one = all.model.iter().next().map(|e| e.handle).expect("something on the panel");
            h.state_mut().cad.session.set_selection(vec![one]);
        }
        let over = h.state().shell.slots.unwrap().main.center();
        h.hover_at(over);
        for event in [egui::Event::Copy, egui::Event::Paste("x".into())] {
            h.event(event);
            h.run_steps(3);
            assert_eq!(running(&h), None, "{w:?} {tab:?}");
        }
        for (m, key) in [(Modifiers::COMMAND, Key::D), (Modifiers::NONE, Key::W), (Modifiers::NONE, Key::I), (Modifiers::NONE, Key::T)] {
            h.key_press_modifiers(m, key);
            h.run_steps(3);
            assert_eq!(running(&h), None, "{key:?} in {w:?} {tab:?}");
        }
        h.state_mut().cad.run("newpage", json!({"title": "Spare"})).unwrap();
        h.run_steps(3);
    }
}

/// The page takes keys only where the person works on it: in no tab of any workspace that has no page, and behind no dialog.
#[test]
fn keys_reach_the_page_only_where_it_is_worked_on() {
    let (_tmp, mut h, _) = demo("keys-everywhere");
    let keys = |h: &mut H, whereabouts: &str| {
        for event in [egui::Event::Copy, egui::Event::Cut, egui::Event::Paste("x".into())] {
            h.event(event.clone());
            h.run_steps(3);
            assert_eq!(running(h), None, "{event:?} in {whereabouts}");
        }
        h.key_press_modifiers(Modifiers::NONE, Key::W);
        h.run_steps(3);
        assert_eq!(running(h), None, "W in {whereabouts}");
    };
    let mut seen = 0;
    for w in Workspace::ALL {
        for tab in w.tabs().iter().copied().filter(|tab| !w.shows_page(*tab)) {
            go(&mut h, w, tab);
            keys(&mut h, &format!("{w:?} {tab:?}"));
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen} tabs without a page");
    // A dialog over the page.
    go(&mut h, Workspace::Draw, Tab::Page);
    h.state_mut().request_open();
    h.run_steps(3);
    assert!(h.ctx.memory(|m| m.top_modal_layer().is_some()), "a dialog is open");
    keys(&mut h, "a dialog over Draw");
}

/// A command left running ends with the page: going to another workspace, back, or to a tab without the page.
#[test]
fn leaving_the_page_ends_the_command_that_runs() {
    let (_tmp, mut h, _) = demo("left-running");
    go(&mut h, Workspace::Devices, Tab::Devices);
    go(&mut h, Workspace::Draw, Tab::Page);
    start(&mut h, "line");
    h.state_mut().shell.state.set_tab(Tab::View);
    h.run_steps(3);
    assert_eq!(running(&h).as_deref(), Some("line"), "Draw ▸ View has the page still");
    h.state_mut().go_back(false);
    h.run_steps(3);
    assert_eq!((h.state().shell_state().workspace, running(&h)), (Workspace::Devices, None), "back");
    go(&mut h, Workspace::Panels, Tab::Layout);
    start(&mut h, "line");
    h.state_mut().shell.state.set_tab(Tab::ThreeD);
    h.run_steps(3);
    assert_eq!(running(&h).as_deref(), Some("line"), "Panels ▸ 3D has the page still");
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(3);
    assert_eq!(running(&h), None, "Panels ▸ Manage has not");
}

/// An edit refused because a command runs says which one.
#[test]
fn a_refusal_names_the_command_that_runs() {
    let (_tmp, mut h, _) = demo("names-it");
    start(&mut h, "wire");
    let refused = h.state_mut().cad.run("newpage", json!({"title": "Spare"})).unwrap_err().to_string();
    assert_eq!(refused, "Wire is still running: finish or cancel it first");
}
