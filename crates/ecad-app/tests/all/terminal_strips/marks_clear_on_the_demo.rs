//! A terminal drawn one level at a time on the demo, its wires down or across the page, with and without jumper bars: its
//! number is clear of its symbol, and no jumper bar is on an earth mark.

use super::edges::demo_app;
use super::strip_tags_on_the_demo::{Box2, faults, texts};
use ecad_app::shell::app::App;
use ecad_electrical::references::devices::table::Shape;
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::terminal_strips::jumper_bars::parts_on_page;
use ecad_electrical::terminal_strips::terminal_blocks::{TYPE_WORDS, by_word, level_ticks};
use ecad_model::{Document, PageId, Primitive, Pt};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// How near ink may come to other ink before the two print as one: a wide pen's line.
const PEN_MM: f64 = 0.35;

/// The lines and circles on `page` of the terminal symbols `of` picks.
fn symbols(d: &Document, page: PageId, of: impl Fn(StarterKey) -> bool) -> (Vec<Box2>, Vec<(Pt, f64)>) {
    let (mut lines, mut circles) = (Vec::new(), Vec::new());
    for (_, r) in d.representations_on(page) {
        let Some((def, pl)) = ecad_electrical::devices::tags::rep_definition(d, r) else { continue };
        if !ecad_electrical::devices::tags::rep_starter(d, r).is_some_and(|s| of(s.key)) {
            continue;
        }
        for g in &def.graphics {
            match &g.shape {
                Primitive::Line { a, b } => lines.push((pl.apply(*a), pl.apply(*b))),
                Primitive::Circle { center, radius } => circles.push((pl.apply(*center), *radius)),
                Primitive::Polyline { vertices, .. } => {
                    lines.extend(vertices.iter().zip(vertices.iter().cycle().skip(1)).map(|(a, b)| (pl.apply(*a), pl.apply(*b))));
                }
                _ => {}
            }
        }
    }
    (lines, circles)
}

/// The space between a box and a flat or upright line.
fn apart(b: &Box2, l: &Box2) -> f64 {
    let gap = |lo: f64, hi: f64, p: f64, q: f64| (p.min(q) - hi).max(lo - p.max(q)).max(0.0);
    gap(b.0.x, b.1.x, l.0.x, l.1.x).hypot(gap(b.0.y, b.1.y, l.0.y, l.1.y))
}

/// The numbers on `page` that touch a terminal's symbol.
fn numbers_touching(d: &Document, page: PageId) -> Vec<String> {
    let (_, others) = texts(d, page);
    let (lines, circles) = symbols(d, page, |_| true);
    assert!(!others.is_empty(), "the numbers are shown");
    let mut out = Vec::new();
    for (value, at) in &others {
        out.extend(
            circles.iter().filter(|(c, r)| apart(at, &(*c, *c)) - r <= PEN_MM).map(|(c, _)| format!("{value} {at:?} touches the circle at {c:?}")),
        );
        out.extend(lines.iter().filter(|l| apart(at, l) <= PEN_MM).map(|l| format!("{value} {at:?} touches {l:?}")));
    }
    out
}

/// The jumper bar pieces on `page` that touch an earth mark, a symbol's own or that of a PE level whose number is hidden.
fn bars_on_marks(d: &Document, page: PageId, numbers_hidden: bool) -> Vec<String> {
    let mut marks = symbols(d, page, |k| k == StarterKey::TerminalBlockPe).0;
    if numbers_hidden {
        marks.extend(level_ticks(d, page, &BTreeSet::new()).into_iter().filter_map(|p| match p.shape {
            Shape::Line(a, b) => Some((a, b)),
            _ => None,
        }));
        assert!(!marks.is_empty(), "the earth marks are drawn");
    }
    let bars = parts_on_page(d, page);
    assert!(!bars.is_empty(), "the bar is drawn");
    let on = |a: Pt, b: Pt| marks.iter().find(|m| apart(&(Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y))), m) <= PEN_MM);
    bars.iter().filter_map(|p| on(p.a, p.b).map(|m| format!("the bar {:?} to {:?} is on the mark {m:?}", p.a, p.b))).collect()
}

fn doc(t: &mut App) -> Document {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

/// What touches on a page of each one-level type, with a strip that has no bar and one with a bar over all of it.
fn touching(across: bool) -> Vec<String> {
    let mut types: Vec<(Value, String)> = Vec::new();
    for t in TYPE_WORDS {
        let ty = by_word(t).unwrap();
        for n in 1..=ty.count() {
            types.push((json!({"type": t, "level": n.to_string()}), if ty.multi() { format!(".{n}") } else { String::new() }));
        }
    }
    let (_tmp, mut t) = demo_app("marks-clear");
    let mut wrong = Vec::new();
    for (extra, level) in &types {
        t.cad.run("newpage", json!({"title": "Terminals"})).unwrap();
        let page = *doc(&mut t).page_order().last().unwrap();
        t.show_page(page).unwrap();
        for (mid, bar) in [(60, false), (120, true)] {
            for p in [100, 115, 130, 145] {
                let ends = if across { [[mid - 25, p], [mid + 25, p]] } else { [[p, mid - 25], [p, mid + 25]] };
                t.cad.run("wire", json!({"points": ends})).unwrap();
            }
            let mut place = if across { json!({"from": [mid, 150], "to": [mid, 95]}) } else { json!({"from": [95, mid], "to": [150, mid]}) };
            place.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let strip = t.cad.run("terminalblocks", place).unwrap()["strip"].clone();
            if bar {
                t.cad.run("jumperbar", json!({"strip": strip, "positions": format!("1{level}-4{level}")})).unwrap();
            }
        }
        let d = doc(&mut t);
        let mut found = numbers_touching(&d, page);
        found.extend(bars_on_marks(&d, page, false));
        if extra["type"] == "LNPE" && level == ".3" {
            found.extend(bars_on_marks(&d, page, true));
        }
        found.extend(faults(&d, page));
        wrong.extend(found.into_iter().map(|f| format!("{extra}: {f}")));
    }
    wrong
}

#[test]
fn on_wires_down_numbers_are_clear_of_symbols_and_bars_of_earth_marks() {
    assert_eq!(touching(false), Vec::<String>::new());
}

#[test]
fn on_wires_across_numbers_are_clear_of_symbols_and_bars_of_earth_marks() {
    assert_eq!(touching(true), Vec::<String>::new());
}

/// The straight lines printed on `page`.
fn printed_lines(t: &mut App, page: PageId) -> Vec<Box2> {
    let d = doc(t);
    let (print, _) = ecad_engine::export::printbook::build_in(&d, &[page], &Default::default(), 0.01, None, false, true).unwrap();
    let line = |e: &ecad_canvas::doc::Entity| match &e.kind {
        ecad_canvas::doc::EntityKind::Line(l) => Some((Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y))),
        _ => None,
    };
    print.model.iter().filter_map(|e| line(e)).collect()
}

#[test]
fn a_pe_terminal_whose_number_is_hidden_has_one_earth_mark() {
    let (_tmp, mut t) = demo_app("one-mark");
    for (across, bar) in [(false, false), (false, true), (true, false), (true, true)] {
        t.cad.run("newpage", json!({"title": "Earth"})).unwrap();
        let page = *doc(&mut t).page_order().last().unwrap();
        t.show_page(page).unwrap();
        for p in [100, 115] {
            let ends = if across { [[80, p], [130, p]] } else { [[p, 80], [p, 130]] };
            t.cad.run("wire", json!({"points": ends})).unwrap();
        }
        let ends = if across { json!({"from": [105, 120], "to": [105, 95]}) } else { json!({"from": [95, 105], "to": [120, 105]}) };
        let mut place = json!({"type": "PE"});
        place.as_object_mut().unwrap().extend(ends.as_object().unwrap().clone());
        let strip = t.cad.run("terminalblocks", place).unwrap()["strip"].clone();
        if bar {
            t.cad.run("jumperbar", json!({"strip": strip, "positions": "1-2"})).unwrap();
        }
        let shown = printed_lines(&mut t, page);
        for x in ecad_engine::devices::draw::all_texts_on_page(&doc(&mut t), page) {
            if let ecad_electrical::devices::texts::TextOf::ConnectionPoint(p) = x.text.of {
                let hide = json!({"representation": x.text.rep, "kind": "point_label", "connection_point": p, "shown": false});
                t.cad.run("textplace", hide).unwrap();
            }
        }
        assert_eq!(printed_lines(&mut t, page), shown, "across {across}, bar {bar}: hiding the numbers draws no more lines");
    }
}
