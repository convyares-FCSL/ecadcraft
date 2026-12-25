//! `potentialline`: a potential drawn as one line, and what hangs from it.

use crate::common::{H, place};
use ecad_canvas::geom::Vec2;
use ecad_electrical::checks::Kind;
use serde_json::json;

fn open_rows(h: &mut H) -> usize {
    ecad_engine::checks::all(&h.doc(), 1e-6).iter().filter(|c| matches!(c.kind, Kind::LooseWire | Kind::OpenEnd | Kind::NoWireYet)).count()
}

/// The two-click form: the potential, the start and the end.
fn draw_24v(h: &mut H) {
    h.s.viewport_px = (1280.0, 800.0);
    h.s.start("potentialline").unwrap();
    h.s.input(ecad_canvas::Input::Text("24v".into())).unwrap();
    h.s.input(ecad_canvas::Input::Point(Vec2::new(50.0, 260.0))).unwrap();
    h.s.input(ecad_canvas::Input::Point(Vec2::new(250.0, 256.0))).unwrap();
    h.s.cancel();
}

#[test]
fn coils_hung_from_a_potentials_line_carry_it_and_its_ends_are_not_open() {
    let mut h = H::new(0x0002_1111);
    draw_24v(&mut h);
    let line = h.doc().routes().values().next().unwrap().points.clone();
    assert!(line.len() == 2 && line[0].y == line[1].y, "straight across: {line:?}");
    assert!(open_rows(&mut h) > 0, "nothing hangs from it yet");
    for x in [100.0, 150.0, 200.0] {
        place(&mut h, "coil", (x, 200.0));
        h.run("wire", json!({"points": [[x, 205], [x, 260]]})).unwrap();
        h.checks_as_built("hung");
    }
    let doc = h.doc();
    let named: Vec<_> = doc.wires().values().filter_map(|w| w.potential.map(|p| doc.settings().wiring.potential_name(p))).collect();
    assert_eq!(named, ["24V", "24V"], "one wire from each coil to the next");
    assert_eq!(open_rows(&mut h), 0);
    // With two gone, one hangs there alone: its line reaches nothing again.
    h.cmdline("u");
    h.cmdline("u");
    h.cmdline("u");
    h.cmdline("u");
    h.checks_as_built("undone");
    assert!(open_rows(&mut h) > 0);
}

#[test]
fn a_line_with_no_potential_named_is_refused() {
    let mut h = H::new(0x0002_1110);
    let e = h.run("potentialline", json!({"potential": " ", "from": [0, 0], "to": [10, 0]})).unwrap_err();
    assert_eq!(e, "Name the potential to draw (24V).");
}
