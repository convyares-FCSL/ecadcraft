//! The right panel beside a list, on the demo project: it is headed by what it shows.

use super::on_the_demo::{H, demo};
use ecad_app::shell::cards::Card;
use ecad_app::shell::{Tab, Workspace};
use egui_kittest::kittest::{NodeT, Queryable};

fn go(h: &mut H, w: Workspace, tab: Tab) {
    h.state_mut().choose_workspace(w);
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(6);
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
        assert_eq!(heading(&h), want, "{w:?} {tab:?}");
    }
    // Two kinds of row in one tab: the picked one's.
    go(&mut h, Workspace::Devices, Tab::Structure);
    for (list, want) in [(0, "Location"), (1, "Function")] {
        h.state_mut().shell.structure.pick(list, 0);
        h.run_steps(4);
        assert_eq!(heading(&h), want);
    }
}
