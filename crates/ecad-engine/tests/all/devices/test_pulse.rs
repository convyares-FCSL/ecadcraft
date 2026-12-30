//! `testpulse` (docs/user/wires.md, "Test pulses"): what a connection point or a PLC channel says it does with a test pulse,
//! and what a safety potential says of its own.

use ecad_model::objects::test_pulse::PulseUse;
use serde_json::json;

use crate::common::{H, id, place, tmp_dir};

#[test]
fn a_point_expects_the_pulse_of_another_device_and_is_cleared_again() {
    let mut h = H::new(0x0106_0001);
    place(&mut h, "coil", (100.0, 200.0));
    place(&mut h, "coil", (150.0, 200.0));
    let v = h.run("testpulse", json!({"device": "-K01", "point": "A1", "use": "expects", "name": "T1", "from": "-K02"})).unwrap();
    assert_eq!((&v["changed"], &v["at"], &v["test_pulse"]), (&json!(true), &json!("-K01:A1"), &json!("expects T1 of -K02")));
    let doc = h.doc();
    let (k1, k2) = (doc.components_tagged("-K01")[0], doc.components_tagged("-K02")[0]);
    let said = |doc: &ecad_model::Document| {
        doc.connection_points_of(k1).filter_map(|(_, t)| Some((t.label.as_deref()?.to_string(), t.test_pulse.clone()?))).collect::<Vec<_>>()
    };
    let all = said(&doc);
    assert_eq!(all.len(), 1, "A1 alone: {all:?}");
    assert_eq!((all[0].0.as_str(), all[0].1.pulse_use, all[0].1.from), ("A1", PulseUse::Expects, Some(k2)));
    // The same again changes nothing.
    let head = h.head();
    let again = h.run("testpulse", json!({"device": "-K01", "point": "A1", "use": "expects", "name": "T1", "from": "-K02"})).unwrap();
    assert_eq!((again["changed"].clone(), h.head()), (json!(false), head));
    let v = h.run("testpulse", json!({"device": "-K01", "point": "A1"})).unwrap();
    assert!(v.get("test_pulse").is_none(), "{v}");
    assert!(said(&h.doc()).is_empty());
    h.check();
}

/// A pulse of the point's own device names no device: T1 of -K01 and T1 of -K02 are two pulses.
#[test]
fn a_pulse_with_no_device_named_is_its_own_devices() {
    let mut h = H::new(0x0106_0002);
    place(&mut h, "coil", (100.0, 200.0));
    place(&mut h, "coil", (150.0, 200.0));
    for (d, says) in [("-K01", "gives T1 of -K01"), ("-K02", "gives T1 of -K02")] {
        let v = h.run("testpulse", json!({"device": d, "point": "A1", "use": "gives", "name": "T1", "from": d})).unwrap();
        assert_eq!(v["test_pulse"], json!(says));
    }
    let doc = h.doc();
    let pulses: Vec<_> = ["-K01", "-K02"]
        .iter()
        .map(|t| {
            let c = doc.components_tagged(t)[0];
            let p = doc.connection_points_of(c).find_map(|(_, x)| x.test_pulse.clone()).unwrap();
            assert_eq!(p.from, None, "its own device is not stored");
            p.pulse(c)
        })
        .collect();
    assert_ne!(pulses[0], pulses[1]);
}

#[test]
fn a_plc_channel_gives_a_pulse_and_it_is_kept_in_the_file() {
    let mut h = H::new(0x0106_0003);
    let v = h.run("place", json!({"symbol": "plcdq", "at": [70, 250]})).unwrap();
    let slot: ecad_model::DeviceId = id(&v, "device");
    let tag = ecad_electrical::devices::tags::tag_words(&h.doc(), slot);
    let v = h.run("testpulse", json!({"device": tag, "channel": 1, "use": "gives", "name": "T2"})).unwrap();
    assert_eq!(v["test_pulse"], json!(format!("gives T2 of {tag}")));
    let e = h.run("testpulse", json!({"device": tag, "channel": 900, "use": "gives", "name": "T2"})).unwrap_err();
    assert!(e.contains("has no channel 900"), "{e}");
    let mut again = crate::styles::contracts::save_and_reopen(h, &tmp_dir("test-pulse"), "pulses", 0x0106_0004);
    let doc = again.doc();
    let first = ecad_electrical::plc::channels::first_number(&doc, slot);
    let card = ecad_electrical::plc::edit::slot_of(&doc, slot).unwrap();
    let kept: Vec<_> = (0..32).filter_map(|i| Some((i + first, card.channel(i)?.test_pulse.clone()?))).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].0, kept[0].1.pulse_use, kept[0].1.name.as_str()), (1, PulseUse::Gives, "T2"));
}

#[test]
fn half_said_pulses_are_refused_and_write_nothing() {
    let mut h = H::new(0x0106_0005);
    place(&mut h, "coil", (100.0, 200.0));
    let head = h.head();
    for (p, why) in [
        (json!({"device": "-K01", "point": "A1", "name": "T1"}), "given or expected"),
        (json!({"device": "-K01", "point": "A1", "use": "gives"}), "needs a `name`"),
        (json!({"device": "-K01", "use": "gives", "name": "T1"}), "one of them"),
        (json!({"device": "-K01", "point": "A1", "use": "gives", "name": " "}), "1 to 24 characters"),
    ] {
        let e = h.run("testpulse", p.clone()).unwrap_err();
        assert!(e.contains(why), "{p}: {e}");
    }
    assert_eq!(h.head(), head);
}
