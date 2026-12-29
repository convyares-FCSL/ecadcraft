//! Wires' numbers on the demo stand clear of the symbols, the arrows and the other texts (docs/user/wires.md, "Where a number stands").

use std::collections::BTreeMap;

use ecad_electrical::wires::labels::{LabelShape, Which, WireLabel, label_box};
use ecad_model::{PageId, Pt, RepresentationId, Route, Subject};
use serde_json::json;

use super::number_run::{press, run};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

type Box2 = (Pt, Pt);

/// Whether two boxes share more than a hairline.
fn meet(a: &Box2, b: &Box2) -> bool {
    a.1.x.min(b.1.x) - a.0.x.max(b.0.x) > 0.05 && a.1.y.min(b.1.y) - a.0.y.max(b.0.y) > 0.05
}

/// What a number may not stand on: each symbol and arrow of `page`, and each text drawn on it but the wires' own.
struct Page {
    numbers: Vec<WireLabel>,
    /// The symbols and the texts, each with what it is: a text's box is as wide as its font prints it.
    things: Vec<(String, Box2)>,
    lines: Vec<(RepresentationId, Pt, Pt)>,
}

impl Page {
    fn of(h: &mut H, page: PageId) -> Page {
        let t = h.state_mut();
        t.show_page(page).unwrap();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, pg| {
            let d = p.ledger.document();
            let drawing = pg.drawing_of(p, page).unwrap();
            let points = ecad_model::connectivity::derive::connection_point_positions(d, page);
            let body = |t| Some(("a symbol".to_string(), ecad_electrical::wires::placing::body_of(d, page, t)?));
            let one_each: BTreeMap<_, _> = points.iter().map(|(t, rep, _)| (*rep, *t)).collect();
            let mut things: Vec<(String, Box2)> = one_each.into_values().filter_map(body).collect();
            for e in pg.entities_of(p, page).iter().filter(|e| e.common.layer != ecad_electrical::wires::LABEL_LAYER) {
                if let Some(text) = e.kind.text() {
                    let b = ecad_canvas::doc::entity_bounds(&drawing, e, 0);
                    let guess = (Pt::new(b.min.x, b.min.y), Pt::new(b.max.x, b.max.y));
                    let font = ecad_canvas::fonts::TextFont::resolve(&drawing.text_style(&text.style).expect("its style is in the drawing").font);
                    things.push((format!("{text:?}"), ecad_engine::dev::page_faults::in_its_font(&font, text, guess)));
                }
            }
            let line = |s: &Subject| if let Subject::Route(r) = s { d.routes()[r].points.clone() } else { Vec::new() };
            let lines = d.representations_on(page).flat_map(|(k, r)| line(&r.subject).windows(2).map(|w| (k, w[0], w[1])).collect::<Vec<_>>());
            let lines = lines.collect();
            Page { numbers: ecad_engine::wires::draw::labels_on_page(d, page), things, lines }
        })
        .unwrap()
    }

    /// What box `b` stands on.
    fn under(&self, b: &Box2) -> Option<&str> {
        self.things.iter().find(|(_, x)| meet(b, x)).map(|(name, _)| name.as_str())
    }

    /// Whether box `b` of number `i` has room round it from everything on the page, the other wires and numbers too.
    fn is_free(&self, i: usize, own: RepresentationId, b: &Box2) -> bool {
        let room = (Pt::new(b.0.x - 0.7, b.0.y - 0.7), Pt::new(b.1.x + 0.7, b.1.y + 0.7));
        let others = self.numbers.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, l)| label_box(l));
        let wires = self
            .lines
            .iter()
            .filter(|(k, _, _)| *k != own)
            .map(|(_, p, q)| (Pt::new(p.x.min(q.x) - 0.1, p.y.min(q.y) - 0.1), Pt::new(p.x.max(q.x) + 0.1, p.y.max(q.y) + 0.1)));
        self.under(&room).is_none() && !others.chain(wires).any(|x| meet(&room, &x))
    }

    /// A free place of number `i` on `route`: beside it, on either side and anywhere along its straights, or for an inline one along
    /// the straights it can be read on.
    fn free_place(&self, i: usize, route: &Route) -> Option<Pt> {
        let l = &self.numbers[i];
        let now = label_box(l);
        let inline = matches!(l.shape, LabelShape::Inline(_));
        let (wide, off) = (l.width, ecad_electrical::wires::gap(l.height));
        route.legs().into_iter().find_map(|(a, b, _)| {
            let upright = (a.x - b.x).abs() < 1e-6;
            if inline && upright != (l.rotation.abs() > 1.0) {
                return None;
            }
            let len = a.dist(b);
            let steps = ((len - wide - 1.0) / 0.25).floor();
            (0..=steps.max(-1.0) as i64).find_map(|k| {
                let s = (0.5 + wide / 2.0 + k as f64 * 0.25) / len;
                let on = Pt::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s);
                let boxes = if inline {
                    let by = (on.x - l.at.x, on.y - l.at.y);
                    vec![(Pt::new(now.0.x + by.0, now.0.y + by.1), Pt::new(now.1.x + by.0, now.1.y + by.1))]
                } else {
                    let beside = |o: f64| match upright {
                        true => (Pt::new(on.x - o - l.height, on.y - wide / 2.0), Pt::new(on.x - o, on.y + wide / 2.0)),
                        false => (Pt::new(on.x - wide / 2.0, on.y + o), Pt::new(on.x + wide / 2.0, on.y + o + l.height)),
                    };
                    vec![beside(off), beside(-off - l.height)]
                };
                boxes.iter().any(|b| self.is_free(i, l.rep, b)).then_some(on)
            })
        })
    }
}

/// The numbers of `pages` that stand on a symbol, an arrow or a text: those whose wire has a free place, and how
/// many have none.
fn covering(h: &mut H, pages: &[PageId]) -> (Vec<String>, usize) {
    let d = doc(h);
    let (mut found, mut crowded) = (Vec::new(), 0);
    for page in pages {
        let n = d.page_order().iter().position(|p| p == page).unwrap();
        let on = Page::of(h, *page);
        for (i, l) in on.numbers.iter().enumerate().filter(|(_, l)| !matches!(l.which, Which::End(_))) {
            let route = l.route(&d).unwrap();
            let Some(under) = on.under(&label_box(l)).filter(|_| route.label_at.is_empty()) else { continue };
            match on.free_place(i, route) {
                Some(at) => found.push(format!("page {}: {:?} on {under} at {:?}, free at {at:?}", n + 1, l.text, l.at)),
                None => {
                    println!("page {}: {:?} on {under} at {:?} has no free place", n + 1, l.text, l.at);
                    crowded += 1;
                }
            }
        }
    }
    (found, crowded)
}

/// The project's wires' numbers above their wires, inline and in boxes.
const FORMS: [(&str, &str); 3] = [("above", "no"), ("inline", "no"), ("inline", "yes")];

fn draw_as(h: &mut H, (form, boxed): (&str, &str)) {
    run(h, "setdefault", json!({"key": "wiring.label_form", "value": form}));
    run(h, "setdefault", json!({"key": "wiring.label_box", "value": boxed}));
}

/// Take every number off and press Number wires.
fn number_again(h: &mut H) {
    run(h, "setdefault", json!({"key": "wiring.number_auto", "level": "project", "value": "no"}));
    run(h, "renumberwires", json!({"take_off": true, "clear_fixed": true}));
    press(h, "numbering.wires.unnumbered");
}

/// As the demo is drawn and after Number wires, whichever way the numbers are drawn.
#[test]
fn a_number_stands_on_nothing_while_its_wire_has_a_free_place() {
    let (_t, mut h, _) = demo("number-clear");
    let d = doc(&mut h);
    let drawn: Vec<PageId> = d.page_order().iter().copied().filter(|p| ecad_electrical::pages::generated::kind_of(&d, *p).is_none()).collect();
    let mut all = Vec::new();
    for again in [false, true] {
        if again {
            number_again(&mut h);
        }
        for form in FORMS {
            draw_as(&mut h, form);
            let (found, crowded) = covering(&mut h, &drawn);
            println!("{form:?}, numbered again {again}: {} with a free place, {crowded} without", found.len());
            all.extend(found.into_iter().map(|f| format!("{form:?}, numbered again {again}: {f}")));
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// One number put inline by a person, each of the page in turn: neither it nor a neighbour that makes way for it lands on anything.
#[test]
fn a_number_put_inline_and_those_that_make_way_stand_on_nothing() {
    let (_t, mut h, _) = demo("number-way");
    let d = doc(&mut h);
    let mut all = Vec::new();
    for page in d.page_order().iter().take(3) {
        for l in Page::of(&mut h, *page).numbers {
            run(&mut h, "wirelabelform", json!({"wires": [l.conductor.hex()], "form": "inline", "page": page.hex()}));
            let (found, crowded) = covering(&mut h, &[*page]);
            println!("{} inline: {} with a free place, {crowded} without", l.text, found.len());
            all.extend(found.into_iter().map(|f| format!("{} inline: {f}", l.text)));
            h.state_mut().cad.session.undo().unwrap();
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// The pictures, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_numbers_clear_of_symbols() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let pages = doc(&mut h).page_order()[..2].to_vec();
    let near = |h: &mut H, at: Pt, name: &str| {
        run(h, "zoom", json!({"mode": "window", "p1": [at.x - 60.0, at.y - 35.0], "p2": [at.x + 60.0, at.y + 35.0]}));
        drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));
    };
    let named = |h: &mut H, n: usize, text: &str| Page::of(h, pages[n]).numbers.into_iter().find(|l| l.text.starts_with(text)).unwrap();
    let motor = named(&mut h, 1, "L1-02");
    run(&mut h, "wirelabelform", json!({"wires": [motor.conductor.hex()], "form": "inline", "page": pages[1].hex()}));
    near(&mut h, motor.at, "2-one-inline.png");
    h.state_mut().cad.session.undo().unwrap();
    number_again(&mut h);
    for (form, name) in FORMS.into_iter().zip(["1-supply-above.png", "3-supply-inline.png", "4-supply-boxed.png"]) {
        draw_as(&mut h, form);
        let on = Page::of(&mut h, pages[0]);
        let supply = on.things.iter().find(|(name, _)| name.contains("-G01")).unwrap().1.0;
        near(&mut h, supply, name);
    }
}

/// Where a location box crosses a wire, the wire's number, size and colour stand beside the dashed line, not on it.
#[test]
fn a_wire_label_keeps_off_a_location_boxs_outline() {
    let (_tmp, mut h, _) = demo("label-outline");
    let d = doc(&mut h);
    let mut on = Vec::new();
    let mut crossed = 0;
    for (n, page) in d.page_order().iter().enumerate() {
        let boxes = ecad_electrical::locations::boxes_on(&d, *page);
        let edges: Vec<Box2> = boxes
            .iter()
            .flat_map(|b| b.vertices.iter().zip(b.vertices.iter().cycle().skip(1)))
            .map(|(p, q)| (Pt::new(p.x.min(q.x) - 0.1, p.y.min(q.y) - 0.1), Pt::new(p.x.max(q.x) + 0.1, p.y.max(q.y) + 0.1)))
            .collect();
        for l in ecad_engine::wires::draw::labels_on_page(&d, *page) {
            let Subject::Route(r) = d.representations()[&l.rep].subject else { continue };
            let legs = d.routes()[&r].legs();
            let line = |(a, b, _): &(Pt, Pt, f64)| (Pt::new(a.x.min(b.x) - 0.1, a.y.min(b.y) - 0.1), Pt::new(a.x.max(b.x) + 0.1, a.y.max(b.y) + 0.1));
            crossed += usize::from(legs.iter().any(|l| edges.iter().any(|e| meet(&line(l), e))));
            if edges.iter().any(|e| meet(&label_box(&l), e)) {
                on.push(format!("page {}: {} at {:?}", n + 1, l.text, l.at));
            }
        }
    }
    assert!(crossed > 0, "a box of the demo crosses a wire with a label");
    assert!(on.is_empty(), "{on:#?}");
}

/// Page 4 of the demo, where a location box crosses a cable's wires (a picture when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_picture_of_labels_beside_a_location_boxs_outline() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = Default::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let page = doc(&mut h).page_order()[3];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    run(&mut h, "zoom", json!({"mode": "window", "p1": [0.0, 160.0], "p2": [140.0, 240.0]}));
    h.run_steps(4);
    drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("page-4.png")));
}
