//! Text placement: tag blocks avoid wires and each other, a placed tag keeps its place relative to its symbol, an
//! anchor turns with its symbol while the text reads upright, a terminal's tag and label take their default anchors,
//! a hidden text is listed but not drawn, and a stored place the document cannot hold is refused.

use crate::common::{H, id};

use ecad_model::{DeviceId, ItemKind, PageId, Pt, RepresentationId, Subject, Word};
use serde_json::{Value, json};

const SEED: u64 = 0x31_02;

fn place(h: &mut H, symbol: &str, at: [f64; 2]) -> (DeviceId, RepresentationId) {
    let v = h.run("place", json!({"symbol": symbol, "at": at})).unwrap();
    let c: DeviceId = id(&v, "device");
    let r = h.doc().representations_of(Subject::Device(c)).map(|(r, _)| r).next().unwrap();
    (c, r)
}

/// The `pagetexts` row of `rep`'s tag.
fn tag_row(h: &mut H, page: PageId, rep: RepresentationId) -> Value {
    let v = h.run("pagetexts", json!({"page": page.hex()})).unwrap();
    v["texts"].as_array().unwrap().iter().find(|t| t["kind"] == "tag" && t["representation"] == rep.hex().as_str()).unwrap().clone()
}

fn bx(row: &Value) -> (Pt, Pt) {
    let b = &row["box"];
    (Pt::new(b[0][0].as_f64().unwrap(), b[0][1].as_f64().unwrap()), Pt::new(b[1][0].as_f64().unwrap(), b[1][1].as_f64().unwrap()))
}

fn intersects(a: (Pt, Pt), b: (Pt, Pt)) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

#[test]
fn a_tag_on_a_wire_moves_to_the_next_free_candidate() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    let first = bx(&tag_row(&mut h, page, r));
    // A wire straight through the first place.
    let y = (first.0.y + first.1.y) / 2.0;
    h.run("wire", json!({"points": [[first.0.x - 30.0, y], [first.1.x + 0.5, y]]})).unwrap();
    let row = tag_row(&mut h, page, r);
    let now = bx(&row);
    assert_ne!(now, first, "moved off the wire");
    let wire = (Pt::new(first.0.x - 30.3, y - 0.3), Pt::new(first.1.x + 0.8, y + 0.3));
    assert!(!intersects(now, wire), "{now:?} still on the wire");
    assert_eq!(row["overlaps"], json!(false));
    h.check();
}

#[test]
fn neighbouring_tags_never_overlap_when_a_free_place_exists() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let reps: Vec<RepresentationId> = (0..4).map(|i| place(&mut h, "no", [100.0 + 10.0 * f64::from(i), 150.0]).1).collect();
    let boxes: Vec<(Pt, Pt)> = reps.iter().map(|r| bx(&tag_row(&mut h, page, *r))).collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in boxes.iter().skip(i + 1) {
            assert!(!intersects(*a, *b), "{a:?} overlaps {b:?}");
        }
    }
    for r in &reps {
        assert_eq!(tag_row(&mut h, page, *r)["overlaps"], json!(false));
    }
}

#[test]
fn a_moved_tag_follows_its_symbol_and_reset_puts_it_back() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (c, r) = place(&mut h, "no", [100.0, 150.0]);
    let auto = tag_row(&mut h, page, r);
    let head = h.head();
    let v = h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "at": [130, 170], "justify": "lt"})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(v["changed"], json!(true));
    let row = tag_row(&mut h, page, r);
    assert_eq!((row["moved"].as_bool(), row["justify"].as_str()), (Some(true), Some("LT")));
    assert_eq!((row["at"][0].as_f64(), row["at"][1].as_f64()), (Some(130.0), Some(170.0)));
    // Move the symbol 20 mm: the tag follows.
    let item = h.doc().representations()[&r].items[0];
    let hd = h.handle_of(page, item);
    h.run("move", json!({"handles": [hd.hex()], "delta": [20, 0]})).unwrap();
    let row = tag_row(&mut h, page, r);
    assert!((row["at"][0].as_f64().unwrap() - 150.0).abs() < 1e-6, "{row}");
    // Renumbering keeps it (the place is the symbol's, not the tag's).
    h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": "-K77"})).unwrap();
    assert_eq!(tag_row(&mut h, page, r)["moved"], json!(true));
    // Reset: placed automatically again.
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "reset": true})).unwrap();
    let row = tag_row(&mut h, page, r);
    assert_eq!(row["moved"], json!(false));
    assert_ne!(row["at"], auto["at"], "the symbol moved, so the automatic place moved with it");
    h.check();
}

#[test]
fn textplace_refusals() {
    let mut h = H::new(SEED);
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    for (p, words) in [
        (json!({"representation": r.hex(), "kind": "tag", "at": [1]}), "`at` must be a point [x, y], or null"),
        (json!({"representation": r.hex(), "kind": "tag"}), "Give an anchor, a point (at), a rotation, shown or reset."),
        (json!({"representation": r.hex(), "kind": "tag", "at": [1, 2], "justify": "XX"}), "`justify` must be one of"),
        (json!({"representation": r.hex(), "kind": "tag", "anchor": "n", "at": [1, 2]}), "Give an anchor or a point (at), not both."),
        (json!({"representation": r.hex(), "kind": "tag", "anchor": "n", "reset": true}), "reset puts the text back"),
        (json!({"representation": r.hex(), "kind": "point_label", "at": [1, 2]}), "point_label needs the connection point."),
        (json!({"representation": "00000000000000000000000000000001", "kind": "tag", "at": [1, 2]}), "No representation"),
    ] {
        let e = h.run("textplace", p.clone()).unwrap_err();
        assert!(e.contains(words), "{p}: {e}");
    }
}

/// A place the document cannot hold (a point that is not finite) is refused by the document itself; a huge one
/// draws without trouble.
#[test]
fn a_stored_place_must_be_finite() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    let auto = tag_row(&mut h, page, r);
    let with = |h: &mut H, x: f64| {
        let before = h.doc().representations()[&r].clone();
        let mut after = before.clone();
        after.texts.tag = Some(ecad_model::TextPlace {
            place: Some(ecad_model::Place::At { at: Pt::new(x, 0.0), justify: ecad_model::Justify::LeftTop }),
            shown: true,
            rotation: ecad_model::TextTurn::Upright,
        });
        h.project.apply_ops(&mut h.s, "hostile", vec![ecad_model::Op::ModifyRepresentation { id: r, before, after }])
    };
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(with(&mut h, bad).is_err(), "{bad} is refused");
        assert_eq!(tag_row(&mut h, page, r)["at"], auto["at"], "{bad}: nothing changed");
    }
    with(&mut h, 1e300).unwrap();
    assert_eq!(tag_row(&mut h, page, r)["moved"], json!(true));
}

/// The tag row of `rep`'s tag, its page side relative to the symbol's box: (left of it, right of it, above, below).
fn side_of(h: &mut H, page: PageId, rep: RepresentationId) -> (bool, bool, bool, bool) {
    let doc = h.doc();
    let (def, pl) = ecad_electrical::devices::tags::rep_definition(&doc, &doc.representations()[&rep]).unwrap();
    let (lo, hi) = ecad_electrical::symbols::graphics::bounds(def);
    let corners = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(|q| pl.apply(q));
    let (sx0, sx1) = (corners.iter().map(|p| p.x).fold(f64::MAX, f64::min), corners.iter().map(|p| p.x).fold(f64::MIN, f64::max));
    let (sy0, sy1) = (corners.iter().map(|p| p.y).fold(f64::MAX, f64::min), corners.iter().map(|p| p.y).fold(f64::MIN, f64::max));
    let b = bx(&tag_row(h, page, rep));
    (b.1.x <= sx0 + 1e-6, b.0.x >= sx1 - 1e-6, b.0.y >= sy1 - 1e-6, b.1.y <= sy0 + 1e-6)
}

/// An anchor is a side of the symbol before it is turned: E is right of an upright symbol and above it once the
/// symbol is turned 90° counter-clockwise; the text itself is drawn upright.
#[test]
fn an_anchor_turns_with_its_symbol_and_the_text_reads_upright() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    let v = h.run("textplace", json!({"representation": r.hex(), "anchor": "e"})).unwrap();
    // A tag block's lines hang from its top, left-justified on the right of the symbol.
    assert_eq!((v["anchor"].as_str(), v["justify"].as_str()), (Some("e"), Some("LT")), "{v}");
    assert_eq!(side_of(&mut h, page, r), (false, true, false, false), "right of the symbol");
    let item = h.doc().representations()[&r].items[0];
    let hd = h.handle_of(page, item);
    h.run("rotate", json!({"handles": [hd.hex()], "base": [100, 150], "angle": 90})).unwrap();
    assert_eq!(side_of(&mut h, page, r), (false, false, true, false), "above the turned symbol");
    let row = tag_row(&mut h, page, r);
    assert_eq!(row["justify"], json!("CT"), "centred above: {row}");
    let upright = h.pv(|p, pg| pg.entities_of(p, page)).iter().all(|e| match &e.kind {
        ecad_canvas::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER => {
            t.rotation == 0.0 && !t.backwards && !t.upside_down
        }
        _ => true,
    });
    assert!(upright);
    h.check();
}

/// A terminal block's tag is to its left (clear of the wire through it) and its label to its right by default; its four
/// sides show the label once.
#[test]
fn a_terminals_tag_and_label_take_their_default_anchors() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "terminal_block", [100.0, 150.0]);
    assert_eq!(side_of(&mut h, page, r), (true, false, false, false), "the tag is left of the terminal");
    let v = h.run("pagetexts", json!({"page": page.hex()})).unwrap();
    let labels: Vec<Value> =
        v["texts"].as_array().unwrap().iter().filter(|t| t["representation"] == r.hex().as_str() && t["kind"] == "terminal_text").cloned().collect();
    assert_eq!(labels.len(), 1, "one label for the four sides: {labels:?}");
    let label = &labels[0];
    assert_eq!((label["justify"].as_str(), label["moved"].as_bool()), (Some("LM"), Some(false)), "{label}");
    assert!(bx(label).0.x > 100.0, "right of the terminal: {label}");
    // Placing it by any side's point places the one label.
    let doc = h.doc();
    let c = match doc.representations()[&r].subject {
        Subject::Device(c) => c,
        _ => unreachable!(),
    };
    let side = doc.connection_points_of(c).map(|(t, _)| t).max().unwrap();
    h.run("textplace", json!({"representation": r.hex(), "kind": "point_label", "connection_point": side.hex(), "anchor": "s"})).unwrap();
    let v = h.run("pagetexts", json!({"page": page.hex()})).unwrap();
    let label =
        v["texts"].as_array().unwrap().iter().find(|t| t["representation"] == r.hex().as_str() && t["kind"] == "terminal_text").cloned().unwrap();
    assert_eq!((label["justify"].as_str(), label["moved"].as_bool()), (Some("CT"), Some(true)), "{label}");
    h.check();
}

/// A hidden tag is not drawn but is still listed; showing it again draws it.
#[test]
fn a_hidden_tag_is_listed_but_not_drawn() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    let drawn = |h: &mut H| {
        h.pv(|p, pg| pg.entities_of(p, page))
            .iter()
            .any(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER && t.value.starts_with('-')))
    };
    assert!(drawn(&mut h));
    h.run("textplace", json!({"representation": r.hex(), "shown": false})).unwrap();
    assert_eq!(tag_row(&mut h, page, r)["shown"], json!(false));
    assert!(!drawn(&mut h), "a hidden tag is not drawn");
    h.run("textplace", json!({"representation": r.hex(), "shown": true})).unwrap();
    assert!(drawn(&mut h));
    assert!(h.doc().representations()[&r].texts.is_empty(), "shown again, nothing is stored");
    h.check();
}

/// A tag (moved or automatic) stays upright when its symbol rotates 90°, and a moved
/// tag keeps its place relative to the symbol.
#[test]
fn a_tag_stays_upright_when_its_symbol_rotates() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    let (_, auto) = place(&mut h, "no", [160.0, 150.0]);
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "at": [90, 160], "justify": "rt"})).unwrap();
    for rep in [r, auto] {
        let item = h.doc().representations()[&rep].items[0];
        let hd = h.handle_of(page, item);
        let origin = match &h.doc().items()[&item].kind {
            ecad_model::ItemKind::Symbol(s) => s.placement.origin,
            _ => unreachable!(),
        };
        h.run("rotate", json!({"handles": [hd.hex()], "base": [origin.x, origin.y], "angle": 90})).unwrap();
    }
    let tags: Vec<(String, f64)> = h
        .pv(|p, pg| pg.entities_of(p, page))
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER && t.value.starts_with('-') => {
                Some((t.value.clone(), t.rotation))
            }
            _ => None,
        })
        .collect();
    assert_eq!(tags.len(), 2, "{tags:?}");
    assert!(tags.iter().all(|(_, rot)| *rot == 0.0), "upright: {tags:?}");
    // The moved tag turned with the symbol: (90, 160) is (-10, +10) from the origin (100, 150),
    // so after 90° it is at (90, 140).
    let row = tag_row(&mut h, page, r);
    assert_eq!(row["moved"], json!(true));
    let at = (row["at"][0].as_f64().unwrap(), row["at"][1].as_f64().unwrap());
    assert!((at.0 - 90.0).abs() < 1e-6 && (at.1 - 140.0).abs() < 1e-6, "{row}");
    h.check();
}

/// A moved tag survives save and reopen.
#[test]
fn a_moved_tag_survives_save_and_reopen() {
    let dir = std::env::temp_dir().join(format!("ecad-031-moved-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = H::new(SEED);
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "at": [130, 170], "justify": "lt"})).unwrap();
    let before = tag_row(&mut h, page, r);
    let path = dir.join("moved").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &format!("{path}.ecadproj"), 0x31_06).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let after = tag_row(&mut h, page, r);
    assert_eq!((after["moved"].clone(), after["at"].clone(), after["justify"].clone()), (json!(true), before["at"].clone(), json!("LT")));
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The entry point for other drawing code: `ecad_engine::styles::draw::apply` gives an entity its kind's height,
/// style name (with a kind's own font) and, for bold in the stroke font, the bold lineweight.
#[test]
fn apply_styles_an_entity_like_the_page_does() {
    use ecad_canvas::doc::{Entity, EntityKind, HAlign, Handle, Lineweight, VAlign};
    use ecad_model::look::TextKind;
    let mut doc = ecad_model::Document::default();
    let mut e: Entity = ecad_engine::devices::draw::text_entity_with("X", Pt::new(0.0, 0.0), 9.0, HAlign::Left, VAlign::Top, Handle(1), "0");
    ecad_engine::styles::draw::apply(&doc, &mut e, TextKind::Tag, &ecad_model::palette::sheet::PAPER);
    let EntityKind::Text(t) = &e.kind else { unreachable!() };
    assert_eq!((t.height, t.style.as_str()), (2.0, "ECAD-BOLD"));
    let stroke = ecad_engine::styles::draw::Fonts::resolve(&doc).bold_lineweight;
    assert_eq!(e.common.lineweight, stroke.map_or(Lineweight::ByLayer, Lineweight::Mm100));
    // A kind's own font is its text style's `font`.
    let rec = ecad_model::StyleRecord::new(
        "",
        ecad_model::objects::styles::StyleBody::Text(ecad_model::objects::styles::TextStyle {
            font: ecad_model::objects::styles::text::Font::parse("Kind Font 031"),
            ..Default::default()
        }),
    );
    doc.edit_parts(|parts| {
        parts.styles.entry(ecad_model::StyleCatalogue::Text).or_default().insert(ecad_model::StyleRef::Builtin("grid".into()), rec);
    });
    ecad_engine::styles::draw::apply(&doc, &mut e, TextKind::Grid, &ecad_model::palette::sheet::PAPER);
    let EntityKind::Text(t) = &e.kind else { unreachable!() };
    assert_eq!((t.height, t.style.as_str()), (2.5, "ECAD-GRID"));
    // text_width measures one kind, the same as from a held Look.
    let draw = ecad_engine::styles::draw::DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER);
    let w = ecad_engine::styles::draw::width_in(draw.fonts_for(TextKind::Grid), draw.style(TextKind::Grid), "ABC");
    assert_eq!(ecad_engine::styles::draw::text_width(&doc, TextKind::Grid, "ABC"), w);
}

/// Dragging a symbol's tag on its own (MOVE on the selected text): dropped near one of its eight anchors it snaps
/// there and the anchor is stored; dropped away from them it stays where it was dropped. One transaction each.
#[test]
fn a_dragged_tag_snaps_to_the_nearest_anchor_or_stays_where_dropped() {
    use ecad_electrical::devices::texts::TextOf;
    let mut h = H::new(SEED);
    let page = h.first_page();
    let (_, r) = place(&mut h, "no", [100.0, 150.0]);
    // Put it at N, then work out where E would put it.
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "anchor": "n"})).unwrap();
    let at_n = bx(&tag_row(&mut h, page, r));
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "anchor": "e"})).unwrap();
    let at_e = bx(&tag_row(&mut h, page, r));
    h.run("textplace", json!({"representation": r.hex(), "kind": "tag", "anchor": "n"})).unwrap();
    let centre = |b: (Pt, Pt)| Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0);
    let (n, e) = (centre(at_n), centre(at_e));
    // Dropped 1 mm off E's place: it snaps to E.
    let text = h.p(|p| p.pages[&page].map.tag_text(r, TextOf::Tag)).unwrap();
    let head = h.head();
    h.run("move", json!({"handles": [text.hex()], "delta": [e.x - n.x + 1.0, e.y - n.y]})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let stored = h.doc().representations()[&r].texts.tag;
    assert_eq!(stored.and_then(|t| t.place), Some(ecad_model::Place::Anchor(ecad_model::Compass8::E)), "snapped to E");
    assert_eq!(bx(&tag_row(&mut h, page, r)), at_e, "drawn at E's place");
    // Dropped far from every anchor: a free place where it was dropped.
    let text = h.p(|p| p.pages[&page].map.tag_text(r, TextOf::Tag)).unwrap();
    let before = tag_row(&mut h, page, r);
    h.run("move", json!({"handles": [text.hex()], "delta": [0, 40]})).unwrap();
    let row = tag_row(&mut h, page, r);
    assert!(matches!(h.doc().representations()[&r].texts.tag.and_then(|t| t.place), Some(ecad_model::Place::At { .. })), "a free place");
    assert!((row["at"][1].as_f64().unwrap() - before["at"][1].as_f64().unwrap() - 40.0).abs() < 1e-6, "where it was dropped: {row}");
    h.check();
}

/// Whether the segment `a`–`b` runs through the inside of box `r`.
fn runs_through(r: (Pt, Pt), a: Pt, b: Pt) -> bool {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (from, step, lo, hi) in [(a.x, b.x - a.x, r.0.x, r.1.x), (a.y, b.y - a.y, r.0.y, r.1.y)] {
        if step.abs() < 1e-9 {
            if from <= lo + 1e-6 || from >= hi - 1e-6 {
                return false;
            }
            continue;
        }
        let (p, q) = ((lo - from) / step, (hi - from) / step);
        (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
    }
    t1 - t0 > 1e-6
}

/// The lines symbol `rep` draws on the page, a circle or an arc as short ones.
fn drawn_lines(d: &ecad_model::Document, rep: RepresentationId) -> Vec<(Pt, Pt)> {
    use ecad_model::Primitive;
    let mut out = Vec::new();
    for i in &d.representations()[&rep].items {
        let ItemKind::Symbol(s) = &d.items()[i].kind else { continue };
        let mut add = |v: Vec<Pt>| out.extend(v.windows(2).map(|w| (s.placement.apply(w[0]), s.placement.apply(w[1]))));
        for g in &d.definitions()[&s.definition].graphics {
            match g {
                Primitive::Line { a, b } => add(vec![*a, *b]),
                Primitive::Polyline { vertices, closed, .. } => {
                    add(vertices.iter().chain(vertices.first().filter(|_| *closed)).copied().collect());
                }
                Primitive::Circle { center, radius } | Primitive::Arc { center, radius, .. } => {
                    let at = |k: i32| f64::from(k) * std::f64::consts::TAU / 48.0;
                    add((0..=48).map(|k| Pt::new(center.x + radius * at(k).cos(), center.y + radius * at(k).sin())).collect());
                }
                _ => {}
            }
        }
    }
    out
}

/// Every built-in symbol, turned and mirrored: no number of its connection points is printed across its own drawing.
#[test]
fn no_built_in_symbol_prints_a_points_number_across_its_own_drawing() {
    use ecad_electrical::symbols::{Kind, catalogue::STARTERS};
    let (mut across, mut read) = (Vec::new(), 0);
    // An arrow and a cable mark have no numbers.
    for s in STARTERS.iter().filter(|s| !matches!(s.kind, Kind::Tagless | Kind::CableMark)) {
        let mut h = H::new(SEED);
        let page = h.first_page();
        for (n, (rotation, mirror)) in [0, 90, 180, 270].into_iter().flat_map(|r| [(r, false), (r, true)]).enumerate() {
            let symbol = s.key.word();
            h.run("place", json!({"symbol": symbol, "at": [200.0 * n as f64, 0.0], "rotation": rotation, "mirror": mirror}))
                .unwrap_or_else(|e| panic!("{symbol}: {e}"));
        }
        let d = h.doc();
        let texts = h.run("pagetexts", json!({"page": page.hex()})).unwrap();
        for (rep, r) in d.representations_on(page) {
            let lines = drawn_lines(&d, rep);
            let ItemKind::Symbol(at) = &d.items()[&r.items[0]].kind else { panic!("{}: no symbol", s.key) };
            for t in texts["texts"].as_array().unwrap().iter().filter(|t| t["representation"] == rep.hex().as_str()) {
                if t["kind"] != "point_label" || t["shown"] != true {
                    continue;
                }
                read += 1;
                if lines.iter().any(|(a, b)| runs_through(bx(t), *a, *b)) {
                    across.push(format!("{} {:?}: {} {:?}", s.key, at.placement, t["value"], bx(t)));
                }
            }
        }
    }
    assert!(read > STARTERS.len(), "only {read} numbers read");
    assert!(across.is_empty(), "{} across\n{}", across.len(), across.join("\n"));
}
