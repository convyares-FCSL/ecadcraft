//! Joining an existing device on the demo project, as the review tried: picking a contact offers the devices that can
//! take one (the contactor -K01 first among them), and never a device that cannot (the motor); picking the breaker
//! -Q01 offers symbols it can take, never a motor.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::library::search::{Pick, choices};
use ecad_electrical::symbols::StarterKey;

#[test]
fn the_join_choices_offer_only_what_can_join() {
    let tmp = tempfile::Builder::new().prefix("ecad-join-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let (contact, q01) =
        p.read(&mut t.cad.session, |p, _| (choices(p, &Pick::Symbol(StarterKey::No)), choices(p, &Pick::Device("-Q01".into())))).unwrap();
    let joins: Vec<&str> = contact.iter().filter_map(|c| c.device.as_deref()).collect();
    assert!(contact[0].device.is_none(), "a new device first: {contact:?}");
    assert_eq!(joins.first().copied(), Some("-K01"), "the contactor first: {joins:?}");
    assert!(!joins.contains(&"-M01"), "a motor takes no contact: {joins:?}");
    assert!(!q01.is_empty(), "the breaker takes some symbol");
    assert!(q01.iter().all(|c| !matches!(c.symbol, StarterKey::Motor3 | StarterKey::Motor1)), "no motor for -Q01: {q01:?}");
}

/// The reset coil is offered on the relay that has its set coil, as its contacts are, and then no more.
#[test]
fn the_other_coil_of_a_latching_relay_is_offered() {
    use ecad_electrical::devices::next_symbol::{What, next};
    let mut d = crate::checks::miswired::Drawn::new("other-coil");
    let doc = |d: &mut crate::checks::miswired::Drawn| crate::pages::project_panel::doc(&mut d.h);
    let offered = |d: &mut crate::checks::miswired::Drawn, symbol| {
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        let (on, by) = p.read(&mut t.cad.session, |p, _| (choices(p, &Pick::Symbol(symbol)), choices(p, &Pick::Device("-K87".into())))).unwrap();
        let of_symbol = on.into_iter().find(|c| c.device.as_deref() == Some("-K87")).map(|c| c.text);
        (of_symbol, by.iter().any(|c| c.symbol == symbol))
    };
    let c: ecad_model::DeviceId = serde_json::from_value(d.place("coil_set", "K87", [100.0, 200.0])["device"].clone()).unwrap();
    let (on, by) = offered(&mut d, StarterKey::CoilReset);
    assert!(on.is_some_and(|text| text.ends_with("B1/B2")) && by, "offered from the symbol and from the device");
    assert_eq!(offered(&mut d, StarterKey::CoilSet), (None, false), "it has that one");
    let first = next(&doc(&mut d), c).symbols().first().cloned().unwrap();
    assert_eq!((first.what, first.labels), (What::Starter(StarterKey::CoilReset), vec!["B1".to_string(), "B2".into()]));
    d.place("coil_reset", "K87", [140.0, 200.0]);
    assert_eq!(offered(&mut d, StarterKey::CoilReset), (None, false));
    assert!(next(&doc(&mut d), c).symbols().is_empty());
    // One coil that does both has no other.
    let single: ecad_model::DeviceId = serde_json::from_value(d.place("coil_latching", "K88", [180.0, 200.0])["device"].clone()).unwrap();
    assert!(next(&doc(&mut d), single).symbols().is_empty());
}
