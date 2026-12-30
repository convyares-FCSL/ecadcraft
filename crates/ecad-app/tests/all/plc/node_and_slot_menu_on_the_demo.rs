//! On the demo project, a right-click on a PLC node or slot: go to, properties, add to project, duplicate and delete, on its
//! tile, in the Device browser and in Devices. What does not apply is greyed, and the ribbon's Node and Slot groups do the same.

use super::add_to_project_on_the_demo::{click, drawn_on};
use super::counts_on_the_demo::{H, demo, iolist, node, pick, run, slot, view};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::{open_panel, take};
use ecad_app::shell::{LeftTab, ListsView, Workspace};
use ecad_model::DeviceId;
use eframe::egui::Modifiers;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

const GO_TO: &str = "ecad.plc.menu.goto";
const PROPERTIES: &str = "ecad.plc.menu.properties";
const TO_PROJECT: &str = "ecad.plc.menu.toproject";
const DUPLICATE: &str = "ecad.plc.menu.duplicate";
const DELETE: &str = "ecad.plc.menu.delete";

fn menu(h: &mut H, tile: &str) {
    h.get_by_id(tile).click_secondary();
    h.run_steps(6);
}

/// The items of the open menu that can be chosen.
fn offered(h: &H) -> Vec<&'static str> {
    [GO_TO, PROPERTIES, TO_PROJECT, DUPLICATE, DELETE].into_iter().filter(|i| !h.get_by_id(i).accesskit_node().is_disabled()).collect()
}

fn tag(h: &mut H, c: DeviceId) -> String {
    ecad_electrical::devices::tags::tag_words(&doc(h), c)
}

fn addresses(h: &mut H, c: DeviceId) -> Vec<String> {
    iolist(h, c).iter().map(|r| r["address"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_slots_tile_has_a_menu_that_goes_to_it_adds_duplicates_and_deletes_it() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    let a = slot(&mut h, &n, "plcdi", 8);
    let b = slot(&mut h, &n, "plcdi", 8);
    // A first byte typed on the one copied: its copy cannot have it too.
    run(&mut h, "plcaddress", json!({"slot": a.hex(), "input_start": 20})).unwrap();
    pick(&mut h, n);

    menu(&mut h, "ecad.plc.tile.1");
    assert_eq!(view(&h).picked_slots(), [a], "a right-click picks it");
    assert_eq!(offered(&h), [PROPERTIES, TO_PROJECT, DUPLICATE, DELETE], "it is on no page to go to");
    take(&h, &deltas, "menu-slot.png");
    click(&mut h, DUPLICATE);
    let of: Vec<DeviceId> = view(&h).tiles.iter().filter_map(|t| t.slot()).collect();
    assert_eq!(of.len(), 4);
    let copy = of[3];
    let tags: std::collections::BTreeSet<String> = of.iter().map(|c| tag(&mut h, *c)).collect();
    assert_eq!(tags.len(), 4, "{tags:?}");
    let all: Vec<String> = [a, b, copy].iter().flat_map(|c| addresses(&mut h, *c)).collect();
    let once: std::collections::BTreeSet<&String> = all.iter().collect();
    assert_eq!(once.len(), all.len(), "{all:?}");

    // Two picked: the menu of either is for both, and one undo takes both back.
    click(&mut h, "ecad.plc.tile.2");
    h.get_by_id("ecad.plc.tile.3").click_modifiers(Modifiers::COMMAND);
    h.run_steps(6);
    menu(&mut h, "ecad.plc.tile.2");
    assert_eq!(view(&h).picked_slots(), [b, copy]);
    click(&mut h, DELETE);
    assert!([b, copy].iter().all(|c| !doc(&mut h).devices().contains_key(c)));
    run(&mut h, "u", json!({})).unwrap();
    assert!([b, copy].iter().all(|c| doc(&mut h).devices().contains_key(c)), "one step");

    // Asked for from the menu, and then on its page, which Go to shows again.
    pick(&mut h, n);
    menu(&mut h, "ecad.plc.tile.1");
    click(&mut h, TO_PROJECT);
    click(&mut h, ecad_app::plc::add_slots::ADD);
    let page = drawn_on(&mut h, a)[0];
    let other = doc(&mut h).page_order()[0];
    h.state_mut().show_page(other).unwrap();
    pick(&mut h, n);
    menu(&mut h, "ecad.plc.tile.1");
    assert!(offered(&h).contains(&GO_TO));
    click(&mut h, GO_TO);
    assert_eq!((h.state().panel.active, h.state().shell.state.workspace), (Some(page), Workspace::Draw));

    // Once every slot is drawn, there is none to add.
    for c in [view(&h).tiles[0].slot().unwrap(), b, copy] {
        run(&mut h, "plcpage", json!({"slot": c.hex()})).unwrap();
    }
    pick(&mut h, n);
    menu(&mut h, "ecad.plc.tile.1");
    assert_eq!(offered(&h), [GO_TO, PROPERTIES, DUPLICATE, DELETE]);
}

#[test]
fn a_nodes_tile_has_the_same_menu_and_its_page_is_shown_once_added() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let own = ecad_electrical::plc::node::nodes(&doc(&mut h)).len();
    let n = node(&mut h, "plccpu", 8);
    slot(&mut h, &n, "plcdi", 8);
    pick(&mut h, n);
    let name = view(&h).picks[view(&h).chip].name.clone();
    menu(&mut h, &name);
    assert_eq!(offered(&h), [PROPERTIES, TO_PROJECT, DUPLICATE, DELETE]);
    take(&h, &deltas, "menu-node.png");
    click(&mut h, TO_PROJECT);
    let before = doc(&mut h).page_order().to_vec();
    click(&mut h, ecad_app::pages::add_page::ADD);
    let made = doc(&mut h).page_order().iter().copied().find(|p| !before.contains(p)).expect("a page of the PLC nodes");
    assert_eq!((h.state().panel.active, h.state().shell.state.workspace), (Some(made), Workspace::Draw));

    pick(&mut h, n);
    menu(&mut h, &name);
    assert_eq!(offered(&h), [GO_TO, PROPERTIES, TO_PROJECT, DUPLICATE, DELETE]);
    click(&mut h, DUPLICATE);
    let d = doc(&mut h);
    let nodes = ecad_electrical::plc::node::nodes(&d);
    let tags: std::collections::BTreeSet<String> = nodes.iter().map(|x| ecad_electrical::devices::tags::tag_words(&d, *x)).collect();
    assert_eq!((nodes.len(), tags.len()), (own + 2, own + 2), "the demo's, the one made and its copy: {tags:?}");
}

#[test]
fn the_device_browser_and_devices_have_the_same_menu_on_a_slot() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    let c = slot(&mut h, &n, "plcdi", 8);

    let first = doc(&mut h).page_order()[0];
    h.state_mut().show_page(first).unwrap();
    open_panel(&mut h, LeftTab::Devices);
    h.state_mut().panel.devices.filter = tag(&mut h, c);
    h.run_steps(6);
    let entry = h.state().panel.devices.source.row(c).unwrap().entry.clone();
    let of = format!("Device {}: {}", entry.shown().unwrap(), entry.description);
    h.get_by_label(&of).click_secondary();
    h.run_steps(6);
    assert_eq!(offered(&h), [PROPERTIES, TO_PROJECT, DUPLICATE, DELETE]);
    take(&h, &deltas, "menu-browser.png");
    click(&mut h, TO_PROJECT);
    assert!(h.query_by_id(ecad_app::plc::add_slots::ADD).is_some());
    click(&mut h, ecad_app::plc::add_slots::CANCEL);

    h.state_mut().show_list(ListsView::Devices);
    h.run_steps(6);
    h.get_by_label(&of).click_secondary();
    h.run_steps(6);
    assert!(h.get_by_label("Go to").accesskit_node().is_disabled(), "on no page yet");
    take(&h, &deltas, "menu-devices.png");
    // The ribbon has one for the list itself.
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    h.query_all_by_label("Add to project").find(|x| !ribbon.contains(x.rect().center())).unwrap().click();
    h.run_steps(6);
    click(&mut h, ecad_app::plc::add_slots::ADD);
    assert_eq!(drawn_on(&mut h, c).len(), 1);
}
