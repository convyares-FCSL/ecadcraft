//! A symbol on the straight piece of a wire is wired into it, and so is one a wire is drawn straight through: with every pole
//! that stands on a wire, or with none.

use std::collections::BTreeSet;

use ecad_canvas::geom::Vec2;
use ecad_electrical::checks::{Check, Kind};
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, Pt, RouteEnd, Subject};
use serde_json::{Value, json};

use crate::common::{H, id, place, pts};

/// The points of device `c` on `page`, the leftmost first and the upper of two before the lower.
fn points(doc: &Document, page: PageId, c: DeviceId) -> Vec<(ConnectionPointId, Pt)> {
    let reps: BTreeSet<_> = doc.representations_of(Subject::Device(c)).map(|(r, _)| r).collect();
    let mut out: Vec<_> = connection_point_positions(doc, page).into_iter().filter(|(_, r, _)| reps.contains(r)).map(|(t, _, p)| (t, p)).collect();
    out.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(b.1.y.total_cmp(&a.1.y)));
    out
}

/// The device whose symbol stands at `at`: the one with a point there.
fn device_at(doc: &Document, page: PageId, at: Pt, but: &[ConnectionPointId]) -> DeviceId {
    let (t, ..) = connection_point_positions(doc, page).into_iter().find(|(t, _, p)| p.near(at, 1e-6) && !but.contains(t)).unwrap();
    doc.connection_points()[&t].device().unwrap()
}

fn together(doc: &Document, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let nets = doc.connectivity();
    nets.net_of_connection_point(a).is_some() && nets.net_of_connection_point(a) == nets.net_of_connection_point(b)
}

/// No line runs from one of the device's points to another, and none ends free.
fn nothing_past(doc: &Document, own: &[(ConnectionPointId, Pt)]) {
    let on = |e: RouteEnd| own.iter().any(|(t, _)| e == RouteEnd::Point(*t));
    assert!(doc.routes().values().all(|r| !(on(r.ends[0]) && on(r.ends[1])) && !r.ends.contains(&RouteEnd::Free)), "{:?}", doc.routes());
}

/// Upright wires at each of `xs` between points of their own at 200 and 0.
fn wires(h: &mut H, xs: &[f64]) -> Vec<[ConnectionPointId; 2]> {
    xs.iter()
        .map(|x| {
            let t = h.points_at(&[(*x, 200.0), (*x, 0.0)]);
            h.run("wire", json!({"points": pts(&[(*x, 200.0), (*x, 0.0)])})).unwrap();
            [t[0], t[1]]
        })
        .collect()
}

/// Brings `symbol` to `(100, 100)` each way there is; the document after it, the device there and the wires' ends.
fn brought(symbol: &str, xs: &[f64], mut then: impl FnMut(&str, &mut H, PageId, DeviceId, &[[ConnectionPointId; 2]])) {
    for (seed, how) in ["place", "move", "grab", "copy"].into_iter().enumerate() {
        let mut h = H::new(0x7201 + seed as u64);
        let page = h.first_page();
        let ends = wires(&mut h, xs);
        let away = place(&mut h, symbol, (300.0, 100.0));
        let from = points(&h.doc(), page, id(&away, "device"))[0].1;
        let before = h.doc();
        if how == "place" {
            place(&mut h, symbol, (100.0, 100.0));
        } else {
            let handles = h.rep_handles(page, id(&away, "device"));
            h.run(how, json!({"handles": handles, "delta": [-200.0, 0.0]})).unwrap();
        }
        let doc = h.doc();
        let c = device_at(&doc, page, Pt::new(from.x - 200.0, from.y), &ends.concat());
        then(how, &mut h, page, c, &ends);
        h.check();
        h.cmdline("u");
        assert!(h.doc() == before, "{how}: one undo");
    }
}

#[test]
fn a_contact_on_a_wire_gives_two_wires() {
    brought("no", &[100.0], |how, h, page, c, ends| {
        let doc = h.doc();
        let own = points(&doc, page, c);
        assert_eq!(doc.wires().len(), 2, "{how}: {:?}", doc.routes());
        assert!(together(&doc, ends[0][0], own[0].0) && together(&doc, ends[0][1], own[1].0), "{how}");
        assert!(!together(&doc, ends[0][0], ends[0][1]), "{how}: the contact is between them");
        nothing_past(&doc, &own);
    });
}

#[test]
fn every_pole_of_a_contactor_is_wired_in() {
    brought("power3", &[95.0, 100.0, 105.0], |how, h, page, c, ends| {
        let doc = h.doc();
        let own = points(&doc, page, c);
        assert_eq!((own.len(), doc.wires().len()), (6, 6), "{how}");
        for (pole, [top, bottom]) in own.chunks(2).zip(ends) {
            assert!(together(&doc, *top, pole[0].0) && together(&doc, *bottom, pole[1].0) && !together(&doc, *top, *bottom), "{how}");
        }
        nothing_past(&doc, &own);
    });
}

/// Only the poles that stand on a wire: the wire is drawn through one of three.
#[test]
fn a_pole_beside_the_wires_stays_open() {
    brought("power3", &[100.0], |how, h, page, c, ends| {
        let doc = h.doc();
        let own = points(&doc, page, c);
        assert_eq!(doc.wires().len(), 2, "{how}");
        assert!(together(&doc, ends[0][0], own[2].0) && together(&doc, ends[0][1], own[3].0), "{how}");
    });
}

/// With PE on the third wire no pole is wired in, and the wires are as they were.
#[test]
fn a_pe_wire_is_never_cut_and_then_no_pole_is_wired_in() {
    for how in ["place", "move"] {
        let mut h = H::new(0x7210);
        let page = h.first_page();
        wires(&mut h, &[95.0, 100.0]);
        h.points_at(&[(105.0, 200.0), (105.0, 0.0)]);
        h.run("wire", json!({"points": pts(&[(105.0, 200.0), (105.0, 0.0)]), "potential": "PE"})).unwrap();
        let away = place(&mut h, "power3", (300.0, 100.0));
        let before = h.doc();
        if how == "place" {
            let v = place(&mut h, "power3", (100.0, 100.0));
            assert!(v["not_cut"].as_str().is_some_and(|w| w.contains("PE")), "{v}");
            assert!(v.get("cut").is_none(), "{v}");
        } else {
            let handles = h.rep_handles(page, id(&away, "device"));
            h.run("move", json!({"handles": handles, "delta": [-200.0, 0.0]})).unwrap();
        }
        assert_eq!(h.doc().routes(), before.routes(), "{how}");
        assert_eq!(h.doc().wires(), before.wires(), "{how}");
    }
}

/// A terminal goes into PE, also when it is moved there.
#[test]
fn a_terminal_is_cut_into_pe() {
    for how in ["place", "move", "copy"] {
        let mut h = H::new(0x7220);
        let page = h.first_page();
        let t = h.points_at(&[(100.0, 200.0), (100.0, 0.0)]);
        h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 0.0)]), "potential": "PE"})).unwrap();
        if how == "place" {
            place(&mut h, "terminal_block_pe", (100.0, 100.0));
        } else {
            let v = place(&mut h, "terminal_block_pe", (300.0, 100.0));
            let handles = h.rep_handles(page, id(&v, "device"));
            h.run(how, json!({"handles": handles, "delta": [-200.0, 0.0]})).unwrap();
        }
        let doc = h.doc();
        assert_eq!(doc.wires().len(), 2, "{how}: {:?}", doc.routes());
        assert!(together(&doc, t[0], t[1]), "{how}: PE goes on through the terminal");
    }
}

/// Another wire that joins inside the symbol would be left hanging: nothing is cut.
#[test]
fn a_wire_with_a_t_inside_the_symbol_is_not_cut() {
    let mut h = H::new(0x7230);
    wires(&mut h, &[100.0]);
    h.points_at(&[(150.0, 100.0)]);
    h.run("wire", json!({"points": pts(&[(150.0, 100.0), (100.0, 100.0)])})).unwrap();
    let before = h.doc();
    let v = place(&mut h, "no", (100.0, 100.0));
    assert!(v["not_cut"].as_str().is_some_and(|w| w.contains("inside")), "{v}");
    assert_eq!(h.doc().routes(), before.routes());
}

/// The reply of `place` names the wires cut, as they were called.
#[test]
fn the_reply_says_which_wires_were_cut() {
    let mut h = H::numbered(0x7240);
    wires(&mut h, &[95.0, 100.0, 105.0]);
    let before = h.doc();
    let mut numbers: Vec<String> = before.wires().keys().map(|w| ecad_electrical::wires::commands::wires::number_of(&before, *w).unwrap()).collect();
    let v = place(&mut h, "power3", (100.0, 100.0));
    let mut said: Vec<String> = v["cut"].as_array().unwrap().iter().map(|c| c["wire"].as_str().unwrap().to_string()).collect();
    numbers.sort();
    said.sort();
    assert_eq!(said, numbers, "{v}");
}

/// Two contacts one above the other, moved onto one wire together.
#[test]
fn two_symbols_moved_onto_one_wire_are_both_in_it() {
    let mut h = H::new(0x7250);
    let page = h.first_page();
    let ends = wires(&mut h, &[100.0]);
    let a = place(&mut h, "no", (300.0, 140.0));
    let b = place(&mut h, "no", (300.0, 60.0));
    let handles = [h.rep_handles(page, id(&a, "device")), h.rep_handles(page, id(&b, "device"))].concat();
    h.run("move", json!({"handles": handles, "delta": [-200.0, 0.0]})).unwrap();
    let doc = h.doc();
    let (a, b) = (points(&doc, page, id(&a, "device")), points(&doc, page, id(&b, "device")));
    assert_eq!(doc.wires().len(), 3, "{:?}", doc.routes());
    assert!(together(&doc, ends[0][0], a[0].0) && together(&doc, a[1].0, b[0].0) && together(&doc, b[1].0, ends[0][1]));
}

/// A contact whose lower point is on the wire's corner takes the wire on its two sides, not past it.
#[test]
fn a_contact_that_ends_on_a_corner_is_in_the_wire() {
    let mut h = H::new(0x7260);
    let page = h.first_page();
    let t = h.points_at(&[(100.0, 200.0), (160.0, 95.0)]);
    h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 95.0), (160.0, 95.0)])})).unwrap();
    let v = place(&mut h, "no", (100.0, 100.0));
    let doc = h.doc();
    let own = points(&doc, page, id(&v, "device"));
    assert_eq!(doc.wires().len(), 2, "{:?}", doc.routes());
    assert!(together(&doc, t[0], own[0].0) && together(&doc, t[1], own[1].0) && !together(&doc, t[0], t[1]));
}

/// A wire across the upper points of a contactor goes from one to the next: it is no pole's.
#[test]
fn a_wire_across_the_upper_points_joins_them() {
    let mut h = H::new(0x7270);
    let page = h.first_page();
    let t = h.points_at(&[(0.0, 105.0), (200.0, 105.0)]);
    h.run("wire", json!({"points": pts(&[(0.0, 105.0), (200.0, 105.0)])})).unwrap();
    let v = place(&mut h, "power3", (100.0, 100.0));
    let doc = h.doc();
    let own = points(&doc, page, id(&v, "device"));
    for i in [0, 2, 4] {
        assert!(together(&doc, t[0], own[i].0) && together(&doc, t[1], own[i].0), "{:?}", doc.routes());
    }
}

/// `draw` draws over a contactor at (100, 100) between points of their own; every pole is then wired to both sides.
fn drawn_through(draw: impl Fn(&mut H) -> Value) {
    let mut h = H::new(0x7280);
    let page = h.first_page();
    let c: DeviceId = id(&place(&mut h, "power3", (100.0, 100.0)), "device");
    let ends: Vec<_> = [95.0, 100.0, 105.0].iter().map(|x| h.points_at(&[(*x, 200.0), (*x, 0.0)])).collect();
    let before = h.doc();
    let r = draw(&mut h);
    let doc = h.doc();
    let own = points(&doc, page, c);
    let drawn = doc.wires().len() / 2;
    assert!(drawn > 0, "{r}");
    for (pole, e) in own.chunks(2).zip(&ends).take(drawn) {
        assert!(together(&doc, e[0], pole[0].0) && together(&doc, e[1], pole[1].0) && !together(&doc, e[0], e[1]), "{r}");
    }
    nothing_past(&doc, &own);
    assert_eq!(r["through"].as_array().map(Vec::len), Some(drawn), "{r}");
    h.check();
    h.cmdline("u");
    assert!(h.doc() == before, "one undo");
}

#[test]
fn a_wire_drawn_straight_through_a_contactor_is_wired_to_both_sides() {
    drawn_through(|h| h.run("wire", json!({"points": pts(&[(95.0, 200.0), (95.0, 0.0)])})).unwrap());
}

#[test]
fn a_multi_wire_drawn_straight_through_a_contactor_is_wired_to_both_sides() {
    drawn_through(|h| h.run("multiwire", json!({"points": pts(&[(95.0, 200.0), (95.0, 0.0)]), "wires": 3, "spacing": 5.0})).unwrap());
}

/// The end a person puts on a connection point stays there: a wire that runs over another point of the symbol to reach it is
/// not cut, says why, and has a row in Checks.
#[test]
fn a_wire_drawn_to_the_far_point_stays_on_it() {
    let mut h = H::new(0x7290);
    let page = h.first_page();
    let c: DeviceId = id(&place(&mut h, "no", (100.0, 100.0)), "device");
    let t = h.points_at(&[(100.0, 200.0)]);
    let r = h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 95.0)])})).unwrap();
    let doc = h.doc();
    let own = points(&doc, page, c);
    assert!(together(&doc, t[0], own[1].0) && !together(&doc, own[0].0, own[1].0), "{r}");
    assert_eq!(r["attached"][1]["connection_point"], json!(own[1].0.hex()), "{r}");
    assert!(r["not_through"][0].as_str().is_some_and(|w| w.contains("ends on another connection point")), "{r}");
    assert_eq!(passing(&mut h).len(), 1);
    // From one point to the other on purpose.
    h.run("wire", json!({"points": pts(&[(100.0, 105.0), (100.0, 95.0)])})).unwrap();
    let doc = h.doc();
    assert!(together(&doc, own[0].0, own[1].0));
}

/// From the minus of a power supply over its plus: the wire is the minus's, and never joins the two.
#[test]
fn a_wire_from_one_point_over_the_next_does_not_join_them() {
    let mut h = H::new(0x7298);
    let page = h.first_page();
    let c: DeviceId = id(&place(&mut h, "psu", (100.0, 100.0)), "device");
    let own = points(&h.doc(), page, c);
    let low = own.iter().map(|(_, p)| p.y).fold(f64::INFINITY, f64::min);
    let [plus, minus] = own.iter().filter(|(_, p)| p.y == low).copied().collect::<Vec<_>>()[..] else { panic!("{own:?}") };
    let t = h.points_at(&[(20.0, low)]);
    h.run("wire", json!({"points": pts(&[(minus.1.x, low), (20.0, low)])})).unwrap();
    let doc = h.doc();
    assert!(together(&doc, t[0], minus.0) && !together(&doc, plus.0, minus.0), "{:?}", doc.routes());
}

/// A device on a wire moves with it and stays wired as it was.
#[test]
fn a_symbol_moved_along_its_own_wire_keeps_its_wires() {
    let mut h = H::new(0x72a0);
    let page = h.first_page();
    let ends = wires(&mut h, &[100.0]);
    let c: DeviceId = id(&place(&mut h, "no", (100.0, 100.0)), "device");
    for by in [40.0, -80.0] {
        let handles = h.rep_handles(page, c);
        h.run("move", json!({"handles": handles, "delta": [0.0, by]})).unwrap();
        let doc = h.doc();
        let own = points(&doc, page, c);
        assert_eq!(doc.wires().len(), 2, "{by}: {:?}", doc.routes());
        assert!(together(&doc, ends[0][0], own[0].0) && together(&doc, ends[0][1], own[1].0), "{by}");
    }
}

/// The two parts keep the wire's size.
#[test]
fn both_parts_keep_the_wires_type() {
    let mut h = H::new(0x72b0);
    wires(&mut h, &[100.0]);
    let w = *h.doc().wires().keys().next().unwrap();
    h.run("setprop", json!({"wire": w.hex(), "key": "size", "value": "2.5"})).unwrap();
    place(&mut h, "no", (100.0, 100.0));
    let doc = h.doc();
    let sizes: BTreeSet<String> = doc.wires().values().map(|w| format!("{:?}", w.size)).collect();
    assert_eq!((doc.wires().len(), sizes.len()), (2, 1), "{sizes:?}");
}

/// The core of a cable drawn across a wire goes on with the part under its slash, as it does where a terminal is put.
#[test]
fn a_cable_core_stays_on_the_part_its_slash_crosses() {
    for (symbol, side, y) in [("no", 0, 150.0), ("no", 1, 50.0), ("terminal_block", 0, 150.0), ("terminal_block", 1, 50.0)] {
        let mut h = H::new(0x72b8);
        let ends = wires(&mut h, &[100.0]);
        let cable: ecad_model::CableId = id(&h.run("cablenew", json!({})).unwrap(), "cable");
        h.run("cableslash", json!({"from": [90.0, y], "to": [110.0, y], "cable": cable.hex()})).unwrap();
        place(&mut h, symbol, (100.0, 100.0));
        let doc = h.doc();
        let on: Vec<_> = doc.cables()[&cable].cores.iter().filter_map(|c| c.wire()).collect();
        assert_eq!((doc.wires().len(), on.len()), (2, 1), "{symbol} {y}");
        assert!(doc.wires()[&on[0]].ends.contains(&ends[0][side]), "{symbol}: the core is on the part at {y}");
        h.check();
    }
}

/// Copied to the clipboard and pasted on a wire, whole.
#[test]
fn a_contactor_pasted_on_three_wires_is_wired_in() {
    let mut h = H::new(0x72c0);
    let page = h.first_page();
    let ends = wires(&mut h, &[95.0, 100.0, 105.0]);
    let away = place(&mut h, "power3", (300.0, 100.0));
    let from = points(&h.doc(), page, id(&away, "device"))[0].1;
    let handles = h.rep_handles(page, id(&away, "device"));
    h.run("copyclip", json!({"handles": handles})).unwrap();
    let base = h.s.clipboard.as_ref().unwrap().base;
    h.run("pasteclip", json!({"at": [base.x - 200.0, base.y]})).unwrap();
    let doc = h.doc();
    let own = points(&doc, page, device_at(&doc, page, Pt::new(from.x - 200.0, from.y), &ends.concat()));
    assert_eq!(doc.wires().len(), 6, "{:?}", doc.routes());
    for (pole, [top, bottom]) in own.chunks(2).zip(&ends) {
        assert!(together(&doc, *top, pole[0].0) && together(&doc, *bottom, pole[1].0) && !together(&doc, *top, *bottom));
    }
    h.check();
}

/// What the tool that runs says at `at`, and whether it refuses.
fn says(h: &H, at: (f64, f64)) -> Option<(String, bool)> {
    h.s.says(Vec2::new(at.0, at.1)).map(|w| (w.text, w.refused))
}

#[test]
fn the_wires_a_click_would_cut_are_marked_and_a_pe_wire_says_why_not() {
    let mut h = H::new(0x72d0);
    h.s.viewport_px = (1280.0, 800.0);
    let page = h.first_page();
    wires(&mut h, &[95.0, 100.0, 105.0]);
    h.points_at(&[(400.0, 200.0), (400.0, 0.0)]);
    h.run("wire", json!({"points": pts(&[(400.0, 200.0), (400.0, 0.0)]), "potential": "PE"})).unwrap();
    let v = place(&mut h, "power3", (300.0, 100.0));
    let handles = h.rep_handles(page, id(&v, "device"));
    let before = h.doc();
    for tool in ["place", "move", "copy", "paste"] {
        match tool {
            "place" => h.s.cmdline("place power3").unwrap(),
            "paste" => {
                h.run("copyclip", json!({"handles": handles})).unwrap();
                h.s.start("pasteclip").unwrap();
            }
            _ => {
                let picked: Vec<_> = handles.iter().filter_map(|x| ecad_canvas::doc::Handle::parse_hex(x)).collect();
                h.s.set_selection(picked);
                h.s.start(tool).unwrap();
                h.s.input(ecad_canvas::Input::Point(Vec2::new(300.0, 100.0))).unwrap();
            }
        }
        let base = if tool == "paste" { h.s.clipboard.as_ref().unwrap().base } else { Vec2::new(300.0, 100.0) };
        let at = |x: f64| (base.x + x - 300.0, base.y);
        assert_eq!(says(&h, at(100.0)), Some(("cuts 3 wires".into(), false)), "{tool}");
        let marked = h.s.preview(Vec2::new(at(100.0).0, at(100.0).1)).len();
        let beside = h.s.preview(Vec2::new(at(200.0).0, at(200.0).1)).len();
        assert!(marked >= beside + 9, "{tool}: three lines and six rings: {marked} and {beside}");
        assert_eq!(says(&h, at(200.0)), None, "{tool}: clear of the wires");
        let pe = says(&h, at(400.0)).unwrap_or_else(|| panic!("{tool}: says why"));
        assert!(pe.1 && pe.0.contains("PE"), "{tool}: {pe:?}");
        h.s.cancel();
    }
    assert!(h.doc() == before, "a look changes nothing");
}

#[test]
fn the_wire_tool_says_what_it_runs_through() {
    let mut h = H::new(0x72e0);
    h.s.viewport_px = (1280.0, 800.0);
    place(&mut h, "no", (100.0, 100.0));
    h.s.start("wire").unwrap();
    h.s.input(ecad_canvas::Input::Point(Vec2::new(100.0, 200.0))).unwrap();
    assert_eq!(says(&h, (100.0, 0.0)), Some(("wired to the symbol it runs through".into(), false)));
    h.s.cancel();
}

/// The rows for a wire over a point it is not joined to.
fn passing(h: &mut H) -> Vec<Check> {
    let mut out = ecad_engine::checks::all(&h.doc(), 1e-6);
    out.retain(|c| c.kind == Kind::PassesPoint);
    let kept: Vec<Check> = h.cfg(|p| p.checks().rows().filter(|c| c.kind == Kind::PassesPoint).cloned().collect());
    assert_eq!(kept.len(), out.len(), "the kept list is the list built anew");
    out
}

/// A PE wire under a contactor has a row; one that is wired in, and one clear of it, have none.
#[test]
fn a_wire_left_running_through_a_symbol_has_a_row() {
    let mut h = H::new(0x72f0);
    let page = h.first_page();
    h.points_at(&[(100.0, 200.0), (100.0, 0.0), (200.0, 200.0), (200.0, 0.0)]);
    h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 0.0)]), "potential": "PE"})).unwrap();
    h.run("wire", json!({"points": pts(&[(200.0, 200.0), (200.0, 0.0)])})).unwrap();
    assert!(passing(&mut h).is_empty());
    let v = place(&mut h, "no", (100.0, 100.0));
    let rows = passing(&mut h);
    assert_eq!(rows.len(), 1, "one row for the symbol: {rows:?}");
    assert!(rows[0].what().contains("runs over"), "{}", rows[0].what());
    let handles = h.rep_handles(page, id(&v, "device"));
    h.run("move", json!({"handles": handles, "delta": [50.0, 0.0]})).unwrap();
    assert!(passing(&mut h).is_empty(), "clear of the wires");
    h.run("move", json!({"handles": handles, "delta": [50.0, 0.0]})).unwrap();
    assert!(passing(&mut h).is_empty(), "wired in");
}
