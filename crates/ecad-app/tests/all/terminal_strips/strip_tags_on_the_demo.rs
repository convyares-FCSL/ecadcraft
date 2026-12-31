//! A strip's tag on a printed page of the demo: at every run of its terminals, left of the first one, or over it where its wires
//! run level, never on its own wire. It keeps that place however crowded it is, and Checks lists one that is covered there.

use crate::canvas::mouse::{Deltas, doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_app::shell::app::App;
use ecad_engine::styles::draw::LOOK;
use ecad_model::look::TextKind;
use ecad_model::{DeviceId, Document, PageId, Primitive, Pt, RepresentationId, Subject};
use egui_kittest::Harness;
use serde_json::{Value, json};

pub(super) type Box2 = (Pt, Pt);

/// The demo open on a new page.
pub(super) fn demo_page() -> (tempfile::TempDir, Harness<'static, App>, PageId) {
    demo_page_with(None)
}

/// [`demo_page`], its window's pictures kept in `deltas`.
pub(crate) fn demo_page_with(deltas: Option<Deltas>) -> (tempfile::TempDir, Harness<'static, App>, PageId) {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-tags-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Strip tags"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    (tmp, h, page)
}

pub(super) fn wires(h: &mut Harness<'static, App>, lines: &[[i32; 4]]) {
    for [x0, y0, x1, y1] in lines {
        ok(h, &format!(r#"wire {{"points":[[{x0},{y0}],[{x1},{y1}]]}}"#));
    }
}

/// Terminals across the wires from `from` to `to`; the strip they are on.
pub(super) fn terminals(h: &mut Harness<'static, App>, from: [i32; 2], to: [i32; 2], extra: Value) -> DeviceId {
    let mut p = json!({"from": from, "to": to});
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    let placed = h.state_mut().cad.run("terminalblocks", p).unwrap();
    h.run_steps(2);
    serde_json::from_value(placed["strip"].clone()).unwrap()
}

/// A strip's shown tag on a page: its strip, its symbol, its box and whether it reads upwards.
pub(super) struct Tag {
    strip: DeviceId,
    rep: RepresentationId,
    at: Box2,
    upwards: bool,
}

/// The shown texts of `page` with their boxes; the strips' tags among them come first in the pair.
pub(super) fn texts(d: &Document, page: PageId) -> (Vec<Tag>, Vec<(String, Box2)>) {
    let (mut tags, mut others) = (Vec::new(), Vec::new());
    for t in ecad_electrical::devices::texts::texts_on_page_measured(d, page, &LOOK) {
        let style = ecad_model::look::TextStyle { height: t.height, ..ecad_model::look::Look::text_style(&LOOK, d, t.kind) };
        let w = ecad_model::look::Look::width(&LOOK, d, t.kind, style, &t.value);
        let upwards = !t.rotation.is_upright();
        let (x0, y0) = match (upwards, t.halign, t.valign) {
            (false, h, v) => (t.at.x - w * across(h), t.at.y - t.height * up(v)),
            (true, h, v) => (t.at.x - t.height * (1.0 - up(v)), t.at.y - w * across(h)),
        };
        let size = if upwards { (t.height, w) } else { (w, t.height) };
        let at = (Pt::new(x0, y0), Pt::new(x0 + size.0, y0 + size.1));
        match d.representations()[&t.rep].subject {
            Subject::Device(c) if t.kind == TextKind::Tag && matches!(d.devices()[&c].device_type, ecad_model::DeviceType::TerminalStrip(_)) => {
                tags.push(Tag { strip: c, rep: t.rep, at, upwards });
            }
            _ => others.push((t.value, at)),
        }
    }
    let draws = ecad_electrical::styles::wire::WireDraws::new(d);
    others.extend(
        ecad_electrical::wires::labels::labels_measured(
            d,
            &ecad_electrical::wires::routes::LineWires::new(d),
            page,
            &std::collections::BTreeSet::new(),
            &LOOK,
            &draws,
        )
        .iter()
        .map(|l| (l.text.clone(), ecad_electrical::wires::labels::label_box(l))),
    );
    (tags, others)
}

/// How much of a text's width lies left of its alignment point.
fn across(h: ecad_model::TextHAlign) -> f64 {
    match h {
        ecad_model::TextHAlign::Left => 0.0,
        ecad_model::TextHAlign::Center => 0.5,
        ecad_model::TextHAlign::Right => 1.0,
    }
}

/// How much of a text's height lies below its alignment point.
fn up(v: ecad_model::TextVAlign) -> f64 {
    match v {
        ecad_model::TextVAlign::Top => 1.0,
        ecad_model::TextVAlign::Middle => 0.5,
        ecad_model::TextVAlign::Bottom | ecad_model::TextVAlign::Baseline => 0.0,
    }
}

pub(super) fn overlap(a: &Box2, b: &Box2) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

/// The lines drawn on `page` that a tag must not touch: wires, cable slashes and jumper bars.
pub(super) fn lines(d: &Document, page: PageId) -> Vec<Box2> {
    let mut out: Vec<Box2> = Vec::new();
    for (_, r) in d.representations_on(page).filter(|(_, r)| matches!(r.subject, Subject::Route(_) | Subject::Cable(_))) {
        for i in &r.items {
            let points = match &d.items()[i].kind {
                ecad_model::ItemKind::Primitive(Primitive::Line { a, b }) => vec![*a, *b],
                ecad_model::ItemKind::Primitive(Primitive::Polyline { vertices, .. }) => vertices.clone(),
                _ => Vec::new(),
            };
            out.extend(points.windows(2).map(|w| (w[0], w[1])));
        }
    }
    out.extend(ecad_electrical::terminal_strips::jumper_bars::parts_on_page(d, page).into_iter().map(|p| (p.a, p.b)));
    out
}

/// Whether the straight wires on symbol `rep` run level; of one with no wire, whether it is turned.
fn level(d: &Document, page: PageId, rep: RepresentationId) -> bool {
    let at: Vec<_> = ecad_model::connectivity::derive::connection_point_positions(d, page).into_iter().filter(|(_, r, _)| *r == rep).collect();
    let turned = || {
        let turn = ecad_electrical::devices::tags::rep_definition(d, &d.representations()[&rep]).unwrap().1.rotation.0;
        turn.sin().abs() > 0.5
    };
    let on = |e: &ecad_model::RouteEnd| at.iter().any(|(t, _, _)| *e == ecad_model::RouteEnd::Point(*t));
    let flat = |v: Vec<f64>| v.iter().all(|y| (y - v[0]).abs() < 1e-6);
    match d.routes_on(page).map(|r| &d.routes()[&r]).find(|r| r.ends.iter().any(on)) {
        Some(r) => flat(r.points.iter().map(|p| p.y).collect()),
        None => turned(),
    }
}

/// The middle of symbol `rep`, from its connection points.
fn middle(d: &Document, page: PageId, rep: RepresentationId) -> Pt {
    let at: Vec<Pt> =
        ecad_model::connectivity::derive::connection_point_positions(d, page).into_iter().filter(|(_, r, _)| *r == rep).map(|(_, _, p)| p).collect();
    let n = at.len() as f64;
    Pt::new(at.iter().map(|p| p.x).sum::<f64>() / n, at.iter().map(|p| p.y).sum::<f64>() / n)
}

/// The strips' tags on `page` that do not read across at their fixed place: left of the first terminal, or centred over it where
/// its wires run level.
fn misplaced(d: &Document, page: PageId) -> Vec<String> {
    let mut out = Vec::new();
    for t in texts(d, page).0 {
        let (name, at) = (format!("{} at {:?}", ecad_electrical::devices::tags::tag_words(d, t.strip), t.at), middle(d, page, t.rep));
        if t.upwards {
            out.push(format!("{name} reads upwards"));
        }
        if level(d, page, t.rep) {
            if t.at.0.y <= at.y || ((t.at.0.x + t.at.1.x) / 2.0 - at.x).abs() > 1e-6 {
                out.push(format!("{name} is not centred over its first terminal"));
            }
        } else if t.at.1.x >= at.x {
            out.push(format!("{name} is not left of its first terminal"));
        }
    }
    out
}

/// What is wrong with the strips' tags on `page`: one line each.
pub(super) fn faults(d: &Document, page: PageId) -> Vec<String> {
    let (tags, others) = texts(d, page);
    let lines = lines(d, page);
    let left_edge = ecad_model::document::sheet::Grid::of(d, page).frame_left();
    let mut out = misplaced(d, page);
    for t in &tags {
        let name = format!("{} at {:?}", ecad_electrical::devices::tags::tag_words(d, t.strip), t.at);
        if t.at.0.x < left_edge {
            out.push(format!("{name} is outside the frame"));
        }
        for (a, b) in &lines {
            let line = (Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y)));
            if overlap(&t.at, &line) {
                out.push(format!("{name} is crossed by the line {a:?} to {b:?}"));
            }
        }
        for (value, at) in &others {
            if overlap(&t.at, at) {
                out.push(format!("{name} covers {value:?} {at:?}"));
            }
        }
        out.extend(tags.iter().filter(|o| o.rep != t.rep && overlap(&t.at, &o.at)).map(|_| format!("{name} covers another strip's tag")));
    }
    out
}

fn tags_of(d: &Document, page: PageId, strip: DeviceId) -> Vec<Tag> {
    texts(d, page).0.into_iter().filter(|t| t.strip == strip).collect()
}

/// Rows and columns of terminals in awkward places: each strip's tag is at its fixed place, and one that something else is under
/// there, or the frame's edge, is a row in Checks (docs/user/checks/pages.md, "Text prints over something else, or past the
/// frame"), and no other.
#[test]
fn a_strips_tag_is_at_its_fixed_place_and_checks_lists_the_covered_ones() {
    let (_tmp, mut h, page) = demo_page();
    // Another circuit's wire just left of the first terminal.
    wires(&mut h, &[[80, 280, 80, 230], [86, 280, 86, 230], [92, 280, 92, 230], [98, 280, 98, 230]]);
    let beside_a_wire = terminals(&mut h, [84, 255], [100, 255], json!({}));
    // The first terminal close to the frame's left edge.
    wires(&mut h, &[[16, 280, 16, 230], [22, 280, 22, 230], [28, 280, 28, 230]]);
    let at_the_edge = terminals(&mut h, [14, 255], [30, 255], json!({}));
    // Two strips side by side.
    wires(&mut h, &[[130, 280, 130, 230], [135, 280, 135, 230], [140, 280, 140, 230], [145, 280, 145, 230]]);
    terminals(&mut h, [128, 255], [137, 255], json!({}));
    let second = terminals(&mut h, [138, 255], [147, 255], json!({}));
    // Columns on wires that run across the page, one of them of fuse terminals.
    wires(&mut h, &[[40, 200, 110, 200], [40, 190, 110, 190], [40, 180, 110, 180]]);
    let column = terminals(&mut h, [75, 205], [75, 175], json!({}));
    wires(&mut h, &[[140, 200, 230, 200], [140, 180, 230, 180], [140, 160, 230, 160]]);
    let fuses = terminals(&mut h, [185, 205], [185, 155], json!({"type": "FUSE"}));
    // Terminals turned each way round, on their own.
    for (i, turn) in [90, 180, 270].into_iter().enumerate() {
        let x = 60 + 60 * i;
        for (symbol, y) in [("terminal_block", 130), ("terminal_block_fuse", 100)] {
            let tag = format!("X{y}{i}");
            h.state_mut().cad.run("place", json!({"symbol": symbol, "at": [x, y], "rotation": turn, "tag": tag})).unwrap();
        }
    }
    h.run_steps(2);
    let d = doc(&mut h);
    for strip in [beside_a_wire, at_the_edge, second, column, fuses] {
        assert_eq!(tags_of(&d, page, strip).len(), 1, "one tag for one run");
    }
    let wrong: Vec<String> = d.page_order().iter().flat_map(|p| misplaced(&d, *p)).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    let covered = faults(&d, page);
    let said: Vec<String> = crate::checks::text_over::rows(&mut h).iter().filter(|r| r.page == Some(page)).map(|r| r.which()).collect();
    for tag in texts(&d, page).0.iter().map(|t| ecad_electrical::devices::tags::tag_words(&d, t.strip)) {
        let on = |v: &[String], then: &str| v.iter().any(|x| x.starts_with(&format!("{tag} {then}")));
        assert_eq!(on(&covered, "at"), on(&said, "prints over"), "{tag}: {covered:#?} {said:#?}");
    }
    let tag = |s| ecad_electrical::devices::tags::tag_words(&d, s);
    for s in [beside_a_wire, at_the_edge, second] {
        assert!(said.iter().any(|x| x.starts_with(&tag(s))), "{} in {said:#?}", tag(s));
    }
    for s in [column, fuses] {
        assert!(!said.iter().any(|x| x.starts_with(&tag(s))), "a tag over its terminals is off their wires: {said:#?}");
    }
}

/// One circuit that passes a strip in two places, one below the other: both places show the strip's tag.
#[test]
fn a_strip_met_twice_by_one_wire_shows_its_tag_at_both_places() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[100, 280, 100, 120]]);
    let strip = terminals(&mut h, [95, 255], [105, 255], json!({}));
    terminals(&mut h, [95, 150], [105, 150], json!({"strip": strip}));
    let d = doc(&mut h);
    assert_eq!(tags_of(&d, page, strip).len(), 2);
    assert_eq!(faults(&d, page), Vec::<String>::new());
}

/// A tag somebody moved stays where they put it, also when a wire is drawn through it later; a tag that reads upwards
/// still does after it is dragged, moved by as much as the hand moved it.
#[test]
fn a_strips_tag_moved_by_hand_stays_where_it_was_put() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[16, 280, 16, 230], [22, 280, 22, 230]]);
    let strip = terminals(&mut h, [14, 255], [24, 255], json!({}));
    let rep = tags_of(&doc(&mut h), page, strip).remove(0).rep;
    h.state_mut().cad.run("textplace", json!({"representation": rep, "rotation": 90})).unwrap();
    let d = doc(&mut h);
    let before = tags_of(&d, page, strip).remove(0);
    assert!(before.upwards, "turned by hand");
    let by = Pt::new(40.0, -45.0);
    let (op, _) = ecad_electrical::styles::commands::text_places::dragged(&d, before.rep, ecad_electrical::devices::texts::TextOf::Tag, by, &LOOK)
        .unwrap()
        .expect("the drag moves it");
    let ecad_model::Op::ModifyRepresentation { after, .. } = op else { panic!("a drag changes its symbol") };
    let Some(ecad_model::TextPlace { place: Some(ecad_model::Place::At { at, justify }), rotation, .. }) = after.texts.tag else {
        panic!("the drag stores a point: {:?}", after.texts.tag)
    };
    // The terminal is drawn upright: its frame is the page's, from its middle.
    let origin = middle(&d, page, before.rep);
    let at = [origin.x + at.x, origin.y + at.y];
    let put = json!({"representation": before.rep, "at": at, "justify": justify, "rotation": rotation});
    h.state_mut().cad.run("textplace", put).unwrap();
    let moved = tags_of(&doc(&mut h), page, strip).remove(0);
    let near = |a: Pt, b: Pt| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
    assert!(moved.upwards, "it still reads upwards");
    assert!(near(moved.at.0, Pt::new(before.at.0.x + by.x, before.at.0.y + by.y)), "{:?} moved by {by:?} to {:?}", before.at, moved.at);
    wires(&mut h, &[[30, 210, 90, 210]]);
    let after = tags_of(&doc(&mut h), page, strip).remove(0);
    assert!(near(after.at.0, moved.at.0) && near(after.at.1, moved.at.1), "{:?} then {:?}", moved.at, after.at);
}
