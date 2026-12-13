//! Project ▸ PLC adds nodes and cards on no page (`plcadd`), on the demo (which has no PLC yet): the first node
//! is a CPU, a card lands in a free slot of the node shown with no symbol until Make its page draws it, and a
//! later node is a bus coupler.

use ecad_app::shell::ListsView;
use ecad_electrical::plc::rack::{RackRef, rack_ref};
use ecad_model::{DeviceId, Subject};
use egui_kittest::kittest::Queryable;
use std::collections::BTreeSet;

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// Click the ribbon button `label`; the one device it added.
fn adds(h: &mut H, label: &str) -> DeviceId {
    let before: BTreeSet<DeviceId> = doc(h).devices().keys().copied().collect();
    h.get_by_label(label).click();
    h.run_steps(6);
    let new: Vec<DeviceId> = doc(h).devices().keys().copied().filter(|c| !before.contains(c)).collect();
    assert_eq!(new.len(), 1, "{label} adds one device: {new:?}");
    new[0]
}

#[test]
fn add_node_and_add_slot_make_devices_on_no_page() {
    let (mut h, dir, _) = demo("plcadd");
    h.state_mut().show_project_tab(ListsView::Plc);
    h.run_steps(6);
    let cpu = adds(&mut h, "Add node");
    assert!(ecad_electrical::plc::rack::racks(&doc(&mut h)).contains(&cpu), "a node");
    assert_eq!(doc(&mut h).representations_of(Subject::Device(cpu)).count(), 0, "not on a page");
    let card = adds(&mut h, "Add slot");
    assert_eq!(rack_ref(&doc(&mut h), card), RackRef::Rack(cpu), "in the node shown");
    assert_eq!(doc(&mut h).representations_of(Subject::Device(card)).count(), 0, "not on a page");
    ok(&mut h, &format!(r#"plcpage {{"card": "{}"}}"#, card.hex()));
    assert!(doc(&mut h).representations_of(Subject::Device(card)).count() > 0, "Make its page draws it");
    let coupler = adds(&mut h, "Add node");
    assert_ne!(coupler, cpu);
    assert!(ecad_electrical::plc::rack::racks(&doc(&mut h)).contains(&coupler), "a second node");
    let _ = std::fs::remove_dir_all(dir);
}
