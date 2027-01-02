//! A symbol placed with `join_in_line` is wired to the free points straight across from its own: one wire for each pole, in the
//! same undo step, and none where something is in the way or the two may not be joined.

use ecad_canvas::geom::Vec2;
use ecad_electrical::wires::facing::{Facing, find};
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::geometry::units::Radians;
use ecad_model::{ConnectionPointId, DeviceId, Document, LengthUnit, Op, PageId, Placement, ProjectSettings, Pt, RouteEnd};
use serde_json::{Value, json};

use crate::common::{H, id, place, pts};

/// Places `symbol` at `at`, turned by `degrees`, joined to what it faces up to 80 mm away; the answer.
fn joined(h: &mut H, symbol: &str, at: (f64, f64), degrees: f64) -> Value {
    h.run("place", json!({"symbol": symbol, "at": [at.0, at.1], "rotation": degrees, "join_in_line": 80.0})).unwrap()
}

/// How many wires the answer says were joined.
fn count(v: &Value) -> usize {
    v["joined_in_line"].as_array().map_or(0, Vec::len)
}

/// Where point `t` is on `page`.
fn at(doc: &Document, page: PageId, t: ConnectionPointId) -> Pt {
    connection_point_positions(doc, page).into_iter().find(|(x, ..)| *x == t).unwrap().2
}

/// How many wires `second`, put 60 mm under (or over, where it is negative) an upright `first`, is given.
fn over(first: &str, second: &str, down: f64) -> usize {
    let mut h = H::new(0x9001);
    place(&mut h, first, (100.0, 100.0));
    let v = joined(&mut h, second, (100.0, 100.0 - down), 0.0);
    h.check();
    count(&v)
}

/// `second` turned upside down under `first`, so two points of the same end face each other.
fn end_to_end(first: &str, second: &str) -> usize {
    let mut h = H::new(0x9002);
    place(&mut h, first, (100.0, 100.0));
    let v = joined(&mut h, second, (100.0, 40.0), 180.0);
    count(&v)
}

#[test]
fn a_breaker_over_a_contactor_gives_three_wires() {
    let mut h = H::new(0x9000);
    let page = h.first_page();
    place(&mut h, "mcb3", (100.0, 100.0));
    let before = h.doc();
    let v = joined(&mut h, "power3", (100.0, 50.0), 0.0);
    assert_eq!(count(&v), 3, "{v}");
    let doc = h.doc();
    assert_eq!((doc.wires().len(), doc.routes().len()), (3, 3));
    for w in v["joined_in_line"].as_array().unwrap() {
        let (from, to): (ConnectionPointId, ConnectionPointId) = (id(w, "from"), id(w, "to"));
        assert_eq!(doc.routes()[&id(w, "route")].ends, [RouteEnd::Point(from), RouteEnd::Point(to)]);
        let (p, q) = (at(&doc, page, from), at(&doc, page, to));
        assert_eq!((p.x, p.y, q.y), (q.x, 55.0, 95.0), "straight across");
        assert_eq!(w["words"].as_str().unwrap().split(" to ").count(), 2, "{w}");
    }
    h.check();
    h.cmdline("u");
    assert!(h.doc() == before, "one undo step with the symbol");
}

#[test]
fn a_contact_level_with_a_coil_is_wired_to_it() {
    let mut h = H::new(0x9003);
    // Both turned to lie level: the contact's 14 faces the coil's A1.
    h.run("place", json!({"symbol": "coil", "at": [160.0, 100.0], "rotation": 90.0})).unwrap();
    let v = joined(&mut h, "no", (100.0, 100.0), 90.0);
    assert_eq!(count(&v), 1, "{v}");
    let doc = h.doc();
    let r = doc.routes().values().next().unwrap();
    assert_eq!((r.points[0].y, r.points[1].y), (100.0, 100.0));
}

/// The wire is the one a person draws between the two points.
#[test]
fn a_joined_wire_is_as_one_drawn_by_hand() {
    let numbered = |by_hand: bool| {
        let mut h = H::numbered(0x9004);
        h.number_as_drawn();
        // The terminal's upper side is on a line that carries 24V.
        place(&mut h, "terminal_block", (100.0, 100.0));
        h.points_at(&[(100.0, 200.0)]);
        h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 101.0)]), "potential": "24V"})).unwrap();
        if by_hand {
            place(&mut h, "coil", (100.0, 50.0));
            h.run("wire", json!({"points": pts(&[(100.0, 55.0), (100.0, 99.0)])})).unwrap();
        } else {
            assert_eq!(count(&joined(&mut h, "coil", (100.0, 50.0), 0.0)), 1);
        }
        h.check();
        let doc = h.doc();
        let route = doc.routes().iter().find(|(_, r)| r.points.iter().any(|p| p.y < 60.0)).map(|(r, _)| *r).unwrap();
        let wire = &doc.wires()[&ecad_electrical::wires::routes::wire_of_route(&doc, route).unwrap()];
        let net = ecad_electrical::wires::joining::line_potential(&doc, route);
        assert_eq!(net.as_deref(), Some("24V"));
        let words = ecad_electrical::wires::words::route_wire_words(&doc, route);
        let line = doc.routes()[&route].clone();
        (words, wire.wire_type.clone(), wire.number.clone(), doc.wires().len(), line.points.len(), line.potential)
    };
    assert_eq!(numbered(false), numbered(true));
}

#[test]
fn nothing_is_joined_unless_asked() {
    let mut h = H::new(0x9005);
    place(&mut h, "mcb3", (100.0, 100.0));
    let v = place(&mut h, "power3", (100.0, 50.0));
    assert!(h.doc().routes().is_empty() && v.get("joined_in_line").is_none(), "{v}");
    for bad in [4.0, 501.0, -1.0] {
        assert!(h.run("place", json!({"symbol": "no", "at": [200.0, 50.0], "join_in_line": bad})).unwrap_err().contains("5 to 500"));
    }
}

#[test]
fn a_move_draws_no_wire() {
    let mut h = H::new(0x9006);
    let page = h.first_page();
    h.cfg(|p| p.display.join_in_line = Some(80.0));
    place(&mut h, "mcb3", (100.0, 100.0));
    let v = place(&mut h, "power3", (200.0, 50.0));
    let handles = h.rep_handles(page, id(&v, "device"));
    h.run("move", json!({"handles": handles, "delta": [-100.0, 0.0]})).unwrap();
    assert!(h.doc().routes().is_empty());
}

#[test]
fn a_point_further_than_the_distance_is_left() {
    // The breaker's 2 is at 95 and the contact's 13 5 over its place.
    assert_eq!(over("mcb1", "no", 90.0), 1, "80 mm");
    assert_eq!(over("mcb1", "no", 90.5), 0, "80.5 mm");
}

/// The distance is in millimetres on the page, whatever unit the page is drawn in.
#[test]
fn the_distance_is_the_same_in_a_project_in_inches() {
    for (gap, wires) in [(79.0, 1), (81.0, 0)] {
        let mut h = H::new(0x9007);
        let before = h.doc().settings().clone();
        let after = ProjectSettings { length_unit: LengthUnit::Inch, ..before.clone() };
        h.project.apply_ops(&mut h.s, "settings", vec![Op::SetProjectSettings { before, after }]).unwrap();
        let page = h.first_page();
        let first = place(&mut h, "no", (4.0, 8.0));
        let low = |h: &mut H, v: &Value| {
            let doc = h.doc();
            let own: Vec<Pt> = connection_point_positions(&doc, page)
                .into_iter()
                .filter(|(t, ..)| doc.connection_points()[t].device() == Some(id::<DeviceId>(v, "device")))
                .map(|(.., p)| p)
                .collect();
            own.iter().map(|p| p.y).fold(f64::INFINITY, f64::min)
        };
        let half = 8.0 - low(&mut h, &first);
        let v = joined(&mut h, "no", (4.0, 8.0 - 2.0 * half - gap / 25.4), 0.0);
        assert_eq!(count(&v), wires, "{gap} mm: {v}");
    }
}

// ---------------------------------------------------------------- what is never joined

#[test]
fn two_terminals_are_not_joined() {
    assert_eq!(over("terminal_block", "terminal_block", 40.0), 0);
    assert_eq!(over("terminal_block", "no", 40.0), 1, "a terminal and a contact are");
}

#[test]
fn a_terminal_is_joined_across_its_row_only() {
    let mut h = H::new(0x9008);
    place(&mut h, "terminal_block", (100.0, 100.0));
    assert_eq!(count(&joined(&mut h, "no", (140.0, 100.0), 90.0)), 0, "beside it in the row");
}

#[test]
fn pe_is_joined_to_pe_only() {
    assert_eq!(over("terminal_block_pe", "no", 40.0), 0);
    assert_eq!(over("terminal_block_pe", "coil", 40.0), 0);
    let mut h = H::new(0x9009);
    place(&mut h, "terminal_block_pe", (110.0, 100.0));
    let v = joined(&mut h, "motor3", (100.0, 40.0), 0.0);
    assert_eq!(count(&v), 1, "the motor's PE: {v}");
    assert!(h.doc().connection_points()[&id::<ConnectionPointId>(&v["joined_in_line"][0], "from")].protective_earth);
}

/// A terminal placed between two points that carry potentials: the second wire would short them.
#[test]
fn two_potentials_are_not_joined() {
    for (below, wires) in [("24V", 2), ("0V", 1)] {
        let mut h = H::new(0x900a);
        for (y, from, potential) in [(140.0, 200.0, "24V"), (60.0, 0.0, below)] {
            h.points_at(&[(100.0, from)]);
            let v = h.run("place", json!({"symbol": "pinpair", "at": [100.0, y]})).unwrap();
            let doc = h.doc();
            let page = h.first_page();
            let ends: Vec<f64> = connection_point_positions(&doc, page)
                .into_iter()
                .filter(|(t, ..)| doc.connection_points()[t].device() == Some(id::<DeviceId>(&v, "device")))
                .map(|(.., p)| p.y)
                .collect();
            let near = ends.into_iter().min_by(|a, b| (a - from).abs().total_cmp(&(b - from).abs())).unwrap();
            h.run("wire", json!({"points": pts(&[(100.0, from), (100.0, near)]), "potential": potential})).unwrap();
        }
        let v = joined(&mut h, "terminal_block", (100.0, 100.0), 0.0);
        assert_eq!(count(&v), wires, "24V and {below}: {v}");
    }
}

#[test]
fn plus_is_not_joined_to_minus() {
    // The supply's + is over the coil's A2 when the coil is turned upside down.
    assert_eq!(over("psu", "coil", 40.0), 1);
    assert_eq!(end_to_end("psu", "coil"), 0);
}

#[test]
fn two_supplies_are_not_joined() {
    assert_eq!(end_to_end("mcb1", "mcb1"), 0, "two load sides");
    assert_eq!(over("mcb1", "mcb1", 40.0), 1, "a load side and a line side are");
    assert_eq!(end_to_end("psu", "mcb1"), 0);
}

#[test]
fn the_far_side_of_a_load_is_not_joined_to_a_contact() {
    assert_eq!(over("coil", "no", 40.0), 0, "A2 over a contact");
    assert_eq!(over("no", "coil", 40.0), 1, "a contact over A1");
    assert_eq!(over("heater", "no", 40.0), 0, "a load without polarity");
    assert_eq!(over("no", "heater", 40.0), 1);
}

#[test]
fn the_far_side_of_a_load_is_not_joined_to_another_load() {
    assert_eq!(over("coil", "lamp", 40.0), 0);
    assert_eq!(over("coil", "terminal_block", 40.0), 1, "to a terminal it is");
}

// ---------------------------------------------------------------- what is in the way

/// `no` under `no` with `put` done between them; how many wires it is given.
fn past(put: impl FnOnce(&mut H)) -> usize {
    let mut h = H::new(0x900b);
    place(&mut h, "no", (100.0, 100.0));
    put(&mut h);
    let v = joined(&mut h, "no", (100.0, 40.0), 0.0);
    count(&v)
}

#[test]
fn a_symbol_is_in_the_way() {
    assert_eq!(past(|_| {}), 1);
    // A coil lying level across the way, whose own points are beside it.
    assert_eq!(past(|h| drop(h.run("place", json!({"symbol": "coil", "at": [100.0, 70.0], "rotation": 90.0})).unwrap())), 0);
}

#[test]
fn a_wire_is_in_the_way() {
    assert_eq!(past(|h| drop(h.run("wire", json!({"points": pts(&[(50.0, 70.0), (150.0, 70.0)])})).unwrap())), 0);
    assert_eq!(past(|h| drop(h.run("wire", json!({"points": pts(&[(50.0, 70.0), (99.0, 70.0)])})).unwrap())), 1, "one that ends beside it is not");
}

#[test]
fn a_text_is_not_in_the_way() {
    assert_eq!(past(|h| drop(h.run("text", json!({"at": [95.0, 68.0], "text": "To the pump"})).unwrap())), 1);
}

#[test]
fn a_point_that_is_wired_or_not_used_is_left() {
    let mut h = H::new(0x900c);
    place(&mut h, "no", (100.0, 100.0));
    h.run("wire", json!({"points": pts(&[(100.0, 95.0), (130.0, 95.0)])})).unwrap();
    assert_eq!(count(&joined(&mut h, "no", (100.0, 40.0), 0.0)), 0, "a line leaves it already");
    let mut h = H::new(0x9013);
    let v = place(&mut h, "no", (100.0, 100.0));
    h.run("pointnotused", json!({"device": v["device"], "point": "14", "not_used": true})).unwrap();
    assert_eq!(count(&joined(&mut h, "no", (100.0, 40.0), 0.0)), 0, "marked not used");
}

/// The edge of a location box is crossed by a wire as anywhere else.
#[test]
fn a_location_box_is_not_in_the_way() {
    assert_eq!(past(|h| drop(h.run("locationbox", json!({"location": "+CAB1", "corners": [[60, 70], [140, 180]]})).unwrap())), 1);
}

/// A pole with something in its way stays open, and the others are wired.
#[test]
fn each_pole_joins_by_itself() {
    let mut h = H::new(0x9014);
    place(&mut h, "mcb3", (100.0, 100.0));
    h.run("wire", json!({"points": pts(&[(60.0, 75.0), (97.0, 75.0)])})).unwrap();
    let v = joined(&mut h, "power3", (100.0, 50.0), 0.0);
    assert_eq!(count(&v), 2, "a line crosses the first pole's way: {v}");
}

/// A point out of line with another is left, and so is one that faces away.
#[test]
fn only_points_that_face_each_other_are_joined() {
    let mut h = H::new(0x900d);
    place(&mut h, "no", (100.0, 100.0));
    assert_eq!(count(&joined(&mut h, "no", (100.2, 40.0), 0.0)), 0, "0.2 mm out of line");
    let mut h = H::new(0x900e);
    place(&mut h, "motor3", (100.0, 100.0));
    assert_eq!(count(&joined(&mut h, "no", (100.0, 40.0), 0.0)), 0, "the motor's points are at its top");
}

// ---------------------------------------------------------------- before the click

/// The tool shows and says what the click then does, and joins nothing while the switch is off.
#[test]
fn the_wires_are_shown_before_the_click() {
    for on in [true, false] {
        let mut h = H::new(0x900f);
        h.s.viewport_px = (1280.0, 800.0);
        place(&mut h, "mcb3", (100.0, 100.0));
        h.cfg(|p| p.display.join_in_line = on.then_some(80.0));
        h.s.cmdline("place power3").unwrap();
        let says = |h: &H, y: f64| h.s.says(Vec2::new(100.0, y)).map(|w| (w.text, w.refused));
        assert_eq!(says(&h, 50.0), on.then(|| ("joins 3 wires in line".into(), false)));
        assert_eq!(says(&h, -50.0), None, "too far");
        let (near, away) = (h.s.preview(Vec2::new(100.0, 50.0)).len(), h.s.preview(Vec2::new(100.0, -50.0)).len());
        assert!(if on { near >= away + 9 } else { near == away }, "three dashed lines and three rings: {near} and {away}");
        h.s.input(ecad_canvas::Input::Point(Vec2::new(100.0, 50.0))).unwrap();
        assert_eq!(h.doc().wires().len(), if on { 3 } else { 0 });
        assert_eq!(h.s.log.iter().any(|l| l.ends_with("3 wires joined in line.")), on, "{:?}", h.s.log);
        h.s.cancel();
        h.check();
    }
}

/// A PLC channel is shown where the click puts it, and joined there.
#[test]
fn a_plc_channel_is_joined_to_the_contact_it_faces() {
    let mut h = H::new(0x9010);
    place(&mut h, "no", (100.0, 100.0));
    h.cfg(|p| p.display.join_in_line = Some(80.0));
    let v = joined(&mut h, "chdi", (100.0, 50.0), 0.0);
    assert_eq!(count(&v), 1, "{v}");
    h.check();
}

/// What a look costs grows with what the symbol faces, not with the page.
#[test]
fn a_look_costs_what_faces_the_symbol() {
    let looked = |more: usize| {
        let mut h = H::new(0x9011);
        let page = h.first_page();
        place(&mut h, "mcb3", (100.0, 100.0));
        for i in 0..more {
            let x = 300.0 + 30.0 * (i % 10) as f64;
            place(&mut h, "no", (x, 40.0 + 30.0 * (i / 10) as f64));
        }
        let starter = ecad_electrical::devices::json::starter("power3").unwrap();
        let def = starter.iso_definition().unwrap();
        let put = Placement { origin: Pt::new(100.0, 50.0), rotation: Radians(0.0), mirror: false, scale: 1.0 };
        let symbol = Facing::of_definition(def, &def.device_type, &put);
        h.p(|p| {
            let around = p.around(page);
            assert!(std::sync::Arc::ptr_eq(&around, &p.around(page)), "the page is filed once");
            let found = find(p.ledger.document(), &around, &symbol, 80.0);
            assert_eq!(found.wires.len(), 3);
            found.looked
        })
    };
    let small = looked(0);
    assert!(small < 60, "{small}");
    assert_eq!(looked(60), small);
}

/// `place` without a symbol's name joins too.
#[test]
fn a_definition_is_joined() {
    let mut h = H::new(0x9012);
    place(&mut h, "no", (100.0, 100.0));
    let v = h.run("place", json!({"at": [100.0, 40.0], "join_in_line": 80.0})).unwrap();
    assert_eq!(count(&v), 1, "the built-in coil: {v}");
}
