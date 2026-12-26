//! `grab` moves symbols, and the wires on them are drawn again: square, clear of the other symbols and still on their
//! points. What is seen while dragging is what is written.

use ecad_canvas::doc::{EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{PageId, Pt, RepresentationId, RouteId};
use serde_json::json;

use crate::common::{H, id, place};

struct Placed {
    rep: RepresentationId,
    handle: String,
    /// Its connection points, the topmost first.
    points: Vec<Pt>,
}

fn coil(h: &mut H, page: PageId, at: (f64, f64)) -> Placed {
    let v = place(h, "coil", at);
    let doc = h.doc();
    let (rep, _) = doc.representations_of(ecad_model::Subject::Device(id(&v, "device"))).next().unwrap();
    let mut points: Vec<Pt> = connection_point_positions(&doc, page).into_iter().filter(|(_, r, _)| *r == rep).map(|(_, _, p)| p).collect();
    points.sort_by(|a, b| b.y.total_cmp(&a.y));
    let handle = h.rep_handles(page, id(&v, "device")).remove(0);
    Placed { rep, handle, points }
}

fn points_of(h: &mut H, r: RouteId) -> Vec<Pt> {
    h.doc().routes()[&r].points.clone()
}

fn square(points: &[Pt]) -> bool {
    points.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6)
}

/// Two coils one above the other with a straight wire between them, and a third between two places the upper one goes to.
#[test]
fn a_grabbed_symbol_is_followed_square_and_round_what_is_in_the_way() {
    let mut h = H::new(0x67ab);
    let page = h.first_page();
    let upper = coil(&mut h, page, (50.0, 200.0));
    let lower = coil(&mut h, page, (50.0, 100.0));
    let (a, b) = (upper.points[1], lower.points[0]);
    let r: RouteId = id(&h.run("wire", json!({"points": [[a.x, a.y], [b.x, b.y]]})).unwrap(), "route");
    assert_eq!(points_of(&mut h, r), vec![a, b]);

    // Up and down it stays straight; aside it takes two corners; back in line it is straight again.
    h.run("grab", json!({"handles": [upper.handle], "delta": [0, -20]})).unwrap();
    assert_eq!(points_of(&mut h, r), vec![Pt::new(a.x, a.y - 20.0), b]);
    h.run("grab", json!({"handles": [upper.handle], "delta": [40, 20]})).unwrap();
    let z = points_of(&mut h, r);
    assert!(z.len() == 4 && square(&z) && z[0].near(Pt::new(a.x + 40.0, a.y), 1e-9) && z[3].near(b, 1e-9), "{z:?}");
    h.check();
    h.run("grab", json!({"handles": [upper.handle], "delta": [-40, 0]})).unwrap();
    assert_eq!(points_of(&mut h, r), vec![a, b]);

    // Straight down would run through the coil placed between.
    let between = coil(&mut h, page, (90.0, 150.0));
    h.run("grab", json!({"handles": [upper.handle, lower.handle], "delta": [0, 10]})).unwrap();
    assert_eq!(points_of(&mut h, r), vec![Pt::new(a.x, a.y + 10.0), Pt::new(b.x, b.y + 10.0)], "both ends moved: moved whole");
    h.run("grab", json!({"handles": [lower.handle], "delta": [40, 0]})).unwrap();
    h.run("grab", json!({"handles": [upper.handle], "delta": [40, 0]})).unwrap();
    let round = points_of(&mut h, r);
    let (_, body) = {
        let o = ecad_electrical::wires::router::Obstacles::of_page(&h.doc(), page);
        let mid = Pt::new(between.points[0].x, (between.points[0].y + between.points[1].y) / 2.0);
        ((), o.bodies.into_iter().find(|(lo, hi)| lo.x <= mid.x && mid.x <= hi.x && lo.y <= mid.y && mid.y <= hi.y).unwrap())
    };
    let through = round
        .windows(2)
        .any(|w| w[0].x.max(w[1].x) > body.0.x && w[0].x.min(w[1].x) < body.1.x && w[0].y.max(w[1].y) > body.0.y && w[0].y.min(w[1].y) < body.1.y);
    assert!(square(&round) && !through && round.len() > 2, "{round:?} past {body:?}");
    h.check();
    assert_ne!(between.rep, upper.rep);
}

/// The wire is in the selection too: it follows as if it were not, and stays joined. A wire alone is not grabbed.
#[test]
fn a_wire_in_the_selection_stays_joined_and_the_drag_shows_what_is_written() {
    let mut h = H::new(0x67ac);
    let page = h.first_page();
    let upper = coil(&mut h, page, (50.0, 200.0));
    let lower = coil(&mut h, page, (50.0, 100.0));
    let (a, b) = (upper.points[1], lower.points[0]);
    let r: RouteId = id(&h.run("wire", json!({"points": [[a.x, a.y], [b.x, b.y]]})).unwrap(), "route");
    let line = h.line_handle(page, r);
    let ends = h.doc().routes()[&r].ends;
    let wires = h.doc().wires().clone();

    let why = h.run("grab", json!({"handles": [line.hex()], "delta": [5, 0]})).unwrap_err();
    assert!(why.contains("Select a symbol"), "{why}");

    h.s.set_selection(vec![Handle::parse_hex(&upper.handle).unwrap(), line]);
    h.cmdline("grab 0,0");
    let (_, extra) = h.s.drag(Vec2::new(30.0, -10.0)).expect("it drags");
    let seen: Vec<Vec<Pt>> = extra
        .iter()
        .filter_map(|e| if let EntityKind::LwPolyline(p) = &e.kind { Some(p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect()) } else { None })
        .collect();
    h.cmdline("30,-10");
    assert!(h.s.running.is_none());
    let now = points_of(&mut h, r);
    assert_eq!(seen, vec![now.clone()], "seen while dragging, then written");
    assert!(square(&now) && now.len() == 4);
    assert_eq!(h.doc().routes()[&r].ends, ends);
    assert_eq!(*h.doc().wires(), wires);
    h.check();
    h.cmdline("u");
    assert_eq!(points_of(&mut h, r), vec![a, b], "one undo");
}
