//! A PLC slot's frame on the demo (docs/user/plc.md, "Channels"): a slot built in several steps keeps one frame per
//! line, a cell placed into it takes its rotation, its spare channels join the same frame, and a slot named by its
//! slot shows that name in its name block.

use ecad_model::{DeviceId, Document, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

/// A new page with a CPU and four wires running down from y 250, 20 mm apart from x 100; the page.
fn plc_page(h: &mut H) -> PageId {
    let page = PageId(id(&run(h, "newpage", json!({"title": "PLC"})), "page"));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(h, "place", json!({"symbol": "plccpu", "at": [40, 250]}));
    for x in [100, 120, 140, 160] {
        run(h, "wire", json!({"points": [[x, 250], [x, 180]]}));
    }
    page
}

/// The rotations of slot `c`'s cells on `page`, in degrees.
fn rotations(d: &Document, c: DeviceId, page: PageId) -> Vec<i64> {
    d.representations_of(ecad_model::Subject::Device(c))
        .filter(|(_, r)| r.page == page)
        .filter_map(|(_, r)| ecad_electrical::devices::tags::rep_definition(d, r))
        .map(|(_, pl)| ecad_model::geometry::units::Degrees::from(pl.rotation).0.round() as i64)
        .collect()
}

#[test]
fn a_slot_built_in_three_steps_keeps_one_frame() {
    let (_tmp, mut h, _) = demo("plc-frame");
    let page = plc_page(&mut h);
    // Channels 0 and 1, then 3, then 2 placed by hand with no rotation given.
    let slot = DeviceId(id(&run(&mut h, "plcchannels", json!({"plc_type": "DI", "first": 0, "from": [95, 230], "to": [125, 230]})), "slot"));
    run(&mut h, "plcchannels", json!({"slot": slot.hex(), "first": 3, "from": [155, 230], "to": [165, 230]}));
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::plc::draw::runs_of_slot(&d, slot, page).len(), 1, "one frame across the gap at channel 2");
    run(&mut h, "place", json!({"symbol": "chdi", "at": [140, 230], "device": slot.hex(), "channel": 2}));
    let d = doc(&mut h);
    let rot = rotations(&d, slot, page);
    assert!(rot.len() == 4 && rot.windows(2).all(|w| w[0] == w[1]), "the placed cell takes its slot's rotation: {rot:?}");
    assert_eq!(ecad_electrical::plc::draw::runs_of_slot(&d, slot, page).len(), 1, "still one frame");
    // The spare channels continue the same line inside the same frame.
    run(&mut h, "plcchannels", json!({"slot": slot.hex(), "rest": true}));
    let d = doc(&mut h);
    let rot = rotations(&d, slot, page);
    assert!(rot.len() > 4 && rot.windows(2).all(|w| w[0] == w[1]), "{rot:?}");
    assert_eq!(ecad_electrical::plc::draw::runs_of_slot(&d, slot, page).len(), 1, "spare channels inside the frame");
}

#[test]
fn a_slot_named_by_its_slot_shows_it_in_its_name_block() {
    let (_tmp, mut h, _) = demo("plc-slot-name");
    let page = plc_page(&mut h);
    let slot = DeviceId(id(&run(&mut h, "plcchannels", json!({"plc_type": "DI", "from": [95, 230], "to": [165, 230]})), "slot"));
    run(&mut h, "plcslot", json!({"slot": slot.hex(), "node": "-N01", "slot_number": 2}));
    let d = doc(&mut h);
    let name = ecad_electrical::devices::tags::tag_shown_of(&d, slot).unwrap();
    assert_eq!(name, "-N01S02");
    let texts: Vec<String> = ecad_engine::plc::draw::slot::parts_on_page(&d, page)
        .into_iter()
        .filter_map(|p| match p.shape {
            ecad_electrical::references::devices::table::Shape::Text { value, .. } => Some(value),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&name), "the name block shows {name}: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains(" slot ")), "no second, caption form of the slot: {texts:?}");
}
