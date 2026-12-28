//! A device's contact offer on the demo, as an emergency stop is drawn: two contact blocks with the same numbers
//! (`1/2 NC, 1/2 NC`) keep them, and the device's first contact can take its numbers from an offer given with it.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::{Value, json};

fn opened() -> (tempfile::TempDir, egui_kittest::Harness<'static, ecad_app::shell::app::App>) {
    let tmp = tempfile::Builder::new().prefix("ecad-offer-demo-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Emergency stop"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    (tmp, h)
}

fn labels(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect()
}

/// Two NC blocks offered with the same numbers are drawn 1-2 and 1-2, as the part is marked; a block past the offer
/// still takes the next free numbers.
#[test]
fn two_contact_blocks_offered_with_the_same_numbers_keep_them() {
    let (_tmp, mut h) = opened();
    let head = h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [100, 300]})).unwrap();
    let device = head["device"].clone();
    h.state_mut().cad.run("setprop", json!({"device": device, "key": "contacts", "value": "1/2 NC, 1/2 NC"})).unwrap();
    let a = h.state_mut().cad.run("place", json!({"symbol": "nc", "at": [140, 300], "device": device})).unwrap();
    let b = h.state_mut().cad.run("place", json!({"symbol": "nc", "at": [180, 300], "device": device})).unwrap();
    assert_eq!(labels(&a), ["1", "2"]);
    assert_eq!(labels(&b), ["1", "2"], "the second block keeps the offered numbers");
    assert_ne!(a["connection_points"][0]["connection_point"], b["connection_points"][0]["connection_point"], "two blocks, two points");
    // Both blocks are the offered ones: nothing is drawn beyond the offer.
    let checks = h.state_mut().cad.run("checks", json!({})).unwrap().to_string();
    let tag = head["tag"].as_str().unwrap();
    assert!(!(checks.contains("too-many-contacts") && checks.contains(tag)), "{tag} is not over its offer: {checks}");
    let c = h.state_mut().cad.run("place", json!({"symbol": "nc", "at": [220, 300], "device": device})).unwrap();
    assert!(!labels(&c).contains(&"1".to_string()), "a block past the offer takes free numbers: {:?}", labels(&c));
    let checks = h.state_mut().cad.run("checks", json!({})).unwrap().to_string();
    assert!(checks.contains("too-many-contacts") && checks.contains(tag), "the third block is past the offer: {checks}");
}

/// The first contact of a new device follows the offer given with it (`place {contacts}`), and the next block too.
#[test]
fn a_new_devices_first_contact_follows_the_offer_given_with_it() {
    let (_tmp, mut h) = opened();
    let first = h.state_mut().cad.run("place", json!({"symbol": "pbnc", "at": [100, 300], "contacts": "1/2 NC, 1/2 NC"})).unwrap();
    assert_eq!(labels(&first), ["1", "2"], "the first contact takes the offer's numbers");
    let second = h.state_mut().cad.run("place", json!({"symbol": "nc", "at": [140, 300], "device": first["device"]})).unwrap();
    assert_eq!(labels(&second), ["1", "2"]);
    let id: ecad_model::DeviceId = serde_json::from_value(first["device"].clone()).unwrap();
    let offer = ecad_electrical::references::devices::parse::offer_of(&doc(&mut h), id).map(|(text, _)| text);
    assert!(offer.as_deref().is_some_and(|t| t.contains("1/2 NC")), "the device holds the offer: {offer:?}");
    // The offer goes with a new device only.
    let joined = h.state_mut().cad.run("place", json!({"symbol": "nc", "at": [180, 300], "device": first["device"], "contacts": "2NC"}));
    assert!(joined.is_err(), "{joined:?}");
}
