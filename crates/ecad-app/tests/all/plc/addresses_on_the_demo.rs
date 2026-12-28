//! On the demo project, a node's addresses given in one go: what will change is shown before anything is written, an
//! address typed by hand stays unless asked, and two channels on one address are always said.

use super::counts_on_the_demo::{H, demo, iolist, node, run, slot};
use super::set_in_properties_on_the_demo::{reads, show_slot, type_over};
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_model::DeviceId;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

const FIRST_INPUT: &str = "ecad.plc.addresses.input";
const CHANGE: &str = "Change addresses";

fn head(h: &mut H) -> u64 {
    let p = h.state().project().unwrap().clone();
    p.read(&mut h.state_mut().cad.session, |p, _| p.ledger.head()).unwrap()
}

/// The addresses of slot `c`'s channels, as the I/O list gives them.
fn addresses(h: &mut H, c: DeviceId) -> Vec<String> {
    iolist(h, c).iter().map(|r| r["address"].as_str().unwrap_or_default().trim_end_matches('*').to_string()).collect()
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(6);
}

/// A node with two input slots and an output slot; channel 3 of the first has an address typed by hand.
fn typed_node(h: &mut H) -> (DeviceId, [DeviceId; 3]) {
    let n = node(h, "plccpu", 8);
    let slots = [slot(h, &n, "plcdi", 16), slot(h, &n, "plcdi", 8), slot(h, &n, "plcdq", 16)];
    run(h, "plcchannel", json!({"slot": slots[0].hex(), "channel": 3, "address": "I6.0"})).unwrap();
    (n, slots)
}

#[test]
fn a_nodes_addresses_change_in_one_go_after_what_changes_is_shown() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (n, [a, b, q]) = typed_node(&mut h);
    let was = [a, b, q].map(|c| addresses(&mut h, c));
    assert_eq!((was[0][0].as_str(), was[0][3].as_str(), was[1][0].as_str()), ("I0.0", "I6.0", "I2.0"));

    // The ribbon's Addresses goes to the node's, whatever slot is picked.
    show_slot(&mut h, n, b);
    let ribbon = h.query_all_by_label("Addresses").next().expect("on the ribbon");
    ribbon.click();
    h.run_steps(6);
    // The first input byte typed: every input moves, nothing is written yet.
    let at = head(&mut h);
    type_over(&mut h, FIRST_INPUT, "4");
    take(&h, &deltas, "addresses-preview.png");
    assert!(reads(&h, "I2.0 \u{2013} I2.7 \u{2192} I6.0 \u{2013} I6.7"), "before and after, for each slot");
    assert!(reads(&h, "1 address typed by hand stays"));
    // The typed I6.0 meets the second slot's new first address: said before it happens.
    assert!(reads(&h, "I6.0 is the address of"));
    assert_eq!(head(&mut h), at, "nothing written");
    click(&mut h, "Cancel");
    assert_eq!((head(&mut h), reads(&h, CHANGE)), (at, false));

    // Accepted: one step for the whole node, the typed one kept, and Checks says what is shared.
    type_over(&mut h, FIRST_INPUT, "4");
    click(&mut h, CHANGE);
    assert_eq!(head(&mut h), at + 1);
    assert_eq!((addresses(&mut h, a)[0].as_str(), addresses(&mut h, a)[3].as_str()), ("I4.0", "I6.0"));
    assert_eq!((addresses(&mut h, b)[0].as_str(), addresses(&mut h, q)), ("I6.0", was[2].clone()));
    let twice = run(&mut h, "checks", json!({"kinds": ["address-twice"]})).unwrap();
    assert_eq!(twice["checks"].as_array().unwrap().len(), 1, "{twice}");

    // Asked for: the typed one follows too, and then nothing is shared.
    h.get_by_id("ecad.plc.addresses.replace").click();
    h.run_steps(6);
    assert!(reads(&h, "I6.0 \u{2192} I4.3") && !reads(&h, "is the address of"));
    click(&mut h, CHANGE);
    assert_eq!(addresses(&mut h, a)[3], "I4.3");
    let twice = run(&mut h, "checks", json!({"kinds": ["address-twice"]})).unwrap();
    assert!(twice["checks"].as_array().unwrap().is_empty(), "{twice}");
    // A byte that is none is said, and cannot be accepted.
    let at = head(&mut h);
    type_over(&mut h, FIRST_INPUT, "x");
    assert!(reads(&h, "is not a whole number of bytes"));
    click(&mut h, CHANGE);
    assert_eq!(head(&mut h), at);
}

#[test]
fn a_slots_address_style_is_set_in_its_panel_after_what_changes_is_shown() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (n, [a, b, _]) = typed_node(&mut h);
    show_slot(&mut h, n, b);
    let at = head(&mut h);
    h.get_by_id("ecad.plc.slot.editor.style").click();
    h.run_steps(4);
    click(&mut h, "%I2.3");
    take(&h, &deltas, "slot-style-preview.png");
    assert!(reads(&h, "I2.0 \u{2013} I2.7 \u{2192} %I2.0 \u{2013} %I2.7"));
    assert!(!reads(&h, "typed by hand"), "the typed one is on another slot");
    assert_eq!(head(&mut h), at, "nothing written");
    click(&mut h, CHANGE);
    assert_eq!((addresses(&mut h, b)[0].as_str(), addresses(&mut h, a)[0].as_str()), ("%I2.0", "I0.0"), "this slot only");

    // However an address is written, it is the same address: I2.0 typed on the other slot meets %I2.0.
    run(&mut h, "plcchannel", json!({"slot": a.hex(), "channel": 3, "address": "I2.0"})).unwrap();
    let twice = run(&mut h, "checks", json!({"kinds": ["address-twice"]})).unwrap();
    assert_eq!(twice["checks"].as_array().unwrap().len(), 1, "{twice}");
}

#[test]
fn the_command_says_the_same_and_a_dry_run_writes_nothing() {
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let (n, [a, ..]) = typed_node(&mut h);
    let at = head(&mut h);
    let ask = |dry: bool| json!({"node": n.hex(), "input_start": 4, "dry_run": dry});
    let said = run(&mut h, "plcaddress", ask(true)).unwrap();
    assert_eq!((head(&mut h), said["changed"].clone()), (at, json!(false)));
    let same = |v: &Value| (v["slots"].clone(), v["typed"].clone(), v["twice"].clone());
    let done = run(&mut h, "plcaddress", ask(false)).unwrap();
    assert_eq!((same(&said), done["changed"].clone()), (same(&done), json!(true)));
    assert_eq!((done["typed"].clone(), done["twice"].as_array().unwrap().len()), (json!(1), 1), "{done}");
    assert!(done["message"].as_str().unwrap().contains("I6.0 is the address of"), "{done}");
    // One slot's typed addresses are cleared on their own.
    run(&mut h, "plcaddress", json!({"slot": a.hex(), "clear_typed": true})).unwrap();
    assert_eq!(addresses(&mut h, a)[3], "I4.3");
}
