//! What a DXF makes of the symbols, read back: each tag an attribute of its block, no block left with explode on, and each
//! edge of a PLC slot once.

use std::collections::BTreeSet;

use craft_dxf::model::{Document as Dxf, Entity, EntityKind as Kind};
use ecad_canvas::doc::{Drawing, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_engine::export::dxf::{DxfFile, Options, export};
use ecad_engine::export::printbook;
use ecad_model::{Document, PageId, Subject};
use serde_json::json;

use super::dxf::texts;
use crate::common::{H, id, place};

fn written(h: &mut H, page: PageId, explode: bool) -> DxfFile {
    let (doc, tol) = (h.doc(), h.p(|p| p.tolerance));
    let o = Options { explode, ..Options::default() };
    export(&doc, "demo", &[page], &Default::default(), &BTreeSet::new(), tol, None, &o, &mut |_, _| true).unwrap().remove(0)
}

fn read(file: &DxfFile) -> Drawing {
    ecad_engine::import::dxf_file::read(&file.bytes).unwrap()
}

/// The block references of the file, each with its block's name and its attributes (name, value), and the attributes each
/// block defines.
type References = (Vec<(String, Vec<(String, String)>)>, Vec<(String, Vec<String>)>);

fn references(file: &DxfFile) -> References {
    let tags = ecad_engine::import::dxf_file::tags(&file.bytes).unwrap();
    let dxf = Dxf::read(&tags);
    let placed = dxf.entities.iter().filter_map(|e| match Entity::read(e).kind {
        Kind::Insert(i) => Some((i.block, i.attribs.into_iter().map(|(_, a)| (a.tag, a.text.value)).collect())),
        _ => None,
    });
    let defined = |e: &craft_dxf::model::EntityRecord<'_>| if let Kind::AttDef(a) = Entity::read(e).kind { Some(a.tag) } else { None };
    let blocks = dxf.blocks.iter().filter(|b| !b.name.starts_with('*'));
    (placed.collect(), blocks.map(|b| (b.name.to_string(), b.entities.iter().filter_map(defined).collect())).collect())
}

/// How many texts of the printed page say one of `tags`, in a reference to it too.
fn printed_tags(h: &mut H, page: PageId, tags: &[String]) -> usize {
    let (doc, tol) = (h.doc(), h.p(|p| p.tolerance));
    let (printed, _) = printbook::build_in(&doc, &[page], &BTreeSet::new(), tol, None, false, true).unwrap();
    texts(&printed).iter().filter(|t| tags.contains(t)).count()
}

/// The tags printed beside the symbols of `page`.
fn tags(doc: &Document, page: PageId) -> Vec<String> {
    let texts = ecad_electrical::devices::texts::texts_on_page_measured(doc, page, &ecad_engine::styles::draw::LOOK);
    let mut out: Vec<String> = texts.into_iter().filter(|t| t.of == ecad_electrical::devices::texts::TextOf::Tag).map(|t| t.value).collect();
    out.sort();
    out
}

fn symbols() -> (H, PageId) {
    let mut h = H::new(0x18_01);
    let page = h.first_page();
    let k: ecad_model::DeviceId = id(&place(&mut h, "coil", (100.0, 150.0)), "device");
    for x in [160.0, 200.0] {
        h.run("place", json!({"symbol": "no", "at": [x, 150.0], "device": k.hex()})).unwrap();
    }
    place(&mut h, "coil", (240.0, 150.0));
    place(&mut h, "mcb1", (280.0, 150.0));
    (h, page)
}

#[test]
fn every_symbols_tag_is_an_attribute_of_its_block() {
    let (mut h, page) = symbols();
    let doc = h.doc();
    let want = tags(&doc, page);
    assert_eq!(want.len(), 5, "each symbol has its tag: {want:?}");
    let file = written(&mut h, page, false);
    let (placed, blocks) = references(&file);
    let mut found: Vec<String> = placed.iter().flat_map(|(_, a)| a).filter(|(name, _)| name == "TAG").map(|(_, value)| value.clone()).collect();
    found.sort();
    assert_eq!(found, want);
    assert!(placed.iter().all(|(_, a)| a.len() == 1), "one on each symbol: {placed:?}");
    assert!(blocks.iter().all(|(_, a)| a == &["TAG"]), "each block defines it: {blocks:?}");
    let raw = ecad_engine::import::dxf_file::tags(&file.bytes).unwrap();
    let plain = Dxf::read(&raw).entities.iter().filter(|e| matches!(Entity::read(e).kind, Kind::Text(t) if want.contains(&t.value))).count();
    assert_eq!(plain + want.len(), printed_tags(&mut h, page, &want), "and is no text as well");
    let mm1000 = |v: f64| (v * 1000.0).round() as i64;
    // Read back it stands where it is printed.
    let at = |d: &Drawing| -> BTreeSet<(String, i64, i64)> {
        let texts = d.model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.clone()) } else { None });
        texts.filter(|t| want.contains(&t.value)).map(|t| (t.value.clone(), mm1000(t.insert.x), mm1000(t.insert.y))).collect()
    };
    let printed = written(&mut h, page, true);
    assert_eq!(at(&read(&file)), at(&read(&printed)), "where the exploded page has it too");

    let count = doc.representations().values().filter(|r| r.page == page && matches!(r.subject, Subject::Device(_))).count();
    assert_eq!(placed.len(), count);
}

#[test]
fn exploded_no_block_is_left_and_the_page_looks_the_same() {
    let (mut h, page) = symbols();
    let (blocks, plain) = (written(&mut h, page, false), written(&mut h, page, true));
    let (placed, defined) = references(&plain);
    assert!(placed.is_empty() && defined.is_empty(), "{placed:?} {defined:?}");
    let (with, without) = (read(&blocks), read(&plain));
    let tags = tags(&h.doc(), page);
    let as_text = texts(&without).iter().filter(|t| tags.contains(t)).count();
    assert_eq!(as_text, printed_tags(&mut h, page, &tags), "the tags are texts");
    let (a, b) = (segments(&with), segments(&without));
    assert!(!a.is_empty() && a.len() == b.len(), "the same lines: {} and {}", a.len(), b.len());
    let (a, b) = (with.extents(), without.extents());
    assert!(a.min.dist(b.min) < 1e-6 && a.max.dist(b.max) < 1e-6, "{a:?} {b:?}");
    let reply = h.run("exportdxf", json!({"explode": true})).unwrap();
    assert_eq!(reply["files"].as_array().unwrap().len(), 1, "typed too: {reply}");
}

/// Every straight side drawn, in blocks too.
fn segments(d: &Drawing) -> Vec<(Vec2, Vec2)> {
    let mut left: Vec<ecad_canvas::doc::Entity> = d.model.iter().map(|e| (**e).clone()).collect();
    let mut out = Vec::new();
    while let Some(e) = left.pop() {
        match &e.kind {
            EntityKind::Line(l) => out.push((l.a.xy(), l.b.xy())),
            EntityKind::LwPolyline(p) => {
                let next = p.vertices.iter().skip(1).chain(p.vertices.first().filter(|_| p.closed));
                out.extend(p.vertices.iter().zip(next).filter(|(a, _)| a.bulge == 0.0).map(|(a, b)| (a.p, b.p)));
            }
            EntityKind::Insert(_) => {
                let pieces = ecad_canvas::cmd::block_pieces(d, &e).unwrap();
                left.extend(pieces.into_iter().map(|(common, kind)| ecad_canvas::doc::Entity { handle: e.handle, common, kind }));
            }
            _ => {}
        }
    }
    out
}

/// How much of the lines among the slots is drawn twice, mm.
fn doubled(d: &Drawing) -> f64 {
    let among = |p: &Vec2| (60.0..400.0).contains(&p.x) && (120.0..280.0).contains(&p.y);
    let lines: Vec<_> = segments(d).into_iter().filter(|(a, b)| among(a) && among(b) && a.dist(*b) > 1e-6).collect();
    let mut total = 0.0;
    for (i, (a, b)) in lines.iter().enumerate() {
        let unit = (*b - *a) * (1.0 / a.dist(*b));
        let along = |p: &Vec2| unit.x * (p.x - a.x) + unit.y * (p.y - a.y);
        let off = |p: &Vec2| (unit.x * (p.y - a.y) - unit.y * (p.x - a.x)).abs();
        for (c, d) in lines.iter().skip(i + 1).filter(|(c, d)| off(c) < 1e-6 && off(d) < 1e-6) {
            let (lo, hi) = (along(c).min(along(d)).max(0.0), along(c).max(along(d)).min(a.dist(*b)));
            total += (hi - lo).max(0.0);
        }
    }
    total
}

#[test]
fn each_edge_of_a_plc_slot_is_written_once() {
    let (mut p, _) = crate::plc::contracts::with_slots(0x18_02);
    let doc = p.h.doc();
    let tol = p.h.p(|p| p.tolerance);
    let (printed, _) = printbook::build_in(&doc, &[p.cpu_page], &BTreeSet::new(), tol, None, false, true).unwrap();
    assert!(doubled(&printed) > 50.0, "on the page a frame lies over its slot's edges: {} mm", doubled(&printed));
    for explode in [false, true] {
        let d = read(&written(&mut p.h, p.cpu_page, explode));
        assert_eq!(doubled(&d), 0.0, "exploded: {explode}");
        // Nothing is lost: every printed line is still covered.
        let lines = segments(&d);
        for (a, b) in segments(&printed) {
            let middle = (a + b) * 0.5;
            let on = |(c, d): &(Vec2, Vec2)| (c.dist(middle) + d.dist(middle) - c.dist(*d)).abs() < 1e-6;
            assert!(lines.iter().any(on), "exploded: {explode}: nothing drawn at {middle:?}");
        }
    }
}
