//! The ribbon's Rows and Go to on the demo: the same buttons, on the row picked in each list.

use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable as _};

use ecad_app::shell::{ListsView, Workspace};
use ecad_model::{DeviceId, PageKind, Role, RouteEnd, Subject};

use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, button, demo, from_panel, greyed_in, greyed_in_panel, in_plc, press_in, ribbon, ribbon_greyed};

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

/// The contactor -K01 of the demo, with symbols on drawing pages, wired and on the panel.
fn relay(h: &mut H) -> DeviceId {
    let d = doc(h);
    *d.devices()
        .iter()
        .filter(|(_, x)| matches!(x.device_type, ecad_model::DeviceType::Switching(_)) && x.main.is_some() && x.tag() == Some("-K01"))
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

    // A row the filter hides is not deleted, alone or with others.
    let other = *before.iter().find(|c| **c != k).unwrap();
    pick_devices(&mut h, &[k, other]);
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
    for never in ["Add", "Duplicate", "On panel"] {
        assert!(!on_screen(&h, never), "{never} is never of use to a wire");
    }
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
    from_panel(&mut h, "Cable", "Duplicate");
    let d = doc(&mut h);
    let copy = *d.cables().keys().find(|c| !before.cables().contains_key(c)).expect("a new cable");
    assert_eq!((&d.cables()[&copy].cable_type, &d.cables()[&copy].part), (&d.cables()[&k].cable_type, &d.cables()[&k].part));
    assert!(!ecad_electrical::cables::is_drawn(&d, copy));
    assert_eq!(d.cables()[&k], before.cables()[&k], "the first one is as it was");
    assert!(ribbon_greyed(&h, "Its page") && !on_screen(&h, "On panel"), "a cable is on no panel");
    ribbon(&mut h, "Remove");
    assert_eq!(doc(&mut h).cables(), before.cables(), "the copy was picked, and it alone went");
}

/// Whether a button named `label`, with or without its key, is on the screen.
fn on_screen(h: &H, label: &str) -> bool {
    let named = |l: String| l.strip_prefix(label).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("));
    h.query_all_by_role(eframe::egui::accesskit::Role::Button).any(|n| n.accesskit_node().label().is_some_and(named))
}

/// Every list's ribbon has room for its buttons. A button used now and then may be in its group's list instead.
#[test]
fn every_list_s_ribbon_keeps_its_own_buttons_in_view() {
    use ecad_app::commands::ribbon;
    let (_tmp, mut h, _) = demo("rows-ribbons");
    let mut missing = Vec::new();
    for list in ListsView::ALL {
        h.state_mut().show_project_tab(list);
        h.run_steps(6);
        let (workspace, tab) = list.home();
        // A list that a page of the book shows offers Update page where the others have Add to project.
        let groups = match list {
            ListsView::Wires if on_screen(&h, "Update page") => ribbon::WIRES_ON_PAGE,
            ListsView::Cables if on_screen(&h, "Update page") => ribbon::CABLES_ON_PAGE,
            ListsView::Reports if on_screen(&h, "Update page") => ribbon::PARTS_LIST_ON_PAGE,
            ListsView::PurchaseList if on_screen(&h, "Update page") => ribbon::PURCHASE_LIST_ON_PAGE,
            _ => ribbon::groups(workspace, tab, Default::default()),
        };
        for g in groups {
            for b in g.buttons {
                // A label can be the id of a message.
                let label = ecad_app::text::label(b.label);
                let mut found = on_screen(&h, label);
                if !found && b.stand != ecad_app::commands::ribbon::Stand::Row {
                    h.state_mut().ribbon.open = Some(g.caption);
                    h.run_steps(3);
                    found = on_screen(&h, label);
                    h.state_mut().ribbon.open = None;
                    h.run_steps(3);
                }
                if !found {
                    missing.push((list, label));
                }
            }
        }
    }
    assert!(missing.is_empty(), "folded away: {missing:?}");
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
    press_in(&mut h, "Terminal", "Duplicate");
    assert_eq!((rows(&h), head(&mut h)), (n + 1, at + 1), "one more terminal, one undo step");
    key(&mut h, Key::Z, Modifiers::COMMAND);

    pick(&mut h, "1");
    press_in(&mut h, "Terminal", "Its page");
    let page = h.state().panel.active.unwrap();
    assert!(d.representations_of(Subject::Device(strip)).any(|(_, r)| r.page == page));
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);

    // The strips have buttons of their own, also after a terminal was picked.
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(4);
    pick(&mut h, "1");
    h.state_mut().dialogs.reports.as_mut().unwrap().strips_focus = true;
    h.run_steps(3);
    let was = doc(&mut h).devices().keys().copied().collect::<Vec<_>>();
    press_in(&mut h, "Strip", "Duplicate");
    let copy = *doc(&mut h).devices().keys().find(|c| !was.contains(c)).expect("a new strip");
    let d2 = doc(&mut h);
    let positions = |c| ecad_electrical::terminal_strips::accessories::positions(&d2, c).len();
    assert_eq!(positions(copy), positions(strip), "it has the same terminals");
    assert_eq!(d2.connection_points_of(copy).count(), 0, "none is drawn");
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().strip_list.selected(), Some(copy), "the copy is the strip picked");
    assert!(!greyed_in(&h, "Strip", "Duplicate"), "and the buttons act on it");
    press_in(&mut h, "Strip", "Delete");
    assert_eq!(doc(&mut h).devices().len(), was.len(), "the copy alone went");

    h.state_mut().dialogs.reports.as_mut().unwrap().strip_list.table.selection.set([strip]);
    h.run_steps(3);
    press_in(&mut h, "Strip", "Delete");
    let left = doc(&mut h);
    assert!(!left.devices().contains_key(&strip) && left.devices().len() + 1 == d.devices().len());
}

#[test]
fn a_plc_slot_and_a_node_are_duplicated_and_deleted_from_the_ribbon() {
    use crate::plc::counts_on_the_demo as plc;
    let (_tmp, mut h, _) = demo("rows-plc");
    let node = plc::node(&mut h, "plccpu", 8);
    let slot = plc::slot(&mut h, &node, "plcdi", 16);
    plc::slot(&mut h, &node, "plcdq", 8);
    plc::run(&mut h, "plcchannel", serde_json::json!({"slot": slot.hex(), "channel": 2, "text": "Door closed", "plc_variable": "Door_Closed"}))
        .unwrap();
    plc::pick(&mut h, node);
    let picked = |h: &H| plc::view(h).picked();
    let tile = plc::view(&h).tiles.iter().position(|t| t.slot() == Some(slot)).expect("the slot's tile");
    h.state_mut().dialogs.reports.as_mut().unwrap().io.handle(ecad_app::workspace::ListAction::Tile(tile));
    h.run_steps(6);
    assert_eq!(picked(&h), Some(slot));
    let d = doc(&mut h);
    let data = |d: &ecad_model::Document, c: DeviceId| match &d.devices()[&c].device_type {
        ecad_model::DeviceType::PlcSlot(m) => m.clone(),
        other => panic!("not a slot: {other:?}"),
    };
    let was = data(&d, slot);

    let (before, at) = (devices(&mut h), head(&mut h));
    in_plc(&mut h, "Slot", "Duplicate");
    assert_eq!(head(&mut h), at + 1, "one undo step");
    let copy = *devices(&mut h).iter().find(|c| !before.contains(c)).expect("a new slot");
    let is = data(&doc(&mut h), copy);
    assert_eq!((is.node, &is.plc_type, is.channel_count()), (Some(node), &was.plc_type, was.channel_count()));
    let after = doc(&mut h);
    let same = after.plc_slots(node).filter(|c| data(&after, *c).slot_number == is.slot_number).count();
    assert_eq!(same, 1, "it has a slot of its own");
    assert!(is.channels().iter().all(|(_, c)| c.text.is_none() && c.plc_variable.is_none() && c.address.is_none()), "nothing is wired to it");
    assert_eq!(picked(&h), Some(copy), "the copy is picked");
    assert!(greyed_in_panel(&mut h, "Slot", "On panel"), "it is nowhere yet");
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert!(devices(&mut h).contains(&copy), "Del is for what the channels' table has picked");
    in_plc(&mut h, "Slot", "Delete");
    assert_eq!(devices(&mut h), before, "the copy alone went");

    // The node takes its slots with it.
    let slots = |h: &mut H, n: DeviceId| {
        let d = doc(h);
        let mut v: Vec<_> = d.plc_slots(n).map(|c| (data(&d, c).slot_number, data(&d, c).plc_type)).collect();
        v.sort_by_key(|(s, _)| *s);
        v
    };
    h.state_mut().dialogs.reports.as_mut().unwrap().io.handle(ecad_app::workspace::ListAction::NodeAddresses);
    h.run_steps(6);
    assert_eq!(picked(&h), Some(node));
    let at = head(&mut h);
    // The key goes to what was picked last.
    key(&mut h, Key::D, Modifiers::COMMAND);
    assert_eq!(head(&mut h), at + 1, "one undo step");
    let new = picked(&h).unwrap();
    assert!(new != node && !before.contains(&new), "the new node is picked");
    assert_eq!(slots(&mut h, new), slots(&mut h, node));
    let tags: std::collections::BTreeSet<_> = doc(&mut h).devices().values().filter_map(|x| x.tag().map(str::to_string)).collect();
    assert_eq!(tags.len(), doc(&mut h).devices().values().filter(|x| x.tag().is_some()).count(), "every tag is its own");
    in_plc(&mut h, "Node", "Delete");
    assert!(!devices(&mut h).contains(&new), "Delete of the node's group takes the node");
}

/// Several picked rows are duplicated, and deleted, in one undo step, in the lists of devices, wires and terminals.
#[test]
fn several_picked_rows_are_duplicated_and_deleted_in_one_step() {
    let (_tmp, mut h, _) = demo("rows-several");
    let k = relay(&mut h);
    let d = doc(&mut h);
    let motor = *d.devices().iter().find(|(_, x)| matches!(x.device_type, ecad_model::DeviceType::Motor(_)) && x.part_of.is_none()).unwrap().0;
    let before = devices(&mut h);
    pick_devices(&mut h, &[k, motor]);
    assert!(ribbon_greyed(&h, "Its page"), "one page is gone to, so one row is picked for it");
    let at = head(&mut h);
    ribbon(&mut h, "Duplicate");
    assert_eq!(head(&mut h), at + 1, "one undo step");
    let copies = picked_devices(&h);
    assert!(copies.len() == 2 && copies.iter().all(|c| !before.contains(c)), "both copies are picked: {copies:?}");
    assert!(says(&h, &["-K12, -M02"]), "copied in the order the list shows");
    key(&mut h, Key::Delete, Modifiers::NONE);
    assert_eq!(devices(&mut h), before, "both went");

    pick_devices(&mut h, &[k, motor]);
    hover(&mut h, "Delete");
    assert!(says(&h, &["symbols", "on the panel"]), "the button says what goes with them");
    let at = head(&mut h);
    ribbon(&mut h, "Delete");
    assert_eq!(head(&mut h), at + 1, "one undo step");
    assert!(devices(&mut h).iter().all(|c| ![k, motor].contains(c)));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(devices(&mut h), before, "one undo brings both back");

    // Terminals: the levels of one are one, and each picked gets a spare after it.
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(8);
    let strip = h.state().dialogs.reports.as_ref().unwrap().strip_list.selected().unwrap();
    let positions = |h: &mut H| ecad_electrical::terminal_strips::accessories::positions(&doc(h), strip);
    let was = positions(&mut h);
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connection_points;
    let is = |k: &_, labels: &[&str]| matches!(v.source.row(*k), Some(ecad_app::terminal_strips::plan::PlanRow::Block { row, .. }) if labels.contains(&row.label.as_str()));
    let two: Vec<_> = v.table.view.visible_keys().into_iter().filter(|k| is(k, &["1", "2"])).collect();
    v.table.selection.set(two);
    h.run_steps(3);
    let at = head(&mut h);
    press_in(&mut h, "Terminal", "Duplicate");
    assert_eq!((positions(&mut h).len(), head(&mut h)), (was.len() + 2, at + 1));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(positions(&mut h), was);
}
