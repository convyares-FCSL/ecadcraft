//! What works a contact (docs/user/checks/devices.md, "Contacts that nothing works" and "A second coil under one tag"),
//! drawn on new pages of the demo, which has neither row.

use ecad_electrical::checks::Kind;
use ecad_model::DeviceId;
use serde_json::{Value, json};

use super::miswired::Drawn;
use crate::pages::project_panel::doc;

fn device(v: &Value) -> DeviceId {
    serde_json::from_value(v["device"].clone()).unwrap()
}

/// A new page, shown: what is placed next goes on it.
fn another_page(d: &mut Drawn) {
    let before = doc(&mut d.h).page_order().to_vec();
    d.run("newpage", json!({"type": "schematic"}));
    let page = doc(&mut d.h).page_order().iter().find(|p| !before.contains(p)).copied().unwrap();
    d.h.state_mut().show_page(page).unwrap();
    d.h.run_steps(2);
}

#[test]
fn contacts_with_no_coil_are_one_row_until_the_coil_is_drawn_on_any_page() {
    let mut d = Drawn::new("no-coil");
    assert_eq!(d.rows(Kind::NothingWorksIt), Vec::<String>::new(), "the demo's contacts all have what works them");
    d.place("no", "K81", [100.0, 200.0]);
    d.place("nc", "K81", [130.0, 200.0]);
    d.place("power3", "K81", [160.0, 200.0]);
    assert_eq!(d.rows(Kind::NothingWorksIt), ["-K81 has contacts but no coil: nothing drawn works them"]);
    another_page(&mut d);
    d.place("coil", "K81", [100.0, 200.0]);
    assert!(d.rows(Kind::NothingWorksIt).is_empty(), "its coil is on another page");
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::NothingWorksIt).len(), 1, "the coil gone, the row is back");
    // The output of a solid-state relay with its input not drawn.
    d.place("ssrout", "K82", [200.0, 200.0]);
    assert!(d.rows(Kind::NothingWorksIt).contains(&"-K82 has contacts but no input: nothing drawn works them".to_string()));
    d.place("ssrin", "K82", [230.0, 200.0]);
    assert_eq!(d.rows(Kind::NothingWorksIt).len(), 1);
}

#[test]
fn contacts_worked_by_hand_by_a_breaker_or_by_what_is_sensed_have_no_row() {
    let mut d = Drawn::new("worked");
    d.place("pbno", "S81", [40.0, 200.0]);
    d.place("sel", "S82", [70.0, 200.0]);
    d.place("isolator3", "Q81", [100.0, 200.0]);
    d.place("interlockno", "B81", [140.0, 200.0]);
    for (symbol, tag, x) in [("mpcb3", "Q82", 180.0), ("overload3", "F82", 230.0)] {
        d.place(symbol, tag, [x, 200.0]);
        d.place("no", tag, [x, 150.0]);
    }
    assert_eq!(d.rows(Kind::NothingWorksIt), Vec::<String>::new());
}

/// An auxiliary block goes with the contactor it is linked to, and a sub-part with the device it belongs to.
#[test]
fn a_block_worked_by_another_devices_coil_has_no_row() {
    let mut d = Drawn::new("aux-block");
    let k = device(&d.place("coil", "K83", [100.0, 200.0]));
    let block = device(&d.place("no", "K84", [130.0, 200.0]));
    let part = device(&d.place("no", "K85", [160.0, 200.0]));
    assert_eq!(d.rows(Kind::NothingWorksIt).len(), 2);
    let link = d.run("linkdevices", json!({"kind": "mechanical_interlock", "devices": [k.hex(), block.hex()]}));
    assert_eq!(d.rows(Kind::NothingWorksIt).len(), 2, "an interlock works nothing: {link}");
    d.run("linkdevices", json!({"kind": "auxiliary_block", "devices": [k.hex(), block.hex()]}));
    assert_eq!(d.rows(Kind::NothingWorksIt), ["-K85 has contacts but no coil: nothing drawn works them"]);
    d.run("subpart", json!({"device": part.hex(), "of": k.hex(), "name": "X1"}));
    assert_eq!(d.rows(Kind::NothingWorksIt), Vec::<String>::new());
    // The coil erased, with a contact of its own left: nothing works any of the three.
    d.place("no", "K83", [190.0, 200.0]);
    let item = {
        let m = doc(&mut d.h);
        let r = m.representations()[&ecad_electrical::symbols::reps::head(&m, k).unwrap()].clone();
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.pages[&r.page].map.item(r.items[0])).unwrap().unwrap()
    };
    d.run("erase", json!({"handles": [item.hex()]}));
    assert_eq!(d.rows(Kind::NothingWorksIt).len(), 3);
}
