//! The mark where a cable goes on to another page (docs/user/cables.md), on the demo and on cables of many shapes: every
//! core it stands for reaches it, and no line runs through its page reference.

use ecad_electrical::cables::layout::{Role, Shape, cable_on_page};
use ecad_model::look::Look;
use ecad_model::{CableId, Document, PageId, Pt, RouteEnd, RouteId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

/// Whether segment `a`-`b` runs through the inside of `lo`-`hi`.
fn through(a: Pt, b: Pt, lo: Pt, hi: Pt) -> bool {
    (1..400).any(|i| {
        let t = f64::from(i) / 400.0;
        let p = Pt::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        p.x > lo.x + 1e-6 && p.x < hi.x - 1e-6 && p.y > lo.y + 1e-6 && p.y < hi.y - 1e-6
    })
}

fn segments(points: &[Pt], closed: bool) -> Vec<(Pt, Pt)> {
    let mut out: Vec<(Pt, Pt)> = points.windows(2).map(|w| (w[0], w[1])).collect();
    if closed {
        out.push((*points.last().unwrap(), points[0]));
    }
    out
}

/// How far `p` is from segment `a`-`b`.
fn off(p: Pt, (a, b): (Pt, Pt)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    p.dist(Pt::new(a.x + dx * t, a.y + dy * t))
}

/// The lines on `page` that core lines of `k` are drawn by, each with whether an end goes on to another page.
fn core_lines(d: &Document, page: PageId, k: CableId) -> Vec<(Pt, Pt, bool)> {
    let mut out = Vec::new();
    for m in &d.cables()[&k].cores {
        let mut lines: Vec<RouteId> = m.through.iter().flat_map(|t| d.routes_at(*t)).collect();
        lines.extend(m.route());
        lines.extend(m.position.wire().and_then(|w| ecad_electrical::wires::routes::route_of_wire_on(d, w, page)));
        lines.sort();
        lines.dedup();
        for r in lines.iter().filter_map(|l| d.routes().get(l)).filter(|r| r.page == page) {
            let [a, b] = r.end_points().unwrap();
            let goes_on = |e: &RouteEnd| *e == RouteEnd::Free || e.point().is_some_and(|p| m.through.contains(&p));
            out.push((a, b, r.ends.iter().any(goes_on)));
        }
    }
    out
}

/// Checks every reference mark of cable `k` on `page`; how many there are.
fn check(d: &Document, page: PageId, k: CableId, what: &str) -> usize {
    let look = &ecad_engine::styles::draw::LOOK;
    let drawn = cable_on_page(d, page, k, false, 1e-6, &ecad_engine::cables::draw::font_width, look);
    let kind = ecad_model::look::TextKind::Reference;
    let height = look.text_style(d, kind).height;
    let lines = core_lines(d, page, k);
    let mut n = 0;
    for part in drawn.parts.iter().filter(|p| p.role == Role::Flag) {
        n += 1;
        let Shape::Path { points: flag, closed } = &part.shape else { panic!("{what}: a flag is a path") };
        let edges = segments(flag, *closed);
        let text = drawn.parts.iter().find(|p| p.role == Role::ReferenceText && p.reference == part.reference).unwrap();
        let Shape::Text { at, value, .. } = &text.shape else { panic!("{what}: its text") };
        let hi = Pt::new(at.x + look.text_width(d, kind, value), at.y + height);
        let carried: Vec<(Pt, Pt)> = drawn
            .parts
            .iter()
            .filter(|p| p.role == Role::ToFlag)
            .filter_map(|p| match &p.shape {
                Shape::Path { points, .. } => Some((points[0], points[1])),
                _ => None,
            })
            .collect();
        for (a, b, goes_on) in &lines {
            assert!(!through(*a, *b, *at, hi), "{what}: a core runs through {value}");
            if !goes_on {
                continue;
            }
            // The core, or the piece that carries it on, stops on the mark's edge.
            let mut ends = vec![*a, *b];
            ends.extend(carried.iter().filter(|(from, _)| from.dist(*a) < 1e-6 || from.dist(*b) < 1e-6).map(|(_, to)| *to));
            let reach = ends.iter().flat_map(|e| edges.iter().map(|s| off(*e, *s))).fold(f64::MAX, f64::min);
            assert!(reach < 1e-6, "{what}: a core stops {reach} beside its mark {value}");
        }
        for (a, b) in edges.iter().chain(&carried) {
            assert!(!through(*a, *b, *at, hi), "{what}: a line of the mark runs through {value}");
        }
        let (x, y): (Vec<f64>, Vec<f64>) = flag.iter().map(|p| (p.x, p.y)).unzip();
        let (min, max) = (|v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min), |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max));
        assert!(at.x > min(&x) && hi.x < max(&x) && at.y > min(&y) && hi.y < max(&y), "{what}: {value} is inside its mark");
        // It is picked anywhere on it.
        let mid = Pt::new((at.x + hi.x) / 2.0, (at.y + hi.y) / 2.0);
        assert_eq!(ecad_engine::references::draw::cables::reference_at(d, page, mid, 0.1), part.reference, "{what}: picked by its text");
    }
    n
}

#[test]
fn every_core_reaches_the_mark_of_a_cable_that_goes_on() {
    let (_tmp, mut h, _) = demo("cable-mark");
    let d = doc(&mut h);
    let on_demo: usize = d.page_order().iter().flat_map(|p| d.cables().keys().map(|k| (*p, *k))).map(|(p, k)| check(&d, p, k, "the demo")).sum();
    assert!(on_demo >= 2, "the demo's -W01 goes on from one page to another");

    // Cables of `n` cores `apart`, each stopping `step` short of the one before, their mark placed `gap` beyond the first:
    // turned each way, then carried on to another page.
    let shapes = [(1, 5.0, 0.0, 0.0), (2, 10.0, 3.0, 5.0), (3, 5.0, 0.0, 5.0), (7, 2.5, 1.5, -4.0), (12, 5.0, 0.0, 0.0)];
    for (i, (n, apart, step, gap)) in shapes.into_iter().enumerate() {
        for turn in 0..4 {
            let what = format!("{n} cores {apart} apart, turn {turn}");
            // `along` the cable and `across` it, on the page.
            let at = |along: f64, across: f64| match turn {
                0 => json!([200.0 + along, 150.0 + across]),
                1 => json!([200.0 - across, 150.0 + along]),
                2 => json!([200.0 - along, 150.0 - across]),
                _ => json!([200.0 + across, 150.0 - along]),
            };
            let page = PageId(id(&run(&mut h, "newpage", json!({"title": what})), "page"));
            h.state_mut().show_page(page).unwrap();
            let wide = apart * f64::from(n - 1);
            for c in 0..n {
                run(&mut h, "wire", json!({"points": [at(-60.0, apart * f64::from(c)), at(-step * f64::from(c), apart * f64::from(c))]}));
            }
            let made =
                run(&mut h, "cableslash", json!({"from": at(-40.0, -1.2), "to": at(-39.0, wide + 1.2), "tag": format!("-W{}", 900 + i * 4 + turn)}));
            let k = CableId(id(&made, "cable"));
            run(&mut h, "addreference", json!({"cable": k.hex(), "direction": "to", "at": at(gap, wide / 2.0)}));
            assert_eq!(check(&doc(&mut h), page, k, &what), 1, "{what}");
            let next = PageId(id(&run(&mut h, "newpage", json!({"title": "Next"})), "page"));
            h.state_mut().show_page(next).unwrap();
            run(&mut h, "addreference", json!({"cable": k.hex(), "direction": "from", "link": "auto", "at": at(0.0, 0.0), "toward": at(-30.0, 0.0)}));
            let d = doc(&mut h);
            assert_eq!((check(&d, page, k, &what), check(&d, next, k, &what)), (1, 1), "{what}, carried on");
        }
    }
}

#[test]
fn a_mark_is_sized_for_the_height_its_reference_is_drawn_at() {
    let (_tmp, mut h, _) = demo("cable-mark-height");
    for height in [1.5, 6.0] {
        run(&mut h, "textstyle", json!({"kind": "reference", "height": height}));
        let d = doc(&mut h);
        let marks: usize = d.page_order().iter().flat_map(|p| d.cables().keys().map(|k| (*p, *k))).map(|(p, k)| check(&d, p, k, "the demo")).sum();
        assert!(marks >= 2, "the demo's -W01 goes on from one page to another");
    }
}
