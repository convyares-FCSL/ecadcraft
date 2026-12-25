//! A location box's section beside its enclosure's computed inside temperature, with made-up values
//! (follows "Heat" in `docs/user/power.md`): the computed temperature is read only, from Heat, and a
//! warning note says when it is above the panel temperature the wire ratings use.

use ecad_electrical::properties::{COMPUTED_INSIDE_KEY, Section, box_section};
use ecad_model::AidId;
use serde_json::json;

use crate::common::{H, id};

fn section(h: &mut H, b: AidId) -> Section {
    h.cfg(|p| box_section(p.ledger.document(), &ecad_drawing_style::REGISTRY, b, None))
}

fn computed(s: &Section) -> Option<String> {
    s.rows.iter().find(|r| r.key == COMPUTED_INSIDE_KEY).map(|r| r.value.clone())
}

#[test]
fn a_location_box_shows_its_enclosures_computed_inside_temperature() {
    let mut h = H::new(0x0255_0606);
    // 20 W at +CAB1, a 5.5 W/m²K entry, an 800 × 1200 × 300 wall enclosure at 35 °C: 2.16 m², 11.88 W/K,
    // 35 + 20 / 11.88 = 36.7 °C inside.
    let a = id::<ecad_model::DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap(), "device");
    h.run("setprop", json!({"device": a.hex(), "key": "location", "value": "+CAB1"})).unwrap();
    h.run("setprop", json!({"device": a.hex(), "key": "dissipation", "value": "20 W"})).unwrap();
    h.run("setstyle", json!({"catalogue": "heattransfer", "new": true, "name": "Test steel (made up)", "fields": {"k": "5.5", "source": "made up"}}))
        .unwrap();
    let b: AidId = id(&h.run("locationbox", json!({"location": "+CAB1", "corners": [[80, 60], [260, 140]]})).unwrap(), "aid");
    // No enclosure yet: no computed row.
    assert_eq!(computed(&section(&mut h, b)), None);
    h.run(
        "enclosure",
        json!({"location": "+CAB1", "size": "800x1200x300", "installation": "wall", "ambient": 35, "transfer": "Test steel (made up)"}),
    )
    .unwrap();
    let s = section(&mut h, b);
    assert_eq!(computed(&s).as_deref(), Some("36.7 from Heat"), "{:?}", s.rows);
    // Below the project's panel temperature: no warning.
    assert_eq!(s.note, None);
    // Typed below it: the warning names both.
    h.run("setprop", json!({"aids": [b.hex()], "key": "panel_temperature", "value": "30"})).unwrap();
    let note = section(&mut h, b).note.unwrap_or_default();
    assert!(note.contains("36.7 \u{b0}C") && note.contains("typed here, 30 \u{b0}C"), "{note}");
}

/// The box's Properties view follows a dissipation typed on a device elsewhere: it depends on every
/// device and wire once its location has an enclosure, and reads the kept load tree.
#[test]
fn a_location_boxs_computed_temperature_follows_a_device_elsewhere() {
    let mut h = H::new(0x0255_0607);
    let a = id::<ecad_model::DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap(), "device");
    h.run("setprop", json!({"device": a.hex(), "key": "location", "value": "+CAB1"})).unwrap();
    h.run("setstyle", json!({"catalogue": "heattransfer", "new": true, "name": "Test steel (made up)", "fields": {"k": "5.5", "source": "made up"}}))
        .unwrap();
    let b: AidId = id(&h.run("locationbox", json!({"location": "+CAB1", "corners": [[80, 60], [260, 140]]})).unwrap(), "aid");
    h.run(
        "enclosure",
        json!({"location": "+CAB1", "size": "800x1200x300", "installation": "wall", "ambient": 35, "transfer": "Test steel (made up)"}),
    )
    .unwrap();
    let page = h.p(|p| p.ledger.document().page_order()[0]);
    h.activate(page);
    let item = h.p(|p| p.ledger.document().representations_of(ecad_model::Subject::Aid(b)).next().map(|(_, r)| r.items[0])).unwrap();
    let sel = vec![h.handle_of(page, item)];
    let view = |h: &mut H| h.p(|p| ecad_engine::properties::props::view(p, Some(page), &sel));
    let v = view(&mut h);
    assert!(v.deps.contains(&ecad_model::ObjectRef::Device(a)), "a dissipation on -A rebuilds it");
    h.run("setprop", json!({"device": a.hex(), "key": "dissipation", "value": "20 W"})).unwrap();
    h.cfg(|p| p.power(|_, _| ()));
    let v = view(&mut h);
    let row = v.sections[0].rows.iter().find(|r| r.key == COMPUTED_INSIDE_KEY).map(|r| r.value.clone());
    assert_eq!(row.as_deref(), Some("36.7 from Heat"));
}
