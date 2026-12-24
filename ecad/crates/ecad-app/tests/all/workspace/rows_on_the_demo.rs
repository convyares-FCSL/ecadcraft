//! The ribbon's Rows and Go to on the demo: the same buttons, on the row picked in each list.

use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::NodeT;

use ecad_app::shell::{ListsView, Workspace};
use ecad_model::{DeviceId, PageKind, Role, RouteEnd, Subject};

use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, button, demo, ribbon, ribbon_greyed};

fn key(h: &mut H, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
    h.run_steps(6);
}

fn devices(h: &mut H) -> Vec<DeviceId> {
    doc(h).devices().keys().copied().collect()
}

fn pick_devices(h: &mut H, picked: &[DeviceId]) {
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    let panel = &mut h.state_mut().panel.devices;
    panel.table.selection.set(picked.iter().copied());
    panel.selected = picked.first().copied();
    h.run_steps(3);
}

fn picked_devices(h: &H) -> Vec<DeviceId> {
    h.state().panel.devices.table.selection.keys().iter().copied().collect()
}

/// A relay of the demo with symbols on a drawing page, wired and on the panel.
fn relay(h: &mut H) -> DeviceId {
    let d = doc(h);
    *d.devices()
        .iter()
        .filter(|(_, x)| matches!(x.device_type, ecad_model::DeviceType::Switching(_)) && x.main.is_some())
        .map(|(c, _)| c)
        .find(|c| {
            let roles: Vec<Role> = d.representations_of(Subject::Device(**c)).map(|(_, r)| r.role).collect();
            roles.contains(&Role::Footprint) && roles.iter().filter(|r| **r != Role::Footprint).count() > 1
        })
        .expect("a relay drawn more than once and placed on a panel")
}

/// Whether some words on screen contain every one of `parts`.
fn says(h: &H, parts: &[&str]) -> bool {
    h.root().children_recursive().any(|n| {
        let node = n.accesskit_node();
        let label = node.label().or_else(|| node.value()).unwrap_or_default();
        parts.iter().all(|p| label.contains(p))
    })
}

fn hover(h: &mut H, label: &str) {
    button(h, label).hover();
    h.run_steps(60);
}

#[test]
fn a_device_is_duplicated_and_deleted_from_the_ribbon() {
    let (_tmp, mut h, _) = demo("rows-devices");
    let k = relay(&mut h);
    pick_devices(&mut h, &[]);
    assert!(ribbon_greyed(&h, "Duplicate") && ribbon_greyed(&h, "Delete"), "nothing is picked");

    pick_devices(&mut h, &[k]);
    let (before, at) = (devices(&mut h), head(&mut h));
    ribbon(&mut h, "Duplicate");
    assert_eq!(head(&mut h), at + 1, "one undo step");
    let copy = *devices(&mut h).iter().find(|c| !before.contains(c)).expect("a new device");
    let d = doc(&mut h);
    let (was, is) = (&d.devices()[&k], &d.devices()[&copy]);
    assert_ne!(was.tag(), is.tag());
    assert_eq!((&was.main, &was.accessories, &was.device_type, &was.location), (&is.main, &is.accessories, &is.device_type, &is.location));
    assert_eq!(d.representations_of(Subject::Device(copy)).count(), 0, "it is on no page yet");
    assert_eq!(picked_devices(&h), [copy], "the copy is the row picked");
    assert!(ribbon_greyed(&h, "Its page") && ribbon_greyed(&h, "On panel"), "it is nowhere yet");

    ribbon(&mut h, "Delete");
    assert_eq!(devices(&mut h), before, "the copy alone went");

    // The relay takes its symbols, its wires' ends and its place on the panel with it, and says so before and after.
    pick_devices(&mut h, &[k]);
    let tag = doc(&mut h).devices()[&k].tag().unwrap().to_string();
    hover(&mut h, "Delete");
    assert!(says(&h, &["symbols", "on the panel"]), "the button says what goes too");
    let at = head(&mut h);
    ribbon(&mut h, "Delete");
    assert!(says(&h, &[&tag, "symbols", "on the panel"]), "and the status bar what went");
    assert_eq!(head(&mut h), at + 1, "one undo step");
    assert!(before.iter().filter(|c| **c != k).all(|c| devices(&mut h).contains(c)), "no other device went");
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(devices(&mut h), before, "one undo brings it back");
}

#[test]
fn the_keyboard_does_the_same_to_the_picked_device() {
    let (_tmp, mut h, _) = demo("rows-keys");
    let k = relay(&mut h);
    pick_devices(&mut h, &[k]);
    let before = devices(&mut h);
    key(&mut h, Key::D, Modifiers::COMMAND);
    assert_eq!(devices(&mut h).len(), before.len() + 1);
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(devices(&mut h), before);

    // With the pointer over the list, as after a click on its row.
    pick_devices(&mut h, &[k]);
    let main = h.state().shell.slots.unwrap().main.center();
    h.hover_at(main);
    h.run_steps(3);
    key(&mut h, Key::D, Modifiers::COMMAND);
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(devices(&mut h), before);

    // With two rows picked neither guesses which one is meant.
    let two = [k, *before.iter().find(|c| **c != k).unwrap()];
    pick_devices(&mut h, &two);
    assert!(ribbon_greyed(&h, "Delete") && ribbon_greyed(&h, "Duplicate"));
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(devices(&mut h), before);
    // Nor is a row deleted that the filter hides.
    pick_devices(&mut h, &[k]);
    h.state_mut().panel.devices.filter = "no such device".into();
    h.run_steps(4);
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(devices(&mut h), before);
}

#[test]
fn a_device_row_goes_to_its_page_and_its_place_on_the_panel() {
    let (_tmp, mut h, _) = demo("rows-go");
    let k = relay(&mut h);
    let on = |h: &mut H| {
        let page = h.state().panel.active.unwrap();
        let d = doc(h);
        let holds = d.representations_of(Subject::Device(k)).any(|(_, r)| r.page == page);
        (h.state().shell.state.workspace, matches!(d.pages()[&page].kind, PageKind::PanelLayout { .. }), holds)
    };
    pick_devices(&mut h, &[k]);
    ribbon(&mut h, "Its page");
    assert_eq!(on(&mut h), (Workspace::Draw, false, true));
    pick_devices(&mut h, &[k]);
    ribbon(&mut h, "On panel");
    assert_eq!(on(&mut h), (Workspace::Panels, true, true));
}

#[test]
fn a_wire_is_deleted_but_not_added_or_duplicated() {
    let (_tmp, mut h, _) = demo("rows-wires");
    h.state_mut().show_project_tab(ListsView::Wires);
    h.run_steps(6);
    // Two wires drawn as one line each: another line joins the first along its way, none the second.
    let d = doc(&mut h);
    let ids = h.state().dialogs.reports.as_ref().unwrap().wires.source.ids.clone();
    let find = |joined: bool| {
        ids.iter()
            .position(|w| {
                let [a, b] = d.wires()[w].ends;
                let direct = d.routes_at(a).find(|r| [a, b].iter().all(|p| d.routes()[r].ends.contains(&RouteEnd::Point(*p))));
                let on = |r| d.routes().values().any(|x| x.ends.iter().any(|e| matches!(e, RouteEnd::On { route, .. } if *route == r)));
                direct.is_some_and(|r| on(r) == joined)
            })
            .expect("a wire drawn as one line")
    };
    let pick = |h: &mut H, row: usize| {
        h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([row]);
        h.run_steps(3);
    };
    pick(&mut h, find(true));
    hover(&mut h, "Delete");
    assert!(says(&h, &["joined to it", "free end"]), "the button says what the delete does to the line joined to it");
    let row = find(false);
    pick(&mut h, row);
    assert!(ribbon_greyed(&h, "Add") && ribbon_greyed(&h, "Duplicate") && ribbon_greyed(&h, "On panel"));
    hover(&mut h, "Duplicate");
    assert!(says(&h, &["Duplicate", "drawn"]), "the button says why");
    ribbon(&mut h, "Delete");
    let left = doc(&mut h);
    let gone: Vec<_> = ids.iter().filter(|w| !left.wires().contains_key(w)).collect();
    assert_eq!(gone, [&ids[row]]);
    assert_eq!(left.devices().len(), d.devices().len());
}

#[test]
fn a_cable_is_duplicated_and_the_copy_deleted() {
    let (_tmp, mut h, _) = demo("rows-cables");
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = doc(&mut h).cables_tagged("-W01")[0];
    let row = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([row]);
    h.run_steps(6);
    let before = doc(&mut h);
    ribbon(&mut h, "Duplicate");
    let d = doc(&mut h);
    let copy = *d.cables().keys().find(|c| !before.cables().contains_key(c)).expect("a new cable");
    assert_eq!((&d.cables()[&copy].cable_type, &d.cables()[&copy].part), (&d.cables()[&k].cable_type, &d.cables()[&k].part));
    assert!(!ecad_electrical::cables::is_drawn(&d, copy));
    assert_eq!(d.cables()[&k], before.cables()[&k], "the first one is as it was");
    assert!(ribbon_greyed(&h, "Its page") && ribbon_greyed(&h, "On panel"));
    ribbon(&mut h, "Remove");
    assert_eq!(doc(&mut h).cables(), before.cables(), "the copy was picked, and it alone went");
}

#[test]
fn terminals_act_on_the_strip_or_the_terminal_last_picked() {
    let (_tmp, mut h, _) = demo("rows-strips");
    let d = doc(&mut h);
    let strip = *d
        .devices()
        .iter()
        .filter(|(_, x)| x.device_type.as_strip().is_some())
        .map(|(c, _)| c)
        .find(|c| d.representations_of(Subject::Device(**c)).all(|(_, r)| Some(r.page) != h.state().panel.active))
        .expect("a strip that is not on the page shown");
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(6);
    h.state_mut().dialogs.reports.as_mut().unwrap().strip_list.table.selection.set([strip]);
    h.run_steps(6);
    let pick = |h: &mut H, label: &str| {
        let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connection_points;
        let is = |k: &_| matches!(v.source.row(*k), Some(ecad_app::terminal_strips::plan::PlanRow::Block { row, .. }) if row.label == label);
        let k = v.table.view.visible_keys().into_iter().find(is).expect("the terminal's row");
        v.table.selection.set([k]);
        h.run_steps(3);
    };
    pick(&mut h, "1");
    let rows = |h: &H| h.state().dialogs.reports.as_ref().unwrap().connection_points.table.view.visible_keys().len();
    let (n, at) = (rows(&h), head(&mut h));
    ribbon(&mut h, "Duplicate");
    assert_eq!((rows(&h), head(&mut h)), (n + 1, at + 1), "one more terminal, one undo step");
    key(&mut h, Key::Z, Modifiers::COMMAND);

    pick(&mut h, "1");
    ribbon(&mut h, "Its page");
    let page = h.state().panel.active.unwrap();
    assert!(d.representations_of(Subject::Device(strip)).any(|(_, r)| r.page == page));
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);

    // The strip picked in its own list after a terminal of it: Delete means the strip.
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(4);
    pick(&mut h, "1");
    h.state_mut().dialogs.reports.as_mut().unwrap().strips_focus = true;
    h.run_steps(3);
    assert!(ribbon_greyed(&h, "Duplicate"), "a strip is not duplicated");
    let line = format!(r#"ecadduplicate {{"device": "{}"}}"#, strip.hex());
    assert!(h.state_mut().submit_command(&line).is_some(), "nor by command");
    ribbon(&mut h, "Delete");
    let left = doc(&mut h);
    assert!(!left.devices().contains_key(&strip) && left.devices().len() + 1 == d.devices().len());
}
