//! Cable references across pages.
//!
//! Fixture R: page 1 renamed `Supply` holds K1 with connection points at (0,0), (0,5),
//! (0,10), wires W0, W5, W10 from there to x = 60, and cable -C01 slashed across them; page 2
//! `Field` holds K2 with connection points at (100,0), (100,5), (100,10).
//!
//! Every new or changed command (`addreference`, `cablegoto`, `cablereferences`,
//! `renamepage`, `movepage`) is driven through its **JSON form** (`Session::execute`) in a table,
//! checking the result and the transaction, or the absence of one, so the rows can move to the MCP
//! harness unchanged.
//!
//! Acceptance checks for cable references across pages: fixture R, the refusals, the JSON forms and
//! the existing-command table.
//!
//! Every step runs through the harness in `common`, which after each command asserts that replay
//! equals the live document, every open page drawing equals a fresh projection, the handle map is
//! one-to-one and no attached end is away from its terminal. So "the drawing shows the live text"
//! is checked on every page after every step, not only where a test reads it.
//!
//! The JSON forms are driven through `Session::execute`, so the rows can move to the MCP
//! harness unchanged.

use crate::common;
use crate::common::close_all;
use common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::Session;
use ecad_canvas::doc::Drawing;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::doc::color::Color as CColor;
use ecad_canvas::ext::MarkShape;
use ecad_canvas::geom::Vec2;
use ecad_electrical::references::cables::diagnostics;
use ecad_electrical::references::cables::markers_on_page;
use ecad_electrical::references::cables::plan_continue;
use ecad_engine::HandleMap;
use ecad_engine::Persistence;
use ecad_engine::pointer::hover::hover_lines;
use ecad_engine::pointer::marks::overlay_marks;
use ecad_engine::project_page;
use ecad_engine::{Mapped, ProjectHandle};
use ecad_model::connectivity::derive::{cable_references, nets};
use ecad_model::look::{Look, TextKind};
use ecad_model::{
    Cable, CableId, Color, ConnectionPointId, Core, Document, Form, Item, ItemId, ItemKind, Layer, LayerId, Op, Page, PageId, Primitive, Pt,
    Representation, RepresentationId, Style, Subject, WireId,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// `wire` point to point, a wire running between two connection points: a connection point at each
/// end that has none first ([`H::wire_pp`]).
fn wire_pp(h: &mut H, points: Value) -> Result<Value, String> {
    let p: Vec<(f64, f64)> = points.as_array().into_iter().flatten().filter_map(|q| Some((q[0].as_f64()?, q[1].as_f64()?))).collect();
    h.wire_pp(&p)
}

const SEED: u64 = 10_010;

struct R {
    h: H,
    supply: PageId,
    field: PageId,
    c1: CableId,
    w: [WireId; 3],
    k2: [ConnectionPointId; 3],
}

fn tag(h: &mut H, key: &str, id: &str, value: &str) {
    // A wire has no tag: it is named by its wire number.
    if key == "wire" {
        h.run("wirenumber", json!({"wire": id, "value": value})).unwrap();
    } else {
        h.run("setprop", json!({key: id, "key": "tag", "value": value})).unwrap();
    }
}

/// A drawn component from a closed outline typed at the command line, with three terminals.
fn component(h: &mut H, page: PageId, outline: &str, at: [(f64, f64); 3], name: &str) -> [ConnectionPointId; 3] {
    h.cmdline(outline);
    let lines = h.lines_on(page);
    let r = h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    let c = r["device"].as_str().unwrap().to_string();
    tag(h, "device", &c, name);
    at.map(|(x, y)| id(&h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap(), "connection_point"))
}

/// Fixture R up to (not including) `addreference`.
fn before_reference() -> R {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    let supply = h.first_page();
    h.run("renamepage", json!({"page": supply.hex(), "title": "Supply"})).unwrap();
    component(&mut h, supply, "line -10,-5 0,-5 0,15 -10,15 c", [(0.0, 0.0), (0.0, 5.0), (0.0, 10.0)], "K1");
    let mut w = Vec::new();
    // Loose lines leaving the page: no wire until each is continued through the cable's references
    // and lands on K2; until then a core is named by its line.
    for y in [0.0, 5.0, 10.0] {
        let v = h.run("wire", json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
        let line: ecad_model::RouteId = id(&v, "route");
        w.push(WireId::parse(&line.hex()).unwrap());
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap(), "cable");
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    let k2 = component(&mut h, field, "line 100,-5 110,-5 110,15 100,15 c", [(100.0, 0.0), (100.0, 5.0), (100.0, 10.0)], "K2");
    h.activate(supply);
    let _ = h.s.zoom_extents();
    R { h, supply, field, c1, w: [w[0], w[1], w[2]], k2 }
}

/// Fixture R with the reference on Supply and the continuation on Field (not yet connected).
fn continued() -> (R, Value) {
    let mut r = before_reference();
    r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    r.h.activate(r.field);
    let v = r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    (r, v)
}

/// Fixture R with the reference on Supply and C1's other reference end on Field at (20,5), with no wires drawn from it
/// ([`H::reference_end`]). For tests about the two ends' texts, flags and pages, not the wires.
fn paired() -> R {
    let mut r = before_reference();
    r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    let field = r.field;
    r.h.reference_end(r.c1, field, (20.0, 5.0));
    r
}

/// Fixture R complete: the continued wires connected to K2.
fn connected() -> R {
    let (mut r, v) = continued();
    // Each stub's free end onto K2.
    for (s, t) in v["routes"].as_array().cloned().unwrap_or_default().iter().zip(r.k2) {
        r.h.run("connect", json!({"route": s["route"], "end": s["free_end"], "connection_point": t.hex()})).unwrap();
    }
    // Now each core is a wire, from K1 to K2 across the pages: name them W0, W5, W10.
    let doc = r.h.doc();
    let wires: Vec<WireId> = doc.cables()[&r.c1].cores.iter().filter_map(|c| c.wire()).collect();
    for (i, (w, y)) in wires.iter().zip(["0", "5", "10"]).enumerate() {
        tag(&mut r.h, "wire", &w.hex(), &format!("W{y}"));
        r.w[i] = *w;
    }
    r
}

fn reference_on(h: &mut H, page: PageId) -> RepresentationId {
    let doc = h.doc();
    cable_references(&doc).into_iter().find(|x| x.page == page).expect("a reference on the page").reference
}

fn text_of(h: &mut H, page: PageId) -> String {
    let doc = h.doc();
    markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK).first().map(|m| m.text.clone()).unwrap_or_default()
}

fn last_ops(h: &mut H) -> Vec<Op> {
    h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default())
}

/// The page window's document, with `page` made the active page.
fn uid(h: &mut H, page: PageId) -> u64 {
    h.activate(page);
    h.p(|p| p.pages[&page].uid).expect("page open")
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    let _ = h.s.input(Input::Point(at));
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn log_since(h: &H, n: usize) -> String {
    h.s.log.get(n..).unwrap_or_default().join("\n")
}

/// The ops of a transaction with fresh IDs blanked, for comparing JSON and interactive forms.
fn shape(ops: &[Op]) -> Vec<String> {
    ops.iter()
        .map(|op| match op {
            Op::AddItem { item, .. } => format!("AddItem {:?}", item.kind),
            Op::LinkRepresentation { rep, .. } => format!("Link {:?} {} {:?}", rep.form, rep.role, rep.subject),
            other => other.name().to_string(),
        })
        .collect()
}

/// How many times drawing the first page works out the book order, with `cables` cables going on from it to a second page.
fn books_for_a_page_of(cables: u32) -> u64 {
    let mut h = H::new(SEED + 1);
    let supply = h.first_page();
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(supply);
    for i in 0..cables {
        let y = f64::from(i) * 20.0;
        for dy in [0.0, 5.0] {
            h.run("wire", json!({"points": [[0.0, y + dy], [60.0, y + dy]]})).unwrap();
        }
        let slash = json!({"from": [28, y - 3.0], "to": [32, y + 8.0], "tag": format!("C{}", i + 1)});
        let cable: CableId = id(&h.run("cableslash", slash).unwrap(), "cable");
        h.run("addreference", json!({"cable": cable.hex(), "direction": "to", "at": [65.0, y + 2.5]})).unwrap();
        h.reference_end(cable, field, (20.0, y + 2.5));
    }
    let doc = h.doc();
    assert_eq!(markers_on_page(&doc, supply, &ecad_engine::styles::draw::LOOK).len(), cables as usize);
    let before = ecad_model::document::book::books_built();
    project_page(&doc, supply, &Drawing::default(), &HandleMap::default(), None).unwrap();
    ecad_model::document::book::books_built() - before
}

/// The labels of a page's cable references share one book order, however many cables go on from it.
#[test]
fn a_page_works_out_the_book_order_once_for_all_its_cable_references() {
    assert_eq!(books_for_a_page_of(2), books_for_a_page_of(6));
}

// ---------------------------------------------------------------- continuing a cable

/// `addreference` is one transaction with its ops in order: the reference and its named points,
/// the stubs and the slash; the cable's ID, members, conductors and nets are unchanged.
#[test]
fn continuing_a_cable_adds_routes_of_the_same_conductors_in_one_transaction() {
    let mut r = before_reference();
    r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    r.h.activate(r.field);
    let before = r.h.doc();
    let head = r.h.head();
    let v = r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    assert_eq!(r.h.head(), head + 1, "one transaction");
    let ops = last_ops(&mut r.h);
    let names: Vec<&str> = ops.iter().map(Op::name).collect();
    // The reference here with a named point per core, the cores listing their points, Supply's
    // reference placing its points, Supply's lines landing on them, the stubs from the points here,
    // the slash.
    assert_eq!(
        names,
        [
            "AddItem",
            "LinkRepresentation",
            "ModifyCable",
            "ModifyRepresentation",
            "ModifyRoute",
            "ModifyRoute",
            "ModifyRoute",
            "AddRoute",
            "AddItem",
            "LinkRepresentation",
            "AddRoute",
            "AddItem",
            "LinkRepresentation",
            "AddRoute",
            "AddItem",
            "LinkRepresentation",
            "AddItem",
            "LinkRepresentation"
        ]
    );
    // The stubs are routes: their points, then the slash's line.
    let lines: Vec<(Pt, Pt)> = ops
        .iter()
        .filter_map(|op| match op {
            Op::AddRoute { route, .. } => route.end_points().map(|[a, b]| (a, b)),
            Op::AddItem { item: Item { kind: ItemKind::Primitive(Primitive::Line { a, b }), .. }, .. } => Some((*a, *b)),
            _ => None,
        })
        .collect();
    let p = Pt::new;
    assert_eq!(
        lines,
        vec![(p(20.0, 0.0), p(40.0, 0.0)), (p(20.0, 5.0), p(40.0, 5.0)), (p(20.0, 10.0), p(40.0, 10.0)), (p(27.5, -2.5), p(32.5, 12.5))]
    );
    let roles: Vec<(ecad_model::Role, Subject)> = ops
        .iter()
        .filter_map(|op| match op {
            Op::LinkRepresentation { rep, .. } => Some((rep.role, rep.subject)),
            _ => None,
        })
        .collect();
    let k = Subject::Cable(r.c1);
    // The stubs are new routes.
    let stub = |s: &Subject| if matches!(s, Subject::Route(_)) { Subject::Route(ecad_model::RouteId::from(0u128)) } else { *s };
    let roles: Vec<(ecad_model::Role, Subject)> = roles.iter().map(|(role, s)| (*role, stub(s))).collect();
    let any = Subject::Route(ecad_model::RouteId::from(0u128));
    use ecad_model::Role::{Reference, Route, Slash};
    assert_eq!(roles, vec![(Reference, k), (Route, any), (Route, any), (Route, any), (Slash, k)]);
    let after = r.h.doc();
    let positions = |d: &Document| d.cables()[&r.c1].cores.iter().map(|c| c.position).collect::<Vec<_>>();
    assert_eq!(positions(&after), positions(&before), "same cable, same cores where they were");
    assert!(after.cables()[&r.c1].cores.iter().all(|c| c.through.len() == 2), "each core has a point on each reference");
    assert_eq!(after.wires(), before.wires(), "no wire until a stub lands on a device point");
    assert_eq!(nets(&after), nets(&before), "nets unchanged");
    assert_eq!(v["text"], "1/F2");
    assert_eq!(v["partner"], json!(reference_on(&mut r.h, r.supply).hex()));
    let free: Vec<&str> = v["routes"].as_array().unwrap().iter().map(|x| x["free_end"].as_str().unwrap()).collect();
    assert_eq!(free, ["B", "B", "B"]);
    assert_eq!(v["skipped"], Value::Null, "every core goes on");
}

/// After connecting, each net is {K1 terminal i, Wi, K2 terminal i}: the same structure
/// as the circuit drawn on one page; `cablereferences` lists two partners with three wires each.
#[test]
fn a_cable_on_two_pages_gives_the_nets_of_one_page() {
    let mut r = connected();
    let doc = r.h.doc();
    let n = nets(&doc);
    let wired: Vec<_> = n.iter().filter(|x| !x.wires.is_empty()).collect();
    assert_eq!(wired.len(), 3);
    for net in wired {
        assert_eq!((net.wires.len(), net.connection_points.len()), (1, 2), "one wire between two terminals");
        assert!(net.connection_points.iter().any(|t| r.k2.contains(t)), "each net reaches K2");
    }
    let v = r.h.run("cablereferences", json!({})).unwrap();
    let list = v["references"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["partner"], list[1]["reference"]);
    assert_eq!(list[1]["partner"], list[0]["reference"]);
    assert!(list.iter().all(|x| x["wires_here"] == 3 && x["orphan"] == false));
}

// ---------------------------------------------------------------- reference texts

/// Each end shows the other's page and column, placed beyond it away from the wires; no
/// end mark where a continued wire leaves toward a reference.
#[test]
fn each_reference_shows_the_other_end_away_from_its_wires() {
    let mut r = connected();
    let doc = r.h.doc();
    let s = &markers_on_page(&doc, r.supply, &ecad_engine::styles::draw::LOOK)[0];
    assert_eq!((s.text.as_str(), s.text_at, s.right_aligned, s.orphan), ("2/F1", Pt::new(70.0, 5.0), false, false));
    let f = &markers_on_page(&doc, r.field, &ecad_engine::styles::draw::LOOK)[0];
    assert_eq!((f.text.as_str(), f.text_at, f.right_aligned), ("1/F2", Pt::new(15.0, 5.0), true));
    // The drawn text: one Text on ECAD-CABLES, mapped to its reference.
    for page in [r.supply, r.field] {
        // What the page shows once in front (only the page in front is redrawn on a change).
        r.h.activate(page);
        let rid = reference_on(&mut r.h, page);
        let h = r.h.p(|p| p.pages[&page].map.ref_text(rid)).expect("text drawn");
        assert_eq!(r.h.mapped(page, h), Some(Mapped::RefText(rid)));
        let e = r.h.pv(|p, pg| pg.entities_of(p, page)).into_iter().find(|e| e.handle == h).unwrap();
        assert_eq!(e.common.layer, "ECAD-CABLES");
        assert!(matches!(&e.kind, EntityKind::Text(t) if t.value == if page == r.supply { "2/F1" } else { "1/F2" }));
    }
    let ends = |h: &mut H, page: PageId, x: f64| {
        let u = uid(h, page);
        h.p(|p| overlay_marks(p, u)).into_iter().filter(|m| m.shape != MarkShape::Ring && (m.at.x - x).abs() < 1e-9).count()
    };
    assert_eq!(ends(&mut r.h, r.supply, 60.0), 0, "no end mark at the leaving ends on Supply");
    assert_eq!(ends(&mut r.h, r.field, 20.0), 0, "no end mark at the leaving ends on Field");
    assert_eq!(ends(&mut r.h, r.field, 100.0), 3, "dots at K2");
    let u = uid(&mut r.h, r.supply);
    let rings: Vec<_> = r.h.p(|p| overlay_marks(p, u)).into_iter().filter(|m| m.shape == MarkShape::Ring && m.stroke == 2.0).collect();
    assert_eq!(rings.len(), 1, "a bold ring at the reference's flag");
    assert!(clear_of_reference(&mut r.h, r.supply, rings[0].at), "{:?}", rings[0].at);
}

/// Whether a mark at `at` on `page` covers no character of the reference drawn there (2 mm, as large as it is at a zoom one
/// reads the page at).
fn clear_of_reference(h: &mut H, page: PageId, at: Vec2) -> bool {
    h.activate(page);
    let doc = h.doc();
    let (rep, _) = doc.representations_on(page).find(|(_, r)| ecad_electrical::references::cables::is_reference(r)).unwrap();
    let text = h.p(|p| p.pages[&page].map.ref_text(rep)).expect("its text");
    let d = h.s.doc().unwrap();
    let b = ecad_canvas::doc::extent_bounds(d, d.entity(text).unwrap());
    at.x < b.min.x - 2.0 || at.x > b.max.x + 2.0 || at.y < b.min.y - 2.0 || at.y > b.max.y + 2.0
}

/// Moving and renaming pages are one transaction each; the texts follow with none of
/// their own; moving the point changes the other end's column.
#[test]
fn texts_follow_page_moves_renames_and_point_moves_live() {
    let mut r = paired();
    let head = r.h.head();
    r.h.run("movepage", json!({"page": r.field.hex(), "index": 1})).unwrap();
    assert_eq!(r.h.head(), head + 1, "exactly the move");
    // Page numbers are stored: a move changes no number, so no text.
    assert_eq!(text_of(&mut r.h, r.supply), "2/F1");
    assert_eq!(text_of(&mut r.h, r.field), "1/F2");
    assert_eq!(r.h.head(), head + 1, "no transaction of the texts' own");
    r.h.run("renamepage", json!({"page": r.field.hex(), "title": "Field 2"})).unwrap();
    assert_eq!(r.h.head(), head + 2);
    let rid = reference_on(&mut r.h, r.supply);
    let u = uid(&mut r.h, r.supply);
    let point = r.h.doc().representations()[&rid].items[0];
    let hp = r.h.handle_of(r.supply, point);
    let lines = r.h.p(|p| hover_lines(p, u, hp)).unwrap();
    assert!(lines.iter().any(|l| l.contains("Other end: page 2 \"Field 2\"")), "{lines:?}");
    // Move Field's point to (90,5): Supply's text names column B.
    r.h.activate(r.field);
    let fid = reference_on(&mut r.h, r.field);
    let fpoint = r.h.doc().representations()[&fid].items[0];
    let fh = r.h.handle_of(r.field, fpoint);
    r.h.run("move", json!({"handles": [fh.hex()], "delta": [70, 0]})).unwrap();
    assert_eq!(text_of(&mut r.h, r.supply), "2/F2");
}

// ---------------------------------------------------------------- erasing an end

/// Erasing the whole Field drawing makes Supply's end an orphan (red, diagnostic, echo); Supply's
/// lines and the cable's cores stay, but the wires through Field's points go with Field's lines (a
/// wire runs only from device point to device point); undo restores the link with the same IDs.
#[test]
fn erasing_one_drawing_makes_the_other_end_an_orphan_and_undo_restores_it() {
    let mut r = connected();
    r.h.activate(r.field);
    let before = r.h.doc();
    let all: Vec<String> =
        r.h.pv(|p, pg| pg.entities_of(p, r.field))
            .iter()
            .map(|e| e.handle)
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|h| !matches!(r.h.mapped(r.field, *h), Some(Mapped::Marker(..))))
            .map(|h| h.hex())
            .collect();
    // Keep K2's outline: erase only what the continuation drew (stubs, slash, point, text).
    let doc = r.h.doc();
    let keep: Vec<String> = doc
        .representations()
        .values()
        .filter(|x| x.page == r.field && matches!(x.subject, Subject::Device(_)))
        .flat_map(|x| x.items.iter())
        .map(|i| r.h.handle_of(r.field, *i).hex())
        .collect();
    let erase: Vec<String> = all.into_iter().filter(|h| !keep.contains(h)).collect();
    let n = r.h.s.log.len();
    let head = r.h.head();
    r.h.run("erase", json!({ "handles": erase })).unwrap();
    assert_eq!(r.h.head(), head + 1, "one transaction");
    assert_eq!(text_of(&mut r.h, r.supply), "?");
    let doc = r.h.doc();
    assert!(markers_on_page(&doc, r.supply, &ecad_engine::styles::draw::LOOK)[0].orphan);
    // Red: the painted error disc and the text (ACI 1).
    // Only the active page is drawn: Supply shows the new text once it is active.
    r.h.activate(r.supply);
    let su = uid(&mut r.h, r.supply);
    assert!(r.h.p(|p| overlay_marks(p, su)).into_iter().all(|m| m.shape != MarkShape::Ring || m.stroke != 2.0), "no ring mark");
    let painted = r.h.p(|p| ecad_engine::cables::draw::painted_marks(p, su));
    let disc = painted.iter().find_map(|m| match m {
        ecad_engine::cables::draw::Painted::Error(at) => Some(Vec2::new(at.x, at.y)),
        _ => None,
    });
    assert!(clear_of_reference(&mut r.h, r.supply, disc.expect("an error disc")), "{painted:?}");
    let srid = reference_on(&mut r.h, r.supply);
    let th = r.h.p(|p| p.pages[&r.supply].map.ref_text(srid)).expect("text drawn");
    let te = r.h.pv(|p, pg| pg.entities_of(p, r.supply)).into_iter().find(|e| e.handle == th).unwrap();
    assert_eq!(te.common.color, CColor::Index(1));
    assert!(doc.wires().is_empty(), "no wire without Field's lines");
    let supply_lines: Vec<&ecad_model::Route> = before.routes().values().filter(|x| x.page == r.supply).collect();
    assert!(supply_lines.iter().all(|l| doc.routes().values().any(|x| x.points == l.points)), "Supply's lines stay");
    assert_eq!(doc.cables()[&r.c1].cores.len(), before.cables()[&r.c1].cores.len(), "the cable keeps its cores");
    assert!(log_since(&r.h, n).contains("Cable -C01's reference on page 1 now has no other end."), "{}", log_since(&r.h, n));
    assert_eq!(ecad_electrical::references::cables::diagnostics(&doc), vec!["Orphan: cable -C01 on page 1 (?)".to_string()]);
    let snap = r.h.project.snapshot(&mut r.h.s, None).unwrap();
    assert_eq!(snap["checks"]["orphan_references"].as_array().map(Vec::len), Some(1));
    r.h.cmdline("u");
    assert_eq!(r.h.doc(), before, "undo restores the same IDs");
    assert_eq!(text_of(&mut r.h, r.supply), "2/F1");
}

/// Erasing only the reference text erases its reference; moving it is refused.
#[test]
fn the_text_is_derived_erasing_it_erases_the_reference_and_moving_it_is_refused() {
    let mut r = paired();
    r.h.activate(r.supply);
    let rid = reference_on(&mut r.h, r.supply);
    let text = r.h.p(|p| p.pages[&r.supply].map.ref_text(rid)).unwrap();
    let head = r.h.head();
    let e = r.h.run("move", json!({"handles": [text.hex()], "delta": [5, 0]}));
    assert_eq!(e, Err("The reference text is derived; move the reference point instead.".to_string()));
    assert_eq!(r.h.head(), head, "moving the text records nothing");
    r.h.run("erase", json!({"handles": [text.hex()]})).unwrap();
    assert_eq!(r.h.head(), head + 1);
    let doc = r.h.doc();
    assert!(!doc.representations().contains_key(&rid), "the reference is gone");
    assert_eq!(text_of(&mut r.h, r.field), "?", "the other end is an orphan");
}

// ---------------------------------------------------------------- save and reopen

/// Save, reopen and replay give the same cable, drawings and references.
#[test]
fn save_reopen_and_replay_keep_cable_drawings_and_references() {
    let mut r = connected();
    r.h.write().unwrap();
    let doc = r.h.doc();
    let references = r.h.run("cablereferences", json!({})).unwrap();
    let medium = r.h.p(|p| p.storage.store.bytes());
    let mut s = Session::empty();
    let project = ProjectHandle::open_from(&mut s, "R", medium, SEED).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    assert_eq!(h.doc(), doc);
    assert!(h.p(|p| p.ledger.replay_matches().unwrap()));
    assert_eq!(h.run("cablereferences", json!({})).unwrap(), references);
    h.check();
}

// ---------------------------------------------------------------- hover and go to

/// The hover lens names the other end and its terminals; `cablegoto` opens it centred
/// with its point selected, and back; an orphan is refused.
#[test]
fn hover_previews_the_target_and_cablegoto_jumps_there_and_back() {
    let mut r = connected();
    r.h.activate(r.supply);
    let rid = reference_on(&mut r.h, r.supply);
    let u = uid(&mut r.h, r.supply);
    let text = r.h.p(|p| p.pages[&r.supply].map.ref_text(rid)).unwrap();
    let lines = r.h.p(|p| hover_lines(p, u, text)).unwrap();
    assert_eq!(lines[0], "Cable reference  2/F1");
    assert!(lines.iter().any(|l| *l == "Other end: page 2 \"Field\", column 1, row F, 3 wires"), "{lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains("-> -K02:")).count(), 3, "{lines:?}");
    let v = r.h.run("cablegoto", json!({"reference": rid.hex()})).unwrap();
    let fid = reference_on(&mut r.h, r.field);
    assert_eq!(v["reference"], json!(fid.hex()));
    assert_eq!(v["page"], json!(r.field.hex()));
    assert_eq!(v["message"], "Page 2 \"Field\", at the other end of cable -C01 (2/F1).");
    let want = uid(&mut r.h, r.field);
    assert_eq!(r.h.s.state().unwrap().uid, want, "Field is current");
    let point = r.h.doc().representations()[&fid].items[0];
    assert_eq!(r.h.s.selection(), vec![r.h.handle_of(r.field, point)]);
    let c = r.h.s.state().unwrap().view().center;
    assert!((c.x - 20.0).abs() < 1e-9 && (c.y - 5.0).abs() < 1e-9, "centred on the other end");
    // And back, by the interactive form's step 0 (the selected point).
    r.h.s.start("cablegoto").unwrap();
    let want = uid(&mut r.h, r.supply);
    assert_eq!(r.h.s.state().unwrap().uid, want, "jumped back");
}

// ---------------------------------------------------------------- forms, refusals and hostile input

/// The interactive forms commit exactly the JSON forms' transactions (apart from IDs).
#[test]
fn interactive_forms_record_the_json_forms_transactions() {
    // JSON forms.
    let (mut j, _) = continued();
    let json_continue = shape(&last_ops(&mut j.h));
    let json_ref = {
        let mut r = before_reference();
        r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
        shape(&last_ops(&mut r.h))
    };
    // One end by hand: click the slash, To, click 65,5.
    let mut r = before_reference();
    r.h.s.start("addreference").unwrap();
    assert_eq!(prompt(&r.h), "Click a wire, a cable or a free place, or type a cable or a name or [OneEnd/List]:");
    r.h.s.cmdline("OneEnd").unwrap();
    click(&mut r.h, 30.0, 7.5);
    assert_eq!(prompt(&r.h), "Does it leave here (To) or arrive here (From)? [To/From/Undo] <To>:");
    r.h.s.cmdline("to").unwrap();
    assert_eq!(prompt(&r.h), "Specify reference point or [Undo]:", "no end waits, so no link is asked for");
    click(&mut r.h, 65.0, 5.0);
    assert!(r.h.s.running.is_none(), "the command ends");
    assert_eq!(shape(&last_ops(&mut r.h)), json_ref);
    // On Field: Enter takes the end of C1 that waits, click 20,5, click 40,5.
    r.h.activate(r.field);
    let _ = r.h.s.zoom_extents();
    r.h.s.start("addreference").unwrap();
    assert_eq!(prompt(&r.h), "Click a wire, a cable or a free place, or type a cable or a name or [-C01/TwoEnds/List] <-C01>:");
    // The cable by its tag: it can only arrive on a page it is not drawn on, and its ends that wait are offered.
    r.h.s.cmdline("-C01").unwrap();
    assert_eq!(prompt(&r.h), "Does it leave here (To) or arrive here (From)? [From/Undo] <From>:", "To is off: the cable is not on this page");
    let off = r.h.s.current_prompt().unwrap().off;
    assert!(matches!(off.as_slice(), [(word, why)] if word == "To" && why.contains("has no wires drawn on this page")), "{off:?}");
    let n = r.h.s.log.len();
    let _ = r.h.s.input(Input::Keyword("To".into()));
    assert!(log_since(&r.h, n).contains("has no wires drawn on this page"), "asked for all the same, it is refused with the same words");
    assert!(prompt(&r.h).starts_with("Does it leave here"), "{}", prompt(&r.h));
    r.h.s.cmdline("f").unwrap();
    let asked = r.h.s.current_prompt().unwrap();
    assert_eq!(asked.message, "Which end is it linked to?");
    assert_eq!(asked.choices, ["2/F1  page 1 \"Supply\"".replace("2/F1", "1/F2"), "None yet".into()]);
    r.h.s.cancel();
    r.h.s.start("addreference").unwrap();
    r.h.s.input(Input::Enter).unwrap();
    assert_eq!(prompt(&r.h), "Specify reference point or [Undo]:");
    click(&mut r.h, 20.0, 5.0);
    assert_eq!(prompt(&r.h), "Specify direction and length of the wires or [Undo]:");
    r.h.s.cursor = Vec2::new(40.0, 5.0);
    let shown = r.h.s.preview(Vec2::new(40.0, 5.0));
    assert_eq!(shown.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).count(), 4, "three stubs and the slash");
    assert!(r.h.s.says(Vec2::new(40.0, 5.0)).is_some_and(|w| w.text == "-> 3 wires continue"));
    click(&mut r.h, 40.0, 5.0);
    assert!(r.h.s.running.is_none());
    assert_eq!(shape(&last_ops(&mut r.h)), json_continue);
}

/// Every refusal of `addreference`, each with its words and the head unchanged.
#[test]
fn refusals_say_why_and_change_nothing() {
    let (mut r, _) = continued();
    let c1 = r.c1.hex();
    let third: PageId = id(&r.h.run("newpage", json!({"title": "Third"})).unwrap(), "page");
    r.h.activate(r.supply);
    // A cable with no wires on Third, and one with no reference: W-new on Supply.
    let lone: WireId = id(&wire_pp(&mut r.h, json!([[0, 40], [60, 40]])).unwrap(), "wire");
    let c2: CableId = id(&r.h.run("cableadd", json!({"wires": [lone.hex()], "tag": "C2"})).unwrap(), "cable");
    let cases: Vec<(PageId, &str, Value, &str)> = vec![
        (third, "addreference", json!({"cable": c1, "direction": "to", "at": [0, 0]}), "Cable -C01 has no wires drawn on this page"),
        (
            third,
            "addreference",
            json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0], "toward": [10, 0]}),
            "Cable -C01 already goes on to another page from each of its references",
        ),
        (
            third,
            "addreference",
            json!({"cable": c2.hex(), "direction": "to", "at": [0, 0]}),
            "Cable -C02 has no wires drawn on this page; draw or continue it here first.",
        ),
        (
            third,
            "addreference",
            json!({"cable": c2.hex(), "direction": "from", "link": "auto", "at": [0, 0], "toward": [10, 0]}),
            "Cable -C02 has no reference to continue from. To show it on other wires here, slash them with its tag; to carry its loose lines on, add a To reference on its page first.",
        ),
    ];
    for (page, cmd, params, want) in cases {
        r.h.activate(page);
        let head = r.h.head();
        let e = r.h.run(cmd, params.clone()).unwrap_err();
        assert!(e.contains(want), "{cmd} {params}: {e}");
        assert_eq!(r.h.head(), head, "{cmd}: nothing recorded");
    }
    // Continuing on the reference's own page is refused.
    let mut f = before_reference();
    f.h.run("addreference", json!({"cable": f.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    let head = f.h.head();
    let e = f.h.run("addreference", json!({"cable": f.c1.hex(), "direction": "from", "link": "auto", "at": [80, 5], "toward": [90, 5]})).unwrap_err();
    assert!(e.contains("Cable -C01 is already drawn on this page; continue it on another page."), "{e}");
    assert_eq!(f.h.head(), head);
}

/// A cable that runs over three pages: on the middle page its cores arrive at one reference and leave at another, and
/// each reference shows the one its own cores go on to, so a wire is followed page by page.
#[test]
fn a_cable_goes_on_over_a_third_page() {
    let (mut r, _) = continued();
    let c1 = r.c1.hex();
    let far: PageId = id(&r.h.run("newpage", json!({"title": "Far"})).unwrap(), "page");
    let k3 = component(&mut r.h, far, "line 100,-5 110,-5 110,15 100,15 c", [(100.0, 0.0), (100.0, 5.0), (100.0, 10.0)], "K3");
    r.h.activate(r.field);
    let out = r.h.run("addreference", json!({"cable": c1, "direction": "to", "at": [45, 5]})).unwrap();
    assert_eq!(out["orphan"], json!(true), "it waits for its own other end, though the cable has others: {out}");
    r.h.activate(far);
    let v = r.h.run("addreference", json!({"cable": c1, "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    let routes = v["routes"].as_array().cloned().unwrap_or_default();
    assert_eq!(routes.len(), 3, "every core goes on: {v}");
    for (s, t) in routes.iter().zip(k3) {
        r.h.run("connect", json!({"route": s["route"], "end": s["free_end"], "connection_point": t.hex()})).unwrap();
    }
    let doc = r.h.doc();
    let references = cable_references(&doc);
    assert_eq!(references.len(), 4);
    let on = |p: PageId| references.iter().filter(|x| x.page == p).collect::<Vec<_>>();
    let (first, last) = (on(r.supply)[0], on(far)[0]);
    let [arrives, leaves] = on(r.field)[..] else { panic!("two references on Field") };
    let ends = |x: &ecad_model::connectivity::derive::CableReference| x.partners.clone();
    assert_eq!(ends(first), vec![arrives.reference]);
    assert_eq!(ends(arrives), vec![first.reference]);
    assert_eq!(ends(leaves), vec![last.reference]);
    assert_eq!(ends(last), vec![leaves.reference]);
    assert_eq!((first.text.as_str(), leaves.text.as_str()), (arrives.locator().as_str(), last.locator().as_str()));
    // Each core is one wire from K1 to K3.
    let wires: Vec<WireId> = doc.cables()[&r.c1].cores.iter().filter_map(|c| c.wire()).collect();
    assert_eq!(wires.len(), 3, "{:?}", doc.cables()[&r.c1].cores);
    assert!(wires.iter().zip(k3).all(|(w, t)| doc.wires()[w].ends.contains(&t)), "each wire ends on K3");
    // Erasing the last end leaves the others as they are.
    let item = last.item.unwrap();
    let handle = r.h.handle_of(far, item);
    r.h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    let after = cable_references(&r.h.doc());
    let state: Vec<bool> = after.iter().map(|x| x.orphan).collect();
    assert_eq!(state, [false, false, true], "only the end that led there has no other end: {after:?}");
    let doc = r.h.doc();
    let rows = ecad_electrical::checks::cables::reference_checks(&doc, r.c1);
    assert_eq!(rows.iter().map(|c| c.page).collect::<Vec<_>>(), [Some(r.field)], "Checks lists that end alone");
    // It can go on to another page instead.
    let other: PageId = id(&r.h.run("newpage", json!({"title": "Other"})).unwrap(), "page");
    r.h.activate(other);
    let v = r.h.run("addreference", json!({"cable": c1, "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    assert_eq!(v["routes"].as_array().map(Vec::len), Some(3), "{v}");
    assert!(cable_references(&r.h.doc()).iter().all(|x| !x.orphan), "every end has its other end again");
}

/// A cable whose cores leave one page for two others: two references on the page, each with its own cores and its own
/// other end.
#[test]
fn a_cable_leaves_one_page_for_two_others() {
    let mut r = before_reference();
    let c1 = r.c1.hex();
    let far: PageId = id(&r.h.run("newpage", json!({"title": "Far"})).unwrap(), "page");
    r.h.activate(r.supply);
    for at in [[65, 0], [65, 10]] {
        r.h.run("addreference", json!({"cable": c1, "direction": "to", "at": at})).unwrap();
    }
    let waiting = cable_references(&r.h.doc());
    assert!(waiting.len() == 2 && waiting.iter().all(|x| x.orphan), "neither is the other's end: {waiting:?}");
    let low = waiting.iter().find(|x| x.at.unwrap().y < 5.0).unwrap().reference;
    let high = waiting.iter().find(|x| x.at.unwrap().y > 5.0).unwrap().reference;
    r.h.activate(r.field);
    let a =
        r.h.run(
            "addreference",
            json!({"cable": c1, "link": low.hex(), "members": [r.w[0].hex()], "direction": "from", "at": [20, 0], "toward": [40, 0]}),
        )
        .unwrap();
    r.h.activate(far);
    let b =
        r.h.run(
            "addreference",
            json!({"cable": c1, "link": high.hex(), "members": [r.w[2].hex()], "direction": "from", "at": [20, 5], "toward": [40, 5]}),
        )
        .unwrap();
    let references = cable_references(&r.h.doc());
    let of = |k: RepresentationId| references.iter().find(|x| x.reference == k).unwrap();
    assert_eq!(of(low).partners, vec![id::<RepresentationId>(&a, "reference")]);
    assert_eq!(of(high).partners, vec![id::<RepresentationId>(&b, "reference")]);
    assert_eq!((of(low).wires_here, of(high).wires_here), (1, 1), "each counts its own cores");
}

/// The JSON forms of every new or changed command, as an agent drives them:
/// result or refusal, and whether a transaction was recorded.
#[test]
fn json_forms_of_the_reference_and_page_commands() {
    let mut r = before_reference();
    let c1 = r.c1.hex();
    let (supply, field) = (r.supply.hex(), r.field.hex());
    // (page, command, params, Ok: substring of the result | Err: substring of the refusal, transactions added)
    type Row<'a> = (PageId, &'a str, Value, Result<&'a str, &'a str>, u64);
    let rows: Vec<Row<'_>> = vec![
        (r.supply, "cablereferences", json!({}), Ok(r#"{"references":[]}"#), 0),
        (r.supply, "addreference", json!({"cable": c1, "direction": "to", "at": [65, 5]}), Ok(r#""orphan":true"#), 1),
        (r.supply, "cablereferences", json!({"cable": c1}), Ok(r#""text":"?""#), 0),
        (r.supply, "cablegoto", json!({"reference": "<Supply's reference>"}), Err("this reference has no other end"), 0),
        (
            r.field,
            "addreference",
            json!({"cable": c1, "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]}),
            Ok(r#""text":"1/F2""#),
            1,
        ),
        (r.field, "cablereferences", json!({}), Ok(r#""text":"2/F1""#), 0),
        (r.field, "cablegoto", json!({"reference": "00000000000000000000000000000000"}), Err("No such reference."), 0),
        (r.field, "renamepage", json!({"page": supply, "title": "  Supply  "}), Ok(r#""changed":false"#), 0),
        (r.field, "renamepage", json!({"page": supply, "title": "Source"}), Ok(r#""changed":true"#), 1),
        (r.field, "movepage", json!({"page": field, "index": 2}), Ok(r#""changed":false"#), 0),
        (r.field, "movepage", json!({"page": field, "index": 1}), Ok(r#""index":1"#), 1),
        // Page numbers are stored: the move changes no text.
        (r.field, "cablereferences", json!({"cable": c1}), Ok(r#""text":"2/F1""#), 0),
    ];
    for (page, cmd, mut params, want, added) in rows {
        // IDs made by an earlier row are filled in when the row runs.
        if params["reference"] == "<Supply's reference>" {
            params["reference"] = Value::String(reference_hex(&mut r.h, r.supply));
        }
        r.h.activate(page);
        let head = r.h.head();
        let got = r.h.run(cmd, params.clone());
        match (&got, want) {
            (Ok(v), Ok(part)) => assert!(v.to_string().contains(part), "{cmd} {params}: {v}"),
            (Err(e), Err(part)) => assert!(e.contains(part), "{cmd} {params}: {e}"),
            _ => panic!("{cmd} {params}: got {got:?}, wanted {want:?}"),
        }
        assert_eq!(r.h.head(), head + added, "{cmd} {params}: transactions");
    }
    // cablegoto from Field reaches Supply (still page 1, now "Source").
    let rid = reference_hex(&mut r.h, r.field);
    let v = r.h.run("cablegoto", json!({"reference": rid})).unwrap();
    assert_eq!(v["message"], "Page 1 \"Source\", at the other end of cable -C01 (1/F2).");
}

fn reference_hex(h: &mut H, page: PageId) -> String {
    reference_on(h, page).hex()
}

/// Hostile input never panics; each refusal is in words and records nothing.
#[test]
fn hostile_input_is_refused_in_words() {
    let (mut r, _) = continued();
    r.h.activate(r.supply);
    let c1 = r.c1.hex();
    let page = r.supply.hex();
    let w0 = r.w[0].hex();
    let many: Vec<String> = (0..10_001).map(|i| format!("{i:032x}")).collect();
    let rows: Vec<(&str, Value, &str)> = vec![
        ("addreference", json!({"direction": "from", "at": [0, 0], "toward": [1, 0]}), "are of a cable's reference"),
        ("addreference", json!({"direction": "to", "at": [0, 0], "description": "two\nlines"}), "A description is one line"),
        ("addreference", json!({"direction": "to", "at": [0, 0], "link": "00000000000000000000000000000001"}), "No such reference"),
        (
            "addreference",
            json!({"direction": "to", "at": [0, 0], "other": {"at": [5, 0]}, "link": "00000000000000000000000000000001"}),
            "leave out `link`",
        ),
        ("addreference", json!({"direction": "to", "at": [0, 0], "page": "00000000000000000000000000000001"}), "page view not found"),
        ("addreference", json!({"cable": c1, "at": [0, 0]}), "`direction` (one of \"to\", \"from\") is required"),
        ("addreference", json!({"cable": c1, "name": "24V", "direction": "to", "at": [0, 0]}), "are of a wire's reference"),
        ("addreference", json!({"name": "24V", "link": "auto", "direction": "to", "at": [0, 0]}), "are of a cable's reference"),
        ("addreference", json!({"cable": "zz", "direction": "to", "at": [0, 0]}), "No cable \"zz\""),
        ("addreference", json!({"cable": "00000000000000000000000000000001", "direction": "to", "at": [0, 0]}), "No such cable."),
        ("addreference", json!({"cable": c1, "direction": "to"}), "`at` (point [x, y]) is required"),
        ("addreference", json!({"cable": c1, "direction": "to", "at": [f64::NAN, 0]}), "`at` must be a point [x, y]"),
        ("addreference", json!({"cable": c1, "direction": "to", "at": [1e13, 0]}), "is not a finite [x,y] point"),
        ("addreference", json!({"cable": c1, "direction": "to", "at": "x"}), "`at` must be a point [x, y]"),
        ("addreference", json!({"cable": c1, "direction": "from", "at": [0, 0], "toward": [1, 0]}), "it needs `direction` `from` and a `link`"),
        ("addreference", json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0]}), "is waiting for its other end"),
        ("addreference", json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0], "toward": [0, 0]}), "`toward` must differ from `at`"),
        (
            "addreference",
            json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0], "toward": [1, 0], "members": "x"}),
            "`members` must be a list of wire number or hex ids, or null",
        ),
        (
            "addreference",
            json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0], "toward": [1, 0], "members": [1]}),
            "`members` must be a list of wire number or hex ids, or null",
        ),
        (
            "addreference",
            json!({"cable": c1, "direction": "from", "link": "auto", "at": [0, 0], "toward": [1, 0], "members": many}),
            "`members` lists more than 10000 wires",
        ),
        ("cablegoto", json!({}), "`reference` (hex id) is required"),
        ("cablegoto", json!({"reference": w0}), "No such reference."),
        ("cablereferences", json!({"cable": "nope"}), "No cable \"nope\""),
        ("cablereferences", json!({"cable": "00000000000000000000000000000001"}), "No such cable."),
        ("renamepage", json!({"page": page, "title": ""}), "A page's description (`title`) is 1 to 200 characters on one line"),
        ("renamepage", json!({"page": page, "title": "   "}), "A page's description (`title`) is 1 to 200 characters on one line"),
        ("renamepage", json!({"page": page, "title": "x".repeat(10_000)}), "A page's description (`title`) is 1 to 200 characters on one line"),
        ("renamepage", json!({"page": page, "title": "a\u{7}b"}), "A page's description (`title`) is 1 to 200 characters on one line"),
        ("renamepage", json!({"page": page, "title": 5}), "`title` must be text"),
        ("renamepage", json!({"page": "00000000000000000000000000000001", "title": "x"}), "No such page."),
        ("renamepage", json!({"title": "x"}), "`page` (hex id) is required"),
        ("movepage", json!({"page": page, "index": 0}), "`index` must be a whole number from 1 to 2"),
        ("movepage", json!({"page": page, "index": -1}), "`index` must be a whole number, or null"),
        ("movepage", json!({"page": page, "index": 1e20}), "`index` must be a whole number, or null"),
        ("movepage", json!({"page": page, "index": "x"}), "`index` must be a whole number, or null"),
        ("movepage", json!({"page": page, "index": 1.5}), "`index` must be a whole number, or null"),
        ("movepage", json!({"page": page}), "`index` must be a whole number from 1 to 2"),
        ("movepage", json!({"page": "00000000000000000000000000000001", "index": 1}), "No such page."),
    ];
    for (cmd, params, want) in rows {
        let head = r.h.head();
        let e = r.h.run(cmd, params.clone()).unwrap_err();
        assert!(e.contains(want), "{cmd} {params}: {e}");
        assert_eq!(r.h.head(), head, "{cmd}: nothing recorded");
    }
    // `members` naming a non-member, or a member twice (on a fresh continuation page).
    let mut f = before_reference();
    f.h.run("addreference", json!({"cable": f.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    f.h.activate(f.field);
    for (members, want) in [(json!([f.c1.hex()]), "is not a member of cable"), (json!([f.w[0].hex(), f.w[0].hex()]), "is listed twice")] {
        let e =
            f.h.run(
                "addreference",
                json!({"cable": f.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5], "members": members}),
            )
            .unwrap_err();
        assert!(e.contains(want), "{e}");
    }
    // `members` restricts and orders the continuation.
    let v =
        f.h.run(
            "addreference",
            json!({"cable": f.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5], "members": [f.w[2].hex()]}),
        )
        .unwrap();
    assert_eq!(v["routes"].as_array().map(Vec::len), Some(1));
}

/// Hand-built documents (as a file could hold): four references of one cable on a page, one whose point is not finite, and
/// more than a cable may have on another page are derived without panicking (`+N`, `?`).
#[test]
fn hostile_documents_derive_without_panicking() {
    let page: PageId = PageId::from(1);
    let layer: LayerId = LayerId::from(2);
    let cable: CableId = CableId::from(3);
    let mut doc = Document::default();
    doc.edit_parts(|parts| {
        parts.pages.insert(page, Page::titled("1").unwrap());
        parts.page_order.push(page);
        parts.layers.insert(layer, Layer { name: "0".parse().unwrap() });
        parts.cables.insert(cable, Cable::default());
    });
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    doc.edit_parts(|parts| {
        let more = PageId::from(4);
        parts.pages.insert(more, Page::titled("2").unwrap());
        parts.page_order.push(more);
        let here = [0.0, 50.0, 100.0, 150.0, f64::NAN].into_iter().map(|x| (page, x));
        for (i, (page, x)) in here.chain((0..70).map(|x| (more, f64::from(x)))).enumerate() {
            let item = ItemId::from(1_000 + i as u128);
            parts.items.insert(item, Item::new(page, style.clone(), ItemKind::Primitive(Primitive::Point { at: Pt::new(x, 0.0) })));
            parts.representations.insert(
                RepresentationId::from(200 + i as u128),
                Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Cable(cable),
                    page,
                    // Those on the other page are linked to the first one here.
                    form: Form::CableEnd {
                        direction: ecad_model::objects::aid::ReferenceDirection::From,
                        link: (i >= 5).then(|| RepresentationId::from(200)),
                    },
                    role: ecad_model::Role::Reference,
                    items: vec![item],
                    connection_points: Default::default(),
                    locked: false,
                },
            );
        }
    });
    // As a file's document on open: the maps were set directly, so the index is built (a page's
    // markers read the page index).
    let references = cable_references(&doc);
    assert_eq!(references.len(), 75);
    assert!(references[0].text.ends_with(", +67"), "the other page's, three by name: {}", references[0].text);
    let lost = references.iter().find(|r| r.at.is_none()).unwrap();
    assert_eq!(lost.locator(), "?");
    assert!(markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK).len() == 4, "an end that cannot be located is not drawn");
    let lines = ecad_electrical::references::cables::diagnostics(&doc);
    assert!(lines.iter().any(|l| l.contains("has 75 references; at most 64 are supported.")), "{lines:?}");
    let snap_references = ecad_electrical::references::cables::over_referenced(&references);
    assert_eq!(snap_references, vec![cable]);

    // A reference on a page that is in no page order (only from a hostile file): it and its
    // partners read `?` for it, and nothing panics.
    let lost_page = PageId::from(9);
    let mut two = Document::default();
    two.edit_parts(|parts| {
        parts.pages.insert(page, Page::titled("1").unwrap());
    });
    two.edit_parts(|parts| {
        parts.pages.insert(lost_page, Page::titled("lost").unwrap());
    });
    two.edit_parts(|parts| {
        parts.page_order.push(page);
    });
    two.edit_parts(|parts| {
        parts.layers.insert(layer, Layer { name: "0".parse().unwrap() });
    });
    two.edit_parts(|parts| {
        parts.cables.insert(cable, Cable::default());
    });
    two.edit_parts(|parts| {
        for (i, pg) in [page, lost_page].into_iter().enumerate() {
            let item = ItemId::from(300 + i as u128);
            parts.items.insert(item, Item::new(pg, style.clone(), ItemKind::Primitive(Primitive::Point { at: Pt::new(10.0, 0.0) })));
            parts.representations.insert(
                RepresentationId::from(400 + i as u128),
                Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Cable(cable),
                    page: pg,
                    form: Form::CableEnd {
                        direction: ecad_model::objects::aid::ReferenceDirection::From,
                        link: (i == 1).then(|| RepresentationId::from(400)),
                    },
                    role: ecad_model::Role::Reference,
                    items: vec![item],
                    connection_points: Default::default(),
                    locked: false,
                },
            );
        }
    });
    let references = cable_references(&two);
    let on_lost = references.iter().find(|r| r.page == lost_page).unwrap();
    assert_eq!((on_lost.position, on_lost.locator()), (None, "?".to_string()));
    let on_page = references.iter().find(|r| r.page == page).unwrap();
    assert_eq!(on_page.text, "?", "a partner that cannot be located reads ?");
    assert!(!on_page.orphan, "it still has another end");
    assert_eq!(markers_on_page(&two, lost_page, &ecad_engine::styles::draw::LOOK).len(), 1);
    let _ = ecad_electrical::references::cables::diagnostics(&two);
    let _ = ecad_electrical::references::cables::hover_lines(&two, on_lost.reference);
}

/// Never-crash: a hostile file with 20 000 references of one cable derives in bounded time
/// and memory: each reference keeps at most three partner IDs and a count, and the text ends `+N`.
#[test]
#[ignore = "slow: 20,000 references of one cable"]
fn twenty_thousand_references_of_one_cable_stay_bounded_and_fast() {
    let page: PageId = PageId::from(1);
    let layer: LayerId = LayerId::from(2);
    let cable: CableId = CableId::from(3);
    let mut doc = Document::default();
    doc.edit_parts(|parts| {
        parts.pages.insert(page, Page::titled("1").unwrap());
        parts.page_order.push(page);
        parts.pages.insert(PageId::from(4), Page::titled("2").unwrap());
        parts.page_order.push(PageId::from(4));
        parts.layers.insert(layer, Layer { name: "0".parse().unwrap() });
        parts.cables.insert(cable, Cable::default());
    });
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let n: usize = 20_000;
    let fill = |doc: &mut Document, n: usize| {
        doc.edit_parts(|parts| {
            let first_there = n / 2;
            for i in 0..n {
                // Half on each of two pages, so the first reference has every one of the other page's as its other ends.
                let page = if i < n / 2 { page } else { PageId::from(4) };
                let item = ItemId::from(1_000_000 + i as u128);
                parts.items.insert(item, Item::new(page, style.clone(), ItemKind::Primitive(Primitive::Point { at: Pt::new(i as f64, 0.0) })));
                parts.representations.insert(
                    RepresentationId::from(2_000_000 + i as u128),
                    Representation {
                        texts: Default::default(),
                        description: None,
                        subject: Subject::Cable(cable),
                        page,
                        // Every one on the second page is linked to the first one here.
                        form: Form::CableEnd {
                            direction: ecad_model::objects::aid::ReferenceDirection::From,
                            link: (i >= first_there).then(|| RepresentationId::from(2_000_000)),
                        },
                        role: ecad_model::Role::Reference,
                        items: vec![item],
                        connection_points: Default::default(),
                        locked: false,
                    },
                );
            }
        })
    };
    fill(&mut doc, n);
    let started = std::time::Instant::now();
    let references = cable_references(&doc);
    let took = started.elapsed();
    assert_eq!(references.len(), n);
    let kept: usize = references.iter().map(|r| r.partners.len()).sum();
    assert!(kept <= 3 * n, "{kept} partner IDs kept for {n} references");
    assert_eq!((references[0].partner_count, references[0].partners.len()), (n / 2, 3));
    assert!(references[0].text.ends_with(&format!("+{}", n / 2 - 3)), "{}", references[0].text);
    assert!(took < std::time::Duration::from_secs(10), "one derivation took {took:?}");
    let _ = ecad_electrical::references::cables::diagnostics(&doc);
    // The references' leaving ends are folded into the cable's drawing (`quiet`). Drawing is
    // quadratic in the references of one cable once the page index exists (a loaded file always
    // has it), so it runs on a smaller document.
    let mut small = doc.clone();
    small.edit_parts(|parts| {
        parts.items.clear();
        parts.representations.clear();
    });
    fill(&mut small, 200);
    let _ = ecad_engine::cables::views::drawings_on_page(&small, page, &Default::default(), 1e-6);
}

/// The per-page movement rule with named points: each page's line lands on the core's point on
/// that page's reference, so moving the stub on the continuation page never touches the line on
/// the first page, which stays on its point there. The stub's own end leaves Field's point when
/// moved away and lands on it again when moved back.
#[test]
fn moving_a_stub_never_detaches_the_end_connected_on_the_other_page() {
    let (mut r, v) = continued();
    r.h.activate(r.field);
    let before = r.h.doc();
    let s = &v["routes"][1];
    let stub: ecad_model::RouteId = id(s, "route");
    let core = before.cables()[&r.c1].cores[s["core"].as_u64().unwrap() as usize - 1].clone();
    let line = core.route().expect("the core's line on Supply");
    assert_eq!(before.routes()[&line].ends[1], ecad_model::RouteEnd::Point(core.through[0]), "Supply's line on its point");
    assert_eq!(before.routes()[&stub].ends[0], ecad_model::RouteEnd::Point(core.through[1]), "the stub from Field's point");
    let h5 = r.h.line_handle(r.field, stub);
    // Away from everything: the stub's end leaves Field's point; Supply's line stays on its own.
    r.h.run("move", json!({"handles": [h5.hex()], "delta": [0, 50]})).unwrap();
    let doc = r.h.doc();
    assert_eq!(doc.routes()[&stub].end_points().map(|[a, _]| a), Some(Pt::new(20.0, 55.0)));
    assert_eq!(doc.routes()[&stub].ends[0], ecad_model::RouteEnd::Free, "moved away: a free end");
    assert_eq!(doc.routes()[&line], before.routes()[&line], "Supply's line untouched");
    // Back onto Field's point: it lands there again, and the page is as it was.
    r.h.run("move", json!({"handles": [h5.hex()], "delta": [0, -50]})).unwrap();
    let doc = r.h.doc();
    assert_eq!(doc.routes(), before.routes(), "every line as before");
    assert_eq!(doc.cables(), before.cables());
    assert_eq!(doc.wires(), before.wires());
}

// ---------------------------------------------------------------- debugger trail and fan view

/// The trail from a reference reaches its cable and partner; a cable lists its
/// representations by page; a conductor its route on each page.
#[test]
fn the_debugger_trail_follows_references_across_pages() {
    use ecad_engine::dev::debug::ObjectId;
    use ecad_engine::dev::objects::used_by;
    let mut r = connected();
    let doc = r.h.doc();
    let s = reference_on(&mut r.h, r.supply);
    let f = reference_on(&mut r.h, r.field);
    assert_eq!(used_by(&doc, ObjectId::Representation(s)), vec![ObjectId::Cable(r.c1), ObjectId::Representation(f)]);
    let reps: Vec<PageId> = used_by(&doc, ObjectId::Cable(r.c1))
        .into_iter()
        .filter_map(|o| match o {
            ObjectId::Representation(x) => Some(doc.representations()[&x].page),
            _ => None,
        })
        .collect();
    assert_eq!(reps, vec![r.supply, r.supply, r.field, r.field], "grouped by page in page order");
    // A route is an object of its own, not a representation of the wire.
    let pages: std::collections::BTreeSet<PageId> = used_by(&doc, ObjectId::Wire(r.w[0]))
        .into_iter()
        .filter_map(|o| match o {
            ObjectId::Route(x) => doc.routes().get(&x).map(|x| x.page),
            _ => None,
        })
        .collect();
    assert_eq!(pages, [r.supply, r.field].into_iter().collect(), "a route on each page");
    let snap = r.h.project.snapshot(&mut r.h.s, None).unwrap();
    assert_eq!(snap["checks"]["cable_references"].as_array().map(Vec::len), Some(2));
    assert_eq!(snap["checks"]["orphan_references"], json!([]));
}

/// Fan view of C1 draws on both pages with the reference marker and text still shown.
#[test]
fn fan_view_keeps_the_reference_drawn() {
    let mut r = connected();
    r.h.run("cableview", json!({"cable": r.c1.hex(), "view": "fan"})).unwrap();
    for page in [r.supply, r.field] {
        r.h.activate(page);
        let rid = reference_on(&mut r.h, page);
        let point = r.h.doc().representations()[&rid].items[0];
        assert!(r.h.p(|p| p.pages[&page].map.item(point)).is_some(), "the point stays drawn");
        assert!(r.h.p(|p| p.pages[&page].map.ref_text(rid)).is_some(), "the text stays drawn");
    }
    r.h.check();
}

/// A cable of `MAX_CABLE_MEMBERS` (10 000) loose lines with a reference is
/// continued on another page in one transaction, in bounded time, with a stub per line.
#[test]
#[ignore = "slow: ten-thousand-wire cable, over a minute in a debug build"]
fn a_ten_thousand_wire_cable_continues_in_bounded_time() {
    use ecad_model::Author;
    let n = ecad_electrical::cables::slash::MAX_CABLE_MEMBERS;
    let mut h = H::new(SEED + 7);
    let supply = h.first_page();
    let ops = h.cfg(|p| {
        let style = Style { layer: p.default_layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        let cable: CableId = p.ids.fresh();
        // Loose lines landed on the left only: a line with a free end carries no wire, and only
        // such a line can continue on another page.
        let (mut ops, made) = crate::common::loose_lines(&mut p.ids, supply, style.clone(), n, |i| (Pt::new(0.0, i as f64), Pt::new(60.0, i as f64)));
        let cores = made.into_iter().map(|(route, landed)| Core::at(ecad_model::CorePosition::Route { route, landed: Some(landed) }, None)).collect();
        ops.push(Op::CreateCable { id: cable, cable: Cable { cores, ..Cable::default() } });
        let (it, r): (ItemId, RepresentationId) = (p.ids.fresh(), p.ids.fresh());
        ops.push(Op::AddItem { id: it, item: Item::new(supply, style, ItemKind::Primitive(Primitive::Point { at: Pt::new(65.0, 0.0) })) });
        ops.push(Op::LinkRepresentation {
            id: r,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(cable),
                page: supply,
                form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::To, link: None },
                role: ecad_model::Role::Reference,
                items: vec![it],
                connection_points: Default::default(),
                locked: false,
            },
        });
        (cable, ops)
    });
    let (cable, ops) = ops;
    // The page is not reprojected after this direct commit: write the file and open it, and use the reopened project (as
    // other bulk tests do). `H::write` would check the drawing, which is behind until then.
    h.cfg(|p| p.ledger.commit(Author::User, "bulk cable", ops)).unwrap();
    ecad_engine::write_project(&mut h.s).unwrap();
    let medium = h.p(|p| p.storage.store.bytes());
    let mut s = Session::empty();
    let project = ProjectHandle::open_from(&mut s, "Big", medium, SEED + 7).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    h.run("newpage", json!({"title": "Field"})).unwrap();
    let head = h.head();
    let started = std::time::Instant::now();
    let v = h.run("addreference", json!({"cable": cable.hex(), "direction": "from", "link": "auto", "at": [20, 0], "toward": [40, 0]})).unwrap();
    let took = started.elapsed();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(v["routes"].as_array().map(Vec::len), Some(n));
    assert_eq!(v["text"], "1/F2");
    assert!(took < std::time::Duration::from_secs(120), "continuing {n} wires took {took:?}");
}

// ---------------------------------------------------------------- the flag's side

/// The drawn flag outline and text anchor of `page`'s reference end of `cable` (traditional view).
fn drawn_flag(h: &mut H, page: PageId, cable: CableId) -> (Vec<Pt>, Pt) {
    use ecad_electrical::cables::layout::{Role, Shape};
    let doc = h.doc();
    let drawings = ecad_engine::cables::views::drawings_on_page(&doc, page, &Default::default(), 1e-6);
    let d = drawings.get(&cable).expect("the cable is drawn");
    let flag = d.parts.iter().find_map(|p| match (&p.role, &p.shape) {
        (Role::Flag, Shape::Path { points, .. }) => Some(points.clone()),
        _ => None,
    });
    let text = d.parts.iter().find_map(|p| match (&p.role, &p.shape) {
        (Role::ReferenceText, Shape::Text { at, .. }) => Some(*at),
        _ => None,
    });
    (flag.expect("a flag"), text.expect("a reference text"))
}

/// The flag of `page`'s reference end points along `u`, away from the wires; only its flat side's
/// margin (h/2) is behind the point, the text is wholly on the far side, and the pick box follows
/// the flag (its mirror image, among the wires, picks nothing).
fn assert_flag_away(h: &mut H, page: PageId, cable: CableId, u: Pt) {
    let doc = h.doc();
    let m = markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK).into_iter().find(|m| m.cable == cable).expect("a marker");
    let along = |p: Pt| (p.x - m.at.x) * u.x + (p.y - m.at.y) * u.y;
    // The wires leave the point the other way.
    // Each core's line on the page: its wire's, its loose line, or the line from its named point
    // on this page's reference.
    let routes: Vec<Pt> = doc.cables()[&cable]
        .cores
        .iter()
        .flat_map(|x| {
            let mut lines: Vec<ecad_model::RouteId> = x.through.iter().flat_map(|t| doc.routes_at(*t)).collect();
            lines.extend(x.route());
            lines.extend(x.wire().and_then(|w| ecad_electrical::wires::routes::route_of_wire_on(&doc, w, page)));
            lines
        })
        .filter_map(|l| doc.routes().get(&l).filter(|l| l.page == page).and_then(|l| l.end_points()))
        .map(|[a, b]| if a.dist(m.at) <= b.dist(m.at) { b } else { a })
        .collect();
    assert!(!routes.is_empty() && routes.iter().all(|far| along(*far) < 0.0), "the wires leave against {u:?}");

    let (flag, text_at) = drawn_flag(h, page, cable);
    // As references are drawn: the height and the width of the text itself.
    let look = &ecad_engine::styles::draw::LOOK;
    let hh = look.text_style(&doc, TextKind::Reference).height;
    let w = look.text_width(&doc, TextKind::Reference, &m.text);
    for p in &flag {
        assert!(along(*p) >= -0.5 * hh - 1e-9, "flag point {p:?} reaches back into the wires ({u:?})");
    }
    let reach = flag.iter().map(|p| along(*p)).fold(f64::MIN, f64::max);
    assert!(reach >= hh, "the flag points away from the wires ({u:?}): reach {reach}");
    let corners = [text_at, Pt::new(text_at.x + w, text_at.y), Pt::new(text_at.x, text_at.y + hh)];
    for c in corners.iter().chain([Pt::new(text_at.x + w, text_at.y + hh)].iter()) {
        assert!(along(*c) >= -1e-9, "the text {:?} sits away from the wires ({u:?}): corner {c:?}", m.text);
    }
    let centre = Pt::new(text_at.x + 0.5 * w, text_at.y + 0.5 * hh);
    // Among the wires, 1.5 h behind the point (beyond the flat side's h/2 margin).
    let mirror = Pt::new(m.at.x - 1.5 * hh * u.x, m.at.y - 1.5 * hh * u.y);
    assert_eq!(ecad_engine::references::draw::cables::reference_at(&doc, page, centre, 0.1), Some(m.reference), "pick the text");
    assert_eq!(ecad_engine::references::draw::cables::reference_at(&doc, page, mirror, 0.1), None, "the box follows the flag");
}

/// Fixture R's page 1: the wires come from the left, the flag points right.
#[test]
fn the_flag_points_right_when_the_wires_come_from_the_left() {
    let mut r = paired();
    assert_flag_away(&mut r.h, r.supply, r.c1, Pt::new(1.0, 0.0));
}

/// Fixture R's page 2 (the continued end): the wires leave to the right, the flag points left and
/// `1/F2` sits left of the point, clear of the wires.
#[test]
fn the_flag_points_left_when_the_wires_leave_to_the_right() {
    let (mut r, _) = continued();
    assert_flag_away(&mut r.h, r.field, r.c1, Pt::new(-1.0, 0.0));
}

/// Three vertical wires (x = 0, 5, 10, y = 0 to 60) slashed into cable -C01, with a reference at `at`.
fn vertical_cable(at: [f64; 2]) -> (H, PageId, CableId) {
    let mut h = H::new(SEED);
    let page = h.first_page();
    for x in [0.0, 5.0, 10.0] {
        wire_pp(&mut h, json!([[x, 0.0], [x, 60.0]])).unwrap();
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [-3, 28], "to": [13, 32], "tag": "C1"})).unwrap(), "cable");
    h.run("addreference", json!({"cable": c1.hex(), "direction": "to", "at": at})).unwrap();
    (h, page, c1)
}

/// Wires coming from below: the flag sits above the point and points up.
#[test]
fn the_flag_points_up_when_the_wires_come_from_below() {
    let (mut h, page, c1) = vertical_cable([5.0, 65.0]);
    assert_flag_away(&mut h, page, c1, Pt::new(0.0, 1.0));
}

/// Wires coming from above: the flag sits below the point and points down.
#[test]
fn the_flag_points_down_when_the_wires_come_from_above() {
    let (mut h, page, c1) = vertical_cable([5.0, -5.0]);
    assert_flag_away(&mut h, page, c1, Pt::new(0.0, -1.0));
}

// ---------------------------------------------------------------- stale pages

/// The reference texts drawn on `page` (the drawing as it is, not a fresh derivation).
fn drawn_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.pv(|p, pg| {
        let Some(d) = pg.drawing_of(p, page) else { return Vec::new() };
        let view = &p.pages[&page];
        view.map.ref_text_handles().filter_map(|hd| d.model.iter().find(|e| e.handle == hd)).map(|e| format!("{:?}", e.kind)).collect()
    })
}

/// Only the active page is drawn. A commit on Field that changes Supply's reference
/// text draws nothing of Supply (it has no drawing); Supply shows the new text once it is made
/// active. A commit that changes nothing Supply shows logs a change that leaves Supply out.
#[test]
fn only_the_active_page_is_drawn_and_another_page_shows_the_new_text_when_made_active() {
    let mut r = connected();
    r.h.activate(r.supply);
    r.h.check();
    assert!(drawn_texts(&mut r.h, r.supply).iter().any(|t| t.contains("2/F1")));

    // A commit on Field that changes Supply's text (Field's point moves to column 3).
    r.h.activate(r.field);
    assert!(r.h.pv(|p, pg| pg.drawing_of(p, r.supply)).is_none(), "one page window: Supply is not drawn");
    let fid = reference_on(&mut r.h, r.field);
    let fpoint = r.h.doc().representations()[&fid].items[0];
    let fh = r.h.handle_of(r.field, fpoint);
    let n = r.h.p(|p| p.change_count());
    r.h.run("move", json!({"handles": [fh.hex()], "delta": [70, 0]})).unwrap();
    assert_eq!(text_of(&mut r.h, r.supply), "2/F2", "the document says the new text");
    let changed = r.h.p(|p| p.changes_since(n)).expect("pages known");
    assert!(changed.contains(&r.supply) && changed.contains(&r.field), "{changed:?}");
    r.h.check();

    r.h.activate(r.supply);
    let texts = drawn_texts(&mut r.h, r.supply);
    assert!(texts.iter().any(|t| t.contains("2/F2")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("2/F1")), "{texts:?}");
    r.h.check();

    // A commit that moves the cable's wires on Field (K2 moves, its wires follow) but does not
    // change what Supply shows: the change log leaves Supply out.
    let k2 = r.h.p(|p| p.ledger.document().clone()).connection_points()[&r.k2[0]].device().unwrap();
    r.h.activate(r.field);
    let handles = r.h.rep_handles(r.field, k2);
    let n = r.h.p(|p| p.change_count());
    let head = r.h.head();
    r.h.run("move", json!({"handles": handles, "delta": [0, 0.5]})).unwrap();
    assert_eq!(r.h.head(), head + 1, "K2 moved");
    let changed = r.h.p(|p| p.changes_since(n)).expect("pages known");
    assert!(!changed.contains(&r.supply), "Supply's texts did not change: {changed:?}");
    r.h.check();
}

/// The slash on Supply says the shield is earthed at the device on Field, by its tag: renaming that device changes what
/// Supply shows, and it is listed as changed.
#[test]
fn a_page_saying_where_a_shield_is_earthed_follows_the_tag_of_that_device() {
    let mut r = connected();
    r.h.run(
        "cableedit",
        json!({"cable": r.c1.hex(), "set": {"shield": "overall", "to": {"shield_earthed": "overall"}, "from": {"shield_earthed": "none"}}}),
    )
    .unwrap();
    let k2 = r.h.doc().connection_points()[&r.k2[0]].device().unwrap();
    let said = |h: &mut H| ecad_electrical::cables::shields::earthed_lines(&h.doc(), r.c1);
    let before = said(&mut r.h);
    r.h.activate(r.field);
    let n = r.h.p(|p| p.change_count());
    tag(&mut r.h, "device", &k2.hex(), "-K77");
    let after = said(&mut r.h);
    assert!(before != after && after.iter().any(|l| l.contains("K77")), "{before:?} then {after:?}");
    let changed = r.h.p(|p| p.changes_since(n)).expect("pages known");
    assert!(changed.contains(&r.supply), "{changed:?}");
    r.h.check();
}

/// Undo on the active page of an edit made there stays on that page; another page
/// shows the reverted reference text when it is made active.
#[test]
fn undo_on_the_page_of_the_edit_stays_and_other_pages_show_the_reverted_text_when_active() {
    let mut r = paired();
    r.h.activate(r.field);
    let fid = reference_on(&mut r.h, r.field);
    let fpoint = r.h.doc().representations()[&fid].items[0];
    let fh = r.h.handle_of(r.field, fpoint);
    r.h.run("move", json!({"handles": [fh.hex()], "delta": [70, 0]})).unwrap();
    r.h.activate(r.supply);
    assert!(drawn_texts(&mut r.h, r.supply).iter().any(|t| t.contains("2/F2")));

    r.h.activate(r.field);
    let head = r.h.head();
    r.h.run("u", Value::Null).unwrap();
    assert_eq!(r.h.head(), head + 1, "one undo");
    assert_eq!(r.h.p(|p| p.active_page()), Some(r.field), "the undo was on Field: Field stays");
    assert_eq!(text_of(&mut r.h, r.supply), "2/F1", "the document says the reverted text");
    r.h.check();

    r.h.activate(r.supply);
    let texts = drawn_texts(&mut r.h, r.supply);
    assert!(texts.iter().any(|t| t.contains("2/F1")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("2/F2")), "{texts:?}");
    r.h.check();
}

/// Two pages, one page window: page 2's cable end is erased (page 1 shows `?`), then page 1 is
/// made active and the erase is undone from there. The undone edit was on page 2, so page 2 comes
/// to the front with its end back, and page 1 shows `2/F1` when it is active again.
#[test]
fn undo_from_another_page_brings_the_page_of_the_edit_to_the_front() {
    let mut r = paired();
    r.h.activate(r.field);
    let doc = r.h.doc();
    let keep: Vec<ecad_canvas::doc::Handle> = doc
        .representations()
        .values()
        .filter(|x| x.page == r.field && matches!(x.subject, Subject::Device(_)))
        .flat_map(|x| x.items.iter())
        .map(|i| r.h.handle_of(r.field, *i))
        .collect();
    let erase: Vec<String> =
        r.h.pv(|p, pg| pg.entities_of(p, r.field))
            .iter()
            .map(|e| e.handle)
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|h| !matches!(r.h.mapped(r.field, *h), Some(Mapped::Marker(..))) && !keep.contains(h))
            .map(|h| h.hex())
            .collect();
    let field_before = r.h.pv(|p, pg| pg.entities_of(p, r.field)).len();
    r.h.run("erase", json!({ "handles": erase })).unwrap();
    r.h.activate(r.supply);
    let texts = drawn_texts(&mut r.h, r.supply);
    assert!(texts.iter().any(|t| t.contains("?")), "{texts:?}");

    let head = r.h.head();
    r.h.run("u", Value::Null).unwrap();
    assert_eq!(r.h.head(), head + 1, "one undo");
    assert_eq!(r.h.p(|p| p.active_page()), Some(r.field), "the page of the undone edit is in front");
    assert_eq!(r.h.pv(|p, pg| pg.entities_of(p, r.field)).len(), field_before, "Field's end is back");
    assert!(r.h.s.log.iter().any(|l| l == "Page 2 \"Field\" brought to the front."), "{:?}", r.h.s.log);
    assert_eq!(text_of(&mut r.h, r.supply), "2/F1");
    r.h.check();
    // Redo, typed, stays on Field, where the change is.
    r.h.cmdline("redo");
    assert_eq!(r.h.p(|p| p.active_page()), Some(r.field));
    r.h.activate(r.supply);
    assert!(drawn_texts(&mut r.h, r.supply).iter().any(|t| t.contains("?")), "redo erased the end again");
    r.h.cmdline("u");
    assert_eq!(r.h.p(|p| p.active_page()), Some(r.field), "typed u brings Field to the front too");
    r.h.activate(r.supply);
    assert!(drawn_texts(&mut r.h, r.supply).iter().any(|t| t.contains("2/F1")));
    r.h.check();
}

// ---------------------------------------------------------------- which cables an effect reaches

/// The cables whose derived references differ between two states of the document.
fn cables_changed(before: &Document, after: &Document) -> std::collections::BTreeSet<CableId> {
    use std::collections::BTreeMap;
    let group = |d: &Document| {
        let mut m: BTreeMap<CableId, Vec<ecad_model::connectivity::derive::CableReference>> = BTreeMap::new();
        for r in cable_references(d) {
            m.entry(r.cable).or_default().push(r);
        }
        m
    };
    let (b, a) = (group(before), group(after));
    b.keys().chain(a.keys()).copied().filter(|k| b.get(k) != a.get(k)).collect()
}

/// What `cables_touched_by` names is never narrower than a full recompute shows. Each row
/// does one thing, then compares the cables whose references really changed (every reference
/// derived again, before and after) with the cables the transaction's effects name. A device,
/// strip or connector rename changes no cable reference (a reference says the other end's page
/// and column or row, never a name): those rows expect no change and no cable, and will fail the
/// day a derivation starts reading names.
#[test]
fn the_cables_an_effect_names_cover_every_cable_whose_references_change() {
    use std::collections::BTreeSet;
    type Act = Box<dyn Fn(&mut R, &Ids)>;
    struct Ids {
        k1: ecad_model::DeviceId,
        strip: ecad_model::DeviceId,
        connector: ecad_model::DeviceId,
    }
    // (row, what it does, whether a reference must change, whether the effects must name no cable)
    let rows: Vec<(&str, Act, bool, bool)> = vec![
        (
            "a renumber, which sets the project's high-water marks",
            Box::new(|r, _| {
                r.h.run("renumber", json!({"kind": "devices", "scope": "all", "start": 20})).unwrap();
            }),
            false,
            true,
        ),
        (
            "a device tag rename",
            Box::new(|r, i| {
                tag(&mut r.h, "device", &i.k1.hex(), "K9");
            }),
            false,
            true,
        ),
        (
            "a terminal strip rename",
            Box::new(|r, i| {
                tag(&mut r.h, "device", &i.strip.hex(), "X9");
            }),
            false,
            true,
        ),
        (
            "a connector rename",
            Box::new(|r, i| {
                tag(&mut r.h, "device", &i.connector.hex(), "X8");
            }),
            false,
            true,
        ),
        (
            "a page renumber",
            Box::new(|r, _| {
                r.h.run("pageprops", json!({"page": r.field.hex(), "number": "7"})).unwrap();
            }),
            true,
            false,
        ),
        (
            "moving the other end's symbol",
            Box::new(|r, _| {
                r.h.activate(r.field);
                let fid = reference_on(&mut r.h, r.field);
                let fpoint = r.h.doc().representations()[&fid].items[0];
                let fh = r.h.handle_of(r.field, fpoint);
                r.h.run("move", json!({"handles": [fh.hex()], "delta": [70, 0]})).unwrap();
            }),
            true,
            false,
        ),
        (
            "moving a page in the book",
            Box::new(|r, _| {
                r.h.run("movepage", json!({"page": r.field.hex(), "index": 1})).unwrap();
            }),
            true,
            false,
        ),
        (
            "renaming a page",
            Box::new(|r, _| {
                r.h.run("renamepage", json!({"page": r.field.hex(), "title": "Field 2"})).unwrap();
            }),
            false,
            false,
        ),
    ];
    for (what, act, must_change, none_named) in rows {
        let mut r = paired();
        r.h.activate(r.supply);
        let k1 = r.h.doc().devices().iter().find(|(_, d)| d.tag().is_some_and(|t| t.ends_with("K01"))).map(|(id, _)| *id);
        let k1 = k1.unwrap_or_else(|| panic!("K1 in {:?}", r.h.doc().devices().values().map(|d| d.tag().map(str::to_string)).collect::<Vec<_>>()));
        r.h.activate(r.supply);
        let strip = id::<ecad_model::DeviceId>(
            &{
                for x in [200.0, 210.0] {
                    r.h.run("wire", json!({"points": [[x, 40.0], [x, -40.0]]})).unwrap();
                }
                r.h.run("terminalblocks", json!({"from": [196.0, 0.0], "to": [214.0, 0.0]})).unwrap()
            },
            "strip",
        );
        let connector = id::<ecad_model::DeviceId>(
            &r.h.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [300, 100], "page": r.supply.hex()}))
                .unwrap(),
            "device",
        );
        let ids = Ids { k1, strip, connector };
        let (before, head) = (r.h.doc(), r.h.head());
        act(&mut r, &ids);
        let after = r.h.doc();
        let ops: Vec<Op> = r.h.p(|p| p.ledger.log().iter().filter(|t| t.seq > head).flat_map(|t| t.ops.clone()).collect());
        assert!(!ops.is_empty(), "{what}: the row changed nothing");
        let changed = cables_changed(&before, &after);
        assert_eq!(!changed.is_empty(), must_change, "{what}: references changed: {changed:?}");
        if what.starts_with("moving a page") {
            // The pages whose book position changed are the references view's own, after the commit
            // (`Watch::note`, After phase); the effects alone do not name them.
            continue;
        }
        match common::cables_touched(&before, &ops) {
            None => assert!(!none_named, "{what}: named every cable"),
            Some(named) => {
                assert!(changed.is_subset(&named) || changed.is_empty(), "{what}: changed {changed:?} but the effects name {named:?}");
                if none_named {
                    assert_eq!(named, BTreeSet::new(), "{what}: named a cable");
                }
            }
        }
    }
}

const SEED_PAGES: u64 = 10_910;

// ---------------------------------------------------------------- fixture RPages

struct RPages {
    h: H,
    supply: PageId,
    field: PageId,
    c1: CableId,
    w: [WireId; 3],
    k2: [ConnectionPointId; 3],
    /// The continued stubs on Field, with the free end of each.
    stubs: Vec<(ecad_model::RouteId, String)>,
}

fn set_tag(h: &mut H, key: &str, id: &str, value: &str) {
    // A wire has no tag: it is named by its wire number.
    if key == "wire" {
        h.run("wirenumber", json!({"wire": id, "value": value})).unwrap();
    } else {
        h.run("setprop", json!({key: id, "key": "tag", "value": value})).unwrap();
    }
}

fn component_pages(h: &mut H, page: PageId, outline: &str, at: [(f64, f64); 3], name: &str) -> [ConnectionPointId; 3] {
    let before: BTreeSet<_> = h.lines_on(page).into_iter().collect();
    h.cmdline(outline);
    let lines: Vec<_> = h.lines_on(page).into_iter().filter(|l| !before.contains(l)).collect();
    let v = h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    let c = v["device"].as_str().unwrap().to_string();
    set_tag(h, "device", &c, name);
    at.map(|(x, y)| id(&h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap(), "connection_point"))
}

/// Fixture RPages up to (not including) `addreference`. `attached`: wires start on K1's terminals (end A
/// attached) or start in free space (both ends loose).
fn fixture(seed: u64, attached: bool) -> RPages {
    let mut h = H::new(seed);
    let supply = h.first_page();
    h.run("renamepage", json!({"page": supply.hex(), "title": "Supply"})).unwrap();
    component_pages(&mut h, supply, "line -10,-5 0,-5 0,15 -10,15 c", [(0.0, 0.0), (0.0, 5.0), (0.0, 10.0)], "K1");
    let x0 = if attached { 0.0 } else { 5.0 };
    let mut w = Vec::new();
    // Loose lines leaving the page: no wire until each is continued through the cable's references
    // and lands on K2; until then a core is named by its line.
    for y in [0.0, 5.0, 10.0] {
        let v = h.run("wire", json!({"points": [[x0, y], [60.0, y]]})).unwrap();
        let line: ecad_model::RouteId = id(&v, "route");
        w.push(WireId::parse(&line.hex()).unwrap());
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap(), "cable");
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    let k2 = component_pages(&mut h, field, "line 100,-5 110,-5 110,15 100,15 c", [(100.0, 0.0), (100.0, 5.0), (100.0, 10.0)], "K2");
    h.activate(supply);
    RPages { h, supply, field, c1, w: [w[0], w[1], w[2]], k2, stubs: Vec::new() }
}

fn referenced(seed: u64) -> RPages {
    let mut r = fixture(seed, true);
    r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    r
}

/// [`referenced`] with C1's other reference end on Field at (20,5), with no wires drawn from it ([`H::reference_end`]). For
/// tests about the references themselves (texts, orphans, hostile documents, bounded derivation), not the wires.
fn paired_pages(seed: u64) -> RPages {
    let mut r = referenced(seed);
    let field = r.field;
    r.h.reference_end(r.c1, field, (20.0, 5.0));
    r
}

fn continued_pages(seed: u64) -> RPages {
    let mut r = referenced(seed);
    r.h.activate(r.field);
    let v = r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    r.stubs = v["routes"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|s| (id(s, "route"), s["free_end"].as_str().unwrap_or("B").to_string()))
        .collect();
    r
}

fn connected_pages(seed: u64) -> RPages {
    let mut r = continued_pages(seed);
    for ((s, end), t) in r.stubs.clone().into_iter().zip(r.k2) {
        r.h.run("connect", json!({"route": s.hex(), "end": end, "connection_point": t.hex()})).unwrap();
    }
    // Now each core is a wire, from K1 to K2 across the pages: name them W0, W5, W10.
    let doc = r.h.doc();
    let wires: Vec<WireId> = doc.cables()[&r.c1].cores.iter().filter_map(|c| c.wire()).collect();
    for (i, (w, y)) in wires.iter().zip(["0", "5", "10"]).enumerate() {
        set_tag(&mut r.h, "wire", &w.hex(), &format!("W{y}"));
        r.w[i] = *w;
    }
    r
}

// ---------------------------------------------------------------- helpers

fn ref_on(h: &mut H, page: PageId) -> Option<RepresentationId> {
    let doc = h.doc();
    cable_references(&doc).into_iter().find(|x| x.page == page).map(|x| x.reference)
}

/// The text the page drawing actually shows for its reference (the Text entity mapped to it).
fn drawn_text(h: &mut H, page: PageId) -> Option<String> {
    // What `page` shows once it is the active page (one page window). The page that was active is
    // made active again afterwards.
    let prev = h.p(|p| p.active_page());
    h.activate(page);
    let rid = ref_on(h, page);
    let hd = rid.and_then(|rid| h.p(|p| p.pages.get(&page).and_then(|v| v.map.ref_text(rid))));
    let text = hd.and_then(|hd| {
        h.pv(|p, pg| pg.entities_of(p, page)).into_iter().find(|e| e.handle == hd).and_then(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
    });
    if let Some(prev) = prev {
        h.activate(prev);
    }
    text
}

/// The derived text of `page`'s reference, from `cablereferences` (the agent's view).
fn listed_text(h: &mut H, page: PageId) -> String {
    let v = h.run("cablereferences", json!({})).unwrap();
    v["references"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["page"] == json!(page.hex()))
        .map(|x| x["text"].as_str().unwrap().to_string())
        .unwrap_or_default()
}

/// Handles of everything drawn on `page` for the cable's continuation there (stubs, slash,
/// reference point and text), not K2.
fn continuation_handles(h: &mut H, page: PageId) -> Vec<String> {
    let doc = h.doc();
    let map = h.p(|p| p.pages[&page].map.clone());
    let mut out = Vec::new();
    for (rid, r) in doc.representations().iter().filter(|(_, r)| r.page == page) {
        if matches!(r.subject, Subject::Device(_)) {
            continue;
        }
        out.extend(r.items.iter().filter_map(|i| map.item(*i)).map(|x| x.hex()));
        if let Some(t) = map.ref_text(*rid) {
            out.push(t.hex());
        }
    }
    out
}

struct TempDir(PathBuf);

impl TempDir {
    /// A folder with a space and non-ASCII letters, as Windows user folders often have.
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad tester 010 Fält {name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn no_internal_error(e: &str, what: &str) {
    assert!(!e.to_lowercase().contains("internal error"), "{what}: a panic was caught by the guard: {e}");
}

// ---------------------------------------------------------------- splitting a cable between pages

/// One cable, members split between its drawings, `derive::nets` unchanged by splitting it.
/// Table over how the wires are attached and which members are listed; undo returns the exact
/// document before, redo the exact document after.
#[test]
fn splitting_a_cable_keeps_its_id_members_conductors_and_nets() {
    // (row, wires start on K1, `members` listed, routes expected on Field)
    let rows: Vec<(&str, bool, Option<[usize; 2]>, usize)> = vec![
        ("attached at A, all members", true, None, 3),
        ("both ends loose, all members", false, None, 3),
        ("attached at A, two members listed out of order", true, Some([2, 0]), 2),
    ];
    for (row, attached, members, want) in rows {
        let mut r = fixture(SEED_PAGES + 1, attached);
        r.h.run("addreference", json!({"cable": r.c1.hex(), "direction": "to", "at": [65, 5]})).unwrap();
        r.h.activate(r.field);
        let before = r.h.doc();
        let head = r.h.head();
        let mut params = json!({"cable": r.c1.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]});
        if let Some(m) = members {
            params["members"] = json!(m.iter().map(|i| r.w[*i].hex()).collect::<Vec<_>>());
        }
        let v = r.h.run("addreference", params).unwrap();
        assert_eq!(r.h.head(), head + 1, "{row}: one transaction");
        let after = r.h.doc();
        let positions = |d: &Document| d.cables()[&r.c1].cores.iter().map(|c| c.position).collect::<Vec<_>>();
        assert_eq!(positions(&after), positions(&before), "{row}: same cable, same ID, same cores where they were");
        assert_eq!(after.wires(), before.wires(), "{row}: no conductor or end changed");
        assert_eq!(nets(&after), nets(&before), "{row}: nets unchanged by the split");
        let routes = v["routes"].as_array().unwrap();
        assert_eq!(routes.len(), want, "{row}");
        if let Some(m) = members {
            let cores = &after.cables()[&r.c1].cores;
            let got: Vec<String> = routes
                .iter()
                .map(|x| {
                    let c = &cores[x["core"].as_u64().unwrap() as usize - 1];
                    c.wire().map(|w| w.hex()).or(c.route().map(|l| l.hex())).unwrap()
                })
                .collect();
            let order: Vec<String> = m.iter().map(|i| r.w[*i].hex()).collect();
            assert_eq!(got, order, "{row}: routes in the order given");
        }
        // Every continued core now has a line on both pages, joined through its two named points.
        for x in routes {
            let stub: ecad_model::RouteId = id(x, "route");
            assert_eq!(after.routes()[&stub].page, r.field, "{row}");
            let core = &after.cables()[&r.c1].cores[x["core"].as_u64().unwrap() as usize - 1];
            assert_eq!(core.through.len(), 2, "{row}: {core:?}");
            let line = core.route().and_then(|l| after.routes().get(&l)).map(|l| l.page);
            assert_eq!(line, Some(r.supply), "{row}: {core:?}");
        }
        // Loose wires continue from the end nearer the Supply reference (B, at x = 60).
        if !attached {
            assert!(routes.iter().all(|x| x["free_end"] == "B"), "{row}: {routes:?}");
        }
        // New items, representations and stubs; besides them only the named points: this cable's
        // cores listing them, Supply's reference placing them, and the continued cores' Supply
        // lines landing on them, their points unchanged.
        let ops = last_ops(&mut r.h);
        let source = ref_on(&mut r.h, r.supply).unwrap();
        for o in &ops {
            match o {
                Op::AddItem { .. } | Op::LinkRepresentation { .. } | Op::AddRoute { .. } => {}
                Op::ModifyCable { id, .. } => assert_eq!(*id, r.c1, "{row}"),
                Op::ModifyRepresentation { id, .. } => assert_eq!(*id, source, "{row}"),
                Op::ModifyRoute { before: b, after: a, .. } => {
                    assert_eq!(a.page, r.supply, "{row}");
                    assert_eq!(a.points, b.points, "{row}: a Supply line keeps its points");
                    assert!(a.ends.iter().any(|e| e.point().is_some_and(|t| after.named_points(t).is_some())), "{row}: {a:?}");
                }
                other => panic!("{row}: unexpected op {other:?}"),
            }
        }
        r.h.cmdline("u");
        assert_eq!(r.h.doc(), before, "{row}: undo returns the document before");
        r.h.cmdline("redo");
        assert_eq!(r.h.doc(), after, "{row}: redo returns the same continuation");
    }
}

/// After Connect, the cable drawn on two pages gives one net per wire, K1 to K2, and the
/// same net structure as the same circuit drawn on one page.
#[test]
fn two_page_cable_has_the_nets_of_the_one_page_circuit() {
    let mut r = connected_pages(SEED_PAGES + 2);
    let two = nets(&r.h.doc());
    let shape = |n: &[ecad_model::connectivity::derive::Net]| {
        let mut v: Vec<(usize, usize)> = n.iter().filter(|x| !x.wires.is_empty()).map(|x| (x.wires.len(), x.connection_points.len())).collect();
        v.sort();
        v
    };
    // The same circuit on one page: K1 and K2 on Supply, wires terminal to terminal, one slash.
    let mut h = H::new(SEED_PAGES + 3);
    let p = h.first_page();
    component_pages(&mut h, p, "line -10,-5 0,-5 0,15 -10,15 c", [(0.0, 0.0), (0.0, 5.0), (0.0, 10.0)], "K1");
    component_pages(&mut h, p, "line 100,-5 110,-5 110,15 100,15 c", [(100.0, 0.0), (100.0, 5.0), (100.0, 10.0)], "K2");
    for y in [0.0, 5.0, 10.0] {
        wire_pp(&mut h, json!([[0.0, y], [100.0, y]])).unwrap();
    }
    h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap();
    let one = nets(&h.doc());
    assert_eq!(shape(&two), vec![(1, 2), (1, 2), (1, 2)]);
    assert_eq!(shape(&two), shape(&one));
    // The cable and its member list are the ones made by the slash on Supply.
    let doc = r.h.doc();
    assert_eq!(doc.cables().len(), 1);
    let members: Vec<WireId> = doc.cables()[&r.c1].cores.iter().filter_map(|m| m.wire()).collect();
    assert_eq!(members, r.w.to_vec());
}

// ---------------------------------------------------------------- page moves, renames and point moves

/// Page moves and renames, by JSON and typed at the command line, are one transaction each;
/// both drawn texts, the derivation and `cablereferences` follow with no transaction of their own; undo
/// of a move puts the texts back.
#[test]
fn page_moves_and_renames_update_drawn_texts_with_no_transaction_of_their_own() {
    let mut r = paired_pages(SEED_PAGES + 4);
    let spare: PageId = id(&r.h.run("newpage", json!({"title": "Spare"})).unwrap(), "page");
    r.h.activate(r.supply);
    let (s, f, x) = (r.supply.hex(), r.field.hex(), spare.hex());
    // (step, how: JSON command | typed line, expected Supply text, expected Field text). Page
    // numbers are stored, so moving or renaming pages changes no text.
    let rows: Vec<(&str, Result<(&str, Value), String>, &str, &str)> = vec![
        ("start", Ok(("cablereferences", json!({}))), "2/F1", "1/F2"),
        ("Spare first", Ok(("movepage", json!({"page": x, "index": 1}))), "2/F1", "1/F2"),
        ("Field first", Ok(("movepage", json!({"page": f, "index": 1}))), "2/F1", "1/F2"),
        ("rename Supply (unicode)", Ok(("renamepage", json!({"page": s, "title": "Fält ⚡ 電源"}))), "2/F1", "1/F2"),
        ("rename Field", Err(format!("renamepage {{\"page\":\"{f}\",\"title\":\"Field 2\"}}")), "2/F1", "1/F2"),
        ("Supply first, typed", Err(format!("movepage {{\"page\":\"{s}\",\"index\":1}}")), "2/F1", "1/F2"),
        ("undo the move", Err("u".to_string()), "2/F1", "1/F2"),
        ("redo the move", Err("redo".to_string()), "2/F1", "1/F2"),
        ("Field last", Ok(("movepage", json!({"page": f, "index": 3}))), "2/F1", "1/F2"),
    ];
    for (step, how, want_s, want_f) in rows {
        let head = r.h.head();
        let reads = match &how {
            Ok((cmd, params)) => {
                r.h.run(cmd, params.clone()).unwrap();
                *cmd == "cablereferences"
            }
            Err(line) => {
                r.h.cmdline(line);
                false
            }
        };
        assert!(r.h.s.running.is_none(), "{step}: never prompts");
        assert_eq!(r.h.head(), head + u64::from(!reads), "{step}: exactly one transaction (none for a read)");
        let head = r.h.head();
        for (page, want) in [(r.supply, want_s), (r.field, want_f)] {
            assert_eq!(listed_text(&mut r.h, page), want, "{step}: cablereferences");
            assert_eq!(drawn_text(&mut r.h, page).as_deref(), Some(want), "{step}: the drawing shows it");
            let doc = r.h.doc();
            assert_eq!(markers_on_page(&doc, page, &ecad_engine::styles::draw::LOOK)[0].text, want, "{step}: derived");
        }
        assert_eq!(r.h.head(), head, "{step}: the texts recorded nothing");
    }
    // Renames show in the hover (the title), not in the marker text.
    let rid = ref_on(&mut r.h, r.field).unwrap();
    let lines = ecad_electrical::references::cables::hover_lines(&r.h.doc(), rid).unwrap();
    assert!(lines.iter().any(|l| l.contains("\"Fält ⚡ 電源\"")), "{lines:?}");
    // Same title, same position: no transaction.
    let head = r.h.head();
    let v = r.h.run("renamepage", json!({"page": s, "title": "Fält ⚡ 電源"})).unwrap();
    assert_eq!(v["changed"], false);
    let idx = r.h.doc().page_order().iter().position(|p| *p == r.supply).unwrap() + 1;
    let v = r.h.run("movepage", json!({"page": s, "index": idx})).unwrap();
    assert_eq!(v["changed"], false);
    assert_eq!(r.h.head(), head);
}

/// Moving one end's point (MOVE) changes the other end's column; the moved end's own text
/// keeps naming its partner.
#[test]
fn moving_a_reference_point_changes_the_other_ends_column() {
    let mut r = connected_pages(SEED_PAGES + 5);
    r.h.activate(r.supply);
    let rid = ref_on(&mut r.h, r.supply).unwrap();
    let point = r.h.doc().representations()[&rid].items[0];
    let hp = r.h.handle_of(r.supply, point);
    // (delta, expected Field text after it)
    for (dx, want) in [(40.0, "1/F2"), (-200.0, "1/F1"), (1e6, "1/F8")] {
        let head = r.h.head();
        r.h.run("move", json!({"handles": [hp.hex()], "delta": [dx, 0]})).unwrap();
        assert_eq!(r.h.head(), head + 1);
        assert_eq!(drawn_text(&mut r.h, r.field).as_deref(), Some(want), "after moving by {dx}");
        assert_eq!(drawn_text(&mut r.h, r.supply).as_deref(), Some("2/F1"));
    }
}

// ---------------------------------------------------------------- erase and delete

/// Erasing only the other end's reference point makes this end an orphan (red ring, red
/// `?`, diagnostic); undo restores the link with the same IDs; redo orphans it again.
#[test]
fn erasing_the_other_end_orphans_this_one_and_undo_redo_round_trip() {
    let mut r = paired_pages(SEED_PAGES + 6);
    let ring = |h: &mut H, page: PageId| {
        let u = uid(h, page);
        h.p(|p| overlay_marks(p, u)).into_iter().filter(|m| m.shape == MarkShape::Ring && m.stroke == 2.0).collect::<Vec<_>>()
    };
    let linked_colour = ring(&mut r.h, r.supply)[0].color;
    r.h.activate(r.field);
    let fid = ref_on(&mut r.h, r.field).unwrap();
    let point = r.h.doc().representations()[&fid].items[0];
    let hp = r.h.handle_of(r.field, point);
    let linked = r.h.doc();
    r.h.run("erase", json!({"handles": [hp.hex()]})).unwrap();
    let orphaned = r.h.doc();
    assert!(ref_on(&mut r.h, r.field).is_none(), "Field's reference is gone");
    assert_eq!(drawn_text(&mut r.h, r.supply).as_deref(), Some("?"));
    // An orphan is the painted error disc, not a ring in another colour.
    assert!(ring(&mut r.h, r.supply).is_empty(), "no linked ring");
    let su = uid(&mut r.h, r.supply);
    let painted = r.h.p(|p| ecad_engine::cables::draw::painted_marks(p, su));
    assert!(painted.iter().any(|m| matches!(m, ecad_engine::cables::draw::Painted::Error(_))), "{painted:?}");
    let sid = ref_on(&mut r.h, r.supply).unwrap();
    let text = r.h.p(|p| p.pages[&r.supply].map.ref_text(sid)).unwrap();
    let e = r.h.pv(|p, pg| pg.entities_of(p, r.supply)).into_iter().find(|e| e.handle == text).unwrap();
    assert_eq!(format!("{:?}", e.common.color), format!("{:?}", ecad_canvas::doc::color::Color::Index(1)), "red text");
    assert_eq!(diagnostics(&orphaned), vec!["Orphan: cable -C01 on page 1 (?)".to_string()]);
    // The wires and their attachments stay: only the reference went.
    assert_eq!(orphaned.wires(), linked.wires());
    assert_eq!(nets(&orphaned), nets(&linked));
    r.h.cmdline("u");
    assert_eq!(r.h.doc(), linked, "undo restores the link, same IDs");
    assert_eq!(drawn_text(&mut r.h, r.supply).as_deref(), Some("2/F1"));
    assert_eq!(ring(&mut r.h, r.supply)[0].color, linked_colour);
    assert_eq!(diagnostics(&r.h.doc()), vec!["No orphan references.".to_string()]);
    r.h.cmdline("redo");
    assert_eq!(r.h.doc(), orphaned, "redo orphans it again");
}

/// With named points: window-erasing the whole Field drawing orphans Supply and keeps Supply's
/// lines and the cable's cores, but the wires through Field's points go with Field's stubs (a wire
/// runs only from device point to device point);
/// `ecaddelete` of the cable removes both references and keeps every line on both pages;
/// `ecaddelete` of a continued conductor removes its route on every page.
#[test]
fn erase_and_delete_of_cable_drawings_follow_the_section_9_table() {
    let mut r = connected_pages(SEED_PAGES + 7);
    r.h.activate(r.field);
    let linked = r.h.doc();
    let supply_lines: Vec<ecad_model::RouteId> = r.w.iter().map(|w| r.h.route_of(r.supply, *w)).collect();
    let stubs: Vec<ecad_model::RouteId> = r.stubs.iter().map(|(s, _)| *s).collect();
    let handles = continuation_handles(&mut r.h, r.field);
    r.h.run("erase", json!({"handles": handles})).unwrap();
    let doc = r.h.doc();
    assert!(doc.wires().is_empty(), "no wire without Field's lines: {:?}", doc.wires().keys());
    assert!(stubs.iter().all(|s| !doc.routes().contains_key(s)), "Field's stubs erased");
    for l in &supply_lines {
        assert_eq!(doc.routes()[l].points, linked.routes()[l].points, "Supply's line stays");
    }
    assert_eq!(doc.cables()[&r.c1].cores.len(), linked.cables()[&r.c1].cores.len(), "the cable keeps its cores");
    assert_eq!(drawn_text(&mut r.h, r.supply).as_deref(), Some("?"));
    r.h.cmdline("u");
    assert_eq!(r.h.doc(), linked);
    // ecaddelete {cable}: both references and slashes go; the lines on both pages stay.
    r.h.run("ecaddelete", json!({"cable": r.c1.hex()})).unwrap();
    let doc = r.h.doc();
    assert!(cable_references(&doc).is_empty(), "both references removed");
    for l in supply_lines.iter().chain(&stubs) {
        assert_eq!(doc.routes().get(l).map(|x| &x.points), linked.routes().get(l).map(|x| &x.points), "lines stay on both pages");
    }
    r.h.cmdline("u");
    assert_eq!(r.h.doc(), linked);
    // A continued wire runs as a line on each page: `ecaddelete {conductor}` refuses it as any wire
    // drawn as more than one line; erasing its line on each page removes it, and the references
    // stay linked.
    let head = r.h.head();
    let e = r.h.run("ecaddelete", json!({"wire": r.w[1].hex()}));
    assert_eq!(e, Err("This wire is not drawn as one line between its two points; erase the lines it runs along instead.".to_string()));
    assert_eq!(r.h.head(), head);
    for (page, line) in [(r.supply, supply_lines[1]), (r.field, stubs[1])] {
        r.h.activate(page);
        let h = r.h.line_handle(page, line);
        r.h.run("erase", json!({"handles": [h.hex()]})).unwrap();
    }
    let doc = r.h.doc();
    assert!(!doc.wires().contains_key(&r.w[1]), "the wire is gone");
    assert!(ecad_electrical::references::cables::route_pages(&doc, r.w[1]).is_empty());
    assert_eq!(drawn_text(&mut r.h, r.supply).as_deref(), Some("2/F1"));
    let v = r.h.run("cablereferences", json!({})).unwrap();
    assert!(v["references"].as_array().unwrap().iter().all(|x| x["wires_here"] == 2), "{v}");
}

// ---------------------------------------------------------------- save, close and reopen

/// Save to disk (a folder with a space and non-ASCII letters), close, reopen: the same
/// document, the same `cablereferences`, the same drawn texts on both pages; replay equals live; the
/// snapshot at every earlier sequence number replays without error.
#[test]
fn save_close_reopen_and_replay_give_the_same_cable_drawings_and_references() {
    let dir = TempDir::new("reopen");
    let mut r = connected_pages(SEED_PAGES + 8);
    r.h.run("movepage", json!({"page": r.field.hex(), "index": 1})).unwrap();
    r.h.run("renamepage", json!({"page": r.supply.hex(), "title": "Fält ⚡ 電源"})).unwrap();
    r.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.path("two pages.ecadproj");
    r.h.run("saveas", json!({"path": path})).unwrap();
    let doc = r.h.doc();
    let references = r.h.run("cablereferences", json!({})).unwrap();
    let texts = [drawn_text(&mut r.h, r.supply), drawn_text(&mut r.h, r.field)];
    assert_eq!(texts, [Some("2/F1".to_string()), Some("1/F2".to_string())]);
    let head = r.h.head();
    for seq in 0..=head {
        let snap = r.h.project.snapshot(&mut r.h.s, Some(seq));
        assert!(snap.is_ok(), "snapshot at {seq}: {snap:?}");
    }
    close_all(&mut r.h.s);
    drop(r);
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &path, SEED_PAGES).unwrap();
    assert!(!summary.contains("read-only"), "{summary}");
    let mut h = H { s, project, trail: Vec::new() };
    assert_eq!(h.doc(), doc, "same document");
    assert!(h.p(|p| p.ledger.replay_matches().unwrap()), "replay equals live");
    assert_eq!(h.run("cablereferences", json!({})).unwrap(), references, "same references");
    for page in doc.page_order().to_vec() {
        if h.p(|p| p.pages.get(&page).and_then(|v| v.uid)).is_none() {
            h.run("openpage", json!({"page": page.hex()})).unwrap();
        }
    }
    let supply = doc.page_order()[1];
    let field = doc.page_order()[0];
    assert_eq!([drawn_text(&mut h, supply), drawn_text(&mut h, field)], texts, "same drawn texts");
    h.check();
}

// ---------------------------------------------------------------- go to and hover

/// `cablegoto` never records, never prompts, opens a closed target page and selects the other
/// end; it works on a read-only project, where `addreference` is refused.
#[test]
fn cablegoto_opens_a_closed_page_and_works_read_only() {
    let dir = TempDir::new("goto");
    let mut r = connected_pages(SEED_PAGES + 9);
    r.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.path("shared.ecadproj");
    r.h.run("saveas", json!({"path": path})).unwrap();
    // Close Field's tab, then jump to it from Supply by the typed JSON form.
    let fu = uid(&mut r.h, r.field);
    let idx = r.h.s.docs.iter().position(|d| d.uid == fu).unwrap();
    r.h.s.execute("close", &json!({"index": idx})).unwrap();
    assert!(r.h.p(|p| p.pages.get(&r.field).and_then(|v| v.uid)).is_none(), "Field is closed");
    r.h.activate(r.supply);
    let sid = ref_on(&mut r.h, r.supply).unwrap();
    let head = r.h.head();
    r.h.cmdline(&format!("cablegoto {{\"reference\":\"{}\"}}", sid.hex()));
    assert!(r.h.s.running.is_none(), "never prompts");
    assert_eq!(r.h.head(), head, "records nothing");
    let fu = uid(&mut r.h, r.field);
    assert_eq!(r.h.s.state().unwrap().uid, fu, "Field opened and current");
    let fid = ref_on(&mut r.h, r.field).unwrap();
    let point = r.h.doc().representations()[&fid].items[0];
    assert_eq!(r.h.s.selection(), vec![r.h.handle_of(r.field, point)], "the other end is selected");
    close_all(&mut r.h.s);
    drop(r);
    // A second session opens the same file read-only.
    let mut s1 = Session::empty();
    let (_p1, _) = ProjectHandle::open_file(&mut s1, &path, 1).unwrap();
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &path, 2).unwrap();
    assert!(summary.contains("read-only"), "{summary}");
    let mut h = H { s, project, trail: Vec::new() };
    let doc = h.doc();
    let references = cable_references(&doc);
    let (s_ref, f_ref) = (references[0].reference, references[1].reference);
    let head = h.head();
    let v = h.run("cablegoto", json!({"reference": s_ref.hex()})).unwrap();
    assert_eq!(v["reference"], json!(f_ref.hex()));
    assert_eq!(h.head(), head);
    assert!(h.run("cablereferences", json!({})).is_ok());
    // Editing commands follow `wire` on a read-only project: refused, or edits in memory only;
    // never a crash, and never the file.
    let file = std::fs::read(&path).unwrap();
    let w = h.run("wire", json!({"points": [[0, 40], [60, 40]]})).is_ok();
    let cr = h.run("addreference", json!({"cable": references[0].cable.hex(), "direction": "to", "at": [80, 5]}));
    if !w {
        assert!(cr.is_err(), "addreference refused like wire on a read-only project: {cr:?}");
    }
    assert!(h.write().is_err(), "Save refused read-only");
    assert_eq!(std::fs::read(&path).unwrap(), file, "the other session's file is untouched");
}

/// The hover lens on a reference and on member wires names every drawing of the cable.
#[test]
fn hover_on_member_wires_names_the_other_drawing() {
    let mut r = connected_pages(SEED_PAGES + 10);
    for (page, other) in [(r.supply, "Also drawn on page 2"), (r.field, "Also drawn on page 1")] {
        r.h.activate(page);
        let route = r.h.route_handle(page, r.w[0]);
        let u = uid(&mut r.h, page);
        let lines = r.h.p(|p| hover_lines(p, u, route)).unwrap();
        assert!(lines.iter().any(|l| l.contains(other)), "{lines:?}");
        assert!(lines.len() <= 12, "{lines:?}");
    }
    // The slash on Field lists both pages and both references.
    let doc = r.h.doc();
    let slash = doc.representations().iter().find(|(_, x)| x.page == r.field && x.role == ecad_model::Role::Slash).map(|(_, x)| x.items[0]).unwrap();
    let hs = r.h.handle_of(r.field, slash);
    let u = uid(&mut r.h, r.field);
    let lines = r.h.p(|p| hover_lines(p, u, hs)).unwrap();
    assert!(lines.iter().any(|l| l.contains("Drawn on: page 1, page 2")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("1/F2") && l.contains("2/F1")), "{lines:?}");
}

// ---------------------------------------------------------------- one route per conductor per page

/// Edits work per page when a conductor has a route on two pages. Disconnect and Connect on Field
/// act on Field only; moving K2 drags only the Field stub ends (the harness
/// asserts no mismatch on any page after each step); a slash across the stubs is refused.
#[test]
fn per_page_edits_touch_only_the_page_they_are_made_on() {
    let mut r = connected_pages(SEED_PAGES + 11);
    r.h.activate(r.field);
    // Disconnecting the stub ends the wire through it and connecting makes it again (a wire is
    // made of its lines), so Supply's line is followed by its route ID.
    let line = r.h.route_of(r.supply, r.w[0]);
    let supply_route = r.h.doc().routes()[&line].clone();
    let (stub, end) = r.stubs[0].clone();
    r.h.run("disconnect", json!({"route": stub.hex(), "end": end})).unwrap();
    assert_eq!(r.h.doc().routes()[&line], supply_route, "Supply's route untouched");
    r.h.run("connect", json!({"route": stub.hex(), "end": end, "connection_point": r.k2[0].hex()})).unwrap();
    // Move K2 (its outline lines) down 20: Field's stub ends follow, Supply's routes do not.
    let doc = r.h.doc();
    let k2 = doc.connection_points()[&r.k2[0]].device().unwrap();
    let handles = r.h.rep_handles(r.field, k2);
    r.h.run("move", json!({"handles": handles, "delta": [0, -20]})).unwrap();
    assert_eq!(r.h.doc().routes()[&line], supply_route, "Supply's route untouched by the drag");
    let b = r.h.doc().routes()[&stub].end_points().map(|[_, b]| b);
    assert_eq!(b, Some(r.h.connection_point_pos(r.field, r.k2[0])), "Field's stub end followed K2");
    // A slash across the Field stubs: they are already members of C1.
    let head = r.h.head();
    let e = r.h.run("cableslash", json!({"from": [28, -30], "to": [32, 30]}));
    assert!(e.is_err(), "{e:?}");
    assert_eq!(r.h.head(), head);
    let n = nets(&r.h.doc());
    assert_eq!(n.iter().filter(|x| !x.wires.is_empty()).count(), 3);
}

// ---------------------------------------------------------------- forms and hostile input

/// Esc or Enter at every step of the interactive forms writes nothing; `U` steps back.
#[test]
fn escape_and_undo_steps_of_the_interactive_forms_write_nothing() {
    let mut r = referenced(SEED_PAGES + 12);
    r.h.activate(r.field);
    let _ = r.h.s.zoom_extents();
    let before = r.h.doc();
    let head = r.h.head();
    // (keys after starting, then the ending key)
    for end in [Input::Cancel, Input::Enter] {
        r.h.s.start("addreference").unwrap();
        r.h.s.input(Input::Enter).unwrap();
        assert_eq!(prompt(&r.h), "Specify reference point or [Undo]:");
        click(&mut r.h, 20.0, 5.0);
        assert!(prompt(&r.h).starts_with("Specify direction and length"), "{}", prompt(&r.h));
        r.h.s.cmdline("U").unwrap(); // typed, as a user does
        assert_eq!(prompt(&r.h), "Specify reference point or [Undo]:", "U drops the point");
        click(&mut r.h, 20.0, 5.0);
        let _ = r.h.s.input(end.clone());
        if r.h.s.running.is_some() {
            let _ = r.h.s.input(Input::Cancel);
        }
        assert!(r.h.s.running.is_none(), "{end:?} ends the command");
        assert_eq!(r.h.head(), head, "{end:?}: nothing written");
        assert_eq!(r.h.doc(), before);
        r.h.check();
    }
    r.h.activate(r.supply);
    r.h.s.start("addreference").unwrap();
    click(&mut r.h, 30.0, 7.5);
    let _ = r.h.s.input(Input::Cancel);
    assert!(r.h.s.running.is_none());
    assert_eq!(r.h.head(), head, "Esc in addreference writes nothing");
}

/// Every JSON form, given hostile values in each parameter (and as a whole), either refuses
/// in words or records at most one transaction; it never prompts and never panics (a panic
/// caught by the engine's guard shows as an internal error and fails here). The harness checks
/// replay, projection and handle maps after every call.
#[test]
fn hostile_json_values_in_every_parameter_never_panic_or_prompt() {
    let mut r = continued_pages(SEED_PAGES + 13);
    r.h.activate(r.supply);
    let c1 = r.c1.hex();
    let sref = ref_on(&mut r.h, r.supply).unwrap().hex();
    let page = r.supply.hex();
    let long = "x".repeat(100_000);
    let garbage: Vec<Value> = vec![
        Value::Null,
        json!(true),
        json!(0),
        json!(-1),
        json!(1.5),
        json!(1e308),
        json!(-1e308),
        json!(u64::MAX),
        json!(i64::MIN),
        json!(""),
        json!("zz"),
        json!("0"),
        json!("ffffffffffffffffffffffffffffffffffffffff"),
        json!("-1"),
        json!("😀 ⚡ Fält"),
        json!("\u{0}\u{7}\r\n"),
        json!(long),
        json!([]),
        json!([1]),
        json!([1, 2, 3]),
        json!([1e308, 1e308]),
        json!([-1e12, 1e12]),
        json!([1e12, 1e12]),
        json!(["1", "2"]),
        json!([null, null]),
        json!([[1, 2], [3, 4]]),
        json!({}),
        json!({"x": 1, "y": 2}),
    ];
    let bases: Vec<(&str, Value)> = vec![
        ("addreference", json!({"cable": c1, "direction": "to", "at": [80, 5]})),
        ("addreference", json!({"cable": c1, "direction": "from", "link": "auto", "at": [20, 50], "toward": [40, 50], "members": [r.w[0].hex()]})),
        ("cablegoto", json!({"reference": sref})),
        ("cablereferences", json!({"cable": c1})),
        ("renamepage", json!({"page": page, "title": "T"})),
        ("movepage", json!({"page": page, "index": 2})),
    ];
    let mut calls = 0;
    for (cmd, base) in &bases {
        let keys: Vec<String> = base.as_object().unwrap().keys().cloned().collect();
        let mut cases: Vec<Value> = garbage.clone();
        for k in &keys {
            for g in &garbage {
                let mut p = base.clone();
                p[k.as_str()] = g.clone();
                cases.push(p);
            }
        }
        for params in cases {
            let head = r.h.head();
            let what = format!("{cmd} {}", params.to_string().chars().take(160).collect::<String>());
            let res = r.h.run(cmd, params);
            calls += 1;
            assert!(r.h.s.running.is_none(), "{what}: prompted");
            match res {
                Err(e) => {
                    no_internal_error(&e, &what);
                    assert!(!e.trim().is_empty(), "{what}: empty error");
                    assert_eq!(r.h.head(), head, "{what}: a refusal recorded something");
                }
                Ok(_) => {
                    // An accepted call (for example a valid title): undo it to keep later rows comparable.
                    if r.h.head() > head {
                        r.h.cmdline("u");
                    }
                }
            }
            r.h.activate(r.supply);
        }
    }
    assert!(calls > 300, "{calls}");
    assert!(!r.h.s.log.iter().any(|l| l.contains("Internal error")), "a guarded panic was logged");
}

fn ref_rep(subject: Subject, page: PageId, items: Vec<ItemId>) -> Representation {
    Representation {
        texts: Default::default(),
        description: None,
        subject,
        page,
        form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::From, link: None },
        role: ecad_model::Role::Reference,
        items,
        connection_points: Default::default(),
        locked: false,
    }
}

/// Add a reference representation holding one Point item to a hand-built document.
fn add_ref(doc: &mut Document, n: u128, at: Pt, page: PageId, subject: Subject) {
    add_refs(doc, std::iter::once((n, at)), page, subject);
}

/// Adds many references in ONE `edit_parts` call (each call rebuilds every index).
fn add_refs(doc: &mut Document, refs: impl IntoIterator<Item = (u128, Pt)>, page: PageId, subject: Subject) {
    let style = doc.items().values().next().unwrap().style.clone();
    doc.edit_parts(|parts| {
        for (n, at) in refs {
            let item = ItemId::from(0xdead_0000 + n);
            parts.items.insert(item, Item::new(page, style.clone(), ItemKind::Primitive(Primitive::Point { at })));
            parts.representations.insert(RepresentationId::from(0xbeef_0000 + n), ref_rep(subject, page, vec![item]));
        }
    });
}

/// Hand-built (hostile) documents, as a file could hold, derive, draw, hover, diagnose and
/// inspect without panicking: references with no item, a Line item, a non-finite or huge point,
/// a missing cable, a missing member conductor, several on one page, a page in no page order,
/// one item shared by two references, and many references of one cable (bounded time).
#[test]
fn hostile_documents_never_panic() {
    let base = paired_pages(SEED_PAGES + 14).h.doc();
    let cable = *base.cables().keys().next().unwrap();
    let page = base.page_order()[0];
    type Mutate = Box<dyn Fn(&mut Document)>;
    let rows: Vec<(&str, Mutate)> = vec![
        (
            "no item",
            Box::new(move |d| {
                d.edit_parts(|parts| {
                    parts.representations.insert(RepresentationId::from(0xbeef_0001), ref_rep(Subject::Cable(cable), page, vec![]));
                });
            }),
        ),
        (
            "a Line item",
            Box::new(move |d| {
                let item = ItemId::from(0xdead_0002);
                let style = d.items().values().next().unwrap().style.clone();
                d.edit_parts(|parts| {
                    parts
                        .items
                        .insert(item, Item::new(page, style, ItemKind::Primitive(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(1.0, 1.0) })));
                });
                d.edit_parts(|parts| {
                    parts.representations.insert(RepresentationId::from(0xbeef_0002), ref_rep(Subject::Cable(cable), page, vec![item]));
                });
            }),
        ),
        ("NaN point", Box::new(move |d| add_ref(d, 3, Pt::new(f64::NAN, 0.0), page, Subject::Cable(cable)))),
        ("infinite point", Box::new(move |d| add_ref(d, 4, Pt::new(f64::INFINITY, f64::NEG_INFINITY), page, Subject::Cable(cable)))),
        ("huge point", Box::new(move |d| add_ref(d, 5, Pt::new(-1e300, 1e300), page, Subject::Cable(cable)))),
        ("missing cable", Box::new(move |d| add_ref(d, 6, Pt::new(1.0, 1.0), page, Subject::Cable(CableId::from(77))))),
        (
            "missing member conductor",
            Box::new(move |d| {
                d.edit_parts(|parts| {
                    if let Some(c) = parts.cables.get_mut(&cable) {
                        c.cores.push(Core { position: ecad_model::CorePosition::Wire(WireId::from(88)), ..c.cores[0].clone() });
                    }
                });
            }),
        ),
        (
            "three on one page",
            Box::new(move |d| {
                add_ref(d, 7, Pt::new(10.0, 0.0), page, Subject::Cable(cable));
                add_ref(d, 8, Pt::new(10.0, 0.0), page, Subject::Cable(cable));
            }),
        ),
        (
            "page in no order",
            Box::new(move |d| {
                let lost = PageId::from(99);
                d.edit_parts(|parts| {
                    parts.pages.insert(lost, Page::titled("lost").unwrap());
                });
                add_ref(d, 9, Pt::new(0.0, 0.0), lost, Subject::Cable(cable));
            }),
        ),
        ("page missing entirely", Box::new(move |d| add_ref(d, 10, Pt::new(0.0, 0.0), PageId::from(98), Subject::Cable(cable)))),
        (
            "one item in two references",
            Box::new(move |d| {
                add_ref(d, 11, Pt::new(3.0, 3.0), page, Subject::Cable(cable));
                let item = ItemId::from(0xdead_0000 + 11);
                d.edit_parts(|parts| {
                    parts.representations.insert(RepresentationId::from(0xbeef_1011), ref_rep(Subject::Cable(cable), page, vec![item]));
                });
            }),
        ),
        (
            "reference of a conductor, not a cable",
            Box::new(move |d| {
                // The paired fixture's lines are loose (no wire until continued): a wire ID
                // that names nothing is as hostile.
                let w = d.wires().keys().next().copied().unwrap_or(WireId::from(0xbad_0012));
                add_ref(d, 12, Pt::new(3.0, 3.0), page, Subject::Wire(w));
            }),
        ),
        (
            "a cable with no members",
            Box::new(move |d| {
                d.edit_parts(|parts| {
                    if let Some(c) = parts.cables.get_mut(&cable) {
                        c.cores.clear();
                    }
                });
            }),
        ),
        (
            "empty title, all pages unordered",
            Box::new(move |d| {
                d.edit_parts(|parts| {
                    for p in parts.pages.values_mut() {
                        p.title = ecad_model::PageTitle::new("-").unwrap();
                    }
                });
                d.edit_parts(|parts| {
                    parts.page_order.clear();
                });
            }),
        ),
        (
            "1 000 references of one cable",
            Box::new(move |d| {
                add_refs(d, (0..1_000u128).map(|n| (100_000 + n, Pt::new(n as f64, 0.0))), page, Subject::Cable(cable));
            }),
        ),
    ];
    for (row, mutate) in rows {
        let mut doc = base.clone();
        mutate(&mut doc);
        let started = Instant::now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let references = cable_references(&doc);
            let pages: Vec<PageId> = doc.pages().keys().copied().collect();
            for p in &pages {
                let _ = markers_on_page(&doc, *p, &ecad_engine::styles::draw::LOOK);
                // The references' leaving ends are folded into the cable's drawing.
                let _ = ecad_engine::cables::views::drawings_on_page(&doc, *p, &Default::default(), 1e-6);
                let _ = project_page(
                    &doc,
                    *p,
                    &Drawing::new_metric(),
                    &HandleMap::default(),
                    ecad_engine::project::engine_views().report_models(&doc).as_ref(),
                );
                let _ = plan_continue(&doc, *p, cable, None, None, Pt::new(0.0, 0.0), Pt::new(10.0, 0.0), 1e-6, &ecad_engine::styles::draw::LOOK);
                let _ = ecad_electrical::references::cables::check_reference(&doc, *p, cable, ecad_model::objects::aid::ReferenceDirection::To);
            }
            let _ = diagnostics(&doc);
            for r in references.iter().take(50) {
                let _ = ecad_electrical::references::cables::hover_lines(&doc, r.reference);
            }
            let _ = ecad_electrical::references::cables::reference_rows(&doc, &references);
            let _ = ecad_electrical::references::cables::over_referenced(&references);
            references.len()
        }));
        assert!(result.is_ok(), "{row}: panicked");
        // A hang guard, not a speed check: about 10 s alone, but over 100 s under a parallel
        // release build, so the limit leaves room for a busy machine.
        assert!(started.elapsed() < Duration::from_secs(300), "{row}: took {:?}", started.elapsed());
    }
}

/// A large cable continues in bounded time, and the hover on its reference stays capped at 12
/// lines.
#[test]
#[ignore = "slow: a 1,000-wire cable, about 16 s"]
fn a_large_cable_continues_in_bounded_time() {
    const N: usize = 1_000;
    let mut h = H::new(SEED_PAGES + 15);
    let supply = h.first_page();
    // Loose lines landed on the left only: a line with a free end carries no wire, and only such
    // a line can continue on another page.
    let lefts: Vec<(f64, f64)> = (0..N).map(|i| (0.0, i as f64)).collect();
    h.points_at(&lefts);
    for i in 0..N {
        let y = i as f64;
        // Straight through the session: the harness's per-step checks would make this quadratic.
        h.s.execute("wire", &json!({"points": [[0.0, y], [60.0, y]]})).unwrap();
    }
    let top = N as f64;
    let c: CableId = id(&h.run("cableslash", json!({"from": [30, -1], "to": [30, top], "tag": "BIG"})).unwrap(), "cable");
    h.run("addreference", json!({"cable": c.hex(), "direction": "to", "at": [65, 5]})).unwrap();
    let field: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(field);
    let started = Instant::now();
    // The command alone: the harness's check after a step replays the whole history.
    let v = h.s.execute("addreference", &json!({"cable": c.hex(), "direction": "from", "link": "auto", "at": [20, 5], "toward": [40, 5]})).unwrap();
    let took = started.elapsed();
    h.check();
    assert_eq!(v["routes"].as_array().map(Vec::len), Some(N));
    assert!(took < Duration::from_secs(20), "continuing {N} wires took {took:?}");
    let rid = ref_on(&mut h, supply).unwrap();
    h.activate(supply);
    let u = uid(&mut h, supply);
    let text = h.p(|p| p.pages[&supply].map.ref_text(rid)).unwrap();
    let started = Instant::now();
    let lines = h.p(|p| hover_lines(p, u, text)).unwrap();
    assert!(lines.len() <= 12, "{}", lines.len());
    assert!(started.elapsed() < Duration::from_secs(5), "hover took {:?}", started.elapsed());
}

/// References are made only by the commands: COPY of a reference point, of its text, or
/// of the whole Field drawing never gives a cable another one; every such call is refused or leaves the references as they were.
#[test]
fn copying_reference_drawings_never_makes_a_third_reference() {
    // (row, page, what to select)
    let rows: Vec<(&str, bool)> = vec![("the reference point", false), ("the whole continuation", true)];
    for (row, whole) in rows {
        let mut r = connected_pages(SEED_PAGES + 16);
        r.h.activate(r.field);
        let fid = ref_on(&mut r.h, r.field).unwrap();
        let handles: Vec<String> = if whole {
            continuation_handles(&mut r.h, r.field)
        } else {
            let point = r.h.doc().representations()[&fid].items[0];
            vec![r.h.handle_of(r.field, point).hex()]
        };
        let before = cable_references(&r.h.doc()).len();
        let res = r.h.run("copy", json!({"handles": handles, "delta": [0, 40]}));
        if let Err(e) = &res {
            no_internal_error(e, row);
        }
        let doc = r.h.doc();
        let references = cable_references(&doc);
        assert_eq!(references.len(), before, "{row}: COPY {res:?} changed the number of references: {references:#?}");
        assert!(ecad_electrical::references::cables::over_referenced(&references).is_empty(), "{row}: over-referenced after COPY");
    }
    // The text: refused as derived.
    let mut r = connected_pages(SEED_PAGES + 17);
    r.h.activate(r.field);
    let fid = ref_on(&mut r.h, r.field).unwrap();
    let text = r.h.p(|p| p.pages[&r.field].map.ref_text(fid)).unwrap();
    let head = r.h.head();
    for (cmd, params) in
        [("copy", json!({"handles": [text.hex()], "delta": [0, 40]})), ("rotate", json!({"handles": [text.hex()], "base": [0, 0], "angle": 90}))]
    {
        let res = r.h.run(cmd, params);
        if let Err(e) = &res {
            no_internal_error(e, cmd);
        }
        assert_eq!(r.h.head(), head, "{cmd} of the derived text recorded something: {res:?}");
    }
}

/// Picking a reference's point or text jumps. On the continued end the middle stub starts exactly
/// at the reference point, so a click on the point must still pick the reference, not the stub.
/// A click on the text jumps too.
#[test]
fn clicking_the_continued_ends_point_or_text_jumps() {
    // (row, page the click is on, where)
    let rows: Vec<(&str, bool, (f64, f64))> = vec![
        ("Field's point, where the middle stub starts", true, (20.0, 5.0)),
        // The text sits in the cable's flag, just right of and above the point.
        ("Field's text", true, (21.5, 6.0)),
        ("Supply's point", false, (65.0, 5.0)),
        ("Supply's text", false, (66.5, 6.0)),
    ];
    let mut failures = Vec::new();
    for (row, on_field, (x, y)) in rows {
        let mut r = connected_pages(SEED_PAGES + 18);
        let (from, to) = if on_field { (r.field, r.supply) } else { (r.supply, r.field) };
        r.h.s.viewport_px = (1280.0, 800.0);
        r.h.activate(from);
        let _ = r.h.s.zoom_extents();
        r.h.s.set_selection(Vec::new());
        r.h.s.start("cablegoto").unwrap();
        assert_eq!(prompt(&r.h), "Select a reference:");
        let n = r.h.s.log.len();
        click(&mut r.h, x, y);
        let want = uid(&mut r.h, to);
        let now = r.h.s.state().unwrap().uid;
        if now != want {
            failures.push(format!("{row}: no jump; said {:?}", r.h.s.log.get(n..).unwrap_or_default()));
        }
        r.h.s.cancel();
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Never-crash (input-sized work is bounded): a hostile file whose one cable has many references.
/// Keeping every partner would grow with the square of the count (20 000 references: 400 million
/// partner entries, about 6.4 GB, on every draw); each reference keeps at most 3 partner IDs and a
/// count, so time and memory are linear; the debugger's diagnostics stay
/// quick too.
#[test]
#[ignore = "slow: up to 20,000 references of one cable"]
fn many_references_of_one_cable_derive_in_bounded_time() {
    let base = paired_pages(SEED_PAGES + 19).h.doc();
    let cable = *base.cables().keys().next().unwrap();
    let page = base.page_order()[0];
    // (references added, seconds allowed for one derivation)
    for (n, secs) in [(2_000u128, 2u64), (20_000, 5)] {
        let mut doc = base.clone();
        add_refs(&mut doc, (0..n).map(|i| (1_000_000 + i, Pt::new(i as f64, 0.0))), page, Subject::Cable(cable));
        let started = Instant::now();
        let references = cable_references(&doc);
        let took = started.elapsed();
        let partners: usize = references.iter().map(|r| r.partners.len()).sum();
        eprintln!("{n} references: {took:?}, {partners} partner entries");
        assert!(took < Duration::from_secs(secs), "{n} references: one derivation took {took:?} ({partners} partner entries)");
        assert!(partners <= 3 * references.len(), "{partners} partner entries for {} references", references.len());
        let started = Instant::now();
        let lines = diagnostics(&doc);
        assert!(started.elapsed() < Duration::from_secs(secs), "diagnostics took {:?}", started.elapsed());
        assert!(lines.iter().any(|l| l.contains("references; at most 64 are supported.")), "{lines:?}");
    }
}

/// With named points, a stub's end lands on its core's point on this page's reference, never on a
/// connection point of another page. Erasing the reference takes the
/// points, so those ends are free here: grey "loose" squares, no green dot where nothing is
/// connected; the ends on K2 keep their dots.
#[test]
fn an_end_freed_by_erasing_its_reference_shows_as_loose_here() {
    let mut r = connected_pages(SEED_PAGES + 20);
    r.h.activate(r.field);
    let fid = ref_on(&mut r.h, r.field).unwrap();
    let point = r.h.doc().representations()[&fid].items[0];
    let hp = r.h.handle_of(r.field, point);
    r.h.run("erase", json!({"handles": [hp.hex()]})).unwrap();
    let u = uid(&mut r.h, r.field);
    let marks = r.h.p(|p| overlay_marks(p, u));
    let at_20: Vec<_> = marks.iter().filter(|m| (m.at.x - 20.0).abs() < 1e-9 && m.shape != MarkShape::Ring).collect();
    assert_eq!(at_20.len(), 3, "{at_20:?}");
    assert!(at_20.iter().all(|m| m.shape == MarkShape::Square), "loose, not connected: {at_20:?}");
    let dots_at_k2 = marks.iter().filter(|m| m.shape == MarkShape::Dot && (m.at.x - 100.0).abs() < 1e-9).count();
    assert_eq!(dots_at_k2, 3, "the ends connected here keep their dots");
}
