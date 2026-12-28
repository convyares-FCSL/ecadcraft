//! Probes of routes: wires point to point on routes, drawing order, the T-join rule, junctions not
//! stored, and canvas edits (erase, undo, save) becoming the right transaction. Driven through
//! the commands' JSON forms.

use std::collections::BTreeSet;

use ecad_model::{ConnectionPointId, NetId};
use serde_json::{Value, json};

use crate::common::{H, id, tmp_dir};

const SEED: u64 = 0x72_d7;

/// Every wire as (net, net_order, {ends}), sorted by net then order.
fn wires(h: &mut H) -> Vec<(NetId, u16, BTreeSet<ConnectionPointId>)> {
    let doc = h.doc();
    let mut v: Vec<_> = doc.wires().values().map(|w| (w.net, w.net_order, w.ends.iter().copied().collect())).collect();
    v.sort_by_key(|(n, o, _)| (*n, *o));
    v
}

fn pair(a: ConnectionPointId, b: ConnectionPointId) -> BTreeSet<ConnectionPointId> {
    [a, b].into_iter().collect()
}

/// The ends of the wire with `net_order` `n` (only one net expected).
fn nth(h: &mut H, n: u16) -> BTreeSet<ConnectionPointId> {
    wires(h).into_iter().find(|(_, o, _)| *o == n).map(|(_, _, e)| e).unwrap_or_else(|| panic!("no wire {n}"))
}

fn wire(h: &mut H, pts: &[(f64, f64)]) -> Value {
    h.run("wire", json!({"points": crate::common::pts(pts)})).unwrap_or_else(|e| panic!("wire {pts:?}: {e}"))
}

/// B–C, then A→B, then C→D: whatever the order they are drawn in, 1 = A–B, 2 = B–C, 3 = C–D on one net; every
/// wire has its own conductor id and runs between two connection points.
#[test]
fn wires_go_from_one_point_to_the_next_along_the_lines() {
    let mut h = H::new(SEED);
    let p = h.points_at(&[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (150.0, 0.0)]);
    let (a, b, c, d) = (p[0], p[1], p[2], p[3]);
    wire(&mut h, &[(50.0, 0.0), (100.0, 0.0)]);
    wire(&mut h, &[(0.0, 0.0), (50.0, 0.0)]);
    wire(&mut h, &[(100.0, 0.0), (150.0, 0.0)]);
    let w = wires(&mut h);
    assert_eq!(w.len(), 3, "{w:?}");
    assert!(w.iter().all(|(n, _, _)| *n == w[0].0), "one net: {w:?}");
    assert_eq!(w.iter().map(|(_, o, _)| *o).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert_eq!(nth(&mut h, 1), pair(a, b));
    assert_eq!(nth(&mut h, 2), pair(b, c));
    assert_eq!(nth(&mut h, 3), pair(c, d));
    let doc = h.doc();
    let conductors: BTreeSet<_> = doc.wires().values().map(|w| w.conductor).collect();
    assert_eq!(conductors.len(), 3, "distinct conductor ids");
    assert!(doc.wires().values().all(|w| w.ends[0] != w.ends[1]));
    h.check();
}

/// T's onto A–B near A, one after the other: A–B stays the wire of its line, and the others are wired from A to the first,
/// and on to the next, with no terminal over its two. No junction device is made.
#[test]
fn tees_near_an_end_are_linked_to_it_one_after_the_other() {
    let mut h = H::new(SEED + 1);
    let p = h.points_at(&[(0.0, 0.0), (100.0, 0.0), (20.0, 40.0), (30.0, -40.0), (40.0, 40.0)]);
    let (a, b, c, d, e) = (p[0], p[1], p[2], p[3], p[4]);
    let devices = h.doc().devices().len();
    wire(&mut h, &[(0.0, 0.0), (100.0, 0.0)]);
    let r = wire(&mut h, &[(20.0, 40.0), (20.0, 0.0)]);
    assert_eq!(r["joined"][0]["how"], json!("on"), "a T: {r}");
    wire(&mut h, &[(30.0, -40.0), (30.0, 0.0)]);
    wire(&mut h, &[(40.0, 40.0), (40.0, 0.0)]);
    let joined: BTreeSet<_> = wires(&mut h).into_iter().map(|(_, _, e)| e).collect();
    assert_eq!(joined, [pair(a, b), pair(a, c), pair(c, d), pair(d, e)].into());
    let w = wires(&mut h);
    assert!(w.iter().all(|(n, _, _)| *n == w[0].0), "one net: {w:?}");
    let doc = h.doc();
    assert_eq!(doc.devices().len(), devices, "no junction device stored");
    h.check();
}

/// A point that leaves is cut out: routes A–X, X–B and B–A (a loop is allowed); erasing both of
/// X's lines in the canvas leaves one wire A–B, net_order 1, same net id. One undo puts both back.
#[test]
fn erasing_a_points_lines_cuts_it_out_and_undo_restores() {
    let mut h = H::new(SEED + 2);
    let page = h.first_page();
    let p = h.points_at(&[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0)]);
    let (a, x, b) = (p[0], p[1], p[2]);
    let r1 = id(&wire(&mut h, &[(0.0, 0.0), (50.0, 0.0)]), "route");
    let r2 = id(&wire(&mut h, &[(50.0, 0.0), (100.0, 0.0)]), "route");
    wire(&mut h, &[(100.0, 0.0), (100.0, 30.0), (0.0, 30.0), (0.0, 0.0)]);
    let before = wires(&mut h);
    assert_eq!(before.len(), 2, "A–X, X–B; the loop adds no point: {before:?}");
    let net = before[0].0;
    let doc_before = h.doc();
    let hs: Vec<String> = [r1, r2].into_iter().map(|r| h.line_handle(page, r).hex()).collect();
    let head = h.head();
    h.run("erase", json!({"handles": hs})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let after = wires(&mut h);
    assert_eq!(after, vec![(net, 1, pair(a, b))], "X cut out, A–B joined, net kept");
    let _ = x;
    h.check();
    h.cmdline("u");
    assert!(h.doc() == doc_before, "undo restores");
    h.check();
}

/// Two nets joined by a line keep the id of the one with more wires; erasing the line splits
/// them again and the bigger keeps it.
#[test]
fn net_ids_follow_join_and_split() {
    let mut h = H::new(SEED + 3);
    let page = h.first_page();
    let p = h.points_at(&[(0.0, 0.0), (50.0, 0.0), (0.0, 50.0), (50.0, 50.0), (100.0, 50.0)]);
    wire(&mut h, &[(0.0, 0.0), (50.0, 0.0)]);
    wire(&mut h, &[(0.0, 50.0), (50.0, 50.0)]);
    wire(&mut h, &[(50.0, 50.0), (100.0, 50.0)]);
    let doc = h.doc();
    let small = doc.wires().values().find(|w| w.ends.contains(&p[0])).unwrap().net;
    let big = doc.wires().values().find(|w| w.ends.contains(&p[4])).unwrap().net;
    assert_ne!(small, big);
    let j = id(&wire(&mut h, &[(50.0, 0.0), (50.0, 50.0)]), "route");
    let w = wires(&mut h);
    assert_eq!(w.len(), 4, "{w:?}");
    assert!(w.iter().all(|(n, _, _)| *n == big), "bigger net's id kept: {w:?}");
    let hd = h.line_handle(page, j).hex();
    h.run("erase", json!({"handles": [hd]})).unwrap();
    let doc = h.doc();
    let nb = doc.wires().values().find(|w| w.ends.contains(&p[4])).unwrap().net;
    let ns = doc.wires().values().find(|w| w.ends.contains(&p[0])).unwrap().net;
    assert_eq!(nb, big, "bigger part keeps the id");
    assert_ne!(ns, big, "smaller part gets another id");
    h.check();
}

/// A T onto a line of another potential is refused, nothing written.
#[test]
fn a_tee_onto_another_potential_is_refused() {
    let mut h = H::new(SEED + 4);
    h.points_at(&[(0.0, 0.0), (100.0, 0.0), (40.0, 40.0)]);
    h.run("wire", json!({"points": [[0, 0], [100, 0]], "potential": "0V"})).unwrap();
    let head = h.head();
    let e = h.run("wire", json!({"points": [[40, 40], [40, 0]], "potential": "24V"})).unwrap_err();
    assert!(e.contains("0V") && e.contains("24V"), "{e}");
    assert_eq!(h.head(), head, "nothing written");
}

/// Save, reopen: the wires (net, conductor, order, ends) and routes come back the same.
#[test]
fn save_and_reopen_keep_wires_and_routes() {
    ecad_engine::install();
    let mut s = ecad_canvas::Session::empty();
    let project = ecad_engine::Project::create_with(&mut s, "P6", SEED + 5, ecad_engine::Persistence::File).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let d0 = h.doc();
    h.trail.push(d0);
    h.points_at(&[(0.0, 0.0), (100.0, 0.0), (20.0, 40.0)]);
    wire(&mut h, &[(0.0, 0.0), (100.0, 0.0)]);
    wire(&mut h, &[(20.0, 40.0), (20.0, 0.0)]);
    let dir = tmp_dir("072d tester p6");
    let path = dir.join("p6.ecadproj").to_string_lossy().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let (w0, r0) = {
        let d = h.doc();
        (d.wires().clone(), d.routes().clone())
    };
    h.close_all();
    let mut h2 = crate::common::reopen(&path, SEED + 6);
    let d = h2.doc();
    assert!(*d.wires() == w0, "wires round trip");
    assert!(*d.routes() == r0, "routes round trip");
    h2.check();
    let _ = std::fs::remove_dir_all(dir);
}

/// Every order of `n` things.
fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    orders(n - 1).into_iter().flat_map(|o| (0..n).map(move |i| [&o[..i], &[n - 1], &o[i..]].concat())).collect()
}

/// Four coils hung from a 24V line, the last at a T on the third's wire: whatever order the lines are drawn in, the wires
/// run from each coil to the next and no terminal takes more than its two, with a potential's line and with a plain one.
#[test]
fn the_same_lines_give_the_same_wires_whatever_order_they_are_drawn_in() {
    let drops: [&[(f64, f64)]; 4] = [
        &[(100.0, 200.0), (100.0, 145.0)],
        &[(160.0, 200.0), (160.0, 145.0)],
        &[(190.0, 145.0), (190.0, 180.0), (160.0, 180.0)],
        &[(130.0, 200.0), (130.0, 145.0)],
    ];
    for potential in [true, false] {
        // The plain line needs fewer: it differs from the other only in the potential it carries.
        for order in orders(5).into_iter().step_by(if potential { 1 } else { 7 }) {
            let mut h = H::new(SEED + 40);
            for x in [100.0, 130.0, 160.0, 190.0] {
                crate::common::place(&mut h, "coil", (x, 140.0));
            }
            for i in &order {
                match drops.get(*i) {
                    Some(d) => drop(wire(&mut h, d)),
                    None if potential => {
                        h.run("potentialline", json!({"potential": "24V", "from": [60, 200], "to": [160, 200]})).unwrap();
                    }
                    None => drop(wire(&mut h, &[(60.0, 200.0), (160.0, 200.0)])),
                }
            }
            let doc = h.doc();
            let tag = |t: ConnectionPointId| ecad_electrical::devices::tags::tag_words(&doc, doc.connection_points()[&t].device().unwrap());
            let mut joined: Vec<[String; 2]> = doc.wires().values().map(|w| w.ends.map(tag)).collect();
            joined.iter_mut().for_each(|w| w.sort());
            joined.sort();
            assert_eq!(joined, [["-K01", "-K02"], ["-K02", "-K03"], ["-K03", "-K04"]], "{order:?}, {potential}");
            let over = h.run("checks", json!({"kinds": ["over-count"]})).unwrap();
            assert_eq!(over["checks"], json!([]), "{order:?}, {potential}");
        }
    }
}

/// Moving a coil that hangs from a line a little leaves every wire as it is; one more coil hung between two others takes
/// the place of their wire, and the others keep their wires with the length typed on them.
#[test]
fn a_wire_that_joins_the_same_two_points_stays_when_the_net_changes() {
    let mut h = H::new(SEED + 41);
    let coils: Vec<_> = [100.0, 130.0, 160.0, 220.0].map(|x| crate::common::place(&mut h, "coil", (x, 140.0))).into();
    h.run("potentialline", json!({"potential": "24V", "from": [60, 200], "to": [240, 200]})).unwrap();
    for x in [100.0, 130.0, 160.0, 220.0] {
        wire(&mut h, &[(x, 145.0), (x, 200.0)]);
    }
    let first = *h.doc().wires().iter().find(|(_, w)| w.net_order == 1).unwrap().0;
    h.run("setprop", json!({"wire": first.hex(), "key": "length", "value": "2.5"})).unwrap();
    let before = h.doc().wires().clone();
    assert_eq!(before.len(), 3);
    for by in [[0.0, 5.0], [2.5, -5.0]] {
        let page = h.first_page();
        let coil = h.rep_handles(page, id(&coils[1], "device"));
        h.run("move", json!({"handles": coil, "delta": by})).unwrap();
        assert!(*h.doc().wires() == before, "moved by {by:?}");
    }
    crate::common::place(&mut h, "coil", (190.0, 140.0));
    wire(&mut h, &[(190.0, 145.0), (190.0, 200.0)]);
    let doc = h.doc();
    assert_eq!(doc.wires().len(), 4);
    assert_eq!(before.iter().filter(|(w, x)| doc.wires().get(w) == Some(x)).count(), 2);
    assert!(doc.wires()[&first].length.is_some());
    h.check();
}

/// A run is wired from what feeds it outwards, wherever its T is: two coils and a circuit breaker's load side on one
/// line, the breaker at either end and in the middle. A second breaker on the line leaves no one source.
#[test]
fn a_run_starts_at_the_device_that_feeds_it() {
    let run = |breakers: &[f64], coils: &[f64]| {
        let mut h = H::new(SEED + 42);
        for x in breakers {
            crate::common::place(&mut h, "mcb1", (*x, 240.0));
        }
        for x in coils {
            crate::common::place(&mut h, "coil", (*x, 140.0));
        }
        wire(&mut h, &[(60.0, 200.0), (240.0, 200.0)]);
        for x in breakers {
            wire(&mut h, &[(*x, 235.0), (*x, 200.0)]);
        }
        for x in coils {
            wire(&mut h, &[(*x, 145.0), (*x, 200.0)]);
        }
        let doc = h.doc();
        let tag = |t: ConnectionPointId| ecad_electrical::devices::tags::tag_words(&doc, doc.connection_points()[&t].device().unwrap());
        let mut wires: Vec<_> = doc.wires().values().map(|w| (w.net_order, w.ends.map(tag))).collect();
        wires.sort();
        h.check();
        wires.into_iter().map(|(_, [a, b])| format!("{a} {b}")).collect::<Vec<_>>()
    };
    let near = ["-Q01 -K01", "-K01 -K02", "-K02 -K03"];
    assert_eq!(run(&[80.0], &[110.0, 140.0, 170.0]), near);
    assert_eq!(run(&[200.0], &[170.0, 140.0, 110.0]), near);
    assert!(run(&[125.0], &[110.0, 140.0, 170.0])[0].starts_with("-Q01 "));
    assert_eq!(run(&[80.0, 200.0], &[110.0]), ["-Q01 -K01", "-K01 -Q02"]);
    assert_eq!(run(&[200.0, 80.0], &[110.0]), ["-Q02 -K01", "-K01 -Q01"]);
}

/// A point given twice in a row, at the start, at the end or between, counts once: the same line on the same side of each
/// terminal as without it. A line whose points are all in one place is refused.
#[test]
fn a_point_given_twice_counts_once() {
    let mut h = H::new(0x70_01);
    for x in [100.0, 160.0] {
        crate::common::place(&mut h, "terminal_block", (x, 100.0));
    }
    let (a, m, b) = ([100, 100], [130, 100], [160, 100]);
    let mut draw = |points: serde_json::Value| {
        let v = h.run("wire", json!({"points": points})).unwrap();
        let route = h.doc().routes()[&id::<ecad_model::RouteId>(&v, "route")].clone();
        h.run("u", json!({})).unwrap();
        (v["attached"].clone(), route.points, route.ends)
    };
    let plain = draw(json!([a, m, b]));
    assert_eq!(plain.0.as_array().unwrap().len(), 2, "both ends are on a terminal");
    for points in [json!([a, a, m, b]), json!([a, m, b, b]), json!([a, m, m, b]), json!([a, a, a, m, b, b])] {
        assert_eq!(draw(points.clone()), plain, "{points}");
    }
    for points in [json!([a, a]), json!([a, a, a]), json!([[10, 10], [10, 10]])] {
        assert_eq!(h.run("wire", json!({"points": points})).unwrap_err(), "A wire needs two points in different places.");
    }
}
