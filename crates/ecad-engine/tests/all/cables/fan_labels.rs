//! The fan at two to twelve cores, near and far, level and upright (docs/user/cables.md, "Traditional and fan view"): each
//! core's label is centred on its core, the labels of an end stand in one line, and the trunk meets the middle.

use ecad_electrical::cables::layout::{Part, Role, Shape};
use ecad_engine::cables::{draw::font_width, views};
use ecad_model::{CableId, Pt};
use serde_json::json;

use crate::common::{H, id};

/// A fan of `n` cores 5 mm apart and `long` mm long, `upright` or level, with the cores' `labels`; seen level, so that both
/// read alike: along the cores in x.
fn fan(n: usize, long: f64, upright: bool, label: impl Fn(usize) -> String) -> (views::Fan, f64) {
    match on_page(n, long, upright, label) {
        (views::FanOnPage::Drawn(f), height) => (*f, height),
        other => panic!("{n} cores, {long} mm, not drawn: {other:?}"),
    }
}

fn on_page(n: usize, long: f64, upright: bool, label: impl Fn(usize) -> String) -> (views::FanOnPage, f64) {
    let mut h = H::new(0x31F0 + n as u64);
    let at = |along: f64, across: f64| if upright { (100.0 + across, 100.0 + along) } else { (100.0 + along, 100.0 + across) };
    for i in 0..n {
        let y = 5.0 * i as f64;
        h.wire_pp(&[at(0.0, y), at(long, y)]).unwrap();
    }
    let (from, to) = (at(long / 2.0, -1.0), at(long / 2.0, 5.0 * n as f64 - 4.0));
    let r = h.run("cableslash", json!({"from": [from.0, from.1], "to": [to.0, to.1], "tag": "W04"})).unwrap();
    assert_eq!(r["wires"].as_array().unwrap().len(), n);
    let k: CableId = id(&r, "cable");
    h.run("cablecore", json!({"cable": k.hex(), "cores": (0..n).map(&label).collect::<Vec<_>>()})).unwrap();
    h.run("cableview", json!({"cable": k.hex(), "view": "fan"})).unwrap();
    let page = h.first_page();
    let height = ecad_electrical::cables::words::label_height(&h.doc(), &ecad_engine::styles::draw::LOOK);
    (views::fan_on_page(&h.doc(), page, k, 1e-9), height)
}

type Box2 = (Pt, Pt);

/// The box of part `p`, a text or a path.
fn covers(p: &Part, height: f64) -> Box2 {
    let points = match &p.shape {
        Shape::Path { points, .. } => points.clone(),
        Shape::Text { at, rotation, value } => {
            let (w, turned) = (font_width(value) * height, *rotation > 0.1);
            vec![*at, if turned { Pt::new(at.x - height, at.y + w) } else { Pt::new(at.x + w, at.y + height) }]
        }
        // A quarter turn at most: its two ends.
        Shape::Arc { center, radius, start, end } => [start, end].map(|a| Pt::new(center.x + radius * a.cos(), center.y + radius * a.sin())).to_vec(),
    };
    let far = |of: fn(&Pt) -> f64| {
        let v: Vec<f64> = points.iter().map(of).collect();
        (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max))
    };
    let (x, y) = (far(|p| p.x), far(|p| p.y));
    (Pt::new(x.0, y.0), Pt::new(x.1, y.1))
}

fn meet(a: &Box2, b: &Box2) -> bool {
    const TOUCH: f64 = 1e-6;
    a.0.x < b.1.x - TOUCH && b.0.x < a.1.x - TOUCH && a.0.y < b.1.y - TOUCH && b.0.y < a.1.y - TOUCH
}

/// `p` as (along the cores, across them), from the first core's first end.
fn seen(p: Pt, upright: bool) -> (f64, f64) {
    if upright { (p.y - 100.0, p.x - 100.0) } else { (p.x - 100.0, p.y - 100.0) }
}

fn middle(b: &Box2) -> Pt {
    Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0)
}

#[test]
fn each_label_is_on_its_core_all_in_one_line_and_the_trunk_meets_the_middle() {
    for upright in [false, true] {
        for n in 2..=12 {
            for long in [25.0, 40.0, 60.0, 150.0] {
                let (d, h) = fan(n, long, upright, |i| (i + 1).to_string());
                let what = format!("{n} cores, {long} mm, {}", if upright { "upright" } else { "level" });
                let of = |role: Role| d.parts.iter().filter(move |p| p.role == role).map(|p| covers(p, h)).collect::<Vec<_>>();
                let labels = of(Role::CoreLabel);
                assert_eq!(labels.len(), 2 * n, "{what}: one at each end of each core");
                for start in [true, false] {
                    let end: Vec<(f64, f64)> = labels.iter().map(|b| seen(middle(b), upright)).filter(|(a, _)| (*a < long / 2.0) == start).collect();
                    let first = end.first().unwrap_or_else(|| panic!("{what}: labels at both ends")).0;
                    for (i, (along, across)) in end.iter().enumerate() {
                        assert!((along - first).abs() < 1e-6, "{what}: label {} stands at {along}, the first at {first}", i + 1);
                        assert!((across - 5.0 * i as f64).abs() < 1e-6, "{what}: label {} is {across} across, its core {}", i + 1, 5 * i);
                    }
                }
                let trunk = of(Role::Trunk);
                assert!(!trunk.is_empty(), "{what}");
                for b in &trunk {
                    assert!((seen(middle(b), upright).1 - 2.5 * (n - 1) as f64).abs() < 1e-6, "{what}: the trunk is in the middle: {b:?}");
                }
                // Nothing lies on another: a label on a line, the cable's box on a spine or on a label.
                let lines: Vec<Box2> = [Role::Tail, Role::Bend, Role::Spine, Role::Trunk].into_iter().flat_map(of).collect();
                let on_a_line =
                    |b: &Box2| lines.iter().any(|l| meet(&(b.0, b.1), &(Pt::new(l.0.x - 0.1, l.0.y - 0.1), Pt::new(l.1.x + 0.1, l.1.y + 0.1))));
                assert!(!labels.iter().any(on_a_line), "{what}: a label stands on a line");
                let cable = of(Role::LabelBox)[0];
                let keeps_off: Vec<Box2> = labels.iter().copied().chain(of(Role::Spine)).chain(of(Role::Bend)).collect();
                assert!(!keeps_off.iter().any(|b| meet(b, &cable)), "{what}: the cable's box {cable:?} is on a spine, a bend or a label");
            }
        }
    }
}

/// Upright cores 5 mm apart: short labels read across, long ones along their core, all of an end the same way.
#[test]
fn labels_too_wide_for_the_room_between_the_cores_are_turned_along_them() {
    for (label, turned) in [("GN", false), ("Yellow and green", true)] {
        let (d, h) = fan(3, 150.0, true, |_| label.to_string());
        let texts: Vec<&Part> = d.parts.iter().filter(|p| p.role == Role::CoreLabel).collect();
        assert_eq!(texts.len(), 6);
        assert!(texts.iter().all(|p| matches!(p.shape, Shape::Text { rotation, .. } if (rotation > 0.1) == turned)), "{label}");
        let boxes: Vec<Box2> = texts.iter().map(|p| covers(p, h)).collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(boxes.iter().skip(i + 1).all(|b| !meet(a, b)), "{label}: two labels meet");
        }
    }
}

/// Two ends with no room for a trunk between them: the cable is drawn traditional, not as a fan over itself.
#[test]
fn a_cable_too_short_for_a_fan_is_drawn_traditional() {
    for upright in [false, true] {
        assert!(matches!(on_page(3, 10.0, upright, |i| (i + 1).to_string()).0, views::FanOnPage::Failed));
    }
}
