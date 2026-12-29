//! Moving something never changes the wires (docs/user/wires.md, "Draw a wire" and "Scoot"): while the lines of a net meet the
//! same points, lines and arrows in the same order, its wires, their order, numbers and values stay.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, Pt, RepresentationId, RouteEnd, RouteId, Subject, WireId};
use serde_json::{Value, json};

use crate::common::{H, id, place, pts};

fn line(h: &mut H, points: &[(f64, f64)]) -> RouteId {
    id(&h.run("wire", json!({"points": pts(points)})).unwrap(), "route")
}

fn arrow(h: &mut H, name: &str, at: (f64, f64), rotation: u32) -> RepresentationId {
    id(&h.run("place", json!({"symbol": "continuation", "at": [at.0, at.1], "rotation": rotation, "name": name})).unwrap(), "representation")
}

fn symbol(h: &mut H, name: &str, at: (f64, f64)) -> (DeviceId, RepresentationId) {
    let v = place(h, name, at);
    (id(&v, "device"), id(&v, "representation"))
}

/// Every wire with all it holds.
fn wires(h: &mut H) -> BTreeMap<WireId, ecad_model::Wire> {
    h.doc().wires().iter().map(|(w, x)| (*w, x.clone())).collect()
}

/// The devices each net with wires is wired by, in order, as the numbers of `devices`.
fn pairs(h: &mut H, devices: &[DeviceId]) -> Vec<(usize, usize)> {
    let doc = h.doc();
    let of = |t: ConnectionPointId| devices.iter().position(|d| doc.connection_points()[&t].device() == Some(*d)).unwrap();
    let mut out: Vec<_> = doc.wires().values().map(|w| (w.net, w.net_order, (of(w.ends[0]), of(w.ends[1])))).collect();
    out.sort();
    out.into_iter().map(|(_, _, p)| p).collect()
}

/// What is picked to move symbol `rep` of `page`.
fn handles_of(h: &mut H, page: PageId, rep: RepresentationId) -> Vec<Value> {
    let items = h.doc().representations()[&rep].items.clone();
    items.into_iter().map(|i| json!(h.handle_of(page, i).hex())).collect()
}

/// Three coils, each under an arrow of one name.
fn three_arrows(seed: u64) -> (H, [DeviceId; 3], [RepresentationId; 3]) {
    let mut h = H::numbered(seed);
    let xs = [60.0, 100.0, 140.0];
    let coils = xs.map(|x| symbol(&mut h, "coil", (x, 200.0)).0);
    let arrows = xs.map(|x| arrow(&mut h, "24V", (x, 250.0), 180));
    for x in xs {
        line(&mut h, &[(x, 250.0), (x, 205.0)]);
    }
    (h, coils, arrows)
}

#[test]
fn an_arrow_slid_along_its_wire_changes_no_wire() {
    let (mut h, coils, arrows) = three_arrows(0x32_01);
    assert_eq!(pairs(&mut h, &coils), [(0, 1), (1, 2)]);
    let before = wires(&mut h);
    let r = h.run("scoot", json!({"representations": [arrows[0].hex()], "by": -5})).unwrap();
    assert_eq!(r["changed"], json!(true), "{r}");
    assert_eq!(wires(&mut h), before, "lower than the two beside it");
    h.run("scoot", json!({"representations": [arrows[0].hex()], "by": 5})).unwrap();
    assert_eq!(wires(&mut h), before, "and back");
    h.check();
}

/// **Grab** and **Move** take the wire on an arrow along, as they do a symbol's: Grab draws it again with square corners.
#[test]
fn an_arrow_grabbed_or_moved_takes_its_wire_along() {
    let (mut h, _, arrows) = three_arrows(0x3205);
    let page = h.first_page();
    let before = wires(&mut h);
    let handles = handles_of(&mut h, page, arrows[0]);
    // Where the arrow's point is, and the line that ends there.
    let line_of = |h: &mut H| {
        let doc = h.doc();
        let (t, at) = ecad_model::connectivity::derive::shown_by(&doc, &doc.representations()[&arrows[0]])[0];
        let r = doc.routes_at(t).next().unwrap();
        (at, doc.routes()[&r].points.clone())
    };
    for command in ["grab", "move"] {
        let (from, was) = line_of(&mut h);
        for (dx, dy) in [(10.0, 5.0), (-10.0, -5.0)] {
            h.run(command, json!({"handles": handles, "delta": [dx, dy]})).unwrap();
            let (at, points) = line_of(&mut h);
            assert!(points.first().is_some_and(|p| p.near(at, 1e-6)) || points.last().is_some_and(|p| p.near(at, 1e-6)), "{command}: {points:?}");
            assert_eq!(wires(&mut h), before, "{command}");
            if dx > 0.0 {
                assert!(at.near(Pt::new(from.x + dx, from.y + dy), 1e-6), "{command}: {at:?}");
                let square = points.windows(2).all(|p| (p[0].x - p[1].x).abs() < 1e-6 || (p[0].y - p[1].y).abs() < 1e-6);
                assert_eq!(square, command == "grab", "{command}: {points:?}");
            }
        }
        assert_eq!(line_of(&mut h), (from, was), "{command}: and back");
        h.run("undo", json!({})).unwrap();
        h.run("undo", json!({})).unwrap();
    }
    h.check();
}

/// Arrows of one name, or linked, are one place, whatever the name is and with an arrow more that has no line.
#[test]
fn a_new_name_for_every_arrow_and_an_arrow_with_no_line_change_no_wire() {
    let (mut h, coils, arrows) = three_arrows(0x32_02);
    h.run("scoot", json!({"representations": [arrows[0].hex()], "by": -5})).unwrap();
    let ends = |h: &mut H| h.doc().wires().values().map(|w| (w.net_order, w.ends)).collect::<Vec<_>>();
    let before = ends(&mut h);
    arrow(&mut h, "24V", (300.0, 100.0), 0);
    assert_eq!(ends(&mut h), before);
    let doc = h.doc();
    let aids = arrows.map(|r| if let Subject::Aid(a) = doc.representations()[&r].subject { a.hex() } else { unreachable!() });
    h.run("setprop", json!({"aids": aids, "key": "name", "value": "48V"})).unwrap();
    assert_eq!(ends(&mut h), before, "all three have another name");
    // One arrow taken off the name is a change: its coil leaves the net.
    h.run("setprop", json!({"aids": [aids[2]], "key": "name", "value": "12V"})).unwrap();
    assert_eq!(pairs(&mut h, &coils), [(0, 1)], "the two that are left");
    h.check();
}

#[test]
fn a_symbol_moved_a_little_changes_no_wire() {
    let mut h = H::numbered(0x32_03);
    let button = symbol(&mut h, "pbnc", (45.0, 225.0));
    let others = [symbol(&mut h, "nc", (95.0, 215.0)).0, symbol(&mut h, "no", (125.0, 215.0)).0];
    line(&mut h, &[(45.0, 220.0), (95.0, 220.0)]);
    line(&mut h, &[(95.0, 220.0), (125.0, 220.0)]);
    let devices = [button.0, others[0], others[1]];
    assert_eq!(pairs(&mut h, &devices), [(0, 1), (1, 2)]);
    let before = wires(&mut h);
    let page = h.first_page();
    let handles = h.rep_handles(page, button.0);
    for (delta, what) in [([0, -5], "down"), ([0, 5], "back"), ([-10, 20], "away"), ([10, -20], "back again")] {
        h.run("grab", json!({"handles": handles, "delta": delta})).unwrap();
        assert_eq!(wires(&mut h), before, "{what}");
    }
    h.run("move", json!({"handles": handles, "delta": [0, -5]})).unwrap();
    assert_eq!(wires(&mut h), before, "moved, not grabbed");
    // Automatic gives what the lines give where they are now: the first of two level ends is the highest.
    let point = before.values().next().unwrap().ends[0];
    h.run("wireorder", json!({"connection_point": point.hex(), "automatic": true})).unwrap();
    assert_eq!(pairs(&mut h, &devices), [(1, 2), (0, 1)], "from the third to the first");
    // And that holds from then on.
    let now = wires(&mut h);
    h.run("move", json!({"handles": handles, "delta": [0, 5]})).unwrap();
    assert_eq!(wires(&mut h), now);
    h.check();
}

/// A junction that goes past another on their line meets it in another order; one that only comes nearer to the line's other
/// end does not.
#[test]
fn a_junction_that_passes_another_is_a_change_and_one_past_the_middle_is_none() {
    let mut h = H::new(0x32_04);
    let p = h.points_at(&[(0.0, 50.0), (150.0, 50.0), (40.0, 0.0), (100.0, 0.0)]);
    line(&mut h, &[(0.0, 50.0), (150.0, 50.0)]);
    let tees = [40.0, 100.0].map(|x| line(&mut h, &[(x, 0.0), (x, 50.0)]));
    let order = |h: &mut H| {
        let doc = h.doc();
        let of = |t: ConnectionPointId| p.iter().position(|x| *x == t).unwrap();
        let mut out: Vec<_> = doc.wires().values().map(|w| (w.net_order, of(w.ends[0]), of(w.ends[1]))).collect();
        out.sort();
        out
    };
    // The end of the first junction's line at `x`, drawn over to there.
    let land = |h: &mut H, x: f64| {
        let doc = h.doc();
        let before = doc.routes()[&tees[0]].clone();
        let host = before.ends.iter().find_map(|e| e.route()).unwrap();
        let mut after = before.clone();
        after.points = vec![Pt::new(40.0, 0.0), Pt::new(40.0, 25.0), Pt::new(x, 25.0), Pt::new(x, 50.0)];
        after.ends[1] = RouteEnd::On { route: host, at: Pt::new(x, 50.0) };
        let op = ecad_model::Op::ModifyRoute { id: tees[0], before, after };
        h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "junction", vec![op]).unwrap());
    };
    let before = order(&mut h);
    land(&mut h, 90.0);
    assert_eq!(order(&mut h), before, "past the middle");
    land(&mut h, 120.0);
    let passed = order(&mut h);
    assert_ne!(passed, before, "past the other");
    land(&mut h, 110.0);
    assert_eq!(order(&mut h), passed);
}

/// What the lines meet, told apart from the rule itself: each line's ends, and what lands along it in order.
fn met(doc: &Document) -> BTreeMap<RouteId, ([String; 2], Vec<BTreeSet<RouteId>>)> {
    let end = |e: RouteEnd| match e {
        RouteEnd::Point(t) => format!("point {t}"),
        RouteEnd::On { route, .. } => format!("line {route}"),
        RouteEnd::Free => "free".into(),
    };
    let landed = |r: RouteId, route: &ecad_model::Route| {
        let mut on: BTreeMap<i64, BTreeSet<RouteId>> = BTreeMap::new();
        for t in doc.tees_of(r) {
            for e in doc.routes()[&t].ends {
                if let RouteEnd::On { route: x, at } = e
                    && x == r
                {
                    let (s, len) = route.along(at).unwrap_or_default();
                    // At an end of the line, which is not on the way.
                    let place = if s < 1e-4 {
                        -1
                    } else if s > len - 1e-4 {
                        i64::MAX
                    } else {
                        (s * 1e3).round() as i64
                    };
                    on.entry(place).or_default().insert(t);
                }
            }
        }
        let ends = [-1, i64::MAX].map(|k| on.remove(&k).unwrap_or_default());
        let [first, last] = ends;
        std::iter::once(first).chain(on.into_values()).chain([last]).collect()
    };
    doc.routes().iter().map(|(r, x)| (*r, (x.ends.map(end), landed(*r, x)))).collect()
}

/// Symbols and arrows on nets full of ties, moved at random every way there is: whenever the lines meet what they met, the
/// wires are what they were.
#[test]
fn moves_at_random_change_no_wire_while_the_lines_meet_the_same() {
    let mut kept = 0;
    for seed in 1..=4_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut pick = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let mut h = H::numbered(0x3200 + seed);
        let mut things: Vec<RepresentationId> = Vec::new();
        // Arrows over coils, all of one name.
        for x in [60.0, 100.0, 140.0, 180.0] {
            things.push(symbol(&mut h, "coil", (x, 200.0)).1);
            things.push(arrow(&mut h, "24V", (x, 250.0), 180));
            line(&mut h, &[(x, 250.0), (x, 205.0)]);
        }
        // Contacts from one to the next at one height, and coils hung on a line at junctions.
        for x in [60.0, 100.0, 140.0] {
            things.push(symbol(&mut h, "no", (x, 120.0)).1);
        }
        line(&mut h, &[(60.0, 125.0), (100.0, 125.0)]);
        line(&mut h, &[(100.0, 125.0), (140.0, 125.0)]);
        for x in [60.0, 100.0, 140.0, 180.0] {
            things.push(symbol(&mut h, "coil", (x, 40.0)).1);
        }
        line(&mut h, &[(60.0, 45.0), (60.0, 70.0), (180.0, 70.0), (180.0, 45.0)]);
        for x in [100.0, 140.0] {
            line(&mut h, &[(x, 45.0), (x, 70.0)]);
        }
        let second: PageId = id(&h.run("newpage", json!({"title": "Second"})).unwrap(), "page");
        things.extend([arrow(&mut h, "24V", (60.0, 250.0), 180), symbol(&mut h, "coil", (60.0, 200.0)).1]);
        line(&mut h, &[(60.0, 250.0), (60.0, 205.0)]);
        assert!(h.doc().wires().len() >= 9, "{}", h.doc().wires().len());
        for step in 0..30 {
            let rep = things[pick(things.len() as u64) as usize];
            let doc = h.doc();
            let Some(on) = doc.representations().get(&rep).map(|r| r.page) else { continue };
            h.activate(on);
            let arrow = matches!(doc.representations()[&rep].subject, Subject::Aid(_));
            let handles = handles_of(&mut h, on, rep);
            let at = ecad_electrical::devices::tags::rep_definition(&doc, &doc.representations()[&rep]).map(|(_, p)| p.origin).unwrap();
            let by = |n: u64| (n as f64 - 4.0) * 5.0;
            let (dx, dy) = (by(pick(9)), by(pick(9)));
            let (command, params) = match pick(if arrow { 5 } else { 8 }) {
                0 | 1 => ("scoot", json!({"representations": [rep.hex()], "by": dy})),
                2 | 3 => ("grab", json!({"handles": handles, "delta": [dx, dy]})),
                4 => ("move", json!({"handles": handles, "delta": [dx, dy]})),
                5 => ("rotate", json!({"handles": handles, "base": [at.x, at.y], "angle": 90})),
                6 => ("mirror", json!({"handles": handles, "p1": [at.x, at.y], "p2": [at.x, at.y + 10.0], "erase": true})),
                _ => ("movepage", json!({"page": second.hex(), "index": 1 + pick(2)})),
            };
            let (was, before) = (met(&doc), wires(&mut h));
            let head = h.head();
            // A move that is refused changes nothing either.
            let _ = h.s.execute(command, &params);
            if met(&h.doc()) == was {
                kept += usize::from(h.head() > head);
                assert_eq!(wires(&mut h), before, "seed {seed}, step {step}: {command} {params}");
            }
        }
        h.check();
    }
    assert!(kept > 60, "only {kept} moves left what the lines meet as it was");
}
