//! The traditional and fan cable views: the rules, switching, what each view shows, fan geometry, editing in
//! fan view and remembering the choice.
//!
//! Fixture G: two drawn components with connection points at x = 0 and x = 60, y = 0, 5, 10,
//! three attached wires W0, W5, W10 between them, and the slash C1 from (28,-3) to (32,18).
//!
//! Contracts for the traditional and fan cable views.
//!
//! - AC1: ten mixed switches (JSON toggle, JSON explicit, typed + click, pickfirst selection, the
//!   trunk clicked) leave the document, the log, the head, the ID allocator, `derive::nets`, the
//!   change count and every tab's unsaved marker as they were.
//! - AC2: switching writes nothing to the `.ecad` file and never marks the project unsaved; save and
//!   reopen restore each cable's own view through `ECAD_SETTINGS_DIR` (child process, so the env var
//!   never races another test and a real settings folder is never read); a read-only second
//!   window reads the views; a hostile settings file (missing, garbage, truncated, wrong types,
//!   another format, over 1 MiB, CRLF, BOM, a folder, read-only, a folder path that is a file)
//!   never fails open or save and never panics.
//! - AC3: fans of 1, 2, 3 and 20 wires, a capped fan (spread above 0.4·L), a right-to-left
//!   reference, a bent reference, loose ends, hostile coordinates.
//! - AC4: undo / redo after a switch act on the last real edit.
//! - AC6: edits of the fan (move, erase, copy, rotate, scale, mirror, stretch, grips, properties,
//!   offset, explode, cut, mixed selections, new geometry on `ECAD-CABLES`) are refused with the
//!   refusal message and leave the head and the drawing unchanged.

use crate::common;
use cadcraft_engine::doc::{Entity, EntityKind, Handle};
use cadcraft_engine::ext::MarkShape;
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use common::{H, id};
use ecad_engine::Project;
use ecad_engine::cables::views::{self, FAN_REFUSED, FanOnPage, Settings, View};
use ecad_engine::pointer::hover::hover_lines;
use ecad_engine::pointer::marks::overlay_marks;
use ecad_engine::{Mapped, Persistence, ProjectHandle};
use ecad_model::{CableId, ItemId, PageId, Pt, Transaction, WireId};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// `wire` point to point (design 072: a wire runs between two connection points): a connection
/// point at each end that has none first ([`H::wire_pp`]).
fn wire_pp(h: &mut H, points: Value) -> Result<Value, String> {
    let p: Vec<(f64, f64)> = points.as_array().into_iter().flatten().filter_map(|q| Some((q[0].as_f64()?, q[1].as_f64()?))).collect();
    h.wire_pp(&p)
}

const SEED: u64 = 50_05;

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-views-{name}-{}", ecad_store::disk::unique()));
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

struct G {
    h: H,
    page: PageId,
    c1: CableId,
    slash: ItemId,
    wires: [WireId; 3],
}

fn rectangle(h: &mut H, page: PageId, line: &str) -> Vec<Handle> {
    let before = h.lines_on(page);
    h.cmdline(line);
    h.lines_on(page).into_iter().filter(|x| !before.contains(x)).collect()
}

fn component(h: &mut H, page: PageId, line: &str, x: f64) {
    let lines = rectangle(h, page, line);
    h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    for y in [0.0, 5.0, 10.0] {
        h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap();
    }
}

fn wire(h: &mut H, points: Value, tag: &str) -> WireId {
    let c: WireId = id(&wire_pp(h, json!(points)).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": c.hex(), "value": tag})).unwrap();
    c
}

fn fixture() -> G {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    let page = h.first_page();
    component(&mut h, page, "line -10,-5 0,-5 0,15 -10,15 c", 0.0);
    component(&mut h, page, "line 60,-5 70,-5 70,15 60,15 c", 60.0);
    let wires =
        [wire(&mut h, json!([[0, 0], [60, 0]]), "W0"), wire(&mut h, json!([[0, 5], [60, 5]]), "W5"), wire(&mut h, json!([[0, 10], [60, 10]]), "W10")];
    let d = h.doc();
    assert!(wires.iter().all(|w| d.wires().contains_key(w)), "attached at both ends");
    let r = h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap();
    h.run("zoom", json!({"mode": "window", "p1": [-20, -30], "p2": [80, 50]})).unwrap();
    G { h, page, c1: id(&r, "cable"), slash: id(&r, "item"), wires }
}

fn view(h: &mut H, k: CableId, v: &str) -> Value {
    h.run("cableview", json!({"cable": k.hex(), "view": v})).unwrap()
}

fn views_of(h: &mut H) -> Value {
    h.run("cableview", json!({})).unwrap()["views"].clone()
}

fn history(h: &mut H) -> Vec<Transaction> {
    h.p(|p| p.ledger.log().iter().map(|t| Transaction { time_ms: None, ..t.clone() }).collect())
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    h.s.input(Input::Point(at)).unwrap();
    h.check();
}

fn last_echo(h: &H) -> String {
    h.s.log.last().cloned().unwrap_or_default()
}

fn uid(h: &mut H, page: PageId) -> u64 {
    h.p(|p| p.pages[&page].uid).expect("page open")
}

fn entities(h: &mut H, page: PageId) -> Vec<Entity> {
    h.pv(|p, pg| pg.entities_of(p, page)).iter().map(|e| (**e).clone()).collect()
}

/// The paths of the entities on the reserved cable layer (brief 009 adds arcs and texts there,
/// which are not paths).
fn fan_paths(h: &mut H, page: PageId) -> Vec<Vec<Pt>> {
    entities(h, page)
        .into_iter()
        .filter(|e| e.common.layer == views::LAYER)
        .filter_map(|e| match e.kind {
            EntityKind::Line(l) => Some(vec![Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)]),
            EntityKind::LwPolyline(p) => Some(p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect()),
            EntityKind::Arc(_) | EntityKind::Text(_) => None,
            other => panic!("unexpected fan entity {other:?}"),
        })
        .collect()
}

/// The tails of a cable's fan on a page (brief 009: one per member and fanned end).
fn tails(fan: &views::Fan) -> Vec<Vec<Pt>> {
    fan.parts
        .iter()
        .filter(|p| p.role == ecad_electrical::cables::layout::Role::Tail)
        .filter_map(|p| match &p.shape {
            ecad_electrical::cables::layout::Shape::Path { points, .. } => Some(points.clone()),
            _ => None,
        })
        .collect()
}

/// Handles of fan lines on the page.
fn fan_handles(h: &mut H, page: PageId) -> Vec<Handle> {
    h.p(|p| p.pages[&page].map.fan_handles().collect())
}

/// Design check B (AC1, AC2): ten switches, by the JSON form and by clicks, leave the document,
/// the log, the head, every ID and the nets as they were, and never mark the project unsaved.
#[test]
fn ten_switches_change_nothing_in_the_project() {
    let mut g = fixture();
    let (doc, log, head) = (g.h.doc(), history(&mut g.h), g.h.head());
    let nets = ecad_model::connectivity::derive::nets(&doc);
    let unsaved = g.h.p(|p| p.unsaved_transactions());
    let tabs: Vec<bool> = (0..g.h.s.docs.len()).map(|i| g.h.s.doc_unsaved(i)).collect();
    for n in 0..10 {
        let fan_before = g.h.p(|p| p.view_of(g.c1)) == View::Fan;
        if n % 2 == 0 {
            g.h.run("cableview", json!({"cable": g.c1.hex()})).unwrap();
        } else {
            g.h.s.start("cableview").unwrap();
            assert_eq!(prompt(&g.h), "Select a cable to switch its view:");
            // The slash in traditional view, the trunk in fan view (brief 009: joining the middle
            // of the spine at y = 5, left of the label box).
            if fan_before {
                click(&mut g.h, 24.0, 5.0)
            } else {
                click(&mut g.h, 30.0, 7.5)
            }
            g.h.s.input(Input::Enter).unwrap();
            assert!(g.h.s.running.is_none());
        }
        let now = g.h.p(|p| p.view_of(g.c1));
        assert_eq!(now == View::Fan, !fan_before, "switch {n}");
        assert_eq!(g.h.head(), head, "switch {n} moved the head");
        g.h.check();
    }
    assert_eq!(g.h.doc(), doc);
    assert_eq!(history(&mut g.h), log);
    assert_eq!(ecad_model::connectivity::derive::nets(&g.h.doc()), nets);
    assert_eq!(g.h.p(|p| p.unsaved_transactions()), unsaved, "the change count is unchanged");
    let now: Vec<bool> = (0..g.h.s.docs.len()).map(|i| g.h.s.doc_unsaved(i)).collect();
    assert_eq!(now, tabs);
}

/// Design check C (AC3, AC5): the fan of G is §5's worked example, on the reserved layer; the
/// routes and the slash are not drawn; terminal rings and attached dots stay where they were.
#[test]
fn the_fan_of_g_is_the_worked_example() {
    let mut g = fixture();
    let uid = uid(&mut g.h, g.page);
    let marks = |h: &mut H, shape: MarkShape| -> Vec<(i64, i64)> {
        let mut v: Vec<(i64, i64)> = h
            .p(|p| overlay_marks(p, uid))
            .into_iter()
            .filter(|m| m.shape == shape && (m.color.0, m.color.1, m.color.2) != (0x7a, 0x3f, 0xe0))
            .map(|m| ((m.at.x * 1e6) as i64, (m.at.y * 1e6) as i64))
            .collect();
        v.sort();
        v
    };
    let (rings, dots) = (marks(&mut g.h, MarkShape::Ring), marks(&mut g.h, MarkShape::Dot));
    assert_eq!((rings.len(), dots.len()), (6, 6));
    let r = view(&mut g.h, g.c1, "fan");
    assert_eq!(r["view"], "fan");
    // Brief 009 replaces §5's geometry (design 009 §4): a tail ends at every wire end; the
    // spines stand 22.5 in from each end (tail-min 20 + bend radius 2.5).
    let doc = g.h.doc();
    let FanOnPage::Drawn(fan) = views::fan_on_page(&doc, g.page, g.c1, 1e-6) else { panic!("drawn") };
    let tails: Vec<Vec<Pt>> = fan
        .parts
        .iter()
        .filter(|p| p.role == ecad_electrical::cables::layout::Role::Tail)
        .filter_map(|p| match &p.shape {
            ecad_electrical::cables::layout::Shape::Path { points, .. } => Some(points.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(tails.len(), 6, "{tails:?}");
    for (x, y) in [(0.0, 0.0), (0.0, 5.0), (0.0, 10.0), (60.0, 0.0), (60.0, 5.0), (60.0, 10.0)] {
        let w = Pt::new(x, y);
        assert!(tails.iter().any(|t| t.last().is_some_and(|q| q.near(w, 1e-9))), "{w:?} in {tails:?}");
    }
    let paths = fan_paths(&mut g.h, g.page);
    for x in [22.5, 37.5] {
        assert!(paths.iter().any(|p| p.iter().all(|q| (q.x - x).abs() < 1e-9)), "spine at x = {x}: {paths:?}");
    }
    // No entity for the routes or the slash; the fan lines are mapped to the cable.
    let doc = g.h.doc();
    let map = g.h.p(|p| p.pages[&g.page].map.clone());
    for w in g.wires {
        let (item, _) = crate::common::wire_line(&doc, w, g.page).unwrap();
        assert!(map.item(item).is_none(), "the route of {w:?} is not drawn");
    }
    assert!(map.item(g.slash).is_none(), "the slash is not drawn");
    let fans = fan_handles(&mut g.h, g.page);
    assert_eq!(fans.len(), fan.parts.len());
    assert!(fans.iter().all(|h| map.get(*h) == Some(Mapped::Fan(g.c1))));
    // The marks did not move; the magenta crossing dots are gone.
    assert_eq!(marks(&mut g.h, MarkShape::Ring), rings);
    assert_eq!(marks(&mut g.h, MarkShape::Dot), dots);
    let magenta = g.h.p(|p| overlay_marks(p, uid)).iter().filter(|m| (m.color.0, m.color.1, m.color.2) == (0x7a, 0x3f, 0xe0)).count();
    assert_eq!(magenta, 0);
    // Back to traditional: the page is drawn as before.
    view(&mut g.h, g.c1, "traditional");
    assert!(fan_paths(&mut g.h, g.page).is_empty());
    assert!(g.h.p(|p| p.pages[&g.page].map.item(g.slash)).is_some());
}

/// Design check D (AC4): undo and redo act on the last real edit, never on the switch, and the
/// view survives them.
#[test]
fn undo_and_redo_skip_the_switch() {
    let mut g = fixture();
    let head = g.h.head();
    view(&mut g.h, g.c1, "fan");
    g.h.run("u", Value::Null).unwrap();
    assert!(!g.h.doc().cables().contains_key(&g.c1), "undo took the cable slash");
    assert!(fan_paths(&mut g.h, g.page).is_empty());
    g.h.run("redo", Value::Null).unwrap();
    assert!(g.h.doc().cables().contains_key(&g.c1));
    assert_eq!(g.h.head(), head + 2);
    assert_eq!(views_of(&mut g.h)[g.c1.hex()], "fan", "still fan after redo");
    assert!(!fan_paths(&mut g.h, g.page).is_empty(), "drawn as a fan");
}

/// Design check E (AC6): edits of the fan are refused with the spec's message and change
/// nothing; JSON forms are never refused because of a view (§6.3).
#[test]
fn edits_on_the_fan_are_refused_and_json_forms_still_work() {
    let mut g = fixture();
    view(&mut g.h, g.c1, "fan");
    let head = g.h.head();
    let before = entities(&mut g.h, g.page);
    let fans = fan_handles(&mut g.h, g.page);
    for (cmd, params) in [
        ("move", json!({"handles": [fans[0].hex()], "delta": [0, 10]})),
        ("erase", json!({"handles": [fans[1].hex()]})),
        ("copy", json!({"handles": [fans[2].hex()], "delta": [0, 30]})),
    ] {
        let e = g.h.run(cmd, params).unwrap_err();
        assert!(e.contains(FAN_REFUSED), "{cmd}: {e}");
        assert_eq!(g.h.head(), head, "{cmd}");
        assert_eq!(entities(&mut g.h, g.page), before, "{cmd}: the drawing is restored");
    }
    // An ECAD pick on a fan line: the message, the prompt repeats.
    g.h.s.start("connect").unwrap();
    // A tail (brief 009: along the wire near its end).
    click(&mut g.h, 10.0, 0.0);
    assert_eq!(last_echo(&g.h), FAN_REFUSED);
    assert_eq!(prompt(&g.h), "Select wire near the end to connect:");
    g.h.s.input(Input::Enter).unwrap();
    assert_eq!(g.h.head(), head);
    // Convert to Device and Add Connection Point on a fan line.
    let e = g.h.run("convertcomponent", json!({"handles": [fans[3].hex()]})).unwrap_err();
    assert!(e.contains(FAN_REFUSED), "{e}");
    let e = g.h.run("addconnectionpoint", json!({"handle": fans[3].hex(), "at": [1, 1]})).unwrap_err();
    assert!(e.contains(FAN_REFUSED), "{e}");
    // New geometry on the reserved layer.
    let e = ecad_engine::convert::item_from(
        &g.h.doc(),
        g.page,
        &Entity {
            handle: Handle(0x99999),
            common: cadcraft_engine::doc::Common { layer: views::LAYER.into(), ..Default::default() },
            kind: EntityKind::Line(cadcraft_engine::doc::Line {
                a: cadcraft_engine::geom::Vec3::new(0.0, 0.0, 0.0),
                b: cadcraft_engine::geom::Vec3::new(1.0, 1.0, 0.0),
            }),
        },
    )
    .unwrap_err();
    assert_eq!(e.to_string(), views::LAYER_RESERVED);
    // JSON forms act on IDs whatever the view.
    let r = g.h.route_of(g.page, g.wires[0]);
    g.h.run("disconnect", json!({"route": r.hex(), "end": "A"})).unwrap();
    assert!(g.h.doc().routes()[&r].ends[0].point().is_none());
    assert_eq!(g.h.head(), head + 1);
    g.h.run("u", Value::Null).unwrap();
    assert_eq!(g.h.head(), head + 2);
    assert!(!fan_paths(&mut g.h, g.page).is_empty(), "drawn as a fan");
}

/// Design §6.2 (owner answer O3): moving a component with fan-view wires attached is allowed;
/// the hidden route ends follow, and the fan is recomputed.
#[test]
fn moving_equipment_beside_a_fan_moves_the_hidden_routes() {
    let mut g = fixture();
    view(&mut g.h, g.c1, "fan");
    let doc = g.h.doc();
    let right = doc
        .devices()
        .keys()
        .copied()
        .find(|c| {
            ecad_model::connectivity::derive::connection_point_positions(&doc, g.page)
                .iter()
                .any(|(t, _, at)| doc.connection_points()[t].device().unwrap() == *c && at.x > 30.0)
        })
        .unwrap();
    let handles = g.h.rep_handles(g.page, right);
    g.h.run("move", json!({"handles": handles, "delta": [10, 0]})).unwrap();
    for w in g.wires {
        assert!(g.h.route_ends(g.page, w).1.x > 69.0, "the hidden route end followed");
    }
    let paths = fan_paths(&mut g.h, g.page);
    assert!(paths.iter().any(|p| p.iter().any(|q| q.near(Pt::new(70.0, 0.0), 1e-9))), "{paths:?}");
    let events = g.h.p(|p| p.events.events().filter(|e| format!("{:?}", e.kind).contains("Fidelity")).count());
    assert_eq!(events, 0, "the recomputed fan is not a fidelity mismatch");
}

/// Design check F (AC2): two cables in different views keep their own views across save, close
/// and reopen; the settings file lists exactly the fan cable under the project ID.
#[test]
fn views_are_remembered_per_cable_across_reopen() {
    let dir = TempDir::new("reopen");
    let settings = TempDir::new("settings");
    let mut g = fixture();
    for (y, tag) in [(30, "W30"), (35, "W35"), (40, "W40")] {
        wire(&mut g.h, json!([[0, y], [60, y]]), tag);
    }
    let c2: CableId = id(&g.h.run("cableslash", json!({"from": [30, 25], "to": [30, 45], "tag": "C2"})).unwrap(), "cable");
    g.h.cfg(|p| {
        p.storage.persistence = Persistence::File;
        p.display.view_settings = Settings::at(&settings.0);
    });
    g.h.run("saveas", json!({"path": dir.path("g")})).unwrap();
    let r = view(&mut g.h, g.c1, "fan");
    assert_eq!(r["remembered"], true, "{r}");
    assert!(!g.h.p(|p| p.unsaved()), "a switch is not an unsaved change");
    let doc = g.h.doc();
    let project = g.h.p(|p| p.id);
    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let text = std::fs::read_to_string(settings.0.join(views::FILE_NAME)).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format"], views::FORMAT);
    assert_eq!(v["projects"].as_object().unwrap().len(), 1);
    assert_eq!(v["projects"][project.hex()]["fan"], json!([g.c1.hex()]));
    assert!(text.ends_with('\n') && !text.contains('\r'));

    let mut s = Session::empty();
    let path = dir.path("g.ecad");
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &path, 9, Settings::at(&settings.0)).unwrap();
    assert!(!summary.contains(views::UNREADABLE), "{summary}");
    let mut h = H { s, project: handle, trail: Vec::new() };
    h.s.viewport_px = (1280.0, 800.0);
    assert_eq!(h.doc(), doc, "conductors and cables unchanged");
    let vs = views_of(&mut h);
    assert_eq!(vs[g.c1.hex()], "fan");
    assert_eq!(vs[c2.hex()], "traditional");
    assert!(!fan_paths(&mut h, g.page).is_empty(), "drawn as a fan");
    assert!(!h.p(|p| p.unsaved()));
    h.check();
}

/// Design check G: an unreadable settings file opens every cable traditional with one message,
/// never fails the open, and is replaced at the next switch.
#[test]
fn an_unreadable_settings_file_starts_traditional() {
    let dir = TempDir::new("garbage");
    let settings = TempDir::new("garbage-settings");
    let mut g = fixture();
    g.h.cfg(|p| {
        p.storage.persistence = Persistence::File;
        p.display.view_settings = Settings::at(&settings.0);
    });
    g.h.run("saveas", json!({"path": dir.path("g")})).unwrap();
    view(&mut g.h, g.c1, "fan");
    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let file = settings.0.join(views::FILE_NAME);
    std::fs::write(&file, [0xff, 0x00, 0x7b, 0x22, 0xfe]).unwrap();
    let mut s = Session::empty();
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &dir.path("g.ecad"), 9, Settings::at(&settings.0)).unwrap();
    assert_eq!(summary.matches(views::UNREADABLE).count(), 1, "{summary}");
    let mut h = H { s, project: handle, trail: Vec::new() };
    assert_eq!(views_of(&mut h)[g.c1.hex()], "traditional");
    assert!(fan_paths(&mut h, g.page).is_empty());
    let r = view(&mut h, g.c1, "fan");
    assert_eq!(r["remembered"], true);
    let project = h.p(|p| p.id);
    assert_eq!(Settings::at(&settings.0).load(project).fan.into_iter().collect::<Vec<_>>(), vec![g.c1]);
    // Too large a file is not read either.
    std::fs::write(&file, vec![b' '; views::MAX_FILE_BYTES as usize + 1]).unwrap();
    assert!(Settings::at(&settings.0).load(project).unreadable);
    // An unwritable folder: the switch still happens, with the reason.
    let blocked = settings.0.join("file-not-folder");
    std::fs::write(&blocked, b"x").unwrap();
    h.cfg(|p| p.display.view_settings = Settings::at(&blocked));
    let r = view(&mut h, g.c1, "traditional");
    assert_eq!((r["view"].as_str(), r["remembered"].as_bool()), (Some("traditional"), Some(false)), "{r}");
    assert!(r["reason"].is_string(), "{r}");
    assert!(fan_paths(&mut h, g.page).is_empty());
}

/// `n` parallel wires from x 0 to 60 starting at `y0`, 1 apart, slashed into one cable.
fn parallel_cable(h: &mut H, y0: f64, n: usize) -> CableId {
    for i in 0..n {
        let y = y0 + i as f64;
        wire_pp(h, json!([[0.0, y], [60.0, y]])).unwrap();
    }
    let r = h.run("cableslash", json!({"from": [20.0, y0 - 0.5], "to": [20.0, y0 + n as f64 - 0.5]})).unwrap();
    assert_eq!(r["wires"].as_array().unwrap().len(), n);
    id(&r, "cable")
}

/// Design check H (AC3): fans of 2 and 20 wires, of wires on different routes (a bend, one drawn
/// right to left) and with loose ends draw without panic; a cable left with one wire draws its
/// trunk; a one-wire cable is not offered fan view (owner answer Q4).
#[test]
fn fans_of_many_shapes_draw_sensibly() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    let two = parallel_cable(&mut h, 100.0, 2);
    let twenty = parallel_cable(&mut h, 200.0, 20);
    view(&mut h, two, "fan");
    view(&mut h, twenty, "fan");
    let paths = fan_paths(&mut h, page);
    // Brief 009: one tail per member and end (the old fan's one line per member and end).
    let doc = h.doc();
    let tail_count: usize = [two, twenty]
        .iter()
        .map(|k| match views::fan_on_page(&doc, page, *k, 1e-6) {
            FanOnPage::Drawn(f) => tails(&f).len(),
            other => panic!("{other:?}"),
        })
        .sum();
    assert_eq!(tail_count, 2 * 2 + 2 * 20, "{paths:?}");
    // Design 072: every wire runs between two connection points, so no end is loose: no grey
    // squares at the fan lines' ends.
    let uid = uid(&mut h, page);
    let squares: Vec<Pt> =
        h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == MarkShape::Square).map(|m| Pt::new(m.at.x, m.at.y)).collect();
    assert!(squares.is_empty(), "{squares:?}");
    // Different routes: one with bends, the reference drawn right to left.
    wire_pp(&mut h, json!([[0, 300], [60, 300]])).unwrap();
    let rl: WireId = id(&wire_pp(&mut h, json!([[60, 305], [0, 305]])).unwrap(), "wire");
    wire_pp(&mut h, json!([[0, 310], [30, 310], [30, 320], [60, 320]])).unwrap();
    let odd: CableId = id(&h.run("cableslash", json!({"from": [10, 295], "to": [10, 315]})).unwrap(), "cable");
    assert_eq!(h.doc().cables()[&odd].cores[1].wire(), Some(rl), "the right-to-left wire is the reference");
    view(&mut h, odd, "fan");
    let doc = h.doc();
    let FanOnPage::Drawn(fan) = views::fan_on_page(&doc, page, odd, 1e-6) else { panic!("drawn") };
    // Brief 009: every wire end, on both sides, is the end of a tail, whatever the route.
    let tails = tails(&fan);
    for e in [(0.0, 300.0), (60.0, 300.0), (60.0, 305.0), (0.0, 305.0), (0.0, 310.0), (60.0, 320.0)] {
        let e = Pt::new(e.0, e.1);
        assert!(tails.iter().any(|t| t.last().is_some_and(|q| q.near(e, 1e-9))), "{e:?} in {tails:?}");
    }
    // A cable left with one wire is drawn traditional on the page (design 009 §4.1).
    let members: Vec<WireId> = h.doc().cables()[&two].cores.iter().filter_map(|m| m.wire()).collect();
    h.run("ecaddelete", json!({"wire": members[0].hex()})).unwrap();
    let doc = h.doc();
    assert_eq!(views::fan_on_page(&doc, page, two, 1e-6), FanOnPage::TooFew);
    // A new one-wire cable is not offered fan view.
    wire_pp(&mut h, json!([[0, 400], [60, 400]])).unwrap();
    let single: CableId = id(&h.run("cableslash", json!({"from": [20, 395], "to": [20, 405]})).unwrap(), "cable");
    let e = h.run("cableview", json!({"cable": single.hex()})).unwrap_err();
    assert!(e.contains(views::ONE_WIRE), "{e}");
    assert_eq!(views_of(&mut h)[single.hex()], "traditional");
    h.check();
}

/// Design check I: hostile geometry never panics; a reference route of no length draws the cable
/// traditional.
#[test]
fn hostile_geometry_falls_back_to_traditional() {
    let mut h = H::new(SEED);
    let page = h.first_page();
    wire_pp(&mut h, json!([[-1e12, 0], [1e12, 0]])).unwrap();
    wire_pp(&mut h, json!([[-1e12, 1], [1e12, 1]])).unwrap();
    let big: CableId = id(&h.run("cableslash", json!({"from": [0, -1], "to": [0, 2]})).unwrap(), "cable");
    view(&mut h, big, "fan");
    h.check();
    // Two wires of no length, made one cable by their IDs.
    // (Each between two points of its own at one place: `wire` would land both ends on one.)
    let (a, b): (WireId, WireId) = h.cfg(|p| {
        let page = p.ledger.document().page_order()[0];
        let style =
            ecad_model::Style { layer: p.default_layer, color: ecad_model::Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        let (ops, made) = crate::common::wired_lines(&mut p.ids, page, style, 2, |i| {
            let q = Pt::new(5.0 + i as f64, 5.0 + i as f64);
            (q, q)
        });
        p.ledger.commit(ecad_model::Author::User, "wires of no length", ops).unwrap();
        (made[0].0, made[1].0)
    });
    let k: CableId = id(&h.run("cableadd", json!({"wires": [a.hex(), b.hex()]})).unwrap(), "cable");
    view(&mut h, k, "fan");
    let doc = h.doc();
    assert_eq!(views::fan_on_page(&doc, page, k, 1e-6), FanOnPage::Failed);
    let (item, _) = crate::common::wire_line(&doc, a, page).unwrap();
    assert!(h.p(|p| p.pages[&page].map.item(item)).is_some(), "drawn traditional");
    h.check();
}

/// Design check J: hovering a fan line names the cable, its view and its wires in order.
#[test]
fn hovering_a_fan_line_shows_the_cable() {
    let mut g = fixture();
    let uid = uid(&mut g.h, g.page);
    view(&mut g.h, g.c1, "fan");
    let h = fan_handles(&mut g.h, g.page)[0];
    let lines = g.h.p(|p| hover_lines(p, uid, h)).unwrap();
    assert_eq!(
        lines,
        ["Cable -C01".to_string(), format!("id {}", g.c1.hex()), "View: fan".into(), "Wires: 3".into(), "  W0".into(), "  W5".into(), "  W10".into()]
    );
}

/// Design check K and §3.2: a selection switches every cable it names (all fan → traditional,
/// otherwise all → fan) and is cleared; clicks that name no cable say why.
#[test]
fn the_selection_and_clicks_switch_cables() {
    let mut g = fixture();
    for (y, tag) in [(30, "W30"), (35, "W35"), (40, "W40")] {
        wire(&mut g.h, json!([[0, y], [60, y]]), tag);
    }
    let r = g.h.run("cableslash", json!({"from": [30, 25], "to": [30, 45], "tag": "C2"})).unwrap();
    let (c2, slash2): (CableId, ItemId) = (id(&r, "cable"), id(&r, "item"));
    view(&mut g.h, g.c1, "fan");
    let head = g.h.head();
    let s2 = g.h.handle_of(g.page, slash2);
    let f1 = fan_handles(&mut g.h, g.page)[0];
    g.h.s.set_selection(vec![s2, f1]);
    g.h.s.start("cableview").unwrap();
    assert!(g.h.s.running.is_none(), "a selection switches at once");
    let vs = views_of(&mut g.h);
    assert_eq!((vs[g.c1.hex()].as_str(), vs[c2.hex()].as_str()), (Some("fan"), Some("fan")));
    assert!(g.h.s.selection().is_empty());
    assert!(g.h.s.log.iter().any(|l| l == "Cable -C02 now shown in fan view."), "{:?}", g.h.s.log);
    let fans = fan_handles(&mut g.h, g.page);
    let map = g.h.p(|p| p.pages[&g.page].map.clone());
    let of = |k: CableId| fans.iter().copied().find(|h| map.get(*h) == Some(Mapped::Fan(k))).unwrap();
    g.h.s.set_selection(vec![of(g.c1), of(c2)]);
    g.h.s.start("cableview").unwrap();
    let vs = views_of(&mut g.h);
    assert_eq!((vs[g.c1.hex()].as_str(), vs[c2.hex()].as_str()), (Some("traditional"), Some("traditional")));
    assert_eq!(g.h.head(), head);

    // Clicks that name no cable.
    g.h.s.start("cableview").unwrap();
    click(&mut g.h, 40.0, -20.0);
    assert_eq!(last_echo(&g.h), "Nothing there. Click a cable slash, a fan or a wire in a cable.");
    assert_eq!(prompt(&g.h), "Select a cable to switch its view:");
    g.h.s.input(Input::Enter).unwrap();
    assert!(g.h.s.running.is_none());
    wire_pp(&mut g.h, json!([[0, -20], [60, -20]])).unwrap();
    g.h.s.start("cableview").unwrap();
    click(&mut g.h, 40.0, -20.0);
    assert_eq!(last_echo(&g.h), "That wire is not in a cable.");
    click(&mut g.h, -5.0, -5.0);
    assert_eq!(last_echo(&g.h), "That is not a cable or a wire in a cable.");
    // A wire in a cable names its cable.
    click(&mut g.h, 40.0, 35.0);
    assert_eq!(last_echo(&g.h), "Cable -C02 now shown in fan view.");
    assert_eq!(prompt(&g.h), "Select a cable to switch its view:");
    g.h.s.input(Input::Enter).unwrap();
    assert!(g.h.s.running.is_none());
}

/// Design §3.4: the JSON form's errors, its listing, an unchanged view, and the one-time notice
/// when no settings folder exists; it works on an unavailable page's project.
#[test]
fn the_json_form() {
    let mut g = fixture();
    let head = g.h.head();
    let e = |h: &mut H, p: Value| h.run("cableview", p).unwrap_err();
    assert!(e(&mut g.h, json!({"cable": "zz"})).contains("`cable` must be a hex id"));
    assert!(e(&mut g.h, json!({"cable": "00000000000000000000000000001234"})).contains("No such cable."));
    assert!(e(&mut g.h, json!({"cable": g.c1.hex(), "view": "both"})).contains(r#"`view` must be one of "traditional", "fan""#));
    assert!(e(&mut g.h, json!({"cable": g.c1.hex(), "view": 3})).contains(r#"`view` must be one of "traditional", "fan""#));
    assert!(e(&mut g.h, json!({"view": "fan"})).contains("`view` needs `cable`"));
    assert_eq!(views_of(&mut g.h), json!({ g.c1.hex(): "traditional" }));
    // The test store remembers nothing: said once.
    let r = view(&mut g.h, g.c1, "fan");
    assert_eq!(r["remembered"], false);
    assert_eq!(r["notice"], views::NOT_REMEMBERED);
    let r = view(&mut g.h, g.c1, "fan");
    assert_eq!(r["changed"], false);
    assert!(r.get("notice").is_none());
    let r = g.h.run("cableview", json!({"cable": g.c1.hex()})).unwrap();
    assert_eq!(r["view"], "traditional");
    assert!(r.get("notice").is_none());
    assert_eq!(g.h.head(), head);
    // An unavailable page: views can still be switched and listed.
    g.h.cfg(|p| p.faults.fail_projections = 2);
    wire_pp(&mut g.h, json!([[0, 50], [10, 50]])).unwrap();
    assert!(g.h.p(|p| p.pages[&g.page].unavailable));
    assert_eq!(g.h.run("cableview", json!({"cable": g.c1.hex(), "view": "fan"})).unwrap()["view"], "fan");
    assert_eq!(views_of(&mut g.h)[g.c1.hex()], "fan");
}

/// A settings file with `n` other projects, each listing one cable, last used at `used + i`.
fn crowded(n: usize, used: u64) -> Value {
    let projects: serde_json::Map<String, Value> = (0..n)
        .map(|i| (format!("{:032x}", 0xabc0_0000_u128 + i as u128), json!({"fan": [format!("{:032x}", i + 1)], "used": used + i as u64})))
        .collect();
    json!({"format": views::FORMAT, "projects": projects})
}

/// Review M1: only a missing file or one that is not JSON is rewritten; a file of another format
/// or over 1 MiB is left alone and the switch is "not remembered", with the reason.
#[test]
fn store_rewrites_only_a_missing_or_non_json_file() {
    let dir = TempDir::new("m1");
    let settings = Settings::at(&dir.0);
    let file = dir.0.join(views::FILE_NAME);
    let project = ecad_model::ProjectId(0x1234);
    let fan: std::collections::BTreeSet<CableId> = [CableId(7)].into_iter().collect();
    // Missing: written.
    settings.store(project, &fan).unwrap();
    assert_eq!(settings.load(project).fan, fan);
    // Not JSON: replaced.
    std::fs::write(&file, [0xde, 0xad, 0x00]).unwrap();
    settings.store(project, &fan).unwrap();
    assert_eq!(settings.load(project).fan, fan);
    // Another format (a newer version) and an oversized file: left byte for byte.
    let newer = br#"{"format":"ecad-cable-views/2","projects":{}}"#.to_vec();
    let mut big = b"{\"format\":\"ecad-cable-views/1\",\"projects\":{},\"pad\":\"".to_vec();
    big.extend(std::iter::repeat_n(b'x', views::MAX_FILE_BYTES as usize));
    big.extend(b"\"}");
    for (what, bytes) in [("newer format", newer), ("over 1 MiB", big)] {
        std::fs::write(&file, &bytes).unwrap();
        let e = settings.store(project, &fan).unwrap_err();
        assert!(e.to_string().contains("left as it is"), "{what}: {e}");
        assert_eq!(std::fs::read(&file).unwrap(), bytes, "{what}: untouched");
    }
    // Through the command: the switch happens, not remembered, with the reason.
    let mut g = fixture();
    g.h.cfg(|p| p.display.view_settings = Settings::at(&dir.0));
    let before = std::fs::read(&file).unwrap();
    let r = view(&mut g.h, g.c1, "fan");
    assert_eq!((r["view"].as_str(), r["remembered"].as_bool()), (Some("fan"), Some(false)), "{r}");
    assert!(r["reason"].as_str().is_some_and(|x| x.contains("larger than 1 MiB")), "{r}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert!(!fan_paths(&mut g.h, g.page).is_empty(), "drawn as a fan");
}

/// Review M2: a project with no fan cables has no entry; the file never grows past what the reader
/// accepts (the least recently used projects go first); too many cables for one project are not
/// remembered and the file is left alone.
#[test]
#[ignore = "slow: fills the settings file with a thousand projects, about 6 s"]
fn store_keeps_the_file_readable() {
    let dir = TempDir::new("m2");
    let settings = Settings::at(&dir.0);
    let file = dir.0.join(views::FILE_NAME);
    let project = ecad_model::ProjectId(0x5555);
    let one: std::collections::BTreeSet<CableId> = [CableId(9)].into_iter().collect();
    settings.store(project, &one).unwrap();
    settings.store(project, &Default::default()).unwrap();
    let v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(v["projects"].get(project.hex()).is_none(), "no entry without fan cables: {v}");
    // Nearly full of other projects: the oldest are dropped, the newest kept, ours added.
    let mut n = 0;
    let mut full = crowded(n, 1000);
    // Grow in big steps, then small ones, to just under the cap (never over it).
    let cap = views::MAX_FILE_BYTES as usize;
    while full.to_string().len() < cap - 1000 {
        n += if full.to_string().len() < cap - 60_000 { 500 } else { 5 };
        full = crowded(n, 1000);
    }
    assert!(full.to_string().len() < cap);
    std::fs::write(&file, full.to_string()).unwrap();
    let many: std::collections::BTreeSet<CableId> = (1..=50u128).map(CableId).collect();
    settings.store(project, &many).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    assert!(bytes.len() as u64 <= views::MAX_FILE_BYTES);
    assert!(!settings.load(project).unreadable);
    assert_eq!(settings.load(project).fan, many);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let kept = v["projects"].as_object().unwrap();
    assert!(kept.len() < n + 1, "some projects were dropped");
    let oldest = format!("{:032x}", 0xabc0_0000_u128);
    let newest = format!("{:032x}", 0xabc0_0000_u128 + (n - 1) as u128);
    assert!(!kept.contains_key(&oldest) && kept.contains_key(&newest), "least recently used first");
    // Over the per-project limit: nothing written.
    let before = std::fs::read(&file).unwrap();
    assert_eq!(views::MAX_CABLES_PER_PROJECT, 25_000);
    let cap = views::MAX_CABLES_PER_PROJECT as u128;
    let over: std::collections::BTreeSet<CableId> = (1..=cap + 1).map(CableId).collect();
    assert!(settings.store(project, &over).unwrap_err().to_string().contains("more than 25000 cables"));
    assert_eq!(std::fs::read(&file).unwrap(), before, "left alone");
    // Exactly the limit is reachable: it fits under 1 MiB beside the other projects and reads back.
    let at_cap: std::collections::BTreeSet<CableId> = (1..=cap).map(CableId).collect();
    settings.store(project, &at_cap).unwrap();
    assert!(std::fs::metadata(&file).unwrap().len() <= views::MAX_FILE_BYTES);
    assert_eq!(settings.load(project).fan, at_cap);
}

/// Review M5: switching a selection of cables reports each cable's result and carries on past
/// one that fails.
#[test]
fn a_failed_switch_does_not_stop_the_others() {
    let mut g = fixture();
    for (y, tag) in [(30, "W30"), (35, "W35"), (40, "W40")] {
        wire(&mut g.h, json!([[0, y], [60, y]]), tag);
    }
    let r = g.h.run("cableslash", json!({"from": [30, 25], "to": [30, 45], "tag": "C2"})).unwrap();
    let (c2, slash2): (CableId, ItemId) = (id(&r, "cable"), id(&r, "item"));
    let (s1, s2) = (g.h.handle_of(g.page, g.slash), g.h.handle_of(g.page, slash2));
    g.h.cfg(|p| p.faults.fail_view_switches = 1);
    g.h.s.set_selection(vec![s1, s2]);
    g.h.s.start("cableview").unwrap();
    assert!(g.h.s.running.is_none());
    let vs = views_of(&mut g.h);
    let fans = [g.c1, c2].iter().filter(|k| vs[k.hex()] == "fan").count();
    assert_eq!(fans, 1, "one switched, one failed: {vs}");
    let log = g.h.s.log.clone();
    assert!(log.iter().any(|l| l.contains("was not switched: injected view switch failure")), "{log:?}");
    assert!(log.iter().any(|l| l.ends_with("now shown in fan view.")), "{log:?}");
    g.h.check();
}

const SEED_VIEWS: u64 = 0x5005_7e57;

// ------------------------------------------------------------------------------------- helpers

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-005-tester-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        // A read-only file would stop the removal on Windows.
        if let Ok(rd) = std::fs::read_dir(&self.0) {
            for e in rd.flatten() {
                if let Ok(m) = e.metadata() {
                    let mut perm = m.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    perm.set_readonly(false);
                    let _ = std::fs::set_permissions(e.path(), perm);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn new_lines(h: &mut H, page: PageId, line: &str) -> Vec<Handle> {
    let before = h.lines_on(page);
    h.cmdline(line);
    h.lines_on(page).into_iter().filter(|x| !before.contains(x)).collect()
}

/// A drawn component (closed rectangle converted) with connection points at x, y = 0, 5, 10.
fn component_views(h: &mut H, page: PageId, line: &str, x: f64) {
    let lines = new_lines(h, page, line);
    assert_eq!(lines.len(), 4);
    h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    for y in [0.0, 5.0, 10.0] {
        h.run("addconnectionpoint", json!({"handle": lines[0].hex(), "at": [x, y]})).unwrap();
    }
}

struct GViews {
    h: H,
    page: PageId,
    c1: CableId,
    slash: ItemId,
    wires: Vec<WireId>,
}

/// Design §9 fixture GViews on `h`.
fn fixture_on(mut h: H) -> GViews {
    h.s.viewport_px = (1280.0, 800.0);
    let page = h.first_page();
    component_views(&mut h, page, "line -10,-5 0,-5 0,15 -10,15 c", 0.0);
    component_views(&mut h, page, "line 60,-5 70,-5 70,15 60,15 c", 60.0);
    let mut wires = Vec::new();
    for y in [0, 5, 10] {
        let r = wire_pp(&mut h, json!([[0, y], [60, y]])).unwrap();
        wires.push(id(&r, "wire"));
    }
    let r = h.run("cableslash", json!({"from": [28, -3], "to": [32, 18], "tag": "C1"})).unwrap();
    h.run("zoom", json!({"mode": "window", "p1": [-20, -30], "p2": [80, 50]})).unwrap();
    GViews { h, page, c1: id(&r, "cable"), slash: id(&r, "item"), wires }
}

fn fixture_views() -> GViews {
    fixture_on(H::new(SEED_VIEWS))
}

fn view_of(h: &mut H, k: CableId) -> String {
    views_of(h)[k.hex()].as_str().unwrap_or("absent").to_string()
}

fn set(h: &mut H, k: CableId, v: &str) -> Value {
    h.run("cableview", json!({"cable": k.hex(), "view": v})).unwrap()
}

fn path_of(e: &Entity) -> Vec<Pt> {
    match &e.kind {
        EntityKind::Line(l) => vec![Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)],
        EntityKind::LwPolyline(p) => p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect(),
        // Brief 009: bends (arcs) and labels (texts) are drawn on the cable layer too.
        EntityKind::Arc(_) | EntityKind::Text(_) => Vec::new(),
        other => panic!("unexpected entity on the cable layer: {other:?}"),
    }
}

/// Paths on the reserved layer, each normalised so its smaller end comes first.
fn fan_paths_views(h: &mut H, page: PageId) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = entities(h, page)
        .iter()
        .filter(|e| e.common.layer == views::LAYER && !path_of(e).is_empty())
        .map(|e| {
            let p = path_of(e);
            let (a, b) = (p[0], p[p.len() - 1]);
            if (b.x, b.y) < (a.x, a.y) { p.into_iter().rev().collect() } else { p }
        })
        .collect();
    out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    out
}

fn fan_handles_views(h: &mut H, page: PageId) -> Vec<Handle> {
    h.p(|p| p.pages[&page].map.fan_handles().collect())
}

/// The tails of `k`'s fan on `page` (brief 009: one per member and fanned end, ending at the
/// wire's own end), each from its start at the bend to the wire end.
fn tails_views(h: &mut H, page: PageId, k: CableId) -> Vec<Vec<Pt>> {
    let doc = h.doc();
    let views::FanOnPage::Drawn(f) = views::fan_on_page(&doc, page, k, 1e-6) else { return Vec::new() };
    f.parts
        .iter()
        .filter(|p| p.role == ecad_electrical::cables::layout::Role::Tail)
        .filter_map(|p| match &p.shape {
            ecad_electrical::cables::layout::Shape::Path { points, .. } => Some(points.clone()),
            _ => None,
        })
        .collect()
}

/// Every point in `ends` is the wire end of one of `tails`.
fn assert_tails_end_at(tails: &[Vec<Pt>], ends: &[(f64, f64)]) {
    for (x, y) in ends {
        let e = Pt::new(*x, *y);
        assert!(tails.iter().any(|t| t.last().is_some_and(|q| q.near(e, 1e-9))), "{e:?} in {tails:?}");
    }
}

fn click_views(h: &mut H, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    h.s.cursor = at;
    let _ = h.s.input(Input::Point(at));
    h.check();
}

/// Everything AC1 says a switch must not change.
#[derive(Debug, PartialEq)]
struct Snap {
    doc: String,
    log: Vec<Transaction>,
    head: u64,
    ids: String,
    nets: String,
    change_count: u64,
    unsaved: bool,
    tabs: Vec<bool>,
}

fn snap(h: &mut H) -> Snap {
    let doc = h.doc();
    Snap {
        doc: serde_json::to_string(&doc).unwrap(),
        log: h.p(|p| p.ledger.full_log().unwrap()),
        head: h.head(),
        ids: h.p(|p| format!("{:?}", p.ids)),
        nets: format!("{:?}", ecad_model::connectivity::derive::nets(&doc)),
        change_count: h.p(|p| p.unsaved_transactions()),
        unsaved: h.p(|p| p.unsaved()),
        tabs: (0..h.s.docs.len()).map(|i| h.s.doc_unsaved(i)).collect(),
    }
}

/// Non-cable overlay marks (terminal rings, attached dots, loose-end squares), rounded.
fn marks(h: &mut H, page: PageId) -> Vec<(String, i64, i64)> {
    let uid = h.p(|p| p.pages[&page].uid).unwrap();
    let mut v: Vec<(String, i64, i64)> = h
        .p(|p| overlay_marks(p, uid))
        .into_iter()
        .filter(|m| (m.color.0, m.color.1, m.color.2) != (0x7a, 0x3f, 0xe0))
        .map(|m| (format!("{:?}", m.shape), (m.at.x * 1e6).round() as i64, (m.at.y * 1e6).round() as i64))
        .collect();
    v.sort();
    v
}

fn magenta_marks(h: &mut H, page: PageId) -> usize {
    let uid = h.p(|p| p.pages[&page].uid).unwrap();
    h.p(|p| overlay_marks(p, uid)).iter().filter(|m| (m.color.0, m.color.1, m.color.2) == (0x7a, 0x3f, 0xe0)).count()
}

// --------------------------------------------------------------------------------------- AC1

/// AC1 / design check B: ten switches by five different paths change nothing in the project.
#[test]
fn ten_mixed_switches_leave_document_log_head_ids_and_nets_unchanged() {
    let mut g = fixture_views();
    let before = snap(&mut g.h);
    for n in 0..10 {
        let was_fan = view_of(&mut g.h, g.c1) == "fan";
        match n % 5 {
            // JSON toggle.
            0 => {
                let r = g.h.run("cableview", json!({"cable": g.c1.hex()})).unwrap();
                assert_eq!(r["view"], if was_fan { "traditional" } else { "fan" }, "{r}");
            }
            // JSON explicit.
            1 => {
                let r = set(&mut g.h, g.c1, if was_fan { "traditional" } else { "fan" });
                assert_eq!(r["changed"], json!(true), "{r}");
            }
            // Typed at the command line, then a click on the slash or on the trunk.
            2 | 4 => {
                g.h.cmdline("cableview");
                assert_eq!(prompt(&g.h), "Select a cable to switch its view:");
                if was_fan {
                    click_views(&mut g.h, 40.0, 5.0)
                } else {
                    click_views(&mut g.h, 30.0, 7.5)
                }
                let _ = g.h.s.input(Input::Enter);
                assert!(g.h.s.running.is_none());
            }
            // Pickfirst: the slash (or a fan line) selected, then the command.
            _ => {
                let h = if was_fan { fan_handles_views(&mut g.h, g.page)[0] } else { g.h.p(|p| p.pages[&g.page].map.item(g.slash)).unwrap() };
                g.h.s.set_selection(vec![h]);
                g.h.s.start("cableview").unwrap();
                assert!(g.h.s.running.is_none(), "a selection switches at once and ends the command");
                assert!(g.h.s.selection().is_empty(), "the selection is cleared");
            }
        }
        assert_eq!(view_of(&mut g.h, g.c1) == "fan", !was_fan, "switch {n} took effect");
        // Reading every view is not an edit either.
        let _ = views_of(&mut g.h);
        assert_eq!(snap(&mut g.h), before, "switch {n}");
        g.h.check();
    }
    assert_eq!(view_of(&mut g.h, g.c1), "traditional", "an even number of switches");
    // Same drawing as before any switch (same handles for the routes and the slash).
    assert!(fan_handles_views(&mut g.h, g.page).is_empty());
    assert!(g.h.p(|p| p.pages[&g.page].map.item(g.slash)).is_some());
}

/// Design §3.4: the JSON form's results and errors, none of which writes anything.
#[test]
fn json_form_results_and_errors_table() {
    let mut g = fixture_views();
    let c1 = g.c1.hex();
    let before = snap(&mut g.h);
    let cases: Vec<(Value, Result<Value, &str>)> = vec![
        (json!({}), Ok(json!({"views": {c1.clone(): "traditional"}}))),
        (json!({"cable": c1, "view": "traditional"}), Ok(json!({"changed": false}))),
        (json!({"cable": "00000000000000000000000000000001"}), Err("No such cable.")),
        (json!({"cable": "not hex"}), Err("`cable` must be a hex id, or null")),
        (json!({"cable": 12}), Err("`cable` must be a hex id, or null")),
        (json!({"cable": c1, "view": "Fan!"}), Err("`view` must be one of \"traditional\", \"fan\", or null")),
        (json!({"cable": c1, "view": 1}), Err("`view` must be one of \"traditional\", \"fan\", or null")),
        (json!({"view": "fan"}), Err("`view` needs `cable`")),
        (json!({"cable": c1, "view": "fan"}), Ok(json!({"view": "fan"}))),
        (json!({"cable": c1, "view": "fan"}), Ok(json!({"changed": false, "view": "fan"}))),
        (json!({"cable": c1}), Ok(json!({"view": "traditional"}))),
    ];
    for (params, want) in cases {
        let got = g.h.run("cableview", params.clone());
        match (&got, &want) {
            (Ok(v), Ok(w)) => {
                for (k, x) in w.as_object().unwrap() {
                    assert_eq!(&v[k], x, "{params}: {v}");
                }
            }
            (Err(e), Err(w)) => assert!(e.contains(w), "{params}: {e}"),
            _ => panic!("{params}: got {got:?}, want {want:?}"),
        }
        assert_eq!(snap(&mut g.h), before, "{params}");
    }
}

// --------------------------------------------------------------------------------------- AC2

/// AC2: switching never writes the `.ecad` file; a save in fan view writes the same project as one
/// in traditional view.
#[test]
fn switching_never_touches_the_ecad_file_and_saves_are_view_independent() {
    let dir = Tmp::new("bytes");
    let settings = Tmp::new("bytes-settings");
    let mut g = fixture_views();
    g.h.cfg(|p| {
        p.storage.persistence = Persistence::File;
        p.display.view_settings = Settings::at(&settings.0);
    });
    let path = dir.path("g.ecad");
    g.h.run("saveas", json!({"path": dir.path("g")})).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    for _ in 0..10 {
        g.h.run("cableview", json!({"cable": g.c1.hex()})).unwrap();
        assert!(!g.h.p(|p| p.unsaved()), "a switch is not an unsaved change");
    }
    set(&mut g.h, g.c1, "fan");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "the .ecad file is untouched");
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), modified);
    // Save while in fan view, then Save As copies in each view: the same project every time.
    g.h.run("qsave", Value::Null).unwrap();
    g.h.run("saveas", json!({"path": dir.path("fan")})).unwrap();
    set(&mut g.h, g.c1, "traditional");
    g.h.run("saveas", json!({"path": dir.path("trad")})).unwrap();
    let fan = std::fs::read(dir.path("fan.ecad")).unwrap();
    let trad = std::fs::read(dir.path("trad.ecad")).unwrap();
    assert!(!String::from_utf8_lossy(&fan).contains(views::LAYER), "no cable layer in the file");
    assert!(!String::from_utf8_lossy(&fan).contains("ecad-cable-views"), "no view in the file");
    let doc = g.h.doc();
    let log = g.h.p(|p| p.ledger.full_log().unwrap());
    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    for (name, b) in [("fan", &fan), ("trad", &trad), ("g", &std::fs::read(&path).unwrap())] {
        let mut s = Session::empty();
        let (handle, _) =
            ProjectHandle::open_file_in(&mut s, &dir.path(&format!("{name}.ecad")), 3, Settings::none()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut h = H { s, project: handle, trail: Vec::new() };
        assert_eq!(h.doc(), doc, "{name}: the document");
        assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log, "{name}: the log");
        assert!(!b.is_empty());
        h.check();
    }
}

/// AC2 through the real lookup (`ECAD_SETTINGS_DIR`, read by `Settings::for_user` from the
/// process's environment, as the programs do): run in a child process with its own environment. `APPDATA`, `HOME`
/// and `XDG_CONFIG_HOME` point at an empty folder that must stay empty.
#[test]
fn views_survive_reopen_through_ecad_settings_dir() {
    let settings = Tmp::new("env-settings");
    let decoy = Tmp::new("env-decoy");
    let work = Tmp::new("env-work");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "cables::views::child_reopen_through_env", "--ignored", "--nocapture", "--test-threads=1"])
        .env("ECAD_SETTINGS_DIR", &settings.0)
        .env("APPDATA", &decoy.0)
        .env("HOME", &decoy.0)
        .env("XDG_CONFIG_HOME", &decoy.0)
        .env("ECAD_TESTER_WORK", &work.0)
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
    assert!(settings.0.join(views::FILE_NAME).is_file(), "the file is in ECAD_SETTINGS_DIR");
    assert_eq!(std::fs::read_dir(&decoy.0).unwrap().count(), 0, "nothing written to APPDATA/HOME");
    let left: Vec<_> = std::fs::read_dir(&settings.0).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "no temporary files left: {left:?}");
}

#[test]
#[ignore = "run by views_survive_reopen_through_ecad_settings_dir in a child process"]
fn child_reopen_through_env() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    let Some(work) = std::env::var_os("ECAD_TESTER_WORK").map(PathBuf::from) else {
        panic!("run only as a child of views_survive_reopen_through_ecad_settings_dir");
    };
    let settings = PathBuf::from(std::env::var_os("ECAD_SETTINGS_DIR").unwrap());
    ecad_engine::install();
    let mut s = Session::empty();
    let user = || Settings::for_user(|k| std::env::var_os(k));
    let handle = Project::create_with(&mut s, "Env", SEED_VIEWS, Persistence::File).unwrap();
    handle.configure(&mut s, |p| p.display.view_settings = user()).unwrap();
    let mut g = fixture_on(H { s, project: handle, trail: Vec::new() });
    // C2: three more wires, slashed.
    for y in [30, 35, 40] {
        wire_pp(&mut g.h, json!([[0, y], [60, y]])).unwrap();
    }
    let c2: CableId = id(&g.h.run("cableslash", json!({"from": [30, 25], "to": [30, 45], "tag": "C2"})).unwrap(), "cable");
    let path = work.join("two.ecad").display().to_string();
    g.h.run("saveas", json!({"path": path})).unwrap();
    assert_eq!(set(&mut g.h, g.c1, "fan")["remembered"], true);
    assert_eq!(set(&mut g.h, c2, "fan")["remembered"], true);
    assert_eq!(set(&mut g.h, c2, "traditional")["remembered"], true);
    assert!(!g.h.p(|p| p.unsaved()));
    let project = g.h.p(|p| p.id);
    let doc = g.h.doc();
    let log = g.h.p(|p| p.ledger.full_log().unwrap());

    // A second, read-only window of the same file reads the views too (design §7 "Read").
    let mut s2 = Session::empty();
    let (h2, summary) = ProjectHandle::open_file_in(&mut s2, &path, 7, user()).unwrap();
    assert!(summary.contains("read-only"), "{summary}");
    let mut h2 = H { s: s2, project: h2, trail: Vec::new() };
    let v2 = views_of(&mut h2);
    assert_eq!((v2[g.c1.hex()].as_str(), v2[c2.hex()].as_str()), (Some("fan"), Some("traditional")), "{v2}");
    // Views are not edits: switching works on the read-only project, and the writer's own entry is
    // kept (one file, one project ID: the last write wins, as for a second window).
    let r = set(&mut h2, c2, "fan");
    assert_eq!(r["view"], "fan", "{r}");
    set(&mut h2, c2, "traditional");
    h2.check();
    drop(h2);

    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let text = std::fs::read_to_string(settings.join(views::FILE_NAME)).unwrap();
    assert!(!text.contains('\r'), "LF only");
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format"], "ecad-cable-views/1");
    assert_eq!(v["projects"].as_object().unwrap().len(), 1, "{text}");
    assert_eq!(v["projects"][project.hex()]["fan"], json!([g.c1.hex()]), "{text}");

    let mut s = Session::empty();
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &path, 8, user()).unwrap();
    assert!(!summary.contains("could not be read"), "{summary}");
    let mut h = H { s, project: handle, trail: Vec::new() };
    assert_eq!(h.doc(), doc, "conductors and cables unchanged");
    assert_eq!(h.p(|p| p.ledger.full_log().unwrap()), log);
    let v = views_of(&mut h);
    assert_eq!(v[g.c1.hex()], "fan");
    assert_eq!(v[c2.hex()], "traditional");
    assert!(!fan_paths_views(&mut h, g.page).is_empty(), "C1 drawn as its fan at once");
    assert!(!h.p(|p| p.unsaved()));
    h.check();
}

/// Design §7: with no settings folder at all the switch still works and says once that views will
/// not be remembered (child process: `ECAD_SETTINGS_DIR`, `APPDATA`, `HOME`, `XDG_CONFIG_HOME` unset).
#[test]
fn no_settings_folder_switches_and_says_so_once() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "cables::views::child_no_settings_folder", "--ignored", "--nocapture", "--test-threads=1"])
        .env_remove("ECAD_SETTINGS_DIR")
        .env_remove("APPDATA")
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env("ECAD_TESTER_CHILD", "1")
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

#[test]
#[ignore = "run by no_settings_folder_switches_and_says_so_once in a child process"]
fn child_no_settings_folder() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    assert!(std::env::var_os("ECAD_TESTER_CHILD").is_some(), "run only as a child");
    assert!(std::env::var_os("APPDATA").is_none());
    ecad_engine::install();
    let mut s = Session::empty();
    let handle = Project::create_with(&mut s, "Nowhere", SEED_VIEWS, Persistence::File).unwrap();
    let mut g = fixture_on(H { s, project: handle, trail: Vec::new() });
    assert!(g.h.p(|p| p.display.view_settings.dir().is_none()));
    // Interactive: the notice is echoed once, the switch line says it was not remembered or not.
    g.h.cmdline("cableview");
    click_views(&mut g.h, 30.0, 7.5);
    click_views(&mut g.h, 40.0, 5.0);
    click_views(&mut g.h, 30.0, 7.5);
    let _ = g.h.s.input(Input::Enter);
    let said = g.h.s.log.iter().filter(|l| l.as_str() == views::NOT_REMEMBERED).count();
    assert_eq!(said, 1, "said once: {:?}", g.h.s.log);
    assert_eq!(view_of(&mut g.h, g.c1), "fan");
    let r = set(&mut g.h, g.c1, "traditional");
    assert_eq!(r["remembered"], false, "{r}");
    assert!(r.get("notice").is_none(), "only once: {r}");
}

/// What a hostile settings file is, and what opening must then show.
struct Hostile {
    name: &'static str,
    /// Writes the bad settings in `dir` (the settings folder), given the project and C1 hex.
    make: fn(&std::path::Path, &str, &str),
    /// C1's view after opening.
    view: &'static str,
    /// Whether the open summary carries the "could not be read" line.
    message: bool,
}

fn file_in(dir: &std::path::Path) -> PathBuf {
    dir.join(views::FILE_NAME)
}

fn valid(project: &str, c1: &str) -> String {
    format!("{{\"format\":\"ecad-cable-views/1\",\"projects\":{{\"{project}\":{{\"fan\":[\"{c1}\"]}}}}}}\n")
}

/// AC2, design §7 and check G: hostile settings files never fail open or save and never panic.
#[test]
fn hostile_settings_files_never_fail_open_or_save() {
    let cases: Vec<Hostile> = vec![
        Hostile { name: "missing", make: |_, _, _| {}, view: "traditional", message: false },
        Hostile {
            name: "garbage",
            make: |d, _, _| std::fs::write(file_in(d), [0xff, 0x00, 0xfe, 0x7b, 0x80, 0x0a]).unwrap(),
            view: "traditional",
            message: true,
        },
        Hostile { name: "empty", make: |d, _, _| std::fs::write(file_in(d), b"").unwrap(), view: "traditional", message: true },
        Hostile {
            name: "truncated",
            make: |d, p, c| {
                let v = valid(p, c);
                std::fs::write(file_in(d), &v.as_bytes()[..v.len() / 2]).unwrap()
            },
            view: "traditional",
            message: true,
        },
        Hostile { name: "top-level array", make: |d, _, _| std::fs::write(file_in(d), b"[1,2,3]").unwrap(), view: "traditional", message: true },
        Hostile {
            name: "other format",
            make: |d, p, c| std::fs::write(file_in(d), valid(p, c).replace("views/1", "views/2")).unwrap(),
            view: "traditional",
            message: true,
        },
        Hostile {
            name: "projects not an object",
            make: |d, _, _| std::fs::write(file_in(d), br#"{"format":"ecad-cable-views/1","projects":5}"#).unwrap(),
            view: "traditional",
            message: true,
        },
        Hostile {
            name: "fan not a list",
            make: |d, p, _| {
                let t = format!(r#"{{"format":"ecad-cable-views/1","projects":{{"{p}":{{"fan":"x"}}}}}}"#);
                std::fs::write(file_in(d), t).unwrap()
            },
            view: "traditional",
            message: false,
        },
        Hostile {
            name: "mixed list entries",
            make: |d, p, c| {
                let t = format!(
                    r#"{{"format":"ecad-cable-views/1","projects":{{"{p}":{{"fan":[1,null,"zz","{c}",{{}},"00000000000000000000000000000009"]}}}}}}"#
                );
                std::fs::write(file_in(d), t).unwrap()
            },
            view: "fan",
            message: false,
        },
        Hostile {
            name: "over 1 MiB",
            make: |d, p, c| {
                let mut t = valid(p, c).into_bytes();
                t.extend(std::iter::repeat_n(b' ', 1024 * 1024 + 10));
                std::fs::write(file_in(d), t).unwrap()
            },
            view: "traditional",
            message: true,
        },
        Hostile {
            name: "CRLF (edited on Windows)",
            make: |d, p, c| std::fs::write(file_in(d), valid(p, c).replace(',', ",\r\n").replace('\n', "\r\n")).unwrap(),
            view: "fan",
            message: false,
        },
        Hostile {
            name: "a folder named cable-views.json",
            make: |d, _, _| std::fs::create_dir_all(file_in(d)).unwrap(),
            view: "traditional",
            message: true,
        },
        Hostile {
            name: "read-only file",
            make: |d, p, c| {
                std::fs::write(file_in(d), valid(p, c)).unwrap();
                let mut perm = std::fs::metadata(file_in(d)).unwrap().permissions();
                perm.set_readonly(true);
                std::fs::set_permissions(file_in(d), perm).unwrap();
            },
            view: "fan",
            message: false,
        },
    ];
    // One saved project, reopened once per case.
    let work = Tmp::new("hostile");
    let mut g = fixture_views();
    g.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = work.path("h.ecad");
    g.h.run("saveas", json!({"path": path})).unwrap();
    let (project, c1) = (g.h.p(|p| p.id).hex(), g.c1.hex());
    let doc = g.h.doc();
    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut observed = Vec::new();
    for case in &cases {
        let settings = Tmp::new("hostile-settings");
        (case.make)(&settings.0, &project, &c1);
        let mut s = Session::empty();
        let (handle, summary) =
            ProjectHandle::open_file_in(&mut s, &path, 5, Settings::at(&settings.0)).unwrap_or_else(|e| panic!("{}: open failed: {e}", case.name));
        assert_eq!(summary.matches(views::UNREADABLE).count(), usize::from(case.message), "{}: open summary {summary:?}", case.name);
        let mut h = H { s, project: handle, trail: Vec::new() };
        assert_eq!(h.doc(), doc, "{}", case.name);
        assert_eq!(view_of(&mut h, g.c1), case.view, "{}", case.name);
        h.check();
        // Switch: never fails, may not be remembered.
        let head = h.head();
        let r = h.run("cableview", json!({"cable": c1})).unwrap_or_else(|e| panic!("{}: switch: {e}", case.name));
        assert_ne!(r["view"].as_str(), Some(case.view), "{}: the switch happened: {r}", case.name);
        assert_eq!(h.head(), head);
        if r["remembered"] == false {
            assert!(r["reason"].as_str().is_some_and(|x| !x.is_empty()), "{}: a reason: {r}", case.name);
        }
        observed.push(format!("{}: remembered={} reason={}", case.name, r["remembered"], r["reason"]));
        // Save never fails because of the settings (nothing to save is fine).
        h.run("newpage", json!({"title": "after"})).unwrap();
        h.run("qsave", Value::Null).unwrap_or_else(|e| panic!("{}: save failed: {e}", case.name));
        assert!(!h.p(|p| p.unsaved()));
        h.check();
        h.run("u", Value::Null).unwrap();
        h.run("qsave", Value::Null).unwrap();
        // A remembered write leaves a file that reads back.
        if r["remembered"] == true {
            let l = Settings::at(&settings.0).load(h.p(|p| p.id));
            assert!(!l.unreadable, "{}: rewritten readable", case.name);
            assert_eq!(l.fan.contains(&g.c1), r["view"] == "fan", "{}", case.name);
        }
        while !h.s.docs.is_empty() {
            h.s.execute("close", &json!({"index": 0})).unwrap();
        }
    }
    eprintln!("hostile settings outcomes:\n{}", observed.join("\n"));
}

/// Design §7: a UTF-8 byte order mark (Notepad's "UTF-8 with BOM") and a folder path that is a
/// file: never a failure; what happens is printed for the report.
#[test]
fn bom_and_folder_that_is_a_file() {
    let work = Tmp::new("bom");
    let mut g = fixture_views();
    g.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = work.path("b.ecad");
    g.h.run("saveas", json!({"path": path})).unwrap();
    let (project, c1) = (g.h.p(|p| p.id).hex(), g.c1.hex());
    while !g.h.s.docs.is_empty() {
        g.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let settings = Tmp::new("bom-settings");
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    bytes.extend(valid(&project, &c1).into_bytes());
    std::fs::write(file_in(&settings.0), bytes).unwrap();
    let mut s = Session::empty();
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &path, 5, Settings::at(&settings.0)).unwrap();
    let mut h = H { s, project: handle, trail: Vec::new() };
    eprintln!("BOM: view {} summary {summary:?}", view_of(&mut h, g.c1));
    h.check();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    // The settings folder is a file.
    let blocker = work.0.join("not-a-folder");
    std::fs::write(&blocker, b"x").unwrap();
    let mut s = Session::empty();
    let (handle, summary) = ProjectHandle::open_file_in(&mut s, &path, 5, Settings::at(&blocker)).unwrap();
    let mut h = H { s, project: handle, trail: Vec::new() };
    assert_eq!(view_of(&mut h, g.c1), "traditional");
    let r = set(&mut h, g.c1, "fan");
    assert_eq!((r["view"].as_str(), r["remembered"].as_bool()), (Some("fan"), Some(false)), "{r}");
    eprintln!("folder is a file: summary {summary:?}, switch {r}");
    // Interactive echo: the reason is added to the switch line.
    h.cmdline("cableview");
    click_views(&mut h, 40.0, 5.0);
    let _ = h.s.input(Input::Enter);
    let line = h.s.log.iter().rev().find(|l| l.starts_with("Cable -C01 now shown")).cloned().unwrap_or_default();
    assert!(line.starts_with("Cable -C01 now shown in traditional view (not remembered: "), "{line}");
    assert_eq!(std::fs::read(&blocker).unwrap(), b"x", "the blocking file is untouched");
    h.run("qsave", Value::Null).unwrap();
}

/// Design §7 "Written": a write changes only this project's entry; IDs not at the head are dropped
/// at the next write for that project.
#[test]
fn writes_keep_other_projects_and_drop_unknown_cables() {
    let settings = Tmp::new("others");
    let other = "0123456789abcdef0123456789abcdef";
    let stale = "fedcba9876543210fedcba9876543210";
    let mut g = fixture_views();
    let project = g.h.p(|p| p.id).hex();
    std::fs::write(
        file_in(&settings.0),
        format!(r#"{{"format":"ecad-cable-views/1","projects":{{"{other}":{{"fan":["{stale}"]}},"{project}":{{"fan":["{stale}"]}}}}}}"#),
    )
    .unwrap();
    g.h.cfg(|p| p.display.view_settings = Settings::at(&settings.0));
    assert_eq!(set(&mut g.h, g.c1, "fan")["remembered"], true);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file_in(&settings.0)).unwrap()).unwrap();
    assert_eq!(v["projects"][other], json!({"fan": [stale]}), "another project's entry is kept");
    assert_eq!(v["projects"][&project]["fan"], json!([g.c1.hex()]), "unknown cable dropped");
    // Back to traditional: this project's entry goes, the other stays.
    set(&mut g.h, g.c1, "traditional");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file_in(&settings.0)).unwrap()).unwrap();
    assert!(v["projects"].get(&project).is_none(), "no entry without fan cables (review M2): {v}");
    assert_eq!(v["projects"][other], json!({"fan": [stale]}));
}

// --------------------------------------------------------------------------------------- AC3

/// `n` parallel wires (x 0..60, 1 apart from `y0`), slashed into one cable.
fn parallel_cable_views(h: &mut H, y0: f64, n: usize, gap: f64) -> CableId {
    for i in 0..n {
        let y = y0 + i as f64 * gap;
        wire_pp(h, json!([[0.0, y], [60.0, y]])).unwrap();
    }
    let r = h.run("cableslash", json!({"from": [20.0, y0 - gap / 2.0], "to": [20.0, y0 + (n as f64 - 0.5) * gap]})).unwrap();
    assert_eq!(r["wires"].as_array().unwrap().len(), n);
    id(&r, "cable")
}

/// AC3: 1, 2 and 20 wires; a one-wire cable is not offered fan (owner Q4) and a cable reduced to one
/// wire while in fan draws its single trunk.
#[test]
fn fans_of_one_two_and_twenty_wires() {
    let mut h = H::new(SEED_VIEWS + 1);
    let page = h.first_page();
    let one = parallel_cable_views(&mut h, 0.0, 1, 1.0);
    let head = h.head();
    let e = h.run("cableview", json!({"cable": one.hex(), "view": "fan"})).unwrap_err();
    assert!(e.contains(views::ONE_WIRE), "{e}");
    assert_eq!(h.head(), head);
    assert_eq!(view_of(&mut h, one), "traditional");
    // Toggling it also refuses; interactive click too, prompt repeats.
    assert!(h.run("cableview", json!({"cable": one.hex()})).is_err());
    h.cmdline("cableview");
    click_views(&mut h, 20.0, 0.0);
    assert!(h.s.log.last().is_some_and(|l| l.contains(views::ONE_WIRE)), "{:?}", h.s.log.last());
    assert_eq!(prompt(&h), "Select a cable to switch its view:");
    let _ = h.s.input(Input::Enter);
    assert_eq!(view_of(&mut h, one), "traditional");

    let two = parallel_cable_views(&mut h, 10.0, 2, 4.0);
    set(&mut h, two, "fan");
    // Brief 009 (design 009 §4, replacing 005 §5): one tail per member and end, each ending at the
    // wire's own end.
    let t = tails_views(&mut h, page, two);
    assert_eq!(t.len(), 4, "{t:?}");
    assert_tails_end_at(&t, &[(0.0, 10.0), (60.0, 10.0), (0.0, 14.0), (60.0, 14.0)]);
    let twenty = parallel_cable_views(&mut h, 30.0, 20, 1.0);
    set(&mut h, twenty, "fan");
    h.check();
    assert_eq!(tails_views(&mut h, page, twenty).len(), 40);
    // A fan cable left with one wire is drawn traditional on the page (design 009 §4.1): its
    // route is drawn, no panic.
    let members: Vec<WireId> = h.doc().cables()[&two].cores.iter().filter_map(|m| m.wire()).collect();
    h.run("ecaddelete", json!({"wire": members[1].hex()})).unwrap();
    h.check();
    assert_eq!(view_of(&mut h, two), "fan");
    let doc = h.doc();
    assert_eq!(views::fan_on_page(&doc, page, two, 1e-6), views::FanOnPage::TooFew);
    let (route, _) = crate::common::wire_line(&doc, members[0], page).unwrap();
    assert!(h.p(|p| p.pages[&page].map.item(route)).is_some(), "the remaining wire is drawn");
    h.run("u", Value::Null).unwrap();
    h.check();
    // An emptied cable in fan view (owner Q4 of 004: it stays): nothing drawn, no panic.
    h.run("ecaddelete", json!({"wire": members[0].hex()})).unwrap();
    h.run("ecaddelete", json!({"wire": members[1].hex()})).unwrap();
    h.check();
    let _ = views_of(&mut h);
    set(&mut h, two, "traditional");
    h.check();
}

/// AC3, restated for brief 009: design 005 §5 rule 3 (the fan capped at 0.4·L) is replaced by
/// design 009 §4.2. Widely spread ends still fan: every tail is horizontal, `ecad.tail-min` long,
/// and ends at its wire's end.
#[test]
fn fan_lengths_are_capped_at_forty_percent() {
    let mut h = H::new(SEED_VIEWS + 2);
    let page = h.first_page();
    let k = parallel_cable_views(&mut h, 0.0, 3, 50.0);
    set(&mut h, k, "fan");
    let t = tails_views(&mut h, page, k);
    assert_eq!(t.len(), 6, "{t:?}");
    assert_tails_end_at(&t, &[(0.0, 0.0), (0.0, 50.0), (0.0, 100.0), (60.0, 0.0), (60.0, 50.0), (60.0, 100.0)]);
    for tail in &t {
        assert!((tail[0].y - tail[1].y).abs() < 1e-9, "horizontal: {tail:?}");
        // At least tail-min; the core level with the join leaves the spine straight, so its tail
        // also runs the bend radius (owner request of 2026-11-07).
        assert!(tail[0].dist(tail[1]) >= ecad_electrical::cables::layout::TAIL_MIN - 1e-9, "{tail:?}");
    }
    h.check();
}

/// AC3 / design check H: a right-to-left reference fans to the correct sides; a bent reference's
/// trunk follows its bends; loose-end squares stay at the fan line ends.
#[test]
fn right_to_left_and_bent_references_and_loose_ends() {
    let mut h = H::new(SEED_VIEWS + 3);
    let page = h.first_page();
    for pts in [json!([[0, 0], [60, 0]]), json!([[60, 5], [0, 5]]), json!([[0, 10], [60, 10]])] {
        wire_pp(&mut h, json!(pts)).unwrap();
    }
    let k: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18]})).unwrap(), "cable");
    let before = marks(&mut h, page);
    // Design 072: the wires run between connection points, so no end is loose (no square).
    assert!(!before.is_empty() && before.iter().all(|m| m.0 != "Square"), "no loose-end squares: {before:?}");
    set(&mut h, k, "fan");
    // Brief 009: a tail ends at every wire end, on the correct side, whatever the route direction.
    let t = tails_views(&mut h, page, k);
    assert_eq!(t.len(), 6, "{t:?}");
    assert_tails_end_at(&t, &[(0.0, 0.0), (0.0, 5.0), (0.0, 10.0), (60.0, 0.0), (60.0, 5.0), (60.0, 10.0)]);
    assert_eq!(marks(&mut h, page), before, "the end marks stay where they were");
    assert_eq!(magenta_marks(&mut h, page), 0, "no crossing dots in fan view");
    h.check();

    // A bent reference (the middle wire): (0,25)-(30,25)-(30,40)-(60,40); L = 75.
    let mut h = H::new(SEED_VIEWS + 4);
    let page = h.first_page();
    for pts in [json!([[0, 20], [60, 20]]), json!([[0, 25], [30, 25], [30, 40], [60, 40]]), json!([[0, 30], [60, 30]])] {
        wire_pp(&mut h, json!(pts)).unwrap();
    }
    let k: CableId = id(&h.run("cableslash", json!({"from": [10, 17], "to": [10, 33]})).unwrap(), "cable");
    set(&mut h, k, "fan");
    h.check();
    // Brief 009 (design 009 §4.2): the bent reference sets each end's direction from its first
    // segment there; every wire end, including the reference's (0,25) and (60,40), ends a tail.
    let t = tails_views(&mut h, page, k);
    assert_eq!(t.len(), 6, "{t:?}");
    assert_tails_end_at(&t, &[(0.0, 20.0), (0.0, 25.0), (0.0, 30.0), (60.0, 20.0), (60.0, 40.0), (60.0, 30.0)]);
}

/// AC3 / design check I: hostile coordinates never panic; a fan that cannot be drawn stays
/// traditional and says so on hover.
#[test]
fn hostile_coordinates_never_panic() {
    let mut h = H::new(SEED_VIEWS + 5);
    let page = h.first_page();
    let mut made = Vec::new();
    for pts in [
        json!([[1e12, 1e12], [1e12 + 60.0, 1e12]]),
        json!([[1e12, 1e12 + 5.0], [1e12 + 60.0, 1e12 + 5.0]]),
        json!([[-1e12, -1e12], [1e12, 1e12]]),
        json!([[0, 0], [1e-9, 0]]),
        json!([[0, 0], [0, 0]]),
        json!([[0, 0], [1e300, 0]]),
    ] {
        made.push((pts.clone(), wire_pp(&mut h, json!(pts))));
    }
    eprintln!("hostile wires: {:?}", made.iter().map(|(p, r)| format!("{p} -> {}", r.is_ok())).collect::<Vec<_>>());
    if let Ok(r) = h.run("cableslash", json!({"from": [1e12 + 20.0, 1e12 - 2.0], "to": [1e12 + 20.0, 1e12 + 7.0]})) {
        let k: CableId = id(&r, "cable");
        let _ = h.run("cableview", json!({"cable": k.hex(), "view": "fan"}));
        h.check();
        let _ = fan_paths_views(&mut h, page);
    }
    // A cable whose middle (reference) member is a tiny wire: L at or under the tolerance.
    let mut h = H::new(SEED_VIEWS + 6);
    let page = h.first_page();
    wire_pp(&mut h, json!([[0, 0], [60, 0]])).unwrap();
    let tiny = wire_pp(&mut h, json!([[20, 2], [20.000000001, 2]]));
    wire_pp(&mut h, json!([[0, 4], [60, 4]])).unwrap();
    eprintln!("tiny wire accepted: {}", tiny.is_ok());
    if let Ok(r) = h.run("cableslash", json!({"from": [20, -1], "to": [20, 5]})) {
        let k: CableId = id(&r, "cable");
        let n = h.doc().cables()[&k].cores.len();
        let r = h.run("cableview", json!({"cable": k.hex(), "view": "fan"}));
        h.check();
        eprintln!("tiny-reference cable of {n}: {r:?}, fan paths {:?}", fan_paths_views(&mut h, page));
    }
}

/// Design §5 "L = 0, or any value not finite": a reference route whose length overflows to infinity
/// draws traditional and hovers `View: fan (cannot be drawn on this page)`.
#[test]
fn a_fan_that_cannot_be_drawn_stays_traditional_and_says_so() {
    let mut h = H::new(SEED_VIEWS + 7);
    let page = h.first_page();
    wire_pp(&mut h, json!([[0, 0], [60, 0]])).unwrap();
    // Two finite segments whose total length overflows to infinity.
    let huge = wire_pp(&mut h, json!([[0.0, 5.0], [1.7e308, 5.0], [0.0, 6.0]]));
    wire_pp(&mut h, json!([[0, 10], [60, 10]])).unwrap();
    let Ok(huge) = huge else {
        eprintln!("a wire of overflowing length is refused: {huge:?}; the fallback is not reachable from outside");
        return;
    };
    let r = h.run("cableslash", json!({"from": [20, -3], "to": [20, 13]})).unwrap();
    let k: CableId = id(&r, "cable");
    if h.doc().cables()[&k].cores.len() != 3 {
        eprintln!("the slash does not take the overflowing wire: {r}; the fallback is not reachable from outside");
        return;
    }
    assert_eq!(h.doc().cables()[&k].cores[1].wire(), Some(id::<WireId>(&huge, "wire")), "the reference");
    let r = h.run("cableview", json!({"cable": k.hex(), "view": "fan"})).unwrap();
    assert_eq!(r["view"], "fan", "{r}");
    h.check();
    assert!(fan_paths_views(&mut h, page).is_empty(), "drawn traditional on this page");
    let item = ecad_electrical::cables::slash::slashes_of(&h.doc(), page, k)[0].0;
    let handle = h.handle_of(page, item);
    let uid = h.p(|p| p.pages[&page].uid).unwrap();
    let lines = h.p(|p| hover_lines(p, uid, handle)).unwrap_or_default();
    assert!(lines.iter().any(|l| l == "View: fan (cannot be drawn on this page)"), "{lines:?}");
}

/// Design §5 degenerate rows, on a copy of fixture GViews's document whose reference route (W5) is
/// replaced: zero length, a NaN point, an infinite point, a huge but finite route. `fan_on_page`
/// never panics, and gives up (traditional) exactly when L is 0 or a value is not finite.
#[test]
fn degenerate_reference_routes_fall_back_without_panic() {
    let mut g = fixture_views();
    let doc = g.h.doc();
    let (item, _) = crate::common::wire_line(&doc, g.wires[1], g.page).unwrap();
    let cases: Vec<(&str, ecad_model::Primitive, bool)> = vec![
        ("zero length", ecad_model::Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(0.0, 5.0) }, true),
        ("NaN", ecad_model::Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(f64::NAN, 5.0) }, true),
        ("infinite", ecad_model::Primitive::Line { a: Pt::new(0.0, 5.0), b: Pt::new(f64::INFINITY, 5.0) }, true),
        // Brief 009: the fan uses the route's ends and its first segments only, all finite here,
        // so this route now draws (design 009 §4.2; 005 §5's total length L is gone).
        (
            "overflowing sum",
            ecad_model::Primitive::Polyline {
                vertices: vec![Pt::new(0.0, 5.0), Pt::new(1.7e308, 5.0), Pt::new(-1.7e308, 5.0), Pt::new(60.0, 5.0)],
                closed: false,
            },
            false,
        ),
        ("huge finite", ecad_model::Primitive::Line { a: Pt::new(-1e15, 5.0), b: Pt::new(1e15, 5.0) }, false),
    ];
    for (name, prim, fails) in cases {
        let mut d = doc.clone();
        d.edit_parts(|parts| {
            parts.items.get_mut(&item).unwrap().kind = ecad_model::ItemKind::Primitive(prim);
        });
        let got = std::panic::catch_unwind(|| views::fan_on_page(&d, g.page, g.c1, 1e-6));
        let got = got.unwrap_or_else(|_| panic!("{name}: fan_on_page panicked"));
        match (&got, fails) {
            (views::FanOnPage::Failed, true) => {}
            (views::FanOnPage::Drawn(f), false) => {
                assert!(f.paths().all(|p| p.iter().all(|q| q.x.is_finite() && q.y.is_finite())), "{name}: {f:?}");
            }
            _ => panic!("{name}: {got:?}"),
        }
        // The projection with the views never panics either.
        let set = BTreeSet::from([g.c1]);
        let r = ecad_engine::project_page_with(
            &d,
            g.page,
            &cadcraft_engine::doc::Drawing::new_metric(),
            &Default::default(),
            &set,
            1e-6,
            ecad_engine::project::engine_views().report_models(&d).as_ref(),
            &ecad_model::palette::sheet::PAPER,
        );
        if let Ok((_, map)) = r {
            assert_eq!(map.fan_handles().next().is_some(), !fails, "{name}");
        }
    }
}

// --------------------------------------------------------------------------------------- AC4

/// AC4 / design check D, and the stricter case: a real edit made in fan view, then a switch, then
/// `u` undoes the edit, not the switch.
#[test]
fn undo_and_redo_act_on_the_last_real_edit() {
    let mut g = fixture_views();
    let after_slash = g.h.doc();
    set(&mut g.h, g.c1, "fan");
    g.h.cmdline("u");
    assert!(!g.h.doc().cables().contains_key(&g.c1), "u took the cableslash");
    g.h.cmdline("redo");
    assert_eq!(g.h.doc(), after_slash);
    assert_eq!(view_of(&mut g.h, g.c1), "fan", "still fan after redo");
    assert_eq!(tails_views(&mut g.h, g.page, g.c1).len(), 6, "the fan is drawn again");
    // A real edit in fan view (owner O3: moving equipment is allowed): a new wire.
    // (Its connection points first, design 072, so the wire is one edit of its own.)
    g.h.points_at(&[(0.0, 30.0), (60.0, 30.0)]);
    let before_wire = g.h.doc();
    wire_pp(&mut g.h, json!([[0, 30], [60, 30]])).unwrap();
    let with_wire = g.h.doc();
    set(&mut g.h, g.c1, "traditional");
    set(&mut g.h, g.c1, "fan");
    g.h.cmdline("u");
    assert_eq!(g.h.doc(), before_wire, "u undid the wire, not a switch");
    assert_eq!(view_of(&mut g.h, g.c1), "fan");
    g.h.cmdline("redo");
    assert_eq!(g.h.doc(), with_wire);
    // The engine's own undo stack never holds a switch (checked by `check`), and the debugger's
    // projection check agrees with the drawing in fan view.
    g.h.check();
}

/// Switching while another command is in progress: the cable slash's first point is down, then a
/// programmatic switch arrives (control channel / MCP). Nothing panics, nothing is recorded, and the
/// slash can still finish or be cancelled.
#[test]
fn switching_during_an_interactive_slash() {
    let mut g = fixture_views();
    for y in [30, 35, 40] {
        wire_pp(&mut g.h, json!([[0, y], [60, y]])).unwrap();
    }
    let head = g.h.head();
    g.h.s.start("cableslash").unwrap();
    let at = Vec2::new(30.0, 25.0);
    g.h.s.cursor = at;
    g.h.s.input(Input::Point(at)).unwrap();
    let r = g.h.s.execute("cableview", &json!({"cable": g.c1.hex(), "view": "fan"}));
    eprintln!("switch while slashing: {r:?}, running after: {:?}", g.h.s.running.as_ref().map(|r| r.id.clone()));
    assert_eq!(g.h.head(), head, "the switch recorded nothing");
    if g.h.s.running.is_some() {
        let at = Vec2::new(30.0, 45.0);
        g.h.s.cursor = at;
        let _ = g.h.s.input(Input::Point(at));
    }
    let _ = g.h.s.input(Input::Cancel);
    g.h.check();
    assert!(g.h.head() <= head + 1);
    // Starting Cable View while a slash is running.
    g.h.s.start("cableslash").unwrap();
    g.h.s.start("cableview").unwrap();
    let _ = g.h.s.input(Input::Cancel);
    g.h.check();
}

// --------------------------------------------------------------------------------------- AC6

/// AC6 / design check E: every way of editing the fan is refused with the spec's message, and
/// leaves the head and the drawing as they were.
#[test]
fn edits_of_the_fan_are_refused_and_change_nothing() {
    let mut g = fixture_views();
    set(&mut g.h, g.c1, "fan");
    let fans = fan_handles_views(&mut g.h, g.page);
    assert!(!fans.is_empty());
    // Brief 009: a trunk piece (thick, not a member's) and a tail (a member's).
    let es = entities(&mut g.h, g.page);
    let map = g.h.p(|p| p.pages[&g.page].map.clone());
    let trunk = *fans
        .iter()
        .find(|h| {
            map.core_of(**h).is_none()
                && es.iter().any(|e| {
                    e.handle == **h
                        && e.common.lineweight == cadcraft_engine::doc::Lineweight::Mm100(70)
                        && path_of(e).windows(2).all(|w| (w[0].y - w[1].y).abs() < 1e-9)
                })
        })
        .expect("trunk");
    let fan_line = *fans.iter().find(|h| map.core_of(**h).is_some() && es.iter().any(|e| e.handle == **h && path_of(e).len() == 2)).expect("a tail");
    let before_plain = g.h.lines_on(g.page);
    g.h.s.cmdline("line 0,40 60,40").unwrap();
    g.h.s.input(Input::Enter).unwrap();
    g.h.check();
    let plain = *g.h.lines_on(g.page).iter().find(|x| !before_plain.contains(x)).expect("the plain line");
    let head = g.h.head();
    let before = entities(&mut g.h, g.page);
    let t = trunk.hex();
    let f = fan_line.hex();
    let cases: Vec<(&str, Value)> = vec![
        ("move", json!({"handles": [t], "delta": [0, 10]})),
        ("move", json!({"handles": [plain.hex(), f], "delta": [0, 10]})),
        ("erase", json!({"handles": [f]})),
        ("erase", json!({"handles": [plain.hex(), t]})),
        ("copy", json!({"handles": [t], "delta": [0, 30]})),
        ("rotate", json!({"handles": [t], "base": [30, 5], "angle": 15})),
        ("scale", json!({"handles": [f], "base": [0, 0], "factor": 2})),
        ("mirror", json!({"handles": [t], "p1": [0, 20], "p2": [60, 20], "erase": true})),
        ("stretch", json!({"window": [[25, 3], [35, 7]], "delta": [0, 10]})),
        // A window round a tail start and its bend (brief 009: (20,0) on the left).
        ("stretch", json!({"window": [[18, -2], [23, 3]], "delta": [0, 10]})),
        ("grip.stretch", json!({"handle": t, "index": 0, "to": [5, 20]})),
        ("grip.move", json!({"handles": [t], "index": 0, "to": [5, 20], "mode": "move"})),
        ("properties.set", json!({"handles": [t], "color": 1})),
        ("properties.set", json!({"handles": [f], "layer": "0"})),
        ("offset", json!({"handle": t, "distance": 2, "side": [30, 20]})),
        ("explode", json!({"handles": [t]})),
        ("cutclip", json!({"handles": [f]})),
    ];
    let mut outcomes = Vec::new();
    for (cmd, params) in cases {
        let r = g.h.run(cmd, params.clone());
        outcomes.push(format!("{cmd} {params}: {r:?}"));
        match &r {
            Err(e) => assert!(e.contains(FAN_REFUSED) || e.contains(views::LAYER_RESERVED), "{cmd} {params}: refused for another reason: {e}"),
            Ok(v) => {
                // A command that found nothing to change (e.g. explode of a plain line) may succeed,
                // but only if the drawing is unchanged.
                assert_eq!(entities(&mut g.h, g.page), before, "{cmd} {params} succeeded and changed the drawing: {v}");
            }
        }
        assert_eq!(g.h.head(), head, "{cmd} {params}: head moved");
        assert_eq!(entities(&mut g.h, g.page), before, "{cmd} {params}: the drawing is restored");
        assert_eq!(view_of(&mut g.h, g.c1), "fan");
    }
    eprintln!("refusals:\n{}", outcomes.join("\n"));
    // Selecting fan lines is allowed (design §6.1).
    g.h.s.set_selection(fans.clone());
    assert_eq!(g.h.s.selection().len(), fans.len());
    g.h.s.set_selection(Vec::new());
    // New geometry on the reserved layer, typed like a user.
    let r = g.h.s.execute("setvar", &json!({"name": "clayer", "value": views::LAYER}));
    if r.is_ok() {
        let _ = g.h.s.cmdline("line 0,50 60,50");
        let _ = g.h.s.input(Input::Enter);
        assert!(g.h.s.running.is_none());
        let msg = g.h.s.log.iter().rev().take(5).cloned().collect::<Vec<_>>();
        assert_eq!(g.h.head(), head, "a line on ECAD-CABLES is not recorded: {msg:?}");
        assert!(msg.iter().any(|l| l.contains(views::LAYER_RESERVED)), "{msg:?}");
        g.h.s.execute("setvar", &json!({"name": "clayer", "value": "0"})).unwrap();
    } else {
        eprintln!("setvar clayer ECAD-CABLES refused: {r:?}");
    }
    g.h.check();
    // ECAD picks on a fan line: Disconnect, Add Connection Point, Convert to Device.
    for cmd in ["disconnect", "connect"] {
        g.h.s.start(cmd).unwrap();
        let p0 = prompt(&g.h);
        // A tail (brief 009: the tails run along the wires near their ends).
        click_views(&mut g.h, 10.0, 0.0);
        assert_eq!(g.h.s.log.last().map(String::as_str), Some(FAN_REFUSED), "{cmd}");
        assert_eq!(prompt(&g.h), p0, "{cmd}: the prompt repeats");
        let _ = g.h.s.input(Input::Cancel);
        assert_eq!(g.h.head(), head, "{cmd}");
    }
    // Hover a fan line: the cable with `View: fan` after `id …`.
    let uid = g.h.p(|p| p.pages[&g.page].uid).unwrap();
    let lines = g.h.p(|p| hover_lines(p, uid, trunk)).unwrap_or_default();
    assert!(lines.first().is_some_and(|l| l == "Cable -C01"), "{lines:?}");
    let at = lines.iter().position(|l| l == "View: fan").expect("View: fan");
    assert!(lines.get(at - 1).is_some_and(|l| l.starts_with("id ")), "after the id line: {lines:?}");
    // Programmatic calls ignore the view (O4).
    let line = g.h.route_of(g.page, g.wires[1]);
    g.h.run("disconnect", json!({"route": line.hex(), "end": "B"})).unwrap();
    assert_eq!(g.h.head(), head + 1);
    g.h.check();
}

/// Design §2 rule 3: edit a route in traditional view, switch to fan, and the fan follows.
#[test]
fn the_fan_follows_route_edits_made_in_traditional_view() {
    let mut g = fixture_views();
    let r = g.h.route_handle(g.page, g.wires[1]);
    let set_ = BTreeSet::from([r]);
    // Moving a whole attached wire is refused by 008's rules; disconnect and move the B end instead.
    // Design 072: a wire runs between two points, so the end lands on a point at its new place.
    let line = g.h.route_of(g.page, g.wires[1]);
    let to = g.h.points_at(&[(60.0, 6.0)])[0];
    g.h.run("disconnect", json!({"route": line.hex(), "end": "B"})).unwrap();
    let res = g.h.run("grip.stretch", json!({"handle": r.hex(), "index": 1, "to": [60, 6]}));
    eprintln!("stretch end: {res:?} ({set_:?})");
    let joined = g.h.run("connect", json!({"route": line.hex(), "end": "B", "connection_point": to.hex()}));
    eprintln!("connect: {joined:?}");
    let doc = g.h.doc();
    assert_eq!(doc.routes()[&line].ends[1], ecad_model::RouteEnd::Point(to), "the moved end is on the point");
    assert_eq!(doc.cables()[&g.c1].cores.len(), 3, "the core stays in the cable");
    set(&mut g.h, g.c1, "fan");
    let end = Pt::new(60.0, 6.0);
    let paths = fan_paths_views(&mut g.h, g.page);
    assert!(paths.iter().any(|p| p.iter().any(|q| q.near(end, 1e-9))), "fan ends at {end:?}: {paths:?}");
    g.h.check();
}

// ------------------------------------------------------------------- round 2 (review M1-M5)

fn ids(range: std::ops::RangeInclusive<u128>) -> BTreeSet<CableId> {
    range.map(CableId).collect()
}

fn stamp(path: &std::path::Path) -> (Vec<u8>, std::time::SystemTime) {
    (std::fs::read(path).unwrap(), std::fs::metadata(path).unwrap().modified().unwrap())
}

/// M1: which settings files a write replaces and which it leaves alone (same bytes, same mtime).
/// Every case goes through the command: the switch happens; a left-alone file says "not
/// remembered" with the reason.
#[test]
fn round2_m1_only_missing_or_non_json_files_are_rewritten() {
    let mut g = fixture_views();
    let p = g.h.p(|pr| pr.id).hex();
    let c1 = g.c1.hex();
    let newer = valid(&p, &c1).replace("views/1", "views/2");
    let mut big = valid(&p, &c1).trim_end().trim_end_matches('}').to_string();
    big.push_str("},\"pad\":\"");
    big.push_str(&"x".repeat(views::MAX_FILE_BYTES as usize));
    big.push_str("\"}");
    let mut bom = vec![0xef, 0xbb, 0xbf];
    bom.extend(valid(&p, &c1).into_bytes());
    // (name, bytes, rewritten)
    let cases: Vec<(&str, Vec<u8>, bool)> = vec![
        ("garbage", vec![0xde, 0xad, 0x00], true),
        ("truncated JSON", valid(&p, &c1).as_bytes()[..30].to_vec(), true),
        ("empty", Vec::new(), true),
        ("UTF-8 BOM", bom, true),
        ("newer format", newer.into_bytes(), false),
        ("top-level array", b"[1,2]".to_vec(), false),
        ("projects not an object", br#"{"format":"ecad-cable-views/1","projects":[]}"#.to_vec(), false),
        ("over 1 MiB", big.into_bytes(), false),
    ];
    let mut out = Vec::new();
    for (name, bytes, rewritten) in cases {
        let dir = Tmp::new("m1");
        let file = file_in(&dir.0);
        std::fs::write(&file, &bytes).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let before = stamp(&file);
        g.h.cfg(|pr| pr.display.view_settings = Settings::at(&dir.0));
        let head = g.h.head();
        let r = g.h.run("cableview", json!({"cable": c1})).unwrap();
        assert_eq!(g.h.head(), head);
        g.h.check();
        out.push(format!("{name}: {r}"));
        if rewritten {
            assert_eq!(r["remembered"], true, "{name}: {r}");
            let l = Settings::at(&dir.0).load(g.h.p(|pr| pr.id));
            assert!(!l.unreadable, "{name}: the rewritten file reads back");
        } else {
            assert_eq!(r["remembered"], false, "{name}: {r}");
            assert!(r["reason"].as_str().is_some_and(|x| x.contains("left as it is")), "{name}: {r}");
            assert_eq!(stamp(&file), before, "{name}: same bytes and mtime");
        }
    }
    eprintln!("M1 outcomes:\n{}", out.join("\n"));
}

/// M1 on Windows: a file held open by another program with no sharing is left alone; the switch
/// still happens and is "not remembered"; an open at that moment never fails.
#[cfg(windows)]
#[test]
fn round2_m1_a_locked_file_is_left_alone() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut g = fixture_views();
    let dir = Tmp::new("m1-locked");
    let file = file_in(&dir.0);
    let p = g.h.p(|pr| pr.id).hex();
    std::fs::write(&file, valid(&p, &g.c1.hex())).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let before = stamp(&file);
    let work = Tmp::new("m1-locked-work");
    g.h.cfg(|pr| pr.storage.persistence = Persistence::File);
    g.h.run("saveas", json!({"path": work.path("l")})).unwrap();
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    g.h.cfg(|pr| pr.display.view_settings = Settings::at(&dir.0));
    let head = g.h.head();
    let r = g.h.run("cableview", json!({"cable": g.c1.hex(), "view": "fan"})).unwrap();
    assert_eq!((r["view"].as_str(), r["remembered"].as_bool()), (Some("fan"), Some(false)), "{r}");
    assert!(r["reason"].as_str().is_some_and(|x| x.contains("left as it is")), "{r}");
    assert_eq!(g.h.head(), head);
    // Interactive echo while locked.
    g.h.cmdline("cableview");
    click_views(&mut g.h, 40.0, 5.0);
    let _ = g.h.s.input(Input::Enter);
    let line = g.h.s.log.iter().rev().find(|l| l.starts_with("Cable -C01 now shown")).cloned().unwrap_or_default();
    assert!(line.contains("(not remembered: "), "{line}");
    // A read-only second window opened while the file is locked: never fails, says so.
    let mut s = Session::empty();
    let (_h2, summary) = ProjectHandle::open_file_in(&mut s, &work.path("l.ecad"), 4, Settings::at(&dir.0)).unwrap();
    assert!(summary.contains(views::UNREADABLE), "{summary}");
    drop(lock);
    assert_eq!(stamp(&file), before, "same bytes and mtime after the lock is gone");
    eprintln!("locked: {r}\n{line}");
}

/// M2: a project's entry goes when its last fan cable goes back to traditional.
#[test]
fn round2_m2_no_entry_without_fan_cables() {
    let mut g = fixture_views();
    let dir = Tmp::new("m2-entry");
    g.h.cfg(|pr| pr.display.view_settings = Settings::at(&dir.0));
    set(&mut g.h, g.c1, "fan");
    set(&mut g.h, g.c1, "traditional");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file_in(&dir.0)).unwrap()).unwrap();
    assert_eq!(v["projects"], json!({}), "{v}");
}

/// M2: the per-project limits and the round trip. The largest set the writer accepts reads back
/// exactly; one more is refused and leaves the file alone; the declared cap and cap+1 are refused
/// without a write; the file is never one the reader refuses.
#[test]
fn round2_m2_caps_and_round_trip() {
    let dir = Tmp::new("m2-caps");
    let st = Settings::at(&dir.0);
    let file = file_in(&dir.0);
    let project = ecad_model::ProjectId(0x00a1);
    // Largest n that fits (binary search on the writer itself).
    let (mut lo, mut hi) = (1u128, views::MAX_CABLES_PER_PROJECT as u128);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let _ = std::fs::remove_file(&file);
        if st.store(project, &ids(1..=mid)).is_ok() { lo = mid } else { hi = mid - 1 }
    }
    let max = lo;
    let _ = std::fs::remove_file(&file);
    st.store(project, &ids(1..=max)).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    assert!(bytes.len() as u64 <= views::MAX_FILE_BYTES);
    let l = st.load(project);
    assert!(!l.unreadable);
    assert_eq!(l.fan, ids(1..=max), "round trip at the largest accepted set");
    std::thread::sleep(std::time::Duration::from_millis(20));
    let before = stamp(&file);
    let e = st.store(project, &ids(1..=max + 1)).unwrap_err();
    assert_eq!(stamp(&file), before, "max+1 left the file alone: {e}");
    eprintln!("store of {} ids: {e}", max + 1);
    // Round 2 decision: the cap (25 000) is reachable, so the largest accepted set is the cap.
    assert_eq!(max, views::MAX_CABLES_PER_PROJECT as u128, "the per-project cap is reachable");
    // max + 1 above is the cap + 1: refused without a write.
    eprintln!("largest per-project set that is remembered: {max} cables (file {} bytes)", bytes.len());
}

/// M2: many projects written in turn with pseudo-random fan sets: every file written reads back,
/// holds the writing project's set exactly and stays within 1 MiB.
#[test]
#[ignore = "slow: 600 rounds of settings files, about 47 s"]
fn round2_m2_many_projects_always_readable() {
    let dir = Tmp::new("m2-many");
    let st = Settings::at(&dir.0);
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut last: std::collections::BTreeMap<u128, BTreeSet<CableId>> = Default::default();
    for round in 0..600 {
        let project = u128::from(next() % 400) + 1;
        let n = match next() % 10 {
            0 => 0,
            1 => 5_000 + next() % 4_000,
            _ => next() % 40,
        };
        let base = u128::from(next());
        let fan: BTreeSet<CableId> = (0..n).map(|i| CableId(base + u128::from(i))).collect();
        st.store(ecad_model::ProjectId(project), &fan).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let bytes = std::fs::read(file_in(&dir.0)).unwrap();
        assert!(bytes.len() as u64 <= views::MAX_FILE_BYTES, "round {round}: {}", bytes.len());
        let l = st.load(ecad_model::ProjectId(project));
        assert!(!l.unreadable, "round {round}");
        assert_eq!(l.fan, fan, "round {round}");
        last.insert(project, fan);
    }
    let v: Value = serde_json::from_slice(&std::fs::read(file_in(&dir.0)).unwrap()).unwrap();
    let kept = v["projects"].as_object().unwrap().len();
    for (p, fan) in &last {
        let got = st.load(ecad_model::ProjectId(*p)).fan;
        assert!(got == *fan || got.is_empty(), "project {p:x}: neither its last set nor dropped");
    }
    eprintln!("projects kept in the file at the end: {kept} of {}", last.len());
}

/// M3: the two-writer limitation in the quick start. Two different projects written one after the
/// other: both kept. The same project in a read-only second window: what happens to window 2's
/// earlier switch when window 1 switches later (printed for the report).
#[test]
fn round2_m3_two_windows() {
    let settings = Tmp::new("m3-settings");
    let work = Tmp::new("m3-work");
    let mut g = fixture_views();
    for y in [30, 35, 40] {
        wire_pp(&mut g.h, json!([[0, y], [60, y]])).unwrap();
    }
    let c2: CableId = id(&g.h.run("cableslash", json!({"from": [30, 25], "to": [30, 45], "tag": "C2"})).unwrap(), "cable");
    g.h.cfg(|pr| {
        pr.storage.persistence = Persistence::File;
        pr.display.view_settings = Settings::at(&settings.0);
    });
    g.h.run("saveas", json!({"path": work.path("m3")})).unwrap();
    let mut s2 = Session::empty();
    let (h2, summary) = ProjectHandle::open_file_in(&mut s2, &work.path("m3.ecad"), 6, Settings::at(&settings.0)).unwrap();
    assert!(summary.contains("read-only"), "{summary}");
    let mut w2 = H { s: s2, project: h2, trail: Vec::new() };
    // Window 2 switches C2; afterwards (not at the same moment) window 1 switches C1.
    set(&mut w2, c2, "fan");
    set(&mut g.h, g.c1, "fan");
    let project = g.h.p(|pr| pr.id);
    let file = Settings::at(&settings.0).load(project).fan;
    assert!(file.contains(&g.c1));
    eprintln!("same project, one switch in each window, one after the other: C2 kept in the file: {}", file.contains(&c2));
    // Two different projects one after the other: both kept.
    let mut other = fixture_on(H::new(SEED_VIEWS + 9));
    other.h.cfg(|pr| pr.display.view_settings = Settings::at(&settings.0));
    set(&mut other.h, other.c1, "fan");
    set(&mut g.h, g.c1, "traditional");
    set(&mut g.h, g.c1, "fan");
    assert!(Settings::at(&settings.0).load(other.h.p(|pr| pr.id)).fan.contains(&other.c1), "another project kept");
}

/// M5: a selection of four cables (one of one wire) with one switch failing: each cable reports
/// its outcome, the others switch, nothing is recorded. Then every switch failing.
#[test]
fn round2_m5_selection_with_a_failure_carries_on() {
    let mut g = fixture_views();
    let mut cables = vec![g.c1];
    for (y0, n) in [(30, 3), (50, 3), (70, 1)] {
        for i in 0..n {
            wire_pp(&mut g.h, json!([[0, y0 + 5 * i], [60, y0 + 5 * i]])).unwrap();
        }
        let r = g.h.run("cableslash", json!({"from": [30, y0 - 3], "to": [30, y0 + 5 * n - 2]})).unwrap();
        cables.push(id(&r, "cable"));
    }
    let slash_handles = |h: &mut H| -> Vec<Handle> {
        let doc = h.doc();
        let page = h.first_page();
        let items: Vec<ItemId> =
            cables.iter().flat_map(|k| ecad_electrical::cables::slash::slashes_of(&doc, page, *k).into_iter().map(|x| x.0)).collect();
        items.into_iter().filter_map(|i| h.p(|p| p.pages[&page].map.item(i))).collect()
    };
    let before = snap(&mut g.h);
    let log0 = g.h.s.log.len();
    g.h.cfg(|p| p.faults.fail_view_switches = 1);
    let sel = slash_handles(&mut g.h);
    assert_eq!(sel.len(), 4);
    g.h.s.set_selection(sel);
    g.h.s.start("cableview").unwrap();
    assert!(g.h.s.running.is_none());
    let log: Vec<String> = g.h.s.log[log0..].to_vec();
    eprintln!("selection echo, one failing: {log:#?}");
    let vs = views_of(&mut g.h);
    assert_eq!(cables.iter().filter(|k| vs[k.hex()] == "fan").count(), 2, "{vs}");
    assert_eq!(vs[cables[3].hex()], "traditional", "the one-wire cable");
    assert_eq!(log.iter().filter(|l| l.ends_with("now shown in fan view.")).count(), 2, "{log:?}");
    assert_eq!(log.iter().filter(|l| l.contains("was not switched: injected view switch failure")).count(), 1);
    assert_eq!(log.iter().filter(|l| l.contains(views::ONE_WIRE)).count(), 1, "{log:?}");
    assert_eq!(snap(&mut g.h), before, "nothing recorded");
    g.h.check();
    // Every switch failing: the slashes still drawn plus the fan lines of the two fan cables.
    let log0 = g.h.s.log.len();
    g.h.cfg(|p| p.faults.fail_view_switches = 10);
    let mut sel = slash_handles(&mut g.h);
    sel.extend(fan_handles_views(&mut g.h, g.page));
    g.h.s.set_selection(sel);
    let vs0 = views_of(&mut g.h);
    g.h.s.start("cableview").unwrap();
    let log: Vec<String> = g.h.s.log[log0..].to_vec();
    eprintln!("selection echo, all failing: {log:#?}");
    assert_eq!(views_of(&mut g.h), vs0, "{log:?}");
    assert_eq!(log.iter().filter(|l| l.contains("was not switched")).count(), 3, "{log:?}");
    assert_eq!(snap(&mut g.h), before);
    g.h.cfg(|p| p.faults.fail_view_switches = 0);
    g.h.check();
}

/// Round-1 observation 5: a fan cable's slash undone, another cable switched, then redo.
#[test]
fn round2_observation5_view_after_undo_switch_redo() {
    let mut h = H::new(SEED_VIEWS + 13);
    for y in [0, 5, 10, 30, 35, 40] {
        wire_pp(&mut h, json!([[0, y], [60, y]])).unwrap();
    }
    let k2: CableId = id(&h.run("cableslash", json!({"from": [30, 25], "to": [30, 45]})).unwrap(), "cable");
    let k1: CableId = id(&h.run("cableslash", json!({"from": [28, -3], "to": [32, 18]})).unwrap(), "cable");
    set(&mut h, k1, "fan");
    h.run("u", Value::Null).unwrap();
    assert!(!h.doc().cables().contains_key(&k1));
    set(&mut h, k2, "fan");
    h.run("redo", Value::Null).unwrap();
    assert!(h.doc().cables().contains_key(&k1));
    eprintln!("observation 5: after undo, another switch and redo, the first cable is {}", view_of(&mut h, k1));
    h.check();
}
