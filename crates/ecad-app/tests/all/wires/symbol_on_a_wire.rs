//! A contact put on a wire of the demo with the pointer, as docs/user/wires.md "A line and a wire" says: the wire it will cut is
//! marked, the click wires it in, and the wire list has a row for each side. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_canvas::geom::Vec2;
use ecad_electrical::checks::Kind;
use ecad_electrical::wires::in_line::is_earth;
use ecad_model::{Document, PageId, Pt, RouteId};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen};
use crate::pages::project_panel::{doc, ok, take};
use crate::panel::items_on_the_demo::layout;

/// How far `p` is from the piece `a` to `b`.
fn off(p: Pt, a: Pt, b: Pt) -> f64 {
    let (u, l) = (Pt::new(b.x - a.x, b.y - a.y), a.dist(b).max(1e-9));
    let along = (((p.x - a.x) * u.x + (p.y - a.y) * u.y) / (l * l)).clamp(0.0, 1.0);
    p.dist(Pt::new(a.x + u.x * along, a.y + u.y * along))
}

/// The straight pieces of the demo's wires long enough for a contact, each with its middle: PE wires left out.
fn straights(d: &Document) -> Vec<(PageId, RouteId, Pt)> {
    let long = |a: Pt, b: Pt| a.x == b.x && (a.y - b.y).abs() >= 25.0;
    let mut out = Vec::new();
    for (id, r) in d.routes().iter().filter(|(id, _)| !is_earth(d, **id)) {
        if ecad_electrical::wires::routes::wire_of_route(d, *id).is_none() {
            continue;
        }
        let pieces = r.points.windows(2).filter(|w| long(w[0], w[1]));
        out.extend(pieces.map(|w| (r.page, *id, Pt::new(((w[0].x + w[1].x) / 10.0).round() * 5.0, ((w[0].y + w[1].y) / 10.0).round() * 5.0))));
    }
    out
}

/// One with nothing else of the page within 15 mm of its middle, and room for a line of 40 mm beside it, 25 mm to the right.
fn clear(d: &Document, all: Vec<(PageId, RouteId, Pt)>) -> (PageId, RouteId, Pt) {
    let near = |(page, id, at): &(PageId, RouteId, Pt)| {
        let points = ecad_model::connectivity::derive::connection_point_positions(d, *page);
        let lines = d.routes_on(*page).filter(|r| r != id).filter_map(|r| d.routes().get(&r));
        let beside = |r: &ecad_model::Route| r.points.windows(2).any(|w| off(*at, w[0], w[1]) < 7.0);
        points.iter().any(|(_, _, p)| p.dist(*at) < 15.0) || { lines }.any(beside)
    };
    let room = |(page, id, at): &(PageId, RouteId, Pt)| {
        [-20.0, -10.0, 0.0, 10.0, 20.0].iter().all(|up| !near(&(*page, *id, Pt::new(at.x + 25.0, at.y + up))))
    };
    all.into_iter().find(|x| !near(x) && room(x)).expect("a clear straight piece")
}

fn wire_list(h: &mut crate::pages::project_workspace::H) -> Vec<Value> {
    h.state_mut().cad.run("wirelist", json!({"limit": 2000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

fn passing(h: &mut crate::pages::project_workspace::H) -> usize {
    ecad_engine::checks::all(&doc(h), 1e-6).iter().filter(|c| c.kind == Kind::PassesPoint).count()
}

#[test]
fn a_contact_put_on_a_wire_of_the_demo_is_wired_into_it() {
    let deltas = Deltas::default();
    let (_dir, mut h, ..) = layout(&deltas);
    assert_eq!(passing(&mut h), 0, "no wire of the demo runs past a point");
    let d = doc(&mut h);
    let (page, _, on) = clear(&d, straights(&d));
    for earth in [false, true] {
        // The demo has no PE wire with room for a contact: one is drawn beside.
        let at = if earth { Pt::new(on.x + 25.0, on.y) } else { on };
        h.state_mut().show_page(page).unwrap();
        h.run_steps(4);
        if earth {
            ok(&mut h, &format!(r#"wire {{"points":[[{x},{}],[{x},{}]],"potential":"PE"}}"#, at.y + 20.0, at.y - 20.0, x = at.x));
        }
        let before = doc(&mut h);
        ok(&mut h, &format!(r#"zoom {{"mode":"window","p1":[{},{}],"p2":[{},{}]}}"#, at.x - 60.0, at.y - 35.0, at.x + 60.0, at.y + 35.0));
        ok(&mut h, "place no");
        let to = screen(&h, at.x, at.y);
        h.hover_at(to);
        h.run_steps(6);
        let says = h.state().cad.session.says(Vec2::new(at.x, at.y)).expect("says what a click wires in");
        assert_eq!(says.refused, earth, "{says:?}");
        let _ = take(&h, &deltas, if earth { "3-pe-refused.png" } else { "1-before-the-click.png" });
        let rows = wire_list(&mut h);
        crate::common::click(&mut h, to);
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        let _ = take(&h, &deltas, if earth { "4-pe-whole.png" } else { "2-wired-in.png" });
        let after = wire_list(&mut h);
        if earth {
            assert_eq!((after.len(), passing(&mut h)), (rows.len(), 1), "the PE wire is whole, and Checks says so");
        } else {
            assert_eq!((after.len(), passing(&mut h)), (rows.len() + 1, 0), "a row for each side");
            let d = doc(&mut h);
            let new = d.devices().keys().find(|c| !before.devices().contains_key(c)).copied().unwrap();
            let landed = d.connection_points_of(new).filter(|(t, _)| d.has_ends(*t)).count();
            assert_eq!(landed, 2, "a wire on each side of the contact");
        }
        ok(&mut h, "u");
        assert!(doc(&mut h) == before, "one undo");
    }
}
