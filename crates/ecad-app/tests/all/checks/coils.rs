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

/// A second coil given a tag that has one: a row, which a person who means it ignores.
#[test]
fn a_second_coil_under_one_tag_is_a_row_until_it_is_taken_away_or_said_to_be_right() {
    let mut d = Drawn::new("second-coil");
    assert_eq!(d.rows(Kind::SecondCoil), Vec::<String>::new(), "the demo has one coil a device");
    d.place("coil", "K86", [100.0, 200.0]);
    d.place("no", "K86", [130.0, 200.0]);
    assert!(d.rows(Kind::SecondCoil).is_empty());
    let again = d.place("coil", "K86", [160.0, 200.0]);
    assert_eq!(again["additional"], json!(true));
    let rows = d.rows(Kind::SecondCoil);
    assert!(
        matches!(rows.as_slice(), [r] if r.starts_with("-K86 has its coil drawn 2 times (") && r.ends_with("): one may be another device's")),
        "{rows:?}"
    );
    let open = |d: &mut Drawn| d.run("checks", json!({"kinds": ["second-coil"], "limit": 10}))["checks"].as_array().unwrap().clone();
    let finding = open(&mut d)[0]["finding"].clone();
    d.run("ignorecheck", json!({"finding": finding, "reason": "The coil is shown again beside the safety relay"}));
    assert!(open(&mut d).is_empty(), "said to be right");
    // A third is another question.
    d.place("coil", "K86", [190.0, 200.0]);
    assert_eq!(open(&mut d).len(), 1);
    for _ in 0..3 {
        d.run("u", json!({}));
    }
    assert_eq!(d.rows(Kind::SecondCoil), Vec::<String>::new());
}

/// The set and the reset coil of a latching relay are two coils of one device. The one drawn a second time is the row, and it names the
/// places of that coil alone.
#[test]
fn the_two_coils_of_a_latching_relay_have_no_row() {
    let mut d = Drawn::new("set-reset");
    let k = d.place("coil_set", "K87", [100.0, 200.0]);
    let reset = d.place("coil_reset", "K87", [140.0, 200.0]);
    d.place("no", "K87", [180.0, 200.0]);
    assert_eq!(device(&reset), device(&k));
    let heads = |d: &mut Drawn| d.rows(Kind::SecondCoil).into_iter().chain(d.rows(Kind::NothingWorksIt)).collect::<Vec<_>>();
    assert_eq!(heads(&mut d), Vec::<String>::new());
    assert!(!d.rows(Kind::TwoHeads).iter().any(|r| r.contains("-K87")));
    d.place("coil_reset", "K87", [220.0, 200.0]);
    let rows = heads(&mut d);
    assert!(matches!(rows.as_slice(), [r] if r.starts_with("-K87 has its coil drawn 2 times (")), "{rows:?}");
}

/// A latching relay's reset coil has points of its own, and a heater's sensor is no coil.
#[test]
fn a_coil_with_points_of_its_own_and_a_part_drawn_apart_have_no_row() {
    let mut d = Drawn::new("latching");
    let coil = ecad_electrical::symbols::catalogue::by_key("coil").unwrap().id.hex();
    d.run(
        "symbolnew",
        json!({
            "name": "Reset coil", "key": "resetcoil", "from": coil,
            "graphics": [{"kind": "polyline", "vertices": [[-5, -2], [5, -2], [5, 2], [-5, 2]], "closed": true}],
            "points": [{"key": "B1", "label": "B1", "at": [0, 5]}, {"key": "B2", "label": "B2", "at": [0, -5]}],
            "slots": [{"text": "tag", "at": [-8, 0]}],
            "defaults": {"prefix": "K"},
        }),
    );
    let k = d.place("coil", "K87", [100.0, 200.0]);
    let reset = d.place("resetcoil", "K87", [140.0, 200.0]);
    assert_eq!((device(&reset), reset["additional"].clone()), (device(&k), json!(true)));
    d.place("heater", "E87", [200.0, 200.0]);
    d.place("tc", "E87", [240.0, 200.0]);
    assert_eq!(d.rows(Kind::SecondCoil), Vec::<String>::new());
}

/// A coil wired on one side can never pull in; with neither side wired it is still being drawn.
#[test]
fn a_coil_with_one_side_open_is_a_warning() {
    let mut d = Drawn::new("half-coil");
    assert_eq!(d.rows(Kind::CoilOpen), Vec::<String>::new(), "the demo's coils are wired on both sides");
    d.place("coil", "K88", [100.0, 200.0]);
    d.place("terminal_block", "X88", [100.0, 240.0]);
    let notes = |d: &mut Drawn| d.rows(Kind::Unconnected).into_iter().filter(|r| r.contains("-K88")).count();
    assert_eq!((d.rows(Kind::CoilOpen).len(), notes(&mut d)), (0, 2));
    d.wire(&[[100.0, 240.0], [100.0, 205.0]]);
    assert_eq!(d.rows(Kind::CoilOpen), ["-K88:A2 has no wire and the other side of the coil, A1, has: it can never pull in"]);
    assert_eq!(notes(&mut d), 0, "said once, as the warning");
    d.place("terminal_block", "X88", [100.0, 160.0]);
    d.wire(&[[100.0, 195.0], [100.0, 160.0]]);
    assert_eq!(d.rows(Kind::CoilOpen), Vec::<String>::new());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::CoilOpen).len(), 1);
    // The side marked not used is meant.
    d.run("pointnotused", json!({"device": "-K88", "point": "A2"}));
    assert_eq!(d.rows(Kind::CoilOpen), Vec::<String>::new());
}
