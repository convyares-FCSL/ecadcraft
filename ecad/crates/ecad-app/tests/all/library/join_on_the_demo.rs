//! Joining an existing device on the demo project, as the review tried: picking a contact offers the devices that can
//! take one (the contactor -K01 first among them), and never a device that cannot (the motor); picking the breaker
//! -Q01 offers symbols it can take, never a motor.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::library::search::{Pick, choices};
use ecad_electrical::symbols::StarterKey;

#[test]
fn the_join_choices_offer_only_what_can_join() {
    let dir = std::env::temp_dir().join(format!("ecad-join-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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
    let _ = std::fs::remove_dir_all(&dir);
}
