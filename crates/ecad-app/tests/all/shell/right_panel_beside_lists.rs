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
        (Workspace::Wiring, Tab::WireTypes, "Wire type"),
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

/// A check picked in its list is not shown under the heading of what a tab that is no list shows.
#[test]
fn a_check_picked_before_is_not_shown_beside_the_panels() {
    let (_tmp, mut h, _) = demo("check-then-panels");
    go(&mut h, Workspace::Release, Tab::Checks);
    let row = h.state().panel.checks.table.view.visible_keys()[0];
    h.state_mut().panel.checks.table.selection.click(row);
    h.run_steps(4);
    go(&mut h, Workspace::Panels, Tab::PanelsManager);
    let panel = body(&h).expect("the panel is open");
    assert!(!h.query_all_by_label("Go to its page").any(|n| panel.contains_rect(n.rect())), "the check");
    assert!(h.query_all_by_label_contains("+CP1").any(|n| panel.contains_rect(n.rect())), "the enclosure picked");
}

/// The check picked in the list offers its page in words, and the press goes there.
#[test]
fn the_check_beside_the_list_goes_to_its_page_by_a_button_that_says_so() {
    let (_tmp, mut h, _) = demo("check-to-page");
    go(&mut h, Workspace::Release, Tab::Checks);
    let (key, page) = {
        let source = &h.state().panel.checks.source;
        let keys = h.state().panel.checks.table.view.visible_keys();
        keys.iter().find_map(|k| source.row(*k).and_then(|r| r.check.page).map(|p| (*k, p))).expect("a check on a page")
    };
    h.state_mut().panel.checks.table.selection.click(key);
    h.run_steps(4);
    let panel = body(&h).expect("the panel is open");
    let to_page = h.query_all_by_label("Go to its page").find(|n| panel.contains_rect(n.rect())).expect("the way to the page");
    assert!(to_page.rect().width() > to_page.rect().height() * 2.0, "words, not a mark: {:?}", to_page.rect());
    to_page.click();
    h.run_steps(6);
    assert_eq!((h.state().panel.active, h.state().shell.page_rect.is_some()), (Some(page), true));
}

/// The button of a device with no part says it is typed, and leads to the field for it.
#[test]
fn a_device_with_no_part_offers_the_field_to_type_it_in() {
    use ecad_electrical::checks::{Kind, Object};
    let (_tmp, mut h, _) = demo("type-its-part");
    go(&mut h, Workspace::Release, Tab::Checks);
    let row = h.state().panel.checks.rows().iter().find(|r| r.check.kind == Kind::NoPart).cloned().expect("a part not chosen");
    crate::checks::notes::open_notes_of(&mut h, &row);
    let (keys, source) = (h.state().panel.checks.table.view.visible_keys().to_vec(), &h.state().panel.checks.source);
    let no_part = |k: &&_| source.row(**k).is_some_and(|r| r.check.kind == Kind::NoPart && matches!(r.check.object, Object::Device(_)));
    let key = *keys.iter().find(no_part).expect("a device with no part");
    h.state_mut().panel.checks.table.selection.click(key);
    h.run_steps(4);
    let panel = body(&h).expect("the panel is open");
    h.query_all_by_label("Type its part\u{2026}").find(|n| panel.contains_rect(n.rect())).expect("the button").click();
    h.run_steps(8);
    let field = crate::common::get_by_key(&h, "ecad.props.device.manufacturer_part_no");
    assert!(field.accesskit_node().value().is_some_and(|v| v.is_empty()), "an empty field to type in");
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
