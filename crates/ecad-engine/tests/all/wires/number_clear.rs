//! A wire's number keeps off the symbols and texts beside its wire while the wire has a free place, and finding one costs what is
//! near the wire, not what is on the page.

use ecad_electrical::wires::labels::{WireLabel, label_box};
use ecad_engine::wires::draw::labels_on_page;
use ecad_model::{Pt, WireId};
use serde_json::json;

use crate::common::{H, id};

type Box2 = (Pt, Pt);

fn meet(a: &Box2, b: &Box2) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

fn numbered(h: &mut H, points: serde_json::Value, number: &str) -> WireId {
    let ends: Vec<(f64, f64)> = points.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
    h.points_at(&ends);
    let w: WireId = id(&h.run("wire", json!({"points": points})).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": w.hex(), "value": number})).unwrap();
    w
}

fn number_of(h: &mut H, w: WireId) -> WireLabel {
    let page = h.first_page();
    labels_on_page(&h.doc(), page).into_iter().find(|l| l.conductor == w).unwrap()
}

fn symbols(h: &mut H) -> Vec<Box2> {
    let page = h.first_page();
    let d = h.doc();
    let points = ecad_model::connectivity::derive::connection_point_positions(&d, page);
    points.iter().filter_map(|(t, _, _)| ecad_electrical::wires::placing::body_of(&d, page, *t)).collect()
}

fn on_a_symbol(h: &mut H, l: &WireLabel) -> bool {
    symbols(h).iter().any(|b| meet(&label_box(l), b))
}

/// Symbols side by side from `x0` to `x1`, but where `free`, just off both sides of a wire at height 100.
fn both_sides(h: &mut H, x0: u32, x1: u32, free: impl Fn(f64) -> bool) {
    h.run("place", json!({"symbol": "terminal_block", "at": [500, 500]})).unwrap();
    let (lo, hi) = symbols(h).into_iter().find(|b| b.0.x > 400.0).unwrap();
    for x in (x0..=x1).step_by(5).map(f64::from).filter(|x| !free(*x)) {
        for y in [100.0 - 0.5 - (hi.y - 500.0), 100.0 + 0.5 + (500.0 - lo.y)] {
            h.run("place", json!({"symbol": "terminal_block", "at": [x, y]})).unwrap();
        }
    }
}

/// Symbols close along both sides of the middle of a wire: its number goes to the free end of it, whichever that is; put by hand
/// among them it stays there.
#[test]
fn a_number_goes_along_its_wire_past_the_symbols_beside_it() {
    for free in [30.0, 170.0] {
        let mut h = H::new(0x1F90);
        let w = numbered(&mut h, json!([[0, 100], [200, 100]]), "907");
        both_sides(&mut h, 0, 200, |x| f64::abs(x - free) < 14.0);
        let l = number_of(&mut h, w);
        assert!(!on_a_symbol(&mut h, &l) && (l.at.x - free).abs() < 15.0, "{free}: {:?}", l.at);
        h.run("textplace", json!({"representation": l.rep.hex(), "kind": "wire_label", "at": [100, 100]})).unwrap();
        let l = number_of(&mut h, w);
        assert!((l.at.x - 100.0).abs() < 1e-6 && on_a_symbol(&mut h, &l), "{free}: where a person put it: {:?}", l.at);
    }
}

/// The letters of a label are as far from their wire under it as over it, by what the font draws: a label stands on the lowest its font
/// reaches, so its letters are higher than its place.
#[test]
fn a_label_is_as_far_from_its_wire_on_either_side() {
    let letters = |under: bool| {
        let mut h = H::new(0x1F93);
        let w = numbered(&mut h, json!([[0, 100], [200, 100]]), "907");
        if under {
            h.run("place", json!({"symbol": "terminal_block", "at": [500, 500]})).unwrap();
            let (lo, _) = symbols(&mut h).into_iter().find(|b| b.0.x > 400.0).unwrap();
            for x in (0..=200).step_by(5) {
                h.run("place", json!({"symbol": "terminal_block", "at": [x, 100.0 + 0.5 + (500.0 - lo.y)]})).unwrap();
            }
        }
        let l = number_of(&mut h, w);
        let d = h.s.doc().unwrap();
        let texts = d.model.iter().filter_map(|e| if let ecad_canvas::doc::EntityKind::Text(t) = &e.kind { Some(t) } else { None });
        let t = texts.into_iter().find(|t| t.value == "907").unwrap();
        let base = ecad_canvas::text::place(ecad_canvas::text::Fonts::shared(), d, t).start.y;
        (base - 100.0, base - 100.0 + l.height)
    };
    let (over, under) = (letters(false), letters(true));
    assert!(over.0 > 0.0 && under.1 < 0.0, "one over the wire, one under it: {over:?} {under:?}");
    assert!((over.0 + under.1).abs() < 1e-6, "over {} mm, under {} mm", over.0, -under.1);
}

/// With no free place on any straight the number still shows, whole, beside its wire.
#[test]
fn a_number_with_no_free_place_is_still_shown() {
    let mut h = H::new(0x1F91);
    let w = numbered(&mut h, json!([[0, 100], [40, 100]]), "907");
    both_sides(&mut h, 0, 40, |_| false);
    let page = h.first_page();
    let shown = labels_on_page(&h.doc(), page);
    assert!(shown.iter().any(|l| l.conductor == w && l.text.starts_with("907") && l.at.is_finite()), "{shown:?}");
}

/// Twice the wires among symbols is about twice the boxes looked at, their numbers above them or inline.
#[test]
fn twice_the_wires_is_about_twice_the_work() {
    let work = |rows: u32| {
        let mut h = H::new(0x1F92);
        for row in 0..rows {
            let y = f64::from(row) * 20.0;
            numbered(&mut h, json!([[0, y], [40, y]]), &format!("9{row:03}"));
            for x in [15.0, 25.0] {
                h.run("place", json!({"symbol": "terminal_block", "at": [x, y + 6.0]})).unwrap();
            }
        }
        ["above", "inline"].map(|form| {
            h.run("setdefault", json!({"key": "wiring.label_form", "value": form})).unwrap();
            let (page, d) = (h.first_page(), h.doc());
            let before = ecad_electrical::dev::boxes_compared();
            assert_eq!(labels_on_page(&d, page).len(), rows as usize);
            ecad_electrical::dev::boxes_compared() - before
        })
    };
    let (few, twice) = (work(4), work(8));
    for (one, two) in few.into_iter().zip(twice) {
        assert!(one > 0 && two < one * 5 / 2, "{one} comparisons for 4 wires, {two} for 8");
    }
}

/// A page of up to 200 wires with a tagged coil on each: the tags stand at fixed places and
/// look at no box, and twice the circuits is about twice the boxes looked at to tidy every wire.
#[test]
fn tags_and_tidying_cost_what_is_near_them() {
    let work = |rows: u32| {
        let mut h = H::new(0x1F93);
        let page = h.first_page();
        let coil = id(&h.run("place", json!({"symbol": "coil", "at": [0, 0]})).unwrap(), "device");
        // A jog in one of its two wires.
        for points in [json!([[0, 5], [0, 15], [1, 15], [1, 30]]), json!([[0, -5], [0, -20]])] {
            h.run("wire", json!({"points": points})).unwrap();
        }
        let mut handles = h.rep_handles(page, coil);
        let lines: Vec<_> = h.doc().routes_on(page).collect();
        handles.extend(lines.into_iter().map(|r| h.line_handle(page, r).hex()));
        h.run("array", json!({"handles": handles, "type": "rectangular", "rows": rows, "cols": 10, "colSpacing": 35, "rowSpacing": 60})).unwrap();
        let d = h.doc();
        assert_eq!(d.routes_on(page).count(), rows as usize * 20);
        let before = ecad_electrical::dev::boxes_compared();
        assert!(ecad_engine::devices::draw::all_texts_on_page(&d, page).len() >= rows as usize * 10);
        let tags = ecad_electrical::dev::boxes_compared() - before;
        let lines = d.routes_on(page).collect();
        let before = ecad_electrical::dev::boxes_compared();
        let tidied = ecad_electrical::wires::tidy::tidy(&d, page, &lines);
        assert_eq!(tidied.len(), rows as usize * 10, "each jog goes");
        [tags, ecad_electrical::dev::boxes_compared() - before]
    };
    let ([tags, one], [more_tags, two]) = (work(5), work(10));
    assert_eq!((tags, more_tags), (0, 0), "a tag looks for no place");
    assert!(one > 0 && two < one * 5 / 2, "{one} comparisons for 100 wires, {two} for 200");
}

/// Notes over notes on a page: twice as many is about twice the boxes looked at to find them.
#[test]
fn finding_text_over_text_costs_what_is_near_each() {
    let work = |rows: u32| {
        let mut h = H::new(0x1F94);
        h.run("text", json!({"at": [0, 0], "text": "NOTE", "height": 2.5})).unwrap();
        h.run("text", json!({"at": [1, 1], "text": "OVER", "height": 2.5})).unwrap();
        let page = h.first_page();
        let items: Vec<_> = h.doc().items().iter().filter(|(_, i)| i.page == page).map(|(i, _)| *i).collect();
        let handles: Vec<String> = items.into_iter().map(|i| h.handle_of(page, i).hex()).collect();
        h.run("array", json!({"handles": handles, "type": "rectangular", "rows": rows, "cols": 10, "colSpacing": 40, "rowSpacing": 20})).unwrap();
        let d = h.doc();
        let before = ecad_electrical::dev::boxes_compared();
        let found = ecad_engine::checks::all(&d, 1e-6).into_iter().filter(|c| c.kind == ecad_electrical::checks::Kind::TextOver).count();
        assert_eq!(found, rows as usize * 10, "each pair is one row");
        ecad_electrical::dev::boxes_compared() - before
    };
    let (few, twice) = (work(5), work(10));
    assert!(few > 0 && twice < few * 5 / 2, "{few} comparisons for 50 pairs, {twice} for 100");
}
