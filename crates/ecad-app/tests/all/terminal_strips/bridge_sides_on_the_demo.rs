//! A bridge drawn on a page of the demo between two fuse or disconnect terminals shows which side of the fuses it joins:
//! it leaves each clamp away from the fuse and never runs through a terminal, a number or a rating.

use super::bridge_clamps_on_the_demo::bridge;
use super::strip_tags_on_the_demo::{Box2, demo_page, overlap, terminals, texts, wires};
use crate::canvas::mouse::doc;
use ecad_app::shell::app::App;
use ecad_electrical::terminal_strips::terminal_blocks::{level_of, position_label};
use ecad_model::{DeviceId, Document, PageId, Primitive, Pt, RouteEnd, Subject};
use egui_kittest::Harness;
use serde_json::json;

type H = Harness<'static, App>;

/// Four terminals of `ty` on wires down the page, or across it.
fn four(ty: &str, down: bool) -> (tempfile::TempDir, H, PageId, DeviceId) {
    let (tmp, mut h, page) = demo_page();
    let at = [100, 120, 140, 160];
    wires(&mut h, &at.map(|v| if down { [v, 110, v, 210] } else { [90, v, 210, v] }));
    let (from, to) = if down { ([90, 160], [170, 160]) } else { ([150, 170], [150, 90]) };
    let s = terminals(&mut h, from, to, json!({ "type": ty }));
    if ty == "FUSE" {
        for n in 1..=4 {
            h.state_mut().cad.run("setprop", json!({"device": s.hex(), "key": format!("rating.{n}"), "value": "6.3A"})).unwrap();
        }
    }
    (tmp, h, page, s)
}

/// A terminal's number and clamp.
type End = (String, u8);

/// The bridges of strip `s` drawn on `page`: each one's points, from the terminal and clamp it starts at to those it ends at.
fn bridges(d: &Document, page: PageId, s: DeviceId) -> Vec<(End, Vec<Pt>, End)> {
    let on = |e: &RouteEnd| match e {
        RouteEnd::Point(t) if d.connection_points().get(t).and_then(|p| p.device()) == Some(s) => Some((position_label(d, *t), level_of(d, *t).1)),
        _ => None,
    };
    d.routes_on(page).map(|r| &d.routes()[&r]).filter_map(|r| Some((on(&r.ends[0])?, r.points.clone(), on(&r.ends[1])?))).collect()
}

/// The box of each terminal's symbol, between its clamps.
fn bodies(d: &Document, page: PageId, s: DeviceId) -> Vec<Box2> {
    let mut out = Vec::new();
    for (_, r) in d.representations_on(page).filter(|(_, r)| r.subject == Subject::Device(s)) {
        let (def, pl) = ecad_electrical::devices::tags::rep_definition(d, r).unwrap();
        let mut ps: Vec<Pt> = Vec::new();
        for g in &def.graphics {
            match &g.shape {
                Primitive::Line { a, b } => ps.extend([pl.apply(*a), pl.apply(*b)]),
                Primitive::Polyline { vertices, .. } => ps.extend(vertices.iter().map(|v| pl.apply(*v))),
                _ => {}
            }
        }
        let (xs, ys): (Vec<f64>, Vec<f64>) = ps.iter().map(|p| (p.x, p.y)).unzip();
        let least = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min) + 1e-3;
        let most = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max) - 1e-3;
        out.push((Pt::new(least(&xs), least(&ys)), Pt::new(most(&xs), most(&ys))));
    }
    out
}

fn segments(points: &[Pt]) -> Vec<Box2> {
    let thin = |w: &[Pt]| {
        let (a, b) = (w[0], w[1]);
        (Pt::new(a.x.min(b.x) - 1e-6, a.y.min(b.y) - 1e-6), Pt::new(a.x.max(b.x) + 1e-6, a.y.max(b.y) + 1e-6))
    };
    points.windows(2).map(thin).collect()
}

/// How far `p` is out on the side of clamp 1: up the page on wires down, to the left on wires across.
fn towards_clamp1(p: Pt, down: bool) -> f64 {
    if down { p.y } else { -p.x }
}

#[test]
fn a_bridge_is_on_the_side_of_the_fuse_it_joins() {
    for ty in ["FUSE", "DIS"] {
        for down in [true, false] {
            let (_tmp, mut h, page, s) = four(ty, down);
            // Neighbours, and past the terminal between; clamp to clamp, and from one side to the other both ways.
            for ends in [[(1, 1), (2, 1)], [(1, 2), (2, 2)], [(1, 1), (2, 2)], [(2, 2), (3, 1)], [(3, 1), (2, 2)], [(1, 1), (3, 2)], [(1, 2), (3, 2)]]
            {
                let what = format!("{ty}, wires {}, {ends:?}", if down { "down" } else { "across" });
                bridge(&mut h, s, &[ends]);
                let d = doc(&mut h);
                let found = bridges(&d, page, s);
                let [(a, points, b)] = found.as_slice() else { panic!("{what}: one bridge: {found:?}") };
                assert!(points.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "{what}: flat and upright: {points:?}");
                let mut back = points.clone();
                back.reverse();
                for ((label, clamp), line) in [(a, points), (b, &back)] {
                    let out = towards_clamp1(line[1], down) - towards_clamp1(line[0], down);
                    assert!(if *clamp == 1 { out > 0.0 } else { out < 0.0 }, "{what}: leaves {label} away from its fuse: {line:?}");
                }
                for l in segments(points) {
                    assert!(!bodies(&d, page, s).iter().any(|t| overlap(t, &l)), "{what}: runs through a terminal: {points:?}");
                    for (value, at) in &texts(&d, page).1 {
                        assert!(!overlap(at, &l), "{what}: runs through {value}: {points:?} {at:?}");
                    }
                }
                h.state_mut().cad.run("undo", json!({})).unwrap();
            }
        }
    }
}

#[test]
fn a_bridge_from_a_fuse_to_a_feed_through_terminal_beside_it_stays_on_the_fuses_side() {
    for down in [true, false] {
        for clamp in [1, 2] {
            let (_tmp, mut h, page) = demo_page();
            wires(&mut h, &[100, 120].map(|v| if down { [v, 110, v, 210] } else { [90, v, 210, v] }));
            let at = |v: i32| if down { ([v - 5, 160], [v + 5, 160]) } else { ([150, v + 5], [150, v - 5]) };
            let s = terminals(&mut h, at(100).0, at(100).1, json!({"type": "FUSE"}));
            terminals(&mut h, at(120).0, at(120).1, json!({"strip": s.hex()}));
            bridge(&mut h, s, &[[(1, clamp), (2, clamp)]]);
            let d = doc(&mut h);
            let found = bridges(&d, page, s);
            let points = &found[0].1;
            for l in segments(points) {
                assert!(!bodies(&d, page, s).iter().any(|t| overlap(t, &l)), "down {down}, clamp {clamp}: {points:?}");
            }
            let (first, outer) = (towards_clamp1(points[0], down), towards_clamp1(points[1], down));
            assert!(if clamp == 1 { outer > first } else { outer < first }, "down {down}, clamp {clamp}: {points:?}");
        }
    }
}
