//! A T is a line landing on a line. Its dot is drawn with the page from the routes, and the hover names the line a T end
//! joins.

use ecad_canvas::doc::{EntityKind, Handle};
use ecad_engine::pointer::hover::hover_lines;
use ecad_engine::project::Mapped;
use ecad_model::{PageId, Pt, RouteEnd, RouteId};
use serde_json::json;

use crate::common::{H, id, pts, small_project};

/// The middle and the radius of a filled dot: a closed line round it, as wide as it is far from the middle twice.
fn dot(kind: &EntityKind) -> Option<(Pt, f64)> {
    let EntityKind::LwPolyline(p) = kind else { return None };
    let [a, b] = p.vertices.as_slice() else { return None };
    let filled = p.closed && a.bulge == 1.0 && b.bulge == 1.0 && (p.const_width - a.p.dist(b.p)).abs() < 1e-9;
    filled.then(|| (Pt::new((a.p.x + b.p.x) / 2.0, (a.p.y + b.p.y) / 2.0), p.const_width))
}

/// The T dots drawn on `page`: (handle, what it is mapped to, centre, radius, layer).
fn dots(h: &mut H, page: PageId) -> Vec<(Handle, Option<Mapped>, Pt, f64, String)> {
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let map = h.p(|p| p.pages[&page].map.clone());
    ents.iter()
        .filter(|e| matches!(map.get(e.handle), Some(Mapped::Tee(_))))
        .filter_map(|e| dot(&e.kind).map(|(at, radius)| (e.handle, map.get(e.handle), at, radius, e.common.layer.clone())))
        .collect()
}

/// A line drawn onto the middle of a wire's line (a T) draws a dot there, on the line's own
/// (plotted) layer, so it prints; the dot follows the line (moved off: gone; undo: back), and the
/// rebuilt page (the recovery check) agrees. A line on its own has none.
#[test]
fn a_tee_draws_a_dot_that_follows_its_line() {
    let (mut h, _, _, w) = small_project(0x72_da);
    let page = h.first_page();
    assert!(dots(&mut h, page).is_empty(), "no T yet, no dot");
    let (a, b) = h.route_ends(page, w);
    let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let v = h.run("wire", json!({"points": pts(&[(mid.x, mid.y + 30.0), (mid.x, mid.y)])})).unwrap();
    let tee: RouteId = id(&v, "route");
    let main = h.route_of(page, w);
    assert!(matches!(h.doc().routes()[&tee].ends[1], RouteEnd::On { route, .. } if route == main), "a T");

    let d = dots(&mut h, page);
    assert_eq!(d.len(), 1, "one dot, filled: {d:?}");
    assert!(d.iter().all(|(_, m, at, _, _)| *m == Some(Mapped::Tee(tee)) && at.near(mid, 1e-6)), "{d:?}");
    assert!((d[0].3 - 0.5).abs() < 1e-9, "{d:?}");
    // On the T line's own layer, which plots: the dot prints with the drawing.
    let line = h.line_handle(page, tee);
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let layer = ents.iter().find(|e| e.handle == line).map(|e| e.common.layer.clone()).unwrap();
    assert!(d.iter().all(|x| x.4 == layer), "{d:?} on {layer}");
    let plots = h.pv(|p, pg| pg.drawing_of(p, page).unwrap().layer(&layer).is_none_or(|l| l.plot));
    assert!(plots, "layer {layer} plots");
    h.check();

    // Moved off the wire: the end is free again and the dot goes; undo brings both back.
    h.run("move", json!({"handles": [line.hex()], "delta": [0, 5]})).unwrap();
    assert_eq!(h.doc().routes()[&tee].ends[1], RouteEnd::Free);
    assert!(dots(&mut h, page).is_empty());
    h.check();
    h.cmdline("u");
    assert_eq!(dots(&mut h, page).len(), 1);
    // Erasing the T line takes its dot with it.
    let line = h.line_handle(page, tee);
    h.run("erase", json!({"handles": [line.hex()]})).unwrap();
    assert!(dots(&mut h, page).is_empty());
    h.check();
}

/// Hovering a T end names the line it joins and never says "Open end"; the dot hovers as
/// its line; the dot alone cannot be erased or moved (it is drawn from the lines).
#[test]
fn a_tee_end_is_joined_not_open() {
    let (mut h, _, _, w) = small_project(0x72_db);
    h.number_as_drawn();
    h.run("renumberwires", json!({})).unwrap();
    let page = h.first_page();
    let (a, b) = h.route_ends(page, w);
    let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let tee: RouteId = id(&h.run("wire", json!({"points": pts(&[(mid.x, mid.y + 30.0), (mid.x, mid.y)])})).unwrap(), "route");
    let uid = h.p(|p| p.pages[&page].uid).expect("the page is open");
    let line = h.line_handle(page, tee);
    let lines = h.p(|p| hover_lines(p, uid, line)).unwrap();
    let number = h.doc().wires()[&w].number_text().map(str::to_string).unwrap_or_default();
    assert!(lines.iter().any(|l| *l == format!("End B joins wire {number} (a T).")), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("Open end")), "{lines:?}");
    // An end on a point with no name says so; no line shows an internal number.
    assert!(!lines[0].quiet && lines.iter().any(|l| *l == "End A: a connection point of (no tag)"), "{lines:?}");

    let dot = dots(&mut h, page)[0].0;
    assert_eq!(h.p(|p| hover_lines(p, uid, dot)), Some(lines), "the dot hovers as its line");
    for (cmd, extra) in [("erase", json!({})), ("move", json!({"delta": [0, 10]}))] {
        let mut params = extra;
        params["handles"] = json!([dot.hex()]);
        let e = h.run(cmd, params).unwrap_err();
        assert_eq!(e, ecad_electrical::wires::TEE_DERIVED, "{cmd}");
    }
    assert_eq!(dots(&mut h, page).len(), 1, "nothing changed");
}

/// Ink in the page's raster (the preview rasteriser, hairlines) in a box beside the point (30, 0):
/// 0.25 to 0.6 mm right of and above it, clear of a line along x = 30 and one along y = 0.
fn ink_beside_the_tee(h: &mut H, page: PageId) -> usize {
    use ecad_engine::pages::preview::{PreviewView, preview_drawing, rasterise};
    let drawing = h.p(|p| preview_drawing(p, page)).unwrap();
    // 200 px over 4 mm: 50 px per mm, (30, 0) at pixel (100, 100), y up.
    let view = PreviewView { center: Pt::new(30.0, 0.0), height: 4.0 };
    let img = rasterise(&drawing, view, 200, 200, [255, 255, 255], 0.0).unwrap();
    let mut n = 0;
    for y in 70..=87usize {
        for x in 113..=130usize {
            let i = (y * 200 + x) * 4;
            if img.rgba.get(i..i + 3).is_some_and(|c| c.iter().any(|v| *v < 200)) {
                n += 1;
            }
        }
    }
    n
}

/// The page as rasterised shows the T's dot beside the T point (blank there before the T), and
/// Print Book draws it with the page.
#[test]
fn a_tee_dot_shows_in_the_raster_and_the_print() {
    let mut h = H::numbered(0x72_dc);
    let page = h.first_page();
    h.run("wire", json!({"points": pts(&[(0.0, 0.0), (60.0, 0.0)])})).unwrap();
    let printed_dots = |h: &mut H| {
        let doc = h.doc();
        let (d, _) = ecad_engine::export::printbook::build_in(&doc, &[page], &Default::default(), 0.01, None, false, false).unwrap();
        d.model.iter().filter(|e| dot(&e.kind).is_some()).count()
    };
    let (before, printed) = (ink_beside_the_tee(&mut h, page), printed_dots(&mut h));
    let tee: RouteId = id(&h.run("wire", json!({"points": pts(&[(30.0, 30.0), (30.0, 0.0)])})).unwrap(), "route");
    assert!(h.doc().routes()[&tee].ends[1].route().is_some(), "a T");
    let after = ink_beside_the_tee(&mut h, page);
    assert!(after > before + 5, "the dot is drawn: {before} inked pixels before, {after} after");
    assert_eq!(printed_dots(&mut h), printed + 1, "the dot prints");
}

/// A T whose line comes from a device's point has, in a project that draws angles, a stroke towards the end its wire
/// shares a terminal with, whichever end that is; a line that carries no wire has none.
#[test]
fn a_tee_shows_which_end_its_wire_goes_to() {
    use ecad_electrical::wires::tee_marks::{TeeStroke, strokes_on_page};
    let mut h = H::new(0x0002_1119);
    for at in [(50.0, 100.0), (250.0, 100.0), (150.0, 200.0)] {
        crate::common::place(&mut h, "coil", at);
    }
    let page = h.first_page();
    h.run("setdefault", json!({"key": "wiring.tee_form", "value": "angle"})).unwrap();
    let doc = h.doc();
    let point = |tag: &str, label: &str| {
        let c = doc.components_tagged(tag)[0];
        let t = doc.connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(label)).unwrap().0;
        (t, ecad_model::connectivity::derive::connection_point_positions(&doc, page).into_iter().find(|(x, _, _)| *x == t).unwrap().2)
    };
    let ((a, pa), (b, pb), (c, pc)) = (point("-K01", "A1"), point("-K02", "A1"), point("-K03", "A2"));
    let y = pa.y + 20.0;
    h.run("wire", json!({"points": pts(&[(pa.x, pa.y), (pa.x, y), (pb.x, y), (pb.x, pb.y)])})).unwrap();
    for (x, near, side) in [(pa.x + 20.0, a, -1.0), (pb.x - 20.0, b, 1.0)] {
        // From the coil down, across, and down onto the line, `x` along it.
        let v = h.run("wire", json!({"points": pts(&[(pc.x, pc.y), (pc.x, y + 20.0), (x, y + 20.0), (x, y)])})).unwrap();
        let tee: RouteId = id(&v, "route");
        let doc = h.doc();
        assert!(doc.wires().values().any(|w| w.ends.contains(&near) && w.ends.contains(&c)), "it shares the nearer end's terminal");
        let strokes = strokes_on_page(&doc, page);
        let [TeeStroke { route, from, to, .. }] = strokes[..] else { panic!("{strokes:?}") };
        assert_eq!(route, tee);
        assert!(from.y > y && (to.y - y).abs() < 1e-6 && (to.x - x) * side > 0.0, "{strokes:?}");
        let drawn = h
            .pv(|p, pg| pg.entities_of(p, page))
            .iter()
            .filter(|e| matches!(&e.kind, EntityKind::Line(l) if (l.b.x - to.x).abs() < 1e-6 && (l.b.y - y).abs() < 1e-6))
            .count();
        assert_eq!(drawn, 1);
        h.check();
        h.cmdline("u");
        assert!(strokes_on_page(&h.doc(), page).is_empty());
    }
    // A line with a free end carries no wire.
    h.run("wire", json!({"points": pts(&[(150.0, y + 15.0), (150.0, y)])})).unwrap();
    assert!(strokes_on_page(&h.doc(), page).is_empty());
    h.cmdline("u");
    h.run("wire", json!({"points": pts(&[(pc.x, pc.y), (pc.x, y)])})).unwrap();
    assert_eq!(strokes_on_page(&h.doc(), page).len(), 1);
    h.run("setdefault", json!({"key": "wiring.tee_form", "value": "dot"})).unwrap();
    assert!(strokes_on_page(&h.doc(), page).is_empty());
    h.check();
}

/// A new project draws a T as a dot alone. As an angle it has no dot: the line ends 2 mm short of the T and slants to the line
/// it lands on, in print and in a DXF; on the page in the window the whole line is there to edit, its end covered. A T whose way
/// is open keeps its dot.
#[test]
fn a_tee_is_a_dot_or_an_angle() {
    let mut h = H::new(0x0002_1120);
    for at in [(50.0, 100.0), (250.0, 100.0), (150.0, 200.0)] {
        crate::common::place(&mut h, "coil", at);
    }
    let page = h.first_page();
    let doc = h.doc();
    let place = |tag: &str, label: &str| {
        let c = doc.components_tagged(tag)[0];
        let t = doc.connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(label)).unwrap().0;
        ecad_model::connectivity::derive::connection_point_positions(&doc, page).into_iter().find(|(x, _, _)| *x == t).unwrap().2
    };
    let (a, b, c) = (place("-K01", "A1"), place("-K02", "A1"), place("-K03", "A2"));
    let y = a.y + 20.0;
    h.run("wire", json!({"points": pts(&[(a.x, a.y), (a.x, y), (b.x, y), (b.x, b.y)])})).unwrap();
    let tee: RouteId = id(&h.run("wire", json!({"points": pts(&[(c.x, c.y), (c.x, y)])})).unwrap(), "route");
    let near = |p: Pt, x: f64, y: f64| p.near(Pt::new(x, y), 1e-6);
    // The dots drawn at the T, the slants that start on its line, and where its line ends.
    let printed = |h: &mut H| {
        let doc = h.doc();
        let (d, _) = ecad_engine::export::printbook::build_in(&doc, &[page], &Default::default(), 0.01, None, false, false).unwrap();
        // The page lies somewhere on the book's sheet: the T is where the line across at its height is met.
        let lines: Vec<(Pt, Pt)> = d
            .model
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Line(l) => Some((Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y))),
                _ => None,
            })
            .collect();
        let slants = lines.iter().filter(|(p, q)| ((p.x - q.x).abs() - 2.0).abs() < 1e-6 && ((p.y - q.y).abs() - 2.0).abs() < 1e-6).count();
        let round = d.model.iter().filter(|e| dot(&e.kind).is_some()).count();
        let covers = d.model.iter().filter(|e| matches!(&e.kind, EntityKind::LwPolyline(p) if p.const_width > 1.0)).count();
        (slants, round, covers)
    };
    assert_eq!(dots(&mut h, page).len(), 1, "a new project has dots");
    let (slants, round, _) = printed(&mut h);
    h.check();

    h.run("setdefault", json!({"key": "wiring.tee_form", "value": "angle"})).unwrap();
    assert!(dots(&mut h, page).is_empty(), "an angle has no dot");
    assert_eq!(printed(&mut h), (slants + 1, round - 1, 0), "one slant, no dot and nothing covered in print");
    let ends = |h: &mut H, e: RouteId| {
        let line = h.line_handle(page, e);
        h.pv(|p, pg| pg.entities_of(p, page))
            .iter()
            .find(|e| e.handle == line)
            .map(|e| match &e.kind {
                EntityKind::LwPolyline(p) => p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect::<Vec<_>>(),
                EntityKind::Line(l) => vec![Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)],
                other => panic!("{other:?}"),
            })
            .unwrap()
    };
    assert!(near(*ends(&mut h, tee).last().unwrap(), c.x, y), "the line to edit is whole");
    let picture = h.p(|p| ecad_engine::pages::preview::preview_drawing(p, page)).unwrap();
    let short = picture.model.iter().any(|e| match &e.kind {
        EntityKind::Line(l) => near(Pt::new(l.b.x, l.b.y), c.x, y + 2.0),
        EntityKind::LwPolyline(p) => p.vertices.last().is_some_and(|v| near(Pt::new(v.p.x, v.p.y), c.x, y + 2.0)),
        _ => false,
    });
    assert!(short, "a picture of the page has the line cut back");
    h.check();
    // Moving the T's line along keeps it whole and landed.
    let line = h.line_handle(page, tee);
    h.run("move", json!({"handles": [line.hex()], "delta": [10, 0]})).unwrap();
    assert!(near(*ends(&mut h, tee).last().unwrap(), c.x + 10.0, y));
    h.check();
    h.cmdline("u");
    // A line with a free end carries no wire, so its T stays a dot.
    h.run("wire", json!({"points": pts(&[(c.x + 20.0, y + 15.0), (c.x + 20.0, y)])})).unwrap();
    assert_eq!(dots(&mut h, page).len(), 1);
    h.check();
}

/// Lines that leave one place along each other and then part have a dot where they part, as three lines meet there; where the first
/// of them turns off, or the lines go apart at the point itself, there is none.
#[test]
fn lines_that_run_together_and_part_have_a_dot_there() {
    let mut h = H::new(0x32_71);
    let page = h.first_page();
    h.points_at(&[(0.0, 100.0), (0.0, 0.0), (60.0, 100.0), (60.0, 0.0), (30.0, 100.0)]);
    let wire = |h: &mut H, points: &[(f64, f64)]| -> RouteId { id(&h.run("wire", json!({"points": pts(points)})).unwrap(), "route") };
    let at = |h: &mut H| {
        let mut v: Vec<(i64, i64)> = dots(h, page).iter().map(|d| (d.2.x.round() as i64, d.2.y.round() as i64)).collect();
        v.sort_unstable();
        v
    };
    wire(&mut h, &[(0.0, 100.0), (0.0, 0.0)]);
    assert!(at(&mut h).is_empty());
    // Beside the first, between the same two points: apart 10 mm from each.
    let second = wire(&mut h, &[(0.0, 100.0), (0.0, 90.0), (15.0, 90.0), (15.0, 10.0), (0.0, 10.0), (0.0, 0.0)]);
    assert_eq!(at(&mut h), [(0, 10), (0, 90)]);
    // Apart at the point itself: the point says it.
    wire(&mut h, &[(0.0, 100.0), (30.0, 100.0)]);
    assert_eq!(at(&mut h), [(0, 10), (0, 90)]);
    h.check();
    // A T that runs along the line it lands on before it leaves it.
    wire(&mut h, &[(60.0, 100.0), (60.0, 0.0)]);
    wire(&mut h, &[(75.0, 40.0), (60.0, 40.0), (60.0, 60.0)]);
    assert_eq!(at(&mut h), [(0, 10), (0, 90), (60, 40), (60, 60)]);
    h.check();
    // Kept with the lines: gone with the second line, back with undo, and on the page made again.
    let line = h.line_handle(page, second);
    h.run("erase", json!({"handles": [line.hex()]})).unwrap();
    assert_eq!(at(&mut h), [(60, 40), (60, 60)]);
    h.cmdline("u");
    assert_eq!(at(&mut h), [(0, 10), (0, 90), (60, 40), (60, 60)]);
    h.check();
}
