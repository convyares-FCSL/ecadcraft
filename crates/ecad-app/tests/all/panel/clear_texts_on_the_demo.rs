//! A panel layout page reads clearly on paper (docs/user/panel-layout.md), on the demo and on plates of many
//! arrangements: no line of the layout runs through a text, a device hides the rail or trunking run it stands on, every tag
//! is written at its own size, in its device or beside it with a leader line, and an upright dimension's figure stands
//! along its line.

use crate::canvas::mouse::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_canvas::doc::{EntityKind, HAlign, VAlign};
use ecad_canvas::geom::Bounds2;
use ecad_electrical::panel::{footprint_area, footprints};
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::objects::panel::{FacePt, PanelItemKind};
use ecad_model::objects::panel_labels::{LabelKey, LabelShows, Labelled};
use ecad_model::{Document, PageId, PageKind};
use serde_json::{Value, json};

type P = (f64, f64);

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// What a part draws, as short straight pieces.
fn pieces(kind: &EntityKind) -> Vec<(P, P)> {
    let round = |cx: f64, cy: f64, r: f64, a: f64, b: f64| -> Vec<P> {
        (0..=48).map(|i| a + (b - a) * f64::from(i) / 48.0).map(|t| (cx + r * t.cos(), cy + r * t.sin())).collect()
    };
    let path: Vec<P> = match kind {
        EntityKind::Line(l) => vec![(l.a.x, l.a.y), (l.b.x, l.b.y)],
        EntityKind::LwPolyline(l) => {
            let mut v: Vec<P> = l.vertices.iter().map(|v| (v.p.x, v.p.y)).collect();
            if l.closed {
                v.extend(v.first().copied());
            }
            v
        }
        EntityKind::Circle(c) => round(c.center.x, c.center.y, c.radius, 0.0, std::f64::consts::TAU),
        EntityKind::Arc(a) => round(a.center.x, a.center.y, a.radius, a.start, a.end),
        _ => Vec::new(),
    };
    path.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Whether piece `a`-`b` runs through the inside of `lo`-`hi`, once `own` has put a page point in the box's own axes.
fn enters((a, b): (P, P), own: impl Fn(P) -> P, lo: P, hi: P) -> bool {
    let (a, b) = (own(a), own(b));
    // The part of the piece inside, side by side.
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (p, d, l, h) in [(a.0, b.0 - a.0, lo.0, hi.0), (a.1, b.1 - a.1, lo.1, hi.1)] {
        if d.abs() < 1e-9 {
            if p <= l + 1e-6 || p >= h - 1e-6 {
                return false;
            }
            continue;
        }
        let (s, t) = ((l - p) / d, (h - p) / d);
        (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
    }
    (to - from) * (b.0 - a.0).hypot(b.1 - a.1) > 1e-3
}

/// Checks the panel layout page `page`; how many texts and upright dimensions were read.
fn check(d: &Document, page: PageId, what: &str) -> (usize, usize) {
    let styles = ecad_engine::styles::draw::DrawStyles::new(d, &ecad_model::palette::sheet::PAPER);
    let parts: Vec<PanelPart> = ecad_engine::panel::draw::parts_on_page(d, page, &styles, &Default::default(), None);
    let lines: Vec<(&PanelPart, (P, P))> = parts.iter().flat_map(|p| pieces(&p.kind).into_iter().map(move |s| (p, s))).collect();
    let mut texts = 0;
    let mut boxes: Vec<(PanelObject, String, P, P)> = Vec::new();
    let mut upright = 0;
    for p in &parts {
        let EntityKind::Text(t) = &p.kind else { continue };
        texts += 1;
        let kind = p.text.expect("a text has its kind");
        let (w, h) = (ecad_engine::styles::draw::width_in(styles.fonts_for(kind), styles.style(kind), &t.value) * t.width_factor, t.height);
        let x = match t.halign {
            HAlign::Center | HAlign::Middle => -w / 2.0,
            HAlign::Right => -w,
            _ => 0.0,
        };
        let y = match t.valign {
            VAlign::Baseline => 0.0,
            VAlign::Bottom => h / 3.0,
            VAlign::Middle => -h / 2.0,
            VAlign::Top => -h,
        };
        let at = t.align_pt.unwrap_or(t.insert);
        let (sin, cos) = t.rotation.sin_cos();
        let own = |q: P| {
            let (dx, dy) = (q.0 - at.x, q.1 - at.y);
            (dx * cos + dy * sin, dy * cos - dx * sin)
        };
        for (of, s) in &lines {
            assert!(!enters(*s, own, (x, y), (x + w, y + h)), "{what}: a line of {:?} runs through {:?}: {s:?}, {t:?}", of.of, t.value);
        }
        // Every text of the layout is read level or from the right.
        let turn = t.rotation.rem_euclid(std::f64::consts::TAU);
        assert!(turn.abs() < 1e-6 || (turn - std::f64::consts::FRAC_PI_2).abs() < 1e-6, "{what}: {:?} stands at an angle", t.value);
        upright += usize::from(turn > 0.1);
        if t.value != "?" {
            let ends = [(x, y), (x + w, y + h)].map(|(u, v)| (at.x + u * cos - v * sin, at.y + u * sin + v * cos));
            let (lo, hi) = ((ends[0].0.min(ends[1].0), ends[0].1), (ends[0].0.max(ends[1].0), ends[1].1));
            boxes.push((p.of, t.value.clone(), lo, hi));
        }
    }
    let over = |a: (P, P), b: (P, P)| a.0.0 < b.1.0 - 1e-6 && b.0.0 < a.1.0 - 1e-6 && a.0.1 < b.1.1 - 1e-6 && b.0.1 < a.1.1 - 1e-6;
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            assert!(!over((a.2, a.3), (b.2, b.3)), "{what}: {:?} and {:?} overlap", a.1, b.1);
        }
    }
    let PageKind::PanelLayout { enclosure, .. } = &d.pages()[&page].kind else { panic!("{what}: a panel layout page") };
    let l = ecad_electrical::panel::layout::layout(d, page, &d.enclosures()[enclosure]).unwrap();
    for f in footprints(d, *enclosure) {
        let r = footprint_area(d, &f);
        let (Some(lo), Some(hi)) = (l.to_page(f.place.face, FacePt::new(r.x0, r.y0)), l.to_page(f.place.face, FacePt::new(r.x1, r.y1))) else {
            continue;
        };
        // A rail's page shows its band of the plate: what lies outside it is another page's.
        if l.window.is_some_and(|w| r.x1 <= w.lo.x.0 || r.x0 >= w.hi.x.0 || r.y1 <= w.lo.y.0 || r.y0 >= w.hi.y.0) {
            continue;
        }
        // Its tag, whole and at its own size, in it or outside every device with a leader to its edge.
        let tag = ecad_electrical::devices::tags::tag_words(d, f.device);
        let own = PanelObject::Label(LabelKey { of: Labelled::Footprint(f.rep), shows: LabelShows::Tag });
        let of_it = |of: PanelObject| of.footprint() == Some(f.rep);
        let (_, _, a, b) = boxes.iter().find(|t| t.0 == own && t.1 == tag).unwrap_or_else(|| panic!("{what}: {tag} is written whole"));
        assert!(
            parts.iter().filter(|p| p.of == own).all(|p| !matches!(&p.kind, EntityKind::Text(t) if t.width_factor != 1.0)),
            "{what}: nothing of {tag} is squeezed"
        );
        let foot = ((lo.x, lo.y), (hi.x, hi.y));
        let inside = a.0 >= lo.x && b.0 <= hi.x && a.1 >= lo.y && b.1 <= hi.y;
        let edge = |q: P| q.0 > lo.x - 1e-6 && q.0 < hi.x + 1e-6 && ((q.1 - lo.y).abs() < 1e-6 || (q.1 - hi.y).abs() < 1e-6);
        let leader = lines.iter().any(|(p, s)| p.of == own && edge(s.1) && !edge(s.0));
        assert!(inside || (leader && !over((*a, *b), foot)), "{what}: {tag} is in its device, or beside it with a leader");
        for (of, text, a, b) in &boxes {
            assert!(of_it(*of) || !over((*a, *b), foot), "{what}: {text} stands on {tag}");
        }
        // The blank area over all of it, which hides what is drawn before it.
        let blank = parts.iter().position(|p| {
            let EntityKind::Wipeout(w) = &p.kind else { return false };
            let b = Bounds2::from_points(w.boundary.points(0.001));
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
            p.of == PanelObject::Footprint(f.rep)
                && w.holes.is_empty()
                && near(b.min.x, lo.x)
                && near(b.min.y, lo.y)
                && near(b.max.x, hi.x)
                && near(b.max.y, hi.y)
        });
        let blank = blank.unwrap_or_else(|| panic!("{what}: {tag} covers what it stands on"));
        for (p, s) in &lines {
            if p.of.footprint().is_some() && !of_it(p.of) {
                assert!(!enters(*s, |q| q, foot.0, foot.1), "{what}: a leader runs through {tag}");
            }
            let PanelObject::Item(i) = p.of else { continue };
            if matches!(d.panel_items()[&i].kind, PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. }) {
                let hidden = parts[..blank].iter().any(|q| std::ptr::eq(q, *p));
                assert!(hidden || !enters(*s, |q| q, (lo.x, lo.y), (hi.x, hi.y)), "{what}: {i:?} is seen through a device");
            }
        }
    }
    // Balloons stand apart, and clear of every device and every other text.
    let rings: Vec<(&PanelPart, P, f64)> = parts
        .iter()
        .filter_map(|p| match (&p.of, &p.kind) {
            (PanelObject::Label(_), EntityKind::Circle(c)) => Some((p, (c.center.x, c.center.y), c.radius)),
            _ => None,
        })
        .collect();
    for (i, (p, c, r)) in rings.iter().enumerate() {
        for (q, d, s) in &rings[i + 1..] {
            assert!((c.0 - d.0).hypot(c.1 - d.1) > r + s, "{what}: the balloons of {:?} and {:?} overlap", p.of, q.of);
        }
        let round = ((c.0 - r, c.1 - r), (c.0 + r, c.1 + r));
        for (of, text, a, b) in &boxes {
            assert!(*of == p.of || !over((*a, *b), round), "{what}: the balloon of {:?} covers {text}", p.of);
        }
        for f in footprints(d, *enclosure) {
            let at = l.box_on_page(f.place.face, &footprint_area(d, &f));
            assert!(at.is_none_or(|(a, b)| !over(((a.x, a.y), (b.x, b.y)), round)), "{what}: the balloon of {:?} stands on a device", p.of);
        }
    }
    (texts, upright)
}

#[test]
fn no_line_of_a_panel_layout_runs_through_a_text_or_a_device() {
    let (_tmp, mut h, _) = demo("panel-clear");
    let d = doc(&mut h);
    let panels: Vec<PageId> = d.page_order().iter().copied().filter(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).collect();
    let read = panels.iter().map(|p| check(&d, *p, "the demo")).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(read.0 > 5 && read.1 > 0, "the demo's plate has texts and an upright dimension: {read:?}");
    // The same plate smaller, where fewer tags fit their devices, and its rails' detail pages.
    let overview = panels[0];
    run(&mut h, "pageprops", json!({"page": overview.hex(), "scale": "1:10"}));
    check(&doc(&mut h), overview, "the demo at 1:10");
    for rail in super::demo_rails(&doc(&mut h)) {
        let detail = run(&mut h, "newpage", json!({"location": "+CP1", "rail": rail.hex()}));
        check(&doc(&mut h), PageId::parse(detail["page"].as_str().unwrap()).unwrap(), "the demo's rail in detail");
    }

    // Plates of devices of `size`, the first `from` along the rail and the rest `step` apart, a trunking run through the
    // rails and one down the side, a dimension each way.
    let cases = [("45x90", 40.0, 45.0, 4), ("18x80", 60.0, 18.0, 12), ("90x140", 65.0, 130.0, 3), ("12x40", 30.0, 60.0, 5), ("9x60", 40.0, 9.0, 8)];
    for (i, (size, from, step, count)) in cases.into_iter().enumerate() {
        let what = format!("devices {size}, {step} apart from {from}");
        let place = format!("+P{}", 90 + i);
        let sheet = run(&mut h, "newpage", json!({"title": what}));
        let sheet = PageId::parse(sheet["page"].as_str().unwrap()).unwrap();
        h.state_mut().show_page(sheet).unwrap();
        run(&mut h, "designationadd", json!({"aspect": "location", "tag": place}));
        let devices: Vec<Value> = (0..count)
            .map(|n| {
                let v = run(&mut h, "place", json!({"symbol": "coil", "at": [20.0 + 20.0 * f64::from(n), 150.0]}))["device"].clone();
                for (key, value) in [("location", place.as_str()), ("size", size), ("mounting", "rail")] {
                    run(&mut h, "setprop", json!({"device": v, "key": key, "value": value}));
                }
                v
            })
            .collect();
        run(&mut h, "enclosure", json!({"location": place, "plate": "560x760", "door": "none"}));
        let page = run(&mut h, "newpage", json!({"location": place}))["page"].clone();
        let rail = run(&mut h, "rail", json!({"location": place, "from": [30, 500], "length": 480}))["item"].clone();
        run(&mut h, "rail", json!({"location": place, "from": [30, 250], "length": 300}));
        for (n, v) in devices.iter().enumerate() {
            run(&mut h, "placefootprint", json!({"device": v, "page": page, "at": [from + step * n as f64, 500.0], "rail": rail}));
        }
        run(&mut h, "trunking", json!({"location": place, "from": [30, 380], "length": 450, "size": "40x60"}));
        run(&mut h, "trunking", json!({"location": place, "from": [520, 100], "length": 500, "size": "25x60", "axis": "vertical"}));
        let corner = json!({"face": {"face": "plate", "point": "start"}});
        for axis in ["horizontal", "vertical"] {
            run(&mut h, "dimension", json!({"location": place, "a": corner, "b": {"item": {"item": rail, "point": "start"}}, "axis": axis}));
        }
        let page = PageId::parse(page.as_str().unwrap()).unwrap();
        let (texts, upright) = check(&doc(&mut h), page, &what);
        assert!(texts >= 8 && upright >= 1, "{what}: {texts} texts, {upright} upright");
        // With a BOM ref beside every tag, whatever each looks like.
        run(&mut h, "panelautoplace", json!({"page": page, "labels": "both"}));
        for look in ["balloon", "leader", "inline"] {
            run(&mut h, "panellabel", json!({"page": page, "shows": "bom-ref", "look": look}));
            let (more, _) = check(&doc(&mut h), page, &format!("{what}, BOM refs {look}"));
            assert!(more >= texts + count as usize, "{what}: every device has its BOM ref: {more} after {texts}");
        }
    }
}
