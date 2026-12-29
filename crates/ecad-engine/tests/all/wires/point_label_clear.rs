//! The number of a terminal or a pin keeps off the wires that land on its symbol, whichever way they leave it. One placed by hand
//! stays where it was put.

use ecad_electrical::devices::texts::{DerivedText, TextOf};
use ecad_engine::dev::page_faults::{Fault, faults_on};
use ecad_model::RepresentationId;
use serde_json::json;

use crate::common::{H, id};

/// The label of symbol `rep`'s points, as the page draws them.
fn labels(h: &mut H, rep: RepresentationId) -> Vec<DerivedText> {
    let page = h.first_page();
    let texts = ecad_engine::devices::draw::texts_on_page(&h.doc(), page);
    texts.into_iter().filter(|t| t.rep == rep && matches!(t.of, TextOf::ConnectionPoint(_))).collect()
}

fn on_a_wire(h: &mut H) -> Vec<String> {
    let page = h.first_page();
    let found = h.pv(|p, pages| faults_on(p, pages, page));
    // A tag has a fixed place, so a wire may run through it.
    found.into_iter().filter(|f| f.fault == Fault::LabelOnWire && !f.what.starts_with("\"-")).map(|f| f.what).collect()
}

const WAYS: [(f64, f64); 4] = [(1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)];

#[test]
fn a_terminals_number_keeps_off_its_wires_on_any_side() {
    // Every set of sides wires leave from, and the terminal turned each way.
    for turn in [0, 90, 180, 270] {
        for sides in 0..16_u32 {
            let mut h = H::new(0x1F10);
            let t = h.run("place", json!({"symbol": "terminal_block", "at": [100, 100], "rotation": turn})).unwrap();
            let rep: RepresentationId = id(&t, "representation");
            let free = labels(&mut h, rep);
            assert_eq!(free.len(), 1);
            for (_, (dx, dy)) in WAYS.iter().enumerate().filter(|(i, _)| sides & (1 << i) != 0) {
                let to = [100.0 + 50.0 * dx, 100.0 + 50.0 * dy];
                h.run("place", json!({"symbol": "terminal_block", "at": to})).unwrap();
                h.run("wire", json!({"points": [[100, 100], to]})).unwrap();
            }
            let now = labels(&mut h, rep);
            assert_eq!(on_a_wire(&mut h), Vec::<String>::new(), "turned {turn}, sides {sides:04b}: {now:?}");
            if sides & 1 == 0 && turn == 0 {
                assert_eq!(now, free, "with no wire on its side it stays, sides {sides:04b}");
            }
            h.check();
        }
    }
}

#[test]
fn a_terminals_number_goes_under_its_wire_and_back_when_the_wire_goes() {
    let mut h = H::new(0x1F11);
    let t = h.run("place", json!({"symbol": "terminal_block", "at": [100, 100]})).unwrap();
    let rep: RepresentationId = id(&t, "representation");
    let free = labels(&mut h, rep);
    h.run("place", json!({"symbol": "terminal_block", "at": [160, 100]})).unwrap();
    h.run("wire", json!({"points": [[100, 100], [160, 100]]})).unwrap();
    let under = labels(&mut h, rep);
    assert!(under[0].at.y < 100.0 && under[0].at.x > 100.0, "{under:?}");
    h.run("undo", json!({})).unwrap();
    assert_eq!(labels(&mut h, rep), free);
}

#[test]
fn a_number_placed_by_hand_stays_on_the_wire() {
    let mut h = H::new(0x1F12);
    let t = h.run("place", json!({"symbol": "terminal_block", "at": [100, 100]})).unwrap();
    let rep: RepresentationId = id(&t, "representation");
    let TextOf::ConnectionPoint(point) = labels(&mut h, rep)[0].of else { panic!("a point's label") };
    let place = json!({"representation": rep.hex(), "kind": "point_label", "connection_point": point.hex(), "anchor": "e"});
    h.run("textplace", place).unwrap();
    let put = labels(&mut h, rep);
    h.run("place", json!({"symbol": "terminal_block", "at": [160, 100]})).unwrap();
    h.run("wire", json!({"points": [[100, 100], [160, 100]]})).unwrap();
    assert_eq!(labels(&mut h, rep), put);
}

/// A pin whose number stands outside its symbol, its wire bent close to it: every way, at every distance.
#[test]
fn a_pins_number_keeps_off_a_wire_that_bends_beside_it() {
    for symbol in ["coil", "no", "mcb1", "motor3", "psu", "prox3", "fuse_terminal_block", "terminal_block2"] {
        let mut seed = H::new(0x1F13);
        seed.run("place", json!({"symbol": symbol, "at": [150, 150]})).unwrap();
        let page = seed.first_page();
        let points = ecad_model::connectivity::derive::connection_point_positions(&seed.doc(), page);
        for (_, _, at) in points {
            for (dx, dy) in WAYS {
                for out in [1.25, 2.5, 5.0] {
                    let mut h = H::new(0x1F13);
                    h.run("place", json!({"symbol": symbol, "at": [150, 150]})).unwrap();
                    let away = if at.y > 150.0 { 1.0 } else { -1.0 };
                    let y = at.y + away * out;
                    let end = [at.x + 40.0 * dx, y + 40.0 * dy];
                    if dy * away < 0.0 {
                        continue;
                    }
                    h.points_at(&[(end[0], end[1])]);
                    h.run("wire", json!({"points": [[at.x, at.y], [at.x, y], end]})).unwrap();
                    assert_eq!(on_a_wire(&mut h), Vec::<String>::new(), "{symbol} at {at:?}, {out} out, then {dx} {dy}");
                }
            }
        }
    }
}
