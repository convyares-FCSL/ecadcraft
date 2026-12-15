//! New wires on the demo's dense Control page keep clear of what is drawn there: a run never lies along an existing
//! wire and never goes through another symbol; it may cross a wire at right angles. (See `docs/user/wires.md`, "How a
//! new wire runs".)

use ecad_model::{ConnectionPointId, Document, PageId, Pt, RouteId};
use serde_json::json;

use crate::shell::on_the_demo::{H, demo};

/// Device `tag`'s connection point whose label holds `label`.
fn point(d: &Document, tag: &str, label: &str) -> ConnectionPointId {
    let c = d.components_tagged(tag)[0];
    d.connection_points_of(c).find(|(_, x)| x.label.as_ref().is_some_and(|l| l.to_string().contains(label))).map(|(t, _)| t).expect("the point")
}

/// The pieces of every route on `page` but `except`.
fn pieces(d: &Document, page: PageId, except: RouteId) -> Vec<(Pt, Pt)> {
    d.routes_on(page)
        .filter(|r| *r != except)
        .filter_map(|r| d.routes().get(&r))
        .flat_map(|r| r.points.windows(2).filter_map(|w| if let [a, b] = w { Some((*a, *b)) } else { None }).collect::<Vec<_>>())
        .collect()
}

/// Whether `a`-`b` and `c`-`d` lie on one line and share more than a point.
fn along(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let overlap = |p0: f64, p1: f64, q0: f64, q1: f64| p0.max(p1).min(q0.max(q1)) - p0.min(p1).max(q0.min(q1)) > 1e-6;
    let v = (a.x - b.x).abs() < 1e-6 && (c.x - d.x).abs() < 1e-6 && (a.x - c.x).abs() < 1e-6;
    let hz = (a.y - b.y).abs() < 1e-6 && (c.y - d.y).abs() < 1e-6 && (a.y - c.y).abs() < 1e-6;
    (v && overlap(a.y, b.y, c.y, d.y)) || (hz && overlap(a.x, b.x, c.x, d.x))
}

/// Whether `a`-`b` runs through the inside of box `body` (more than touching it).
fn through(a: Pt, b: Pt, body: (Pt, Pt)) -> bool {
    let (lo, hi) = body;
    let (x0, x1, y0, y1) = (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y));
    x1 > lo.x + 0.5 && x0 < hi.x - 0.5 && y1 > lo.y + 0.5 && y0 < hi.y - 0.5
}

/// `connectpoints` from `from` to `to` on the demo's Control page: the new route, the page, and the document before.
fn connect(h: &mut H, from: (&str, &str), to: (&str, &str)) -> (RouteId, PageId, Document) {
    let before = crate::pages::project_panel::doc(h);
    let (a, b) = (point(&before, from.0, from.1), point(&before, to.0, to.1));
    let v = h.state_mut().cad.session.execute("connectpoints", &json!({"from": a.hex(), "to": b.hex()})).expect("connectpoints");
    h.run_steps(3);
    let page = before.page_order()[2];
    let after = crate::pages::project_panel::doc(h);
    let route = after.routes_on(page).find(|r| !before.routes().contains_key(r)).expect("the new route");
    let _ = v;
    (route, page, before)
}

/// -S01:11 to -H01:X1: each end already has its wire, and a one-bend run would go down along one of them and through
/// a contact. The new run lies along no existing wire and goes through no symbol but its own two.
#[test]
fn a_new_wire_lies_along_no_wire_and_goes_through_no_symbol() {
    let (mut h, dir, _) = demo("route-dense");
    let (route, page, before) = connect(&mut h, ("-S01", "11"), ("-H01", "1"));
    let after = crate::pages::project_panel::doc(&mut h);
    let path = after.routes()[&route].points.clone();
    let old = pieces(&before, page, route);
    for w in path.windows(2) {
        assert!(old.iter().all(|(c, d)| !along(w[0], w[1], *c, *d)), "{:?}-{:?} lies along a wire", w[0], w[1]);
    }
    // Every symbol's body on the page but the two the ends are on.
    let ends = [point(&before, "-S01", "11"), point(&before, "-H01", "1")];
    let own: Vec<(Pt, Pt)> = ends.iter().filter_map(|t| ecad_electrical::wires::placing::body_of(&before, page, *t)).collect();
    let bodies = ecad_electrical::wires::router::Obstacles::of_page(&before, page).bodies;
    for w in path.windows(2) {
        for b in bodies.iter().filter(|b| !own.contains(b)) {
            assert!(!through(w[0], w[1], *b), "{:?}-{:?} goes through a symbol at {b:?}", w[0], w[1]);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two free points facing each other on one clear line keep their straight run: the router adds no corner where none
/// is needed. Two coils placed one over the other in the page's empty right half, the upper's A2 to the lower's A1.
#[test]
fn a_clear_straight_run_stays_straight() {
    let (mut h, dir, _) = demo("route-straight");
    let page = crate::pages::project_panel::doc(&mut h).page_order()[2];
    h.state_mut().show_page(page).expect("the Control page");
    let place = |h: &mut H, y: f64| {
        let v = h.state_mut().cad.session.execute("place", &json!({"symbol": "coil", "at": [300, y]})).expect("place");
        h.run_steps(2);
        v["device"].as_str().expect("its device").to_string()
    };
    let (upper, lower) = (place(&mut h, 220.0), place(&mut h, 160.0));
    let d = crate::pages::project_panel::doc(&mut h);
    let point_of = |dev: &str, label: &str| {
        d.devices()
            .keys()
            .find(|k| k.hex() == dev.rsplit('-').next().unwrap_or(dev))
            .and_then(|c| d.connection_points_of(*c).find(|(_, x)| x.label.as_ref().is_some_and(|l| l == label)).map(|(t, _)| t))
    };
    let (a, b) = (point_of(&upper, "A2").expect("A2"), point_of(&lower, "A1").expect("A1"));
    h.state_mut().cad.session.execute("connectpoints", &json!({"from": a.hex(), "to": b.hex()})).expect("connectpoints");
    h.run_steps(3);
    let after = crate::pages::project_panel::doc(&mut h);
    let route = after.routes_on(page).find(|r| !d.routes().contains_key(r)).expect("the new route");
    assert_eq!(after.routes()[&route].points.len(), 2, "straight: {:?}", after.routes()[&route].points);
    let _ = std::fs::remove_dir_all(&dir);
}

/// -F11:12 and -K01:24 each already have a wire leaving them straight down: the new wire never runs sideways out of
/// either pin, and joins each of those wires a step out with a junction (its ends land on them).
#[test]
fn a_second_wire_at_a_used_pin_joins_its_wire_by_a_junction() {
    let (mut h, dir, _) = demo("route-junction");
    let (route, _, before) = connect(&mut h, ("-F11", "12"), ("-K01", "24"));
    let after = crate::pages::project_panel::doc(&mut h);
    let r = &after.routes()[&route];
    for (end, pin) in r.ends.iter().zip([point(&before, "-F11", "12"), point(&before, "-K01", "24")]) {
        let ecad_model::RouteEnd::On { route: on, .. } = end else { panic!("{end:?}: not a junction") };
        assert!(after.routes()[on].ends.iter().any(|e| e.point() == Some(pin)), "it joins the wire leaving its pin");
    }
    let old = pieces(&before, r.page, route);
    for w in r.points.windows(2) {
        assert!(old.iter().all(|(c, d)| !along(w[0], w[1], *c, *d)), "{:?}-{:?} lies along a wire", w[0], w[1]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A new page of the demo with a coil and, above it, a continuation arrow placed as placed by default (hanging below
/// its point, so it points at the coil): the coil's A1, the arrow's point and its symbol, the page.
fn coil_under_arrow(h: &mut H, rotation: f64) -> (ConnectionPointId, ConnectionPointId, ecad_model::RepresentationId, PageId) {
    crate::pages::project_panel::ok(h, "newpage {}");
    let s = &mut h.state_mut().cad.session;
    let coil = s.execute("place", &json!({"symbol": "coil", "at": [100, 100]})).expect("the coil");
    let arrow = s.execute("place", &json!({"symbol": "continuation", "at": [100, 150], "name": "TP1", "rotation": rotation})).expect("the arrow");
    h.run_steps(3);
    let d = crate::pages::project_panel::doc(h);
    let page = *d.page_order().last().unwrap();
    let c = ecad_model::DeviceId::parse(coil["device"].as_str().unwrap()).unwrap();
    let a1 = d.connection_points_of(c).find(|(_, x)| x.label.as_ref().is_some_and(|l| *l == "A1")).map(|(t, _)| t).unwrap();
    let rep = ecad_model::RepresentationId::parse(arrow["representation"].as_str().unwrap()).unwrap();
    let point = arrow["connection_point"].as_str().and_then(ConnectionPointId::parse).unwrap();
    (a1, point, rep, page)
}

fn direction(h: &mut H, rep: ecad_model::RepresentationId) -> ecad_electrical::continuations::Direction {
    ecad_electrical::continuations::arrow(&crate::pages::project_panel::doc(h), rep).expect("the arrow").direction
}

/// The first wire to land on an arrow that points at it turns the arrow to face away, in the same transaction, and runs
/// straight onto its point; one undo puts both back. With connectpoints and with the Wire tool's points alike.
#[test]
fn the_first_wire_onto_an_arrow_turns_it_away_and_runs_straight() {
    use ecad_electrical::continuations::Direction;
    let (mut h, dir, _) = demo("route-arrow");
    let (a1, point, rep, page) = coil_under_arrow(&mut h, 0.0);
    assert_eq!(direction(&mut h, rep), Direction::Down, "placed pointing at the coil below it");
    let before = crate::pages::project_panel::doc(&mut h);
    h.state_mut().cad.session.execute("connectpoints", &json!({"from": a1.hex(), "to": point.hex()})).expect("connectpoints");
    h.run_steps(3);
    let after = crate::pages::project_panel::doc(&mut h);
    let route = after.routes_on(page).find(|r| !before.routes().contains_key(r)).expect("the wire");
    assert_eq!(after.routes()[&route].points.len(), 2, "straight up onto the point: {:?}", after.routes()[&route].points);
    assert_eq!(direction(&mut h, rep), Direction::Up, "turned to face away from its wire");
    h.state_mut().cad.session.execute("undo", &json!({})).expect("undo");
    h.run_steps(3);
    assert_eq!(direction(&mut h, rep), Direction::Down, "one undo turns it back");
    assert!(!crate::pages::project_panel::doc(&mut h).routes().contains_key(&route), "and takes the wire");
    // The Wire tool's points: the same.
    let d = crate::pages::project_panel::doc(&mut h);
    let (pa, pb) = (
        ecad_model::connectivity::derive::connection_point_position(&d, page, a1).unwrap(),
        ecad_model::connectivity::derive::connection_point_position(&d, page, point).unwrap(),
    );
    h.state_mut().cad.session.execute("wire", &json!({"points": [[pa.x, pa.y], [pb.x, pb.y]]})).expect("wire");
    h.run_steps(3);
    assert_eq!(direction(&mut h, rep), Direction::Up, "the Wire tool turns it too");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An arrow that already has a wire, or that was turned by hand, is never turned by the next wire.
#[test]
fn an_arrow_already_wired_or_turned_by_hand_keeps_its_direction() {
    use ecad_electrical::continuations::Direction;
    let (mut h, dir, _) = demo("route-arrow-kept");
    // Turned by hand: a quarter turn, pointing sideways.
    let (a1, point, rep, _) = coil_under_arrow(&mut h, 90.0);
    let was = direction(&mut h, rep);
    h.state_mut().cad.session.execute("connectpoints", &json!({"from": a1.hex(), "to": point.hex()})).expect("connectpoints");
    h.run_steps(3);
    assert_eq!(direction(&mut h, rep), was, "turned by hand: kept");
    // Already wired: a wire from above leaves it pointing down; a second wire from the coil below does not turn it.
    let (a1, point, rep, page) = coil_under_arrow(&mut h, 0.0);
    let d = crate::pages::project_panel::doc(&mut h);
    let pb = ecad_model::connectivity::derive::connection_point_position(&d, page, point).unwrap();
    h.state_mut().cad.session.execute("wire", &json!({"points": [[pb.x, pb.y + 30.0], [pb.x, pb.y]]})).expect("wire from above");
    h.run_steps(3);
    assert_eq!(direction(&mut h, rep), Direction::Down, "a wire from above leaves it as it is");
    h.state_mut().cad.session.execute("connectpoints", &json!({"from": a1.hex(), "to": point.hex()})).expect("connectpoints");
    h.run_steps(3);
    assert_eq!(direction(&mut h, rep), Direction::Down, "already wired: kept");
    let _ = std::fs::remove_dir_all(&dir);
}
