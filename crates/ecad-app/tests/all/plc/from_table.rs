//! Project ▸ PLC adds nodes and slots on no page (`plcadd`), on the demo (which has no PLC yet): a node
//! headed by a CPU, a slot in a free place of the node shown with no symbol until Add to project draws it, and a
//! second node headed by a bus coupler.

use ecad_app::shell::ListsView;
use ecad_electrical::plc::node::{NodeRef, node_ref};
use ecad_model::{DeviceId, Subject};
use egui_kittest::kittest::Queryable;
use std::collections::BTreeSet;

use crate::common::ById;
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// Click the ribbon button `label`, then PLC type `ty` where it is asked; the one device it added.
fn adds(h: &mut H, label: &str, ty: &str) -> DeviceId {
    let before: BTreeSet<DeviceId> = doc(h).devices().keys().copied().collect();
    h.get_by_label(label).click();
    h.run_steps(6);
    h.get_by_id(&format!("ecad.plc.add.{ty}")).click();
    h.run_steps(6);
    let new: Vec<DeviceId> = doc(h).devices().keys().copied().filter(|c| !before.contains(c)).collect();
    let d = doc(h);
    let slots: Vec<DeviceId> = new.iter().copied().filter(|c| ecad_electrical::plc::slot_kind_of(&d, *c).is_some()).collect();
    assert_eq!((slots.len(), new.len()), (1, if label == "Add node" { 2 } else { 1 }), "{label} adds one slot, and its node: {new:?}");
    slots[0]
}

#[test]
fn add_node_and_add_slot_make_devices_on_no_page() {
    let (_tmp, mut h, _) = demo("plcadd");
    h.state_mut().show_project_tab(ListsView::Plc);
    h.run_steps(6);
    let own = ecad_electrical::plc::node::nodes(&doc(&mut h));
    let cpu = adds(&mut h, "Add node", "CPU");
    let NodeRef::Node(first) = node_ref(&doc(&mut h), cpu) else { panic!("in the node it starts") };
    let nodes: BTreeSet<DeviceId> = ecad_electrical::plc::node::nodes(&doc(&mut h)).into_iter().collect();
    assert_eq!(nodes, own.into_iter().chain([first]).collect(), "one more than the demo has");
    assert_eq!(doc(&mut h).representations_of(Subject::Device(cpu)).count(), 0, "not on a page");
    let slot = adds(&mut h, "Add slot", "DI");
    assert_eq!(node_ref(&doc(&mut h), slot), NodeRef::Node(first), "in the node shown");
    assert_eq!(doc(&mut h).representations_of(Subject::Device(slot)).count(), 0, "not on a page");
    ok(&mut h, &format!(r#"plcpage {{"slot": "{}"}}"#, slot.hex()));
    assert!(doc(&mut h).representations_of(Subject::Device(slot)).count() > 0, "Add to project draws it");
    let coupler = adds(&mut h, "Add node", "IM");
    assert!(matches!(node_ref(&doc(&mut h), coupler), NodeRef::Node(n) if n != first), "a second node");
}
