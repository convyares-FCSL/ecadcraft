//! The right panel beside a list, on the demo project: it is headed by what it shows, it shows the check picked, and it is
//! open in a narrow window too.

use super::on_the_demo::{H, demo};
use ecad_app::shell::cards::Card;
use ecad_app::shell::{Tab, Workspace};
use egui_kittest::kittest::{NodeT, Queryable};

fn go(h: &mut H, w: Workspace, tab: Tab) {
    h.state_mut().choose_workspace(w);
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(6);
}

fn body(h: &H) -> Option<eframe::egui::Rect> {
    h.state().shell.slots.expect("a frame was drawn").bodies[Card::Device.index()]
}

/// The words of the panel's heading: what it is spoken as.
fn heading(h: &H) -> String {
    let head = h.state().shell.slots.expect("a frame was drawn").card_heads[Card::Device.index()];
    h.query_all_by_role(eframe::egui::accesskit::Role::Button)
        .find(|n| (n.rect().min - head.min).length() < 1.0 && (n.rect().width() - head.width()).abs() < 1.0)
        .and_then(|n| n.accesskit_node().label())
        .expect("the panel has a head")
}

#[test]
fn the_panel_beside_a_list_is_headed_by_what_it_shows() {
    let (_tmp, mut h, _) = demo("headed");
    // A page's own words are known before the lists are opened, and head none of them.
    h.run_steps(4);
    for (w, tab, want) in [
        (Workspace::Wiring, Tab::Potentials, "Potential"),
        (Workspace::Panels, Tab::PanelsManager, "Enclosure"),
        (Workspace::Release, Tab::Revisions, "Revision"),
        (Workspace::Release, Tab::Checks, "Check"),
        (Workspace::Library, Tab::Symbols, "Symbol"),
        (Workspace::Library, Tab::Parts, "Part"),
        (Workspace::Library, Tab::TitleBlocks, "Title block"),
        (Workspace::Library, Tab::Images, "Image"),
        (Workspace::Devices, Tab::Devices, "Device"),
    ] {
        go(&mut h, w, tab);
        assert_eq!(heading(&h), format!("Properties: {want}"), "{w:?} {tab:?}");
    }
    // Two kinds of row in one tab: the picked one's.
    go(&mut h, Workspace::Devices, Tab::Structure);
    for (list, want) in [(0, "Location"), (1, "Function")] {
        h.state_mut().shell.structure.pick(list, 0);
        h.run_steps(4);
        assert_eq!(heading(&h), format!("Properties: {want}"));
    }
}

#[test]
fn a_check_picked_in_the_list_is_shown_beside_it() {
    let (_tmp, mut h, _) = demo("picked-check");
    go(&mut h, Workspace::Release, Tab::Checks);
    assert!(h.query_by_label("Select a row to see it here.").is_some(), "nothing picked yet");
    let row = h.state().panel.checks.table.view.visible_keys()[0];
    h.state_mut().panel.checks.table.selection.click(row);
    h.run_steps(4);
    assert!(h.query_by_label("Select a row to see it here.").is_none());
    let panel = body(&h).expect("the panel is open");
    let picked = h.state().panel.checks.source.row(row).map(|r| r.check.which().to_string()).expect("the row");
    let shown = h.query_all_by_label_contains(&picked).any(|n| panel.contains_rect(n.rect()));
    assert!(shown, "{picked} in the panel");
}

/// In a window too narrow for a list and the panel side by side the panel still stands beside it, open: its head never
/// stands there alone, dead to a click.
#[test]
fn the_panel_is_open_beside_a_list_in_a_narrow_window() {
    let (_tmp, mut h, _) = demo("narrow-list");
    h.set_size(eframe::egui::vec2(1100.0, 700.0));
    for (w, tab) in [(Workspace::Devices, Tab::Devices), (Workspace::Release, Tab::Checks), (Workspace::Wiring, Tab::Wires)] {
        go(&mut h, w, tab);
        assert!(body(&h).is_some(), "{w:?} {tab:?}");
    }
}
