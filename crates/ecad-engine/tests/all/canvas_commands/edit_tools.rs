//! The everyday edit tools on a page: a trimmed wire stays a wire, an array of a device makes new devices, symbols line up
//! with their wires following, matched wires take a type and never a number, and a symbol locked in place stays there.

use ecad_canvas::doc::Handle;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{DeviceId, PageId, Pt, RepresentationId, RouteEnd, RouteId, Subject, WireId};
use serde_json::{Value, json};

use crate::common::{H, id, place};

struct Coil {
    device: DeviceId,
    rep: RepresentationId,
    handle: String,
    /// Its connection points, the topmost first.
    points: Vec<Pt>,
}

fn points_of(h: &mut H, page: PageId, rep: RepresentationId) -> Vec<Pt> {
    let doc = h.doc();
    let mut points: Vec<Pt> = connection_point_positions(&doc, page).into_iter().filter(|(_, r, _)| *r == rep).map(|(_, _, p)| p).collect();
    points.sort_by(|a, b| b.y.total_cmp(&a.y));
    points
}

fn coil(h: &mut H, page: PageId, at: (f64, f64)) -> Coil {
    let device: DeviceId = id(&place(h, "coil", at), "device");
    let (rep, _) = h.doc().representations_of(Subject::Device(device)).next().map(|(i, r)| (i, r.clone())).unwrap();
    Coil { device, rep, handle: h.rep_handles(page, device).remove(0), points: points_of(h, page, rep) }
}

fn wire(h: &mut H, points: &[Pt]) -> (RouteId, Option<WireId>) {
    let v = h.run("wire", json!({"points": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>()})).unwrap();
    (id(&v, "route"), v["wire"].as_str().map(|_| id(&v, "wire")))
}

fn line_of(h: &mut H, r: RouteId) -> Vec<Pt> {
    h.doc().routes()[&r].points.clone()
}

fn square(points: &[Pt]) -> bool {
    points.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6)
}

fn number(h: &mut H, w: WireId) -> String {
    h.run("wire.info", json!({"wire": w.hex()})).map(|v| v["number"].to_string()).unwrap_or_default()
}

/// Three coils in a row, the first two joined from below, and the third joined to that wire at a T.
fn with_a_branch(seed: u64) -> (H, PageId, [Coil; 3], RouteId, RouteId, WireId) {
    let mut h = H::numbered(seed);
    let page = h.first_page();
    let [a, b, c] = [50.0, 100.0, 75.0].map(|x| coil(&mut h, page, (x, 100.0)));
    let (pa, pb, pc) = (a.points[1], b.points[1], c.points[1]);
    let (main, w) = wire(&mut h, &[pa, Pt::new(pa.x, pa.y - 30.0), Pt::new(pb.x, pb.y - 30.0), pb]);
    let (branch, _) = wire(&mut h, &[pc, Pt::new(pc.x, pc.y - 30.0)]);
    h.check();
    (h, page, [a, b, c], main, branch, w.unwrap())
}

/// What is left past a T keeps its number, and the wire runs from the ends that are still there.
#[test]
fn a_wire_trimmed_back_to_a_branch_keeps_its_number_and_ends_there() {
    let (mut h, page, [a, b, c], main, branch, w) = with_a_branch(0x7001);
    let was = h.doc().wires()[&w].clone();
    let named = number(&mut h, w);
    let before = h.head();
    let line = h.line_handle(page, main);
    let t = c.points[1];
    // The leg between the branch and the second coil goes.
    h.run("trim", json!({"handle": line.hex(), "pick": [t.x + 10.0, t.y - 30.0]})).unwrap();
    h.check();
    assert_eq!(h.head(), before + 1, "one step");
    let doc = h.doc();
    let kept = &doc.routes()[&main];
    assert_eq!(kept.points.last().copied(), Some(Pt::new(t.x, t.y - 30.0)), "cut at the branch's line itself, not beside its dot: {kept:?}");
    let reached = |d: DeviceId| doc.wires().values().any(|x| x.ends.iter().any(|e| doc.connection_points()[e].owner == d.into()));
    assert!(reached(a.device) && reached(c.device) && !reached(b.device), "the first and third coils are joined: {:?}", doc.wires());
    assert_eq!(doc.wires().len(), 1);
    let (left, now) = doc.wires().iter().next().map(|(i, x)| (*i, x.clone())).unwrap();
    assert_eq!(now.number, was.number);
    assert_eq!(number(&mut h, left), named);
    assert!(h.doc().routes().contains_key(&branch));
    h.cmdline("u");
    assert_eq!(h.doc().wires()[&w], was, "one step back");
    h.check();
}

/// The middle of a wire cut out leaves a line on each of its points; each is a wire's line, on its own.
#[test]
fn a_wire_with_its_middle_cut_out_leaves_a_line_at_each_end() {
    for cut in ["trim", "break"] {
        let mut h = H::new(0x7002);
        let page = h.first_page();
        let (a, b) = (coil(&mut h, page, (50.0, 100.0)), coil(&mut h, page, (110.0, 100.0)));
        let (pa, pb) = (a.points[1], b.points[1]);
        let y = pa.y - 30.0;
        let (r, _) = wire(&mut h, &[pa, Pt::new(pa.x, y), Pt::new(pb.x, y), pb]);
        let ends = h.doc().routes()[&r].ends;
        let edge = |h: &mut H, x: f64| {
            h.run("line", json!({"points": [[x, y - 5.0], [x, y + 5.0]]})).unwrap();
            h.lines_on(page).into_iter().max().unwrap()
        };
        let edges: Vec<Handle> = vec![edge(&mut h, 70.0), edge(&mut h, 90.0)];
        let line = h.line_handle(page, r).hex();
        let before = h.head();
        if cut == "trim" {
            h.run("trim", json!({"handle": line, "pick": [80, y], "edges": edges.iter().map(|h| h.hex()).collect::<Vec<_>>()})).unwrap();
        } else {
            h.run("break", json!({"handle": line, "p1": [70, y], "p2": [90, y]})).unwrap();
        }
        h.check();
        assert_eq!(h.head(), before + 1, "{cut}: one step");
        let doc = h.doc();
        let mut left: Vec<(Vec<Pt>, [RouteEnd; 2])> = doc.routes().values().map(|x| (x.points.clone(), x.ends)).collect();
        left.sort_by(|x, y| x.0[0].x.total_cmp(&y.0[0].x));
        assert_eq!(
            left,
            vec![
                (vec![pa, Pt::new(pa.x, y), Pt::new(70.0, y)], [ends[0], RouteEnd::Free]),
                (vec![Pt::new(90.0, y), Pt::new(pb.x, y), pb], [RouteEnd::Free, ends[1]]),
            ],
            "{cut}"
        );
        assert!(doc.wires().is_empty(), "{cut}: neither joins two points");
        h.cmdline("u");
        assert_eq!(h.doc().routes().len(), 1);
        assert_eq!(h.doc().wires().len(), 1);
        h.check();
    }
}

/// A line drawn onto the part that is now another piece lands on that piece.
#[test]
fn a_branch_past_the_cut_stays_on_the_piece_it_is_drawn_to() {
    let (mut h, page, [a, _, c], main, branch, _) = with_a_branch(0x7003);
    let y = a.points[1].y - 30.0;
    let line = h.line_handle(page, main).hex();
    h.run("break", json!({"handle": line, "p1": [a.points[1].x + 5.0, y], "p2": [a.points[1].x + 10.0, y]})).unwrap();
    h.check();
    let doc = h.doc();
    let RouteEnd::On { route, at } = doc.routes()[&branch].ends[1] else { panic!("{:?}", doc.routes()[&branch]) };
    assert!(at.near(Pt::new(c.points[1].x, y), 1e-9));
    assert!(doc.routes()[&route].points.iter().any(|p| p.x > at.x), "on the piece that runs to the second coil");
    assert_eq!(doc.wires().len(), 1, "that coil and the branch's are joined still");
}

#[test]
fn an_array_of_a_device_makes_new_devices_with_their_own_tags() {
    let mut h = H::numbered(0x7004);
    let page = h.first_page();
    let a = coil(&mut h, page, (50.0, 200.0));
    let before = h.head();
    h.run("array", json!({"handles": [a.handle], "type": "rectangular", "rows": 2, "cols": 3, "colSpacing": 30, "rowSpacing": -50})).unwrap();
    h.check();
    assert_eq!(h.head(), before + 1, "one step");
    let doc = h.doc();
    let mut tags: Vec<String> = doc.devices().keys().map(|d| ecad_electrical::devices::tags::tag_words(&doc, *d)).collect();
    tags.sort();
    assert_eq!(tags, ["-K01", "-K02", "-K03", "-K04", "-K05", "-K06"]);
    h.cmdline("u");
    assert_eq!(h.doc().devices().len(), 1);
}

/// In a row at the height of the leftmost, with the wires still on their points and square.
#[test]
fn symbols_line_up_on_one_height_and_their_wires_follow() {
    let mut h = H::new(0x7005);
    let page = h.first_page();
    let coils = [(50.0, 200.0), (90.0, 210.0), (130.0, 185.0)].map(|at| coil(&mut h, page, at));
    let (r, _) = wire(&mut h, &[coils[0].points[1], Pt::new(50.0, 150.0), Pt::new(90.0, 150.0), coils[1].points[1]]);
    let before = h.head();
    let line = h.line_handle(page, r).hex();
    let mut handles: Vec<String> = coils.iter().map(|c| c.handle.clone()).collect();
    handles.push(line);
    let done = h.run("lineup", json!({"handles": handles, "to": "row"})).unwrap();
    h.check();
    assert_eq!((done["moved"].clone(), h.head()), (json!(2), before + 1));
    let top = |h: &mut H, c: &Coil| points_of(h, page, c.rep)[0];
    let now: Vec<Pt> = coils.iter().map(|c| top(&mut h, c)).collect();
    assert_eq!(now.iter().map(|p| p.y).collect::<Vec<_>>(), vec![coils[0].points[0].y; 3]);
    assert_eq!(now.iter().map(|p| p.x).collect::<Vec<_>>(), coils.iter().map(|c| c.points[0].x).collect::<Vec<_>>());
    let line = line_of(&mut h, r);
    assert!(square(&line) && line.last() == Some(&points_of(&mut h, page, coils[1].rep)[1]), "{line:?}");
    assert_eq!(h.doc().wires().len(), 1);

    // They would all land on one another in a column of one height: refused, and nothing moves.
    let before = h.head();
    let e = h.run("lineup", json!({"handles": handles, "to": "column"})).unwrap_err();
    assert!(e.contains("beside each other"), "{e}");
    assert_eq!(h.head(), before);
}

/// A wire takes another's type, size and colours; its number and its place stay its own.
#[test]
fn matched_wires_take_type_size_and_colours_and_no_number() {
    let mut h = H::numbered(0x7006);
    let page = h.first_page();
    let coils = [50.0, 80.0, 110.0].map(|x| coil(&mut h, page, (x, 200.0)));
    let low = |x: &Coil| x.points[1];
    let (_, a) = wire(&mut h, &[coils[0].points[0], Pt::new(50.0, 240.0), Pt::new(80.0, 240.0), coils[1].points[0]]);
    let (_, b) = wire(&mut h, &[low(&coils[1]), Pt::new(80.0, 160.0), Pt::new(110.0, 160.0), low(&coils[2])]);
    let (a, b) = (a.unwrap(), b.unwrap());
    h.run("setprop", json!({"wire": a.hex(), "key": "size", "value": "2.5"})).unwrap();
    h.run("setprop", json!({"wire": a.hex(), "key": "colours", "value": "BU"})).unwrap();
    let was = h.doc().wires()[&b].clone();
    let before = h.head();
    let done = h.run("matchproperties", json!({"wire": a.hex(), "wires": [b.hex()]})).unwrap();
    h.check();
    assert_eq!((done["changed"].clone(), h.head()), (json!(1), before + 1));
    let doc = h.doc();
    let (x, y) = (&doc.wires()[&a], &doc.wires()[&b]);
    assert!(x.size.is_some() && x.colours.is_some());
    assert_eq!((&y.size, &y.colours, &y.wire_type), (&x.size, &x.colours, &x.wire_type));
    assert_eq!((&y.number, &y.potential, y.ends), (&was.number, &was.potential, was.ends));
    h.run("matchproperties", json!({"wire": a.hex(), "wires": [b.hex()]})).unwrap();
    assert_eq!(h.head(), before + 1, "the same again records nothing");
}

#[test]
fn a_matched_text_takes_the_look_and_keeps_its_words() {
    let mut h = H::new(0x7007);
    for (at, text, height) in [(50, "Big", 7.0), (90, "small", 2.5)] {
        h.run("text", json!({"at": [at, 200], "text": text, "height": height})).unwrap();
    }
    let read = |h: &mut H| {
        let mut all: Vec<_> = h
            .doc()
            .items()
            .iter()
            .filter_map(|(i, x)| match &x.kind {
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Text { at, value, height, .. }) => Some((*i, value.clone(), *height, *at)),
                _ => None,
            })
            .collect();
        all.sort_by(|a, b| a.1.cmp(&b.1));
        all
    };
    let was = read(&mut h);
    h.run("matchproperties", json!({"shape": was[0].0.hex(), "shapes": [was[1].0.hex()]})).unwrap();
    let now = read(&mut h);
    assert_eq!(now[1], (was[1].0, "small".to_string(), 7.0, was[1].3));
    assert_eq!(now[0], was[0]);
}

fn lock(h: &mut H, c: &Coil, locked: bool) -> Value {
    h.run("locksymbols", json!({"symbols": [c.rep.hex()], "locked": locked})).unwrap()
}

/// Moved alone it is refused in one sentence; among others they move and it stays, with its wire on it.
#[test]
fn a_locked_symbol_stays_where_it_is_and_the_rest_moves() {
    let mut h = H::numbered(0x7008);
    let page = h.first_page();
    let (a, b) = (coil(&mut h, page, (50.0, 200.0)), coil(&mut h, page, (100.0, 200.0)));
    let (r, w) = wire(&mut h, &[a.points[1], Pt::new(50.0, 160.0), Pt::new(100.0, 160.0), b.points[1]]);
    assert_eq!(lock(&mut h, &a, true)["changed"], json!([a.rep.hex()]));
    let line = h.line_handle(page, r).hex();
    for (command, more) in
        [("move", json!({"delta": [10, 0]})), ("grab", json!({"delta": [10, 0]})), ("rotate", json!({"base": [50, 200], "angle": 90}))]
    {
        let before = h.head();
        let mut params = more;
        params["handles"] = json!([a.handle]);
        let e = h.run(command, params).unwrap_err();
        assert!(e.contains("-K01 is locked in place"), "{command}: {e}");
        assert_eq!((h.head(), points_of(&mut h, page, a.rep)), (before, a.points.clone()));
        h.check();
    }
    h.run("move", json!({"handles": [a.handle, b.handle, line], "delta": [10, 0]})).unwrap();
    h.check();
    assert_eq!(points_of(&mut h, page, a.rep), a.points, "it stayed");
    assert_eq!(points_of(&mut h, page, b.rep), b.points.iter().map(|p| Pt::new(p.x + 10.0, p.y)).collect::<Vec<_>>());
    let line = line_of(&mut h, r);
    assert_eq!((line.first(), line.last()), (Some(&a.points[1]), Some(&points_of(&mut h, page, b.rep)[1])));
    assert_eq!(h.doc().wires().keys().copied().collect::<Vec<_>>(), vec![w.unwrap()], "joined as it was");
    h.run("lineup", json!({"handles": [a.handle, b.handle], "to": "row"})).unwrap();
    assert_eq!(points_of(&mut h, page, a.rep), a.points);

    // It is wired, copied and deleted as any other; its copy is not locked.
    h.run("copy", json!({"handles": [a.handle], "delta": [0, 60]})).unwrap();
    assert_eq!(h.doc().representations().values().filter(|x| x.locked).count(), 1);
    lock(&mut h, &a, false);
    h.run("move", json!({"handles": [a.handle], "delta": [0, 5]})).unwrap();
    assert_ne!(points_of(&mut h, page, a.rep), a.points);
    lock(&mut h, &a, true);
    h.run("erase", json!({"handles": [a.handle]})).unwrap();
    assert!(!h.doc().devices().contains_key(&a.device));
    h.check();
}
