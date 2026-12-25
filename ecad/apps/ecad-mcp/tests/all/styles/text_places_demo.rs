//! Tags and labels on the demo: a turned symbol's tag still reads upright, and the free anchors a text could move to
//! keep clear of wires and other texts.

use ecad_canvas::doc::EntityKind;
use ecad_electrical::devices::texts::TextOf;
use ecad_mcp::{EcadMcp, Options, demo};
use ecad_model::{Compass8, DeviceId, Document, Form, PageId, Pt, RepresentationId, Subject};
use serde_json::json;

/// The demo, built through the MCP `execute` tool.
fn demo_mcp() -> EcadMcp {
    let mut mcp = EcadMcp::in_memory("demo", 0xDE31, Options { write: true, agent: None }).unwrap();
    demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
    mcp
}

fn doc_of(mcp: &mut EcadMcp) -> Document {
    mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone()).unwrap()).unwrap()
}

/// The symbol of device `tag` whose tag is shown, with its page.
fn tagged_symbol(doc: &Document, tag: &str) -> (DeviceId, RepresentationId, PageId) {
    let c = doc.components_tagged(tag)[0];
    for (rid, r) in doc.representations_of(Subject::Device(c)) {
        if r.form != Form::Symbol {
            continue;
        }
        let shown =
            ecad_engine::devices::draw::all_texts_on_page(doc, r.page).into_iter().any(|t| t.text.rep == rid && t.text.of == TextOf::Tag && t.shown);
        if shown {
            return (c, rid, r.page);
        }
    }
    panic!("{tag} shows its tag on no symbol");
}

/// The drawn text entity of `rep`'s tag on `page`: (rotation, backwards, upside down).
fn drawn_tag(mcp: &mut EcadMcp, page: PageId, rep: RepresentationId) -> (f64, bool, bool) {
    mcp.with_session(|s, h| {
        h.open_page(s, page).unwrap();
        h.read(s, |p, pages| {
            let handle = p.pages[&page].map.tag_text(rep, TextOf::Tag).expect("the tag is drawn");
            let e = pages.entities_of(p, page).into_iter().find(|e| e.handle == handle).expect("its entity");
            match &e.kind {
                EntityKind::Text(t) => (t.rotation, t.backwards, t.upside_down),
                other => panic!("a tag is a text, not {other:?}"),
            }
        })
        .unwrap()
    })
    .unwrap()
}

/// Turn `rep` by `angle` degrees about its own origin, as a person's ROTATE does.
fn rotate(mcp: &mut EcadMcp, page: PageId, rep: RepresentationId, angle: f64) {
    let doc = doc_of(mcp);
    let r = &doc.representations()[&rep];
    let item = r.items[0];
    let origin = ecad_electrical::devices::tags::rep_definition(&doc, r).map(|(_, pl)| pl.origin).unwrap();
    mcp.with_session(|s, h| {
        h.open_page(s, page).unwrap();
        let handle = h.read(s, |p, _| p.pages[&page].map.item(item)).unwrap().expect("the symbol is drawn");
        s.execute("rotate", &json!({"handles": [handle.hex()], "base": [origin.x, origin.y], "angle": angle})).unwrap();
    })
    .unwrap();
}

/// Whether `a` is `b` turns, near enough.
fn turns(a: f64, b: f64) -> bool {
    let tau = std::f64::consts::TAU;
    let d = (a - b).rem_euclid(tau);
    d < 1e-6 || tau - d < 1e-6
}

#[test]
fn a_turned_symbols_tag_still_reads_upright() {
    let mut mcp = demo_mcp();
    let doc = doc_of(&mut mcp);
    let (_, rep, page) = tagged_symbol(&doc, "-K01");
    let mut total: f64 = 0.0;
    for angle in [180.0, 90.0, 180.0] {
        rotate(&mut mcp, page, rep, angle);
        total += angle;
        let doc = doc_of(&mut mcp);
        let pl = ecad_electrical::devices::tags::rep_definition(&doc, &doc.representations()[&rep]).map(|(_, pl)| pl).unwrap();
        assert!(turns(pl.rotation.0, total.to_radians()), "the symbol turned to {total}°: {:?}", pl.rotation);
        let (rotation, backwards, upside_down) = drawn_tag(&mut mcp, page, rep);
        let half_pi = std::f64::consts::FRAC_PI_2;
        assert!(turns(rotation, 0.0) || turns(rotation, half_pi), "at {total}°: the tag is drawn at {rotation} rad, not upright");
        assert!(!backwards && !upside_down, "at {total}°: the tag is drawn mirrored");
    }
}

/// Whether the open segment `a`–`b` passes through the inside of the box.
fn crosses(a: Pt, b: Pt, (lo, hi): (Pt, Pt)) -> bool {
    (0..=200).map(|i| f64::from(i) / 200.0).any(|t| {
        let (x, y) = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
        x > lo.x + 1e-6 && x < hi.x - 1e-6 && y > lo.y + 1e-6 && y < hi.y - 1e-6
    })
}

/// The `pagetexts` box of a row.
fn bx(row: &serde_json::Value) -> (Pt, Pt) {
    let b = &row["box"];
    let p = |i: usize| Pt::new(b[i][0].as_f64().unwrap(), b[i][1].as_f64().unwrap());
    (p(0), p(1))
}

/// On the demo, -K01's coil has wires above and below it: its tag's free anchors leave out north and south, and a tag
/// placed at each free anchor touches no wire and no other text.
#[test]
fn the_free_anchors_of_a_tag_keep_clear_of_wires_and_texts() {
    use ecad_electrical::devices::text_place::free_anchors;
    use ecad_model::look::TextKind;
    let mut mcp = demo_mcp();
    let doc = doc_of(&mut mcp);
    let c = doc.components_tagged("-K01")[0];
    let (rep, page) = doc
        .representations_of(Subject::Device(c))
        .find(|(_, r)| ecad_electrical::devices::tags::rep_starter(&doc, r).is_some_and(|s| s.key == ecad_electrical::symbols::StarterKey::Coil))
        .map(|(id, r)| (id, r.page))
        .expect("-K01's coil");
    let free = free_anchors(&doc, rep, TextKind::Tag, None, &ecad_engine::styles::draw::LOOK);
    assert!(!free.is_empty(), "the coil's tag has somewhere to go");
    assert!(!free.contains(&Compass8::N) && !free.contains(&Compass8::S), "its wires leave the coil at the top and bottom: {free:?}");
    let wires: Vec<(Pt, Pt)> =
        doc.routes().values().filter(|r| r.page == page).flat_map(|r| r.points.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()).collect();
    for anchor in &free {
        mcp.with_session(|s, _| s.execute("textplace", &json!({"representation": rep, "anchor": anchor})).unwrap()).unwrap();
        let listed = mcp.with_session(|s, _| s.execute("pagetexts", &json!({"page": page})).unwrap()).unwrap();
        let rows: Vec<serde_json::Value> = listed["texts"].as_array().unwrap().iter().filter(|r| r["shown"] == json!(true)).cloned().collect();
        let tag = rows.iter().find(|r| r["kind"] == "tag" && r["representation"] == json!(rep)).expect("the tag");
        let b = bx(tag);
        for (p, q) in &wires {
            assert!(!crosses(*p, *q, b), "{anchor:?}: the tag {b:?} crosses the wire {p:?}–{q:?}");
        }
        let block = |r: &serde_json::Value| {
            r["representation"] == json!(rep) && ["tag", "description", "manufacturer_part_no"].contains(&r["kind"].as_str().unwrap_or_default())
        };
        for other in rows.iter().filter(|r| !block(r)) {
            let o = bx(other);
            let meet = b.0.x < o.1.x && o.0.x < b.1.x && b.0.y < o.1.y && o.0.y < b.1.y;
            assert!(!meet, "{anchor:?}: the tag {b:?} meets {}", other["value"]);
        }
    }
    // A label's free anchors are anchors around its point.
    let a1 = doc.connection_points_of(c).find(|(_, x)| x.label.as_ref().is_some_and(|l| l == "A1")).map(|(t, _)| t).unwrap();
    let key = doc.connection_points()[&a1].key.clone();
    let label = free_anchors(&doc, rep, TextKind::PointLabel, key.as_ref(), &ecad_engine::styles::draw::LOOK);
    assert!(label.len() < 8, "A1's wire leaves its point: {label:?}");
}
