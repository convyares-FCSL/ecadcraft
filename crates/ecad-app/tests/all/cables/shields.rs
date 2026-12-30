//! What a technician reads about a cable's shields on the page (docs/user/cables.md, "Screen, pairs and length"): which
//! cores are inside which shield, and at which end it is earthed.

use ecad_electrical::cables::layout::{CableDrawing, Part, Role, Shape, cable_on_page};
use ecad_electrical::symbols::Kind;
use ecad_model::{CableId, ItemKind, PageId, Pt, WireId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// Half way along the cables here.
const MIDDLE: f64 = 162.5;

/// Upright cores at `xs` on page 1, clear of the demo's drawing, each between two points of its own, made into a cable.
fn cable(h: &mut H, xs: &[f64]) -> (PageId, CableId) {
    let page = first_page(h);
    let points: Vec<(f64, f64)> = xs.iter().flat_map(|x| [(*x, 150.0), (*x, 175.0)]).collect();
    crate::common::points_at(h.state_mut(), &points);
    let before = wires(h);
    (page, cores(h, xs, &before))
}

/// As [`cable`], two cores between one device above and one below.
fn between_two_devices(h: &mut H) -> (PageId, CableId) {
    let page = first_page(h);
    // Points placed in line with each other are joined at once.
    let before = wires(h);
    for y in [185.0, 140.0] {
        run(h, "place", json!({"symbol": "mcb2", "at": [150, y]}));
    }
    let d = doc(h);
    for (one, other) in [("2", "1"), ("4", "3")] {
        let at = |label: &str, above: bool| {
            let (_, _, p) = ecad_model::connectivity::derive::connection_point_positions(&d, page)
                .into_iter()
                .find(|(t, _, p)| (p.y > MIDDLE) == above && (p.x - 155.0).abs() < 15.0 && d.connection_points()[t].label.as_deref() == Some(label))
                .unwrap();
            [p.x, p.y]
        };
        run(h, "wire", json!({"points": [at(one, true), at(other, false)]}));
    }
    (page, gathered(h, &before))
}

fn first_page(h: &mut H) -> PageId {
    let page = doc(h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    page
}

fn wires(h: &mut H) -> Vec<WireId> {
    doc(h).wires().keys().copied().collect()
}

fn cores(h: &mut H, xs: &[f64], before: &[WireId]) -> CableId {
    for x in xs {
        run(h, "wire", json!({"points": [[x, 150], [x, 175]]}));
    }
    gathered(h, before)
}

/// The wires that `before` does not have, made into a new cable.
fn gathered(h: &mut H, before: &[WireId]) -> CableId {
    let new: Vec<String> = doc(h).wires().keys().filter(|w| !before.contains(w)).map(|w| w.hex()).collect();
    let had: Vec<CableId> = doc(h).cables().keys().copied().collect();
    run(h, "cableadd", json!({"wires": new}));
    doc(h).cables().keys().find(|c| !had.contains(c)).copied().unwrap()
}

fn drawn(h: &mut H, page: PageId, k: CableId) -> CableDrawing {
    cable_on_page(&doc(h), page, k, false, 1e-6, &ecad_engine::cables::draw::font_width, &ecad_engine::styles::draw::LOOK)
}

fn points(p: &Part) -> Vec<Pt> {
    match &p.shape {
        Shape::Path { points, .. } => points.clone(),
        _ => Vec::new(),
    }
}

/// The core at `x` of cable `k`, by its label, else its place.
fn core_at(h: &mut H, k: CableId, x: f64) -> String {
    let d = doc(h);
    let at = |m: &ecad_model::Core| {
        let w = m.wire()?;
        let of = |r: &ecad_model::RouteId| ecad_model::connectivity::wire_order::core_position(&d, *r).wire() == Some(w);
        d.routes().iter().find(|(r, _)| of(r)).map(|(_, r)| r.points[0].x)
    };
    let (i, m) = d.cables()[&k].cores.iter().enumerate().find(|(_, m)| at(m) == Some(x)).unwrap();
    m.label_str().map_or_else(|| (i + 1).to_string(), str::to_string)
}

#[test]
fn a_slash_says_at_which_end_the_shield_is_earthed_and_nothing_until_a_person_does() {
    let (_tmp, mut h, _) = demo("shield-earthed");
    let (page, k) = between_two_devices(&mut h);
    run(&mut h, "cableslash", json!({"cable": k.hex(), "from": [147, 160], "to": [163, 162]}));
    let texts = |h: &mut H| -> Vec<String> {
        let parts = drawn(h, page, k).parts;
        parts
            .iter()
            .filter(|p| p.role == Role::TagAtSlash)
            .filter_map(|p| if let Shape::Text { value, .. } = &p.shape { Some(value.clone()) } else { None })
            .collect()
    };
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}}));
    let unsaid = texts(&mut h);
    assert!(!unsaid.iter().any(|t| t.contains("earthed")), "nothing is known: {unsaid:?}");
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"shield_earthed": "overall"}, "to": {"shield_earthed": "none"}}}));
    let one = texts(&mut h);
    run(&mut h, "cableedit", json!({"cable": k.hex(), "swap_ends": true}));
    let swapped = texts(&mut h);
    assert!(one.iter().any(|t| t.starts_with("Shield earthed at") && t.ends_with("only")), "{one:?}");
    assert_eq!(swapped, one, "the same end is earthed when the cable's ends are named the other way round");
    // The project prints in German: so does the line.
    run(&mut h, "setdefault", json!({"key": "print.language", "value": "german"}));
    assert!(texts(&mut h).iter().any(|t| t.contains("geerdet")), "{:?}", texts(&mut h));
}

/// Three cores put in one group take one screen, as wide as they stand; the fourth stays outside it. A screen round
/// all takes the four.
#[test]
fn one_screen_goes_round_the_cores_of_a_group_and_no_other() {
    let (_tmp, mut h, _) = demo("shield-group");
    let xs = [150.0, 155.0, 160.0, 165.0];
    let (_, k) = cable(&mut h, &xs);
    for x in &xs[..3] {
        let core = core_at(&mut h, k, *x);
        run(&mut h, "setprop", json!({"cable": k.hex(), "key": format!("group.{core}"), "value": "1"}));
    }
    // Where each screen reaches across the cores.
    let mut screen = |p: Value| -> (usize, f64, f64) {
        let v = run(&mut h, "cablemark", p);
        let d = doc(&mut h);
        let rep = d.representations().iter().find(|(id, _)| id.hex() == v["representation"].as_str().unwrap()).unwrap().1;
        let ItemKind::Symbol(s) = &d.items()[&rep.items[0]].kind else { panic!("a symbol") };
        let def = &d.definitions()[&s.definition];
        assert_eq!(ecad_electrical::symbols::catalogue::kind_of_definition(def), Some(Kind::CableMark));
        let (lo, hi) = ecad_model::geometry::geom::extents(def.graphics.iter().map(|g| &g.shape)).unwrap();
        let (a, b) = (s.placement.apply(lo).x, s.placement.apply(hi).x);
        (v["cores"].as_array().unwrap().len(), a.min(b), a.max(b))
    };
    let (n, lo, hi) = screen(json!({"cable": k.hex(), "symbol": "screen", "at": [152.5, 170]}));
    assert_eq!(n, 3);
    assert!(lo < 150.0 && hi > 160.0 && hi < 165.0, "round the three and clear of the fourth: {lo} to {hi}");
    let (n, lo, hi) = screen(json!({"cable": k.hex(), "symbol": "screen", "all": true, "at": [152.5, 155]}));
    assert_eq!(n, 4);
    assert!(lo < 150.0 && hi > 165.0, "round all four: {lo} to {hi}");
}

/// Two screens drawn by hand, one at each end: the earth sign stands at the end that is earthed.
#[test]
fn the_earth_sign_stands_at_the_marked_end_that_is_earthed() {
    let (_tmp, mut h, _) = demo("shield-sign");
    let (page, k) = between_two_devices(&mut h);
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}}));
    for y in [170.0, 155.0] {
        run(&mut h, "cablemark", json!({"cable": k.hex(), "symbol": "screen", "at": [155, y]}));
    }
    // The places along the cable of the lines drawn whole (the drain itself is dashed and grey).
    let sign = |h: &mut H| -> Vec<f64> {
        let parts = drawn(h, page, k).parts;
        parts.iter().filter(|p| p.role == Role::ScreenLink && p.color.is_none()).flat_map(points).map(|p| p.y).collect()
    };
    assert!(sign(&mut h).is_empty(), "nobody said: no sign");
    for (from, to) in [("overall", "none"), ("none", "overall")] {
        run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"shield_earthed": from}, "to": {"shield_earthed": to}}}));
        let at = sign(&mut h);
        assert!(!at.is_empty() && (at.iter().all(|y| *y > MIDDLE) || at.iter().all(|y| *y < MIDDLE)), "one end only: {at:?}");
        let side = if from == "overall" { ecad_electrical::cables::Side::From } else { ecad_electrical::cables::Side::To };
        let d = doc(&mut h);
        let device = ecad_electrical::cables::ends::ends(&d, k).devices(side).next().unwrap();
        let y = d.connection_points_of(device).find_map(|(p, _)| {
            d.routes().values().find_map(|r| {
                let i = r.ends.iter().position(|e| e.point() == Some(p))?;
                r.points.get(if i == 0 { 0 } else { r.points.len() - 1 }).map(|q| q.y)
            })
        });
        assert_eq!(y.map(|y| y > MIDDLE), Some(at[0] > MIDDLE), "at the end of the device it is earthed at");
    }
}
