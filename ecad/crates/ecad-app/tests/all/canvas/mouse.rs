//! Drawing by mouse and keyboard, headless: the example of "Make a device from a drawing"
//! (`ecad/docs/user/devices.md`) built by clicks and keys in a 1280×800 window
//! (egui_kittest, elements by name), Esc and undo from the keyboard, and the hover tooltip.
//!
//! UI checks of drawing with the mouse, driving
//! the app headless (egui_kittest, elements by name) in a 1280×800 window.
//!
//! - the example of "Make a device from a drawing" (`user/devices.md`) built with connection points placed by **clicks** (Midpoint override
//!   typed) gives the same structure as the same example built by JSON.
//! - a typed point near (not on) a connection point does not attach, even with the pointer
//!   resting on the drawing (Dynamic Input must not turn a typed value into a cursor capture).
//! - Ctrl+Z during Wire removes the last point; Space works as Enter.
//! - hovering a connection point names it; hovering writes nothing (head, selection, unsaved state);
//!   the tooltip goes when a command starts.
//! - the overlay glyphs are drawn at their token sizes at three zooms.
//! - reference screenshots, written when `ECAD_TESTER_SHOTS` names a folder
//!   and a wgpu adapter exists; they are never committed.

use crate::common::{self, Opts, click, pointer_to};
use cadcraft_engine::geom::Vec2;
use ecad_app::shell::app::HOVER_ID;
use ecad_model::{Document, End, Form, Pt, Subject};
use ecad_model::{ItemKind, Primitive};
use eframe::egui::{self, Event, Key, Modifiers, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use std::sync::{Arc, Mutex};
use {ecad_app::commands::tools, ecad_app::shell::app::App};

fn harness() -> Harness<'static, App> {
    common::harness(Opts::new())
}

/// The example up to the placed coil: rectangle (typed), window selection, Convert, two
/// terminals, a rotated coil. The view shows -20..130 × -40..50.
fn component_and_coil(h: &mut Harness<'static, App>) {
    assert!(h.state_mut().submit_command("line 0,0 40,0 40,20 0,20 c").is_none());
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-20, -40], "p2": [130, 50]})).unwrap();
    h.run_steps(3);
    // Window selection around the rectangle, dragged from top left to bottom right (starting off
    // the sheet's paper edge at x = -10).
    let (a, b) = (screen(h, -15.0, 30.0), screen(h, 50.0, -10.0));
    common::drag(h, a, b);
    assert_eq!(h.state().cad.session.selection().len(), 4, "the four lines are selected");
    button(h, tools::TAB);
    button(h, "Convert to Device");
    assert_eq!(doc(h).devices().len(), 1);
    button(h, "Add Connection Point");
    assert_eq!(prompt(h), "Specify point for connection point 1 on a component or [Name]:");
    type_enter(h, "40,10");
    type_enter(h, "0,10");
    type_enter(h, "");
    assert!(h.state().cad.session.running.is_none(), "Enter finished Add Connection Point");
    button(h, "Place Symbol");
    type_enter(h, "R");
    assert_eq!(prompt(h), "Specify insertion point (new device -K01, rotation 90) or [Rotate/Mirror/Device/Tag/Contacts]:");
    // The coil follows the cursor before the click.
    let at = screen(h, 100.0, 0.0);
    pointer_to(h, at);
    let preview = h.state().cad.session.preview(Vec2::new(100.0, 0.0));
    assert!(!preview.is_empty(), "the coil follows the cursor");
    type_enter(h, "100,0");
    type_enter(h, "");
    assert!(h.state().cad.session.running.is_none());
}

#[test]
fn the_quick_start_example_is_built_by_clicks_and_keys() {
    let mut h = harness();
    component_and_coil(&mut h);
    button(&mut h, "Wire");
    assert_eq!(prompt(&h), "Specify first point of wire or [Potential/Category/Join] <auto>:");
    let first = screen(&h, 40.0, 10.0) + egui::vec2(2.0, -2.0);
    click(&mut h, first);
    assert_eq!(prompt(&h), "Specify next point or [Potential/Undo/Join]:");
    for (x, y) in [(70.0, 10.0), (70.0, 0.0)] {
        let p = screen(&h, x, y);
        click(&mut h, p);
    }
    // Within 5 px of the coil's A1: the attach ring and name show before the click.
    let near = screen(&h, 95.0, 0.0) + egui::vec2(-4.0, 3.0);
    pointer_to(&mut h, near);
    let cursor = h.state().cad.canvas.cursor.unwrap();
    let preview = h.state().cad.session.preview(cursor);
    assert!(
        preview.iter().any(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Text(t) if t.value == "-> A1")),
        "the capture shows before the click"
    );
    click(&mut h, near);
    assert!(prompt(&h).starts_with("Specify next point"), "a click on a connection point finishes the wire; the next starts there");
    h.state_mut().cad.session.cancel();
    h.run_steps(1);
    // The result: that example's structure (IDs aside), drawn by clicks.
    let d = doc(&mut h);
    assert_eq!(d.devices().len(), 2);
    assert_eq!(d.wires().len(), 1);
    let page = d.page_order()[0];
    let drawn = d
        .representations()
        .values()
        .find_map(|r| match (r.form, r.subject) {
            (Form::Drawn, Subject::Device(c)) => Some((c, r)),
            _ => None,
        })
        .unwrap();
    let mut connection_points: Vec<(String, Pt)> = drawn
        .1
        .connection_points
        .iter()
        .map(|(t, p)| (d.connection_points()[t].label.as_ref().map(ToString::to_string).unwrap_or_default(), *p))
        .collect();
    connection_points.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(connection_points, vec![("1".into(), Pt::new(40.0, 10.0)), ("2".into(), Pt::new(0.0, 10.0))]);
    let c = d.wires().values().next().unwrap();
    let ends: Vec<String> =
        End::BOTH.iter().map(|e| d.connection_points()[&c.end(*e)].label.as_ref().map(ToString::to_string).unwrap_or_default()).collect();
    assert_eq!(ends, ["1", "A1"], "both ends attached: to terminal 1 and to the coil's A1");
    let vertices = d.routes().values().find(|r| r.page == page).unwrap().points.clone();
    let expected = [(40.0, 10.0), (70.0, 10.0), (70.0, 0.0), (95.0, 0.0)];
    assert_eq!(vertices.len(), 4);
    // Bends are where the clicks were (to screen precision); ends are the terminals' points.
    for (i, (v, (x, y))) in vertices.iter().zip(expected).enumerate() {
        let tol = if i == 0 || i == 3 { 1e-9 } else { 1e-3 };
        assert!(v.near(Pt::new(x, y), tol), "{v:?} is {x},{y}");
    }
    assert!(ecad_model::connectivity::derive::mismatches(&d, 1e-9).is_empty());
    // The overlay: three terminal rings, two attached-end dots, no loose ends.
    let marks = h.state().cad.session.owner_overlay();
    let count = |s| marks.iter().filter(|m| m.shape == s).count();
    use cadcraft_engine::ext::MarkShape;
    assert_eq!((count(MarkShape::Ring), count(MarkShape::Dot), count(MarkShape::Square)), (4, 2, 0));
}

#[test]
fn esc_drops_a_wire_being_drawn_and_u_undoes_the_last_connection_point() {
    let mut h = harness();
    component_and_coil(&mut h);
    let before = (head(&mut h), doc(&mut h));
    button(&mut h, "Wire");
    for (x, y) in [(60.0, 30.0), (80.0, 30.0)] {
        let p = screen(&h, x, y);
        click(&mut h, p);
    }
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!((head(&mut h), doc(&mut h)), before, "Esc wrote nothing");
    // One undo takes back the last object only: the coil.
    type_enter(&mut h, "u");
    let d = doc(&mut h);
    assert_eq!(d.devices().len(), 1, "the coil is undone");
    assert_eq!(d.connection_points().len(), 2, "the terminals stay");
}

#[test]
fn hovering_names_the_object_and_its_connections_and_writes_nothing() {
    let mut h = harness();
    // Numbered as wires are drawn (new projects leave it off).
    crate::canvas::mouse::ok(&mut h, r#"setdefault {"key":"wiring.number_auto","value":"yes"}"#);
    component_and_coil(&mut h);
    assert!(h.state_mut().submit_command(r#"wire {"points":[[40,10],[70,10],[70,0],[95,0]]}"#).is_none());
    // Nothing selected, nothing running: hovering shows the tooltip after the delay (0 here).
    let (head0, sel0) = (head(&mut h), h.state().cad.session.selection());
    // The middle of the coil body's top edge (the body spans 98.75..101.25 by -2.5..2.5), well away from
    // A1 (95,0) and A2 (105,0). A connection point within APERTURE pixels wins over the symbol
    // around it, and the canvas's pixel scale depends on the panels' text widths, so a point a
    // few drawing units from A2 named A2 on Linux CI (10.2 px away on Windows, against 10 px).
    let coil_edge = screen(&h, 100.0, 2.5);
    let aperture = h.state().cad.session.settings.aperture as f32;
    for (x, y) in [(95.0, 0.0), (105.0, 0.0)] {
        let px = (coil_edge - screen(&h, x, y)).length();
        assert!(px > 2.0 * aperture, "the hover point is {px} px from the connection point at {x},{y}");
    }
    pointer_to(&mut h, coil_edge);
    h.run_steps(2);
    // The coil placed by Place Symbol is a device: its lens names its tag.
    let lens = "Device -K01   Contactor / relay coil";
    assert_eq!(h.state().hover_lines().map(|l| l[0].clone()).as_deref(), Some(lens));
    assert!(h.query_by_label(lens).is_some(), "{HOVER_ID} shows it");
    assert!(h.query_by_label("This symbol: coil A1/A2, page 1 \"1\"").is_some());
    let on_wire = screen(&h, 55.0, 10.0);
    pointer_to(&mut h, on_wire);
    h.run_steps(2);
    assert!(h.query_by_label("Wire 01").is_some(), "a wire is named by its number");
    assert!(h.query_by_label("End B: connection point A1 of ").is_none(), "lines are whole");
    let lines = h.state().hover_lines().unwrap().to_vec();
    assert!(lines.iter().any(|l| l.starts_with("End B: connection point A1 of ")), "{lines:?}");
    // Empty space: no tooltip.
    let empty = screen(&h, 60.0, 40.0);
    pointer_to(&mut h, empty);
    h.run_steps(2);
    assert!(h.state().hover_lines().is_none());
    assert!(h.query_by_label("Wire (no tag)").is_none());
    assert_eq!(head(&mut h), head0, "hovering writes nothing");
    assert_eq!(h.state().cad.session.selection(), sel0);
}

/// Texture updates in order: `Some(image)` sets, `None` frees.
pub(crate) type Deltas = Arc<Mutex<Vec<(egui::TextureId, Option<egui::epaint::ImageDelta>)>>>;

/// Keeps every texture delta so a frame can be rendered later (see `shot`).
pub(crate) struct Collect(pub(crate) Deltas);

impl egui_kittest::TestRenderer for Collect {
    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        let mut out = self.0.lock().unwrap();
        for (id, imgs) in delta.set.drain() {
            out.extend(imgs.into_iter().map(|i| (id, Some(i))));
        }
        out.extend(delta.free.drain().map(|id| (id, None)));
    }
}

pub(crate) fn harness_with(deltas: Option<Deltas>) -> Harness<'static, App> {
    common::harness(Opts::new().panels().deltas(deltas))
}

fn harness_with_panels() -> Harness<'static, App> {
    harness_with(None)
}

pub(crate) fn doc(h: &mut Harness<'static, App>) -> Document {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

pub(crate) fn head(h: &mut Harness<'static, App>) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
}

fn unsaved(h: &mut Harness<'static, App>) -> (bool, Vec<bool>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let project = p.read(&mut t.cad.session, |p, _| p.unsaved()).unwrap();
    let tabs = (0..t.cad.session.docs.len()).map(|i| t.cad.session.doc_unsaved(i)).collect();
    (project, tabs)
}

pub(crate) fn screen(h: &Harness<'static, App>, x: f64, y: f64) -> Pos2 {
    h.state().cad.canvas.xf.expect("canvas laid out").to_screen(Vec2::new(x, y))
}

pub(crate) fn type_enter(h: &mut Harness<'static, App>, text: &str) {
    if !text.is_empty() {
        h.event(Event::Text(text.into()));
        h.run_steps(1);
    }
    h.key_press(Key::Enter);
    h.run_steps(2);
}

pub(crate) fn button(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

pub(crate) fn prompt(h: &Harness<'static, App>) -> String {
    h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default()
}

pub(crate) fn ok(h: &mut Harness<'static, App>, line: &str) {
    let e = h.state_mut().submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
    h.run_steps(2);
}

fn view(h: &mut Harness<'static, App>) {
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-20, -40], "p2": [130, 50]})).unwrap();
    h.run_steps(3);
}

fn r6(v: f64) -> f64 {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 { 0.0 } else { r }
}

/// A primitive with its coordinates rounded to 1e-6 (the captured end of a wire is the terminal's
/// computed position, which may differ from the typed 95,0 by rounding).
fn prim(p: &Primitive) -> String {
    match p {
        Primitive::Line { a, b } => format!("line {},{} {},{}", r6(a.x), r6(a.y), r6(b.x), r6(b.y)),
        Primitive::Polyline { vertices, closed, .. } => {
            let v: Vec<String> = vertices.iter().map(|v| format!("{},{}", r6(v.x), r6(v.y))).collect();
            format!("polyline {v:?} closed {closed}")
        }
        other => format!("{other:?}"),
    }
}

/// The document without IDs: what each representation shows, terminals by label and position,
/// wires by route and the labels their ends attach to.
fn canon(d: &Document) -> Vec<String> {
    let mut out = Vec::new();
    let label = |t| d.connection_points().get(&t).and_then(|x| x.label.clone()).unwrap_or_else(|| "-".parse().unwrap());
    for r in d.representations().values() {
        let mut items: Vec<String> = r
            .items
            .iter()
            .filter_map(|i| d.items().get(i))
            .map(|i| match &i.kind {
                ItemKind::Primitive(p) => prim(p),
                ItemKind::Symbol(s) => format!(
                    "symbol at {},{} rot {} mirror {} scale {}",
                    r6(s.placement.origin.x),
                    r6(s.placement.origin.y),
                    r6(s.placement.rotation.0),
                    s.placement.mirror,
                    s.placement.scale
                ),
                #[allow(unreachable_patterns)]
                other => format!("{other:?}").chars().take(40).collect(),
            })
            .collect();
        items.sort();
        let mut pts: Vec<String> = r.connection_points.iter().map(|(t, p)| format!("{}@{},{}", label(*t), r6(p.x), r6(p.y))).collect();
        pts.sort();
        let subject = match r.subject {
            Subject::Device(_) => "component".to_string(),
            Subject::Wire(c) => {
                let ends: Vec<String> =
                    End::BOTH.iter().map(|e| d.wires().get(&c).map_or("loose".to_string(), |x| label(x.end(*e)).to_string())).collect();
                format!("wire ends {ends:?}")
            }
            Subject::Cable(_) => "cable".into(),
            Subject::Route(_) => "route".into(),
            Subject::Aid(_) => "aid".into(),
        };
        out.push(format!("{subject} {:?} items {items:?} terminals {pts:?}", r.form));
    }
    out.sort();
    out
}

/// Rectangle, window selection, Convert by button; then terminals by **clicks** with the Midpoint
/// override typed first (`mid` at the prompt).
fn component_by_clicks(h: &mut Harness<'static, App>) {
    ok(h, "line 0,0 40,0 40,20 0,20 c");
    view(h);
    let (a, b) = (screen(h, -15.0, 30.0), screen(h, 50.0, -10.0));
    common::drag(h, a, b);
    assert_eq!(h.state().cad.session.selection().len(), 4);
    button(h, tools::TAB);
    button(h, "Convert to Device");
    assert_eq!(doc(h).devices().len(), 1);
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    button(h, "Add Connection Point");
    for (x, y) in [(40.0, 10.0), (0.0, 10.0)] {
        type_enter(h, "mid");
        // A few pixels off the middle of the edge: the Midpoint override snaps there.
        let near = screen(h, x, y) + egui::vec2(1.0, 3.0);
        click(h, near);
    }
    type_enter(h, "");
    assert!(h.state().cad.session.running.is_none(), "Enter finished Add Connection Point");
}

fn coil_and_wire_by_clicks(h: &mut Harness<'static, App>) {
    button(h, "Place Symbol");
    type_enter(h, "R");
    type_enter(h, "100,0");
    type_enter(h, "");
    button(h, "Wire");
    let first = screen(h, 40.0, 10.0) + egui::vec2(3.0, 2.0);
    click(h, first);
    for (x, y) in [(70.0, 10.0), (70.0, 0.0)] {
        let p = screen(h, x, y);
        click(h, p);
    }
    let last = screen(h, 95.0, 0.0) + egui::vec2(-3.0, -3.0);
    click(h, last);
    assert!(prompt(h).starts_with("Specify next point"), "a click on a connection point finishes the wire; the next starts there");
    h.state_mut().cad.session.cancel();
    h.run_steps(1);
}

/// With connection points placed by clicks, the result has the structure of the same example built by JSON lines
/// (IDs aside; bends to screen precision are snapped to the grid below).
#[test]
fn the_quick_start_with_clicked_connection_points_matches_the_json_example() {
    let mut h = harness_with_panels();
    component_by_clicks(&mut h);
    let d = doc(&mut h);
    let mut terms: Vec<String> = d.connection_points().values().map(|t| t.label.as_ref().map(ToString::to_string).unwrap_or_default()).collect();
    terms.sort();
    assert_eq!(terms, ["1", "2"], "default names 1 and 2");
    coil_and_wire_by_clicks(&mut h);
    // The JSON version of the same example in a second app.
    let mut j = harness_with_panels();
    ok(&mut j, "line 0,0 40,0 40,20 0,20 c");
    let lines: Vec<String> = j
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .map(|e| e.handle.hex())
        .collect();
    ok(&mut j, &format!("convertcomponent {}", json!({ "handles": lines })));
    let edge = |j: &Harness<'static, App>, x: f64| {
        j.state()
            .cad
            .session
            .doc()
            .unwrap()
            .model
            .iter()
            .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
            .find(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Line(l) if l.a.x == x && l.b.x == x))
            .map(|e| e.handle.hex())
            .unwrap()
    };
    let (right, left) = (edge(&j, 40.0), edge(&j, 0.0));
    ok(&mut j, &format!("addconnectionpoint {}", json!({"handle": right, "at": [40, 10], "label": "1"})));
    ok(&mut j, &format!("addconnectionpoint {}", json!({"handle": left, "at": [0, 10], "label": "2"})));
    // Place Symbol by clicks places the starter coil, a device.
    ok(&mut j, r#"place {"symbol":"coil","at":[100,0],"rotation":90}"#);
    ok(&mut j, r#"wire {"points":[[40,10],[70,10],[70,0],[95,0]]}"#);
    let mut by_clicks = doc(&mut h);
    // Clicked bends land within a pixel of 70,10 and 70,0; put them on the grid to compare.
    by_clicks.edit_parts(|parts| {
        for item in parts.items.values_mut() {
            if let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &mut item.kind {
                for v in vertices.iter_mut() {
                    let px = 1.0;
                    if (v.x - 70.0).abs() < px {
                        v.x = 70.0;
                    }
                    for y in [0.0, 10.0] {
                        if (v.y - y).abs() < px && (v.x - 70.0).abs() < 1e-9 {
                            v.y = y;
                        }
                    }
                }
            }
        }
    });
    let (a, b) = (canon(&by_clicks), canon(&doc(&mut j)));
    assert_eq!(a, b, "the clicked example differs from the JSON one");
    assert_eq!(head(&mut h), head(&mut j), "the same number of transactions");
}

/// A value typed at the prompt near (not on) a terminal is taken
/// literally, even while the pointer rests on the drawing.
#[test]
fn a_typed_point_near_a_connection_point_does_not_attach_in_the_ui() {
    let mut h = harness_with_panels();
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    view(&mut h);
    ok(&mut h, r#"place {"at":[100,0],"rotation":90}"#);
    button(&mut h, tools::TAB);
    button(&mut h, "Wire");
    // Pointer on the drawing, away from terminals.
    let rest = screen(&h, 60.0, 30.0);
    pointer_to(&mut h, rest);
    type_enter(&mut h, "60,-20");
    let px = h.state().cad.session.pixel_size();
    let near = format!("{},0", 95.0 + 3.0 * px);
    type_enter(&mut h, &near);
    let ended_by_capture = h.state().cad.session.running.is_none();
    if !ended_by_capture {
        type_enter(&mut h, "");
    }
    let d = doc(&mut h);
    // A line with a free end carries no wire.
    let r = d.routes().values().next().expect("a line was drawn");
    assert!(
        r.ends[1] == ecad_model::RouteEnd::Free && d.wires().is_empty() && !ended_by_capture,
        "typed {near} (3 px from A1) was captured: Q4 says typed points are literal"
    );
}

/// During Wire, Ctrl+Z removes the last point (it does not undo the last committed
/// object nor end the command); Space is Enter at the Add Connection Point prompt.
#[test]
fn ctrl_z_during_wire_removes_the_last_point_and_space_is_enter() {
    let mut h = harness_with_panels();
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    view(&mut h);
    ok(&mut h, r#"place {"at":[100,0],"rotation":90}"#);
    let before = (head(&mut h), doc(&mut h));
    button(&mut h, tools::TAB);
    button(&mut h, "Wire");
    for (x, y) in [(0.0, 40.0), (30.0, 40.0)] {
        let p = screen(&h, x, y);
        click(&mut h, p);
    }
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    let still = h.state().cad.session.running.as_ref().map(|r| r.id.clone());
    let after = (head(&mut h), doc(&mut h));
    assert!(after == before, "Ctrl+Z during Wire changed the project (it undid a committed object)");
    assert_eq!(still.as_deref(), Some("wire"), "Ctrl+Z ended the Wire command");
    assert_eq!(prompt(&h), "Specify next point or [Potential/Undo/Join]:", "one point is left");
    h.key_press(Key::Escape);
    h.run_steps(2);
    // Space as Enter ends Add Connection Point at its point prompt.
    button(&mut h, "Add Connection Point");
    let started = h.state().cad.session.running.is_some();
    // A space typed at a point prompt (egui sends it as text) is Enter.
    h.event(Event::Text(" ".into()));
    h.run_steps(2);
    assert!(started && h.state().cad.session.running.is_none(), "Space ends Add Connection Point");
}

/// Hovering the terminal ring names the terminal; hovering writes nothing (head, selection,
/// unsaved state of the project and of the page tab); the tooltip goes when a command starts.
#[test]
fn hovering_a_connection_point_names_it_and_writes_nothing() {
    let dir = std::env::temp_dir().join(format!("ecad-tester-008-hover-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_with_panels();
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    view(&mut h);
    let lines: Vec<String> = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .map(|e| e.handle.hex())
        .collect();
    ok(&mut h, &format!("convertcomponent {}", json!({ "handles": lines })));
    let right = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .find(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Line(l) if l.a.x == 40.0 && l.b.x == 40.0))
        .map(|e| e.handle.hex())
        .unwrap();
    ok(&mut h, &format!("addconnectionpoint {}", json!({"handle": right, "at": [40, 10], "label": "1"})));
    let left = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .find(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Line(l) if l.a.x == 0.0 && l.b.x == 0.0))
        .map(|e| e.handle.hex())
        .unwrap();
    ok(&mut h, &format!("addconnectionpoint {}", json!({"handle": left, "at": [0, 10], "label": "2"})));
    ok(&mut h, r#"place {"at":[100,0],"rotation":90}"#);
    ok(&mut h, r#"wire {"points":[[40,10],[70,10],[70,0],[95,0]]}"#);
    h.state_mut().save_as(&dir.join("hover.ecad").display().to_string()).unwrap();
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(3);
    let before = (head(&mut h), h.state().cad.session.selection(), unsaved(&mut h));
    assert!(!before.2.0, "saved");
    // Each terminal ring in turn: free drawn (2 at 0,10), free symbol (A2 at 105,0), connected
    // drawn (1 at 40,10, where the wire ends), connected symbol (A1 at 95,0).
    let mut seen = Vec::new();
    for (x, y, want) in [
        (0.0, 10.0, "Connection point 2"),
        (105.0, 0.0, "Connection point A2"),
        (40.0, 10.0, "Connection point 1"),
        (95.0, 0.0, "Connection point A1"),
    ] {
        let p = screen(&h, x, y);
        pointer_to(&mut h, p);
        h.run_steps(3);
        let first = h.state().hover_lines().and_then(|l| l.first().cloned()).unwrap_or_default();
        seen.push((want, first));
    }
    // Over the coil, then the wire, then away.
    for (x, y) in [(100.0, 2.5), (55.0, 10.0), (60.0, 40.0)] {
        let p = screen(&h, x, y);
        pointer_to(&mut h, p);
        h.run_steps(3);
    }
    let after = (head(&mut h), h.state().cad.session.selection(), unsaved(&mut h));
    assert_eq!(after, before, "hovering wrote something");
    // A command starting hides the tooltip.
    let p = screen(&h, 100.0, 2.5);
    pointer_to(&mut h, p);
    h.run_steps(3);
    assert!(h.state().hover_lines().is_some(), "tooltip over the coil");
    button(&mut h, tools::TAB);
    button(&mut h, "Wire");
    pointer_to(&mut h, p);
    h.run_steps(3);
    assert!(h.state().hover_lines().is_none(), "the tooltip goes while a command runs");
    assert!(h.query_by_label("Device (no tag)").is_none());
    h.key_press(Key::Escape);
    h.run_steps(2);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
    // Hovering a terminal ring shows "Terminal <label>".
    let wrong: Vec<_> = seen.iter().filter(|(want, got)| got != want).collect();
    assert!(wrong.is_empty(), "terminal hovers (wanted, shown): {wrong:?}");
}

/// The overlay shapes the canvas painted this frame: (centre, size, colour) of circles and rects.
fn overlay_shapes(h: &Harness<'static, App>) -> Vec<(Pos2, f32, egui::Color32, bool)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(Pos2, f32, egui::Color32, bool)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Circle(c) => {
                let filled = c.fill != egui::Color32::TRANSPARENT;
                out.push((c.center, c.radius * 2.0, if filled { c.fill } else { c.stroke.color }, filled));
            }
            egui::Shape::Rect(r) => out.push((r.rect.center(), r.rect.width(), r.stroke.color, false)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// Design check H: the terminal ring (8 px, cyan), attached dot (4 px, green) and loose square
/// (6 px, neutral) are painted at those sizes at zoom extents, ×0.01 and ×100.
#[test]
fn glyphs_keep_their_token_sizes_at_every_zoom() {
    let mut h = harness_with_panels();
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    let lines: Vec<String> = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .map(|e| e.handle.hex())
        .collect();
    ok(&mut h, &format!("convertcomponent {}", json!({ "handles": lines })));
    ok(&mut h, r#"place {"at":[100,0],"rotation":90}"#);
    ok(&mut h, r#"wire {"points":[[95,0],[95,-20]]}"#);
    // The token colours and sizes (paper sheet).
    let cyan = egui::Color32::from_rgb(0x0a, 0x8f, 0x94);
    let green = egui::Color32::from_rgb(0x17, 0xa0, 0x5b);
    for (what, zoom) in [
        ("extents", json!({"mode": "extents"})),
        ("x0.01", json!({"mode": "scale", "factor": 0.01})),
        ("x100 at A1", json!({"mode": "window", "p1": [94.9, -0.1], "p2": [95.1, 0.1]})),
    ] {
        if what == "x0.01" {
            h.state_mut().cad.run("zoom", json!({"mode": "extents"})).unwrap();
            h.run_steps(2);
        }
        let r = h.state_mut().cad.run("zoom", zoom.clone());
        assert!(r.is_ok(), "zoom {what}: {r:?}");
        h.run_steps(3);
        let a1 = screen(&h, 95.0, 0.0);
        let shapes = overlay_shapes(&h);
        let at_a1: Vec<_> = shapes.iter().filter(|s| (s.0 - a1).length() < 0.5).collect();
        assert!(at_a1.iter().any(|s| s.2 == cyan && (s.1 - 8.0).abs() < 0.01 && !s.3), "{what}: 8 px cyan ring at A1: {at_a1:?}");
        assert!(at_a1.iter().any(|s| s.2 == green && (s.1 - 5.0).abs() < 0.01 && s.3), "{what}: 5 px green dot at A1: {at_a1:?}");
        if what != "x100 at A1" {
            let loose = screen(&h, 95.0, -20.0);
            let sq: Vec<_> = shapes.iter().filter(|s| (s.0 - loose).length() < 0.5).collect();
            assert!(sq.iter().any(|s| (s.1 - 7.0).abs() < 0.01 && s.2 != egui::Color32::from_rgb(255, 0, 0)), "{what}: 7 px neutral square: {sq:?}");
        }
    }
}

// ------------------------------------------------------------------ reference screenshots

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct T(std::thread::Thread);
    impl Wake for T {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(T(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park_timeout(std::time::Duration::from_millis(5));
    }
}

/// Render the harness's last frame with egui-wgpu (the canvas uses its CPU path in tests, so the
/// frame is plain egui shapes) and save it as PNG. `None` when no adapter is available.
pub(crate) fn shot<S>(h: &Harness<'static, S>, deltas: &Deltas, path: &std::path::Path) -> Option<egui::ColorImage> {
    use eframe::egui_wgpu::{self, wgpu};
    let setup = egui_wgpu::WgpuSetup::without_display_handle();
    let instance = block_on(setup.new_instance());
    let config = egui_wgpu::WgpuConfiguration { wgpu_setup: setup, ..Default::default() };
    let rs = block_on(egui_wgpu::RenderState::create(&config, &instance, None, egui_wgpu::RendererOptions::PREDICTABLE)).ok()?;
    let ctx = &h.ctx;
    let ppp = ctx.pixels_per_point();
    {
        let mut r = rs.renderer.write();
        for (id, img) in deltas.lock().unwrap().iter() {
            match img {
                Some(img) => r.update_texture(&rs.device, &rs.queue, *id, img),
                None => r.free_texture(id),
            }
        }
    }
    let size = ctx.content_rect().size() * ppp;
    let screen = egui_wgpu::ScreenDescriptor { pixels_per_point: ppp, size_in_pixels: [size.x.round() as u32, size.y.round() as u32] };
    let tess = ctx.tessellate(h.output().shapes.clone(), ppp);
    let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: screen.size_in_pixels[0], height: screen.size_in_pixels[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rs.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    {
        let mut r = rs.renderer.write();
        let user = r.update_buffers(&rs.device, &rs.queue, &mut encoder, &tess, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            r.render(&mut pass, &tess, &screen);
        }
        rs.queue.submit(user.into_iter().chain(std::iter::once(encoder.finish())));
    }
    let (w, hgt) = (texture.width() as usize, texture.height() as usize);
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded = (w * 4).div_ceil(align) * align;
    let buffer = rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (padded * hgt) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded as u32), rows_per_image: None },
        },
        wgpu::Extent3d { width: w as u32, height: hgt as u32, depth_or_array_layers: 1 },
    );
    let idx = rs.queue.submit(std::iter::once(enc.finish()));
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |v| drop(tx.send(v)));
    rs.device.poll(wgpu::PollType::Wait { submission_index: Some(idx), timeout: Some(std::time::Duration::from_secs(20)) }).ok()?;
    rx.recv().ok()?.ok()?;
    let data = buffer.slice(..).get_mapped_range().ok()?.to_vec();
    let bgra = matches!(rs.target_format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut pixels = Vec::with_capacity(w * hgt);
    for row in data.chunks_exact(padded) {
        for &[c0, c1, c2, _] in row[..w * 4].as_chunks::<4>().0 {
            let (r, g, b) = if bgra { (c2, c1, c0) } else { (c0, c1, c2) };
            pixels.push(egui::Color32::from_rgb(r, g, b));
        }
    }
    let image = egui::ColorImage { size: [w, hgt], pixels, source_size: egui::vec2(w as f32, hgt as f32) };
    let r = cadcraft_ui_egui::control::save_screenshot(&image, Some(&path.display().to_string()), 0);
    assert_eq!(r["ok"], true, "{r}");
    Some(image)
}

fn pixel(img: &egui::ColorImage, at: Pos2) -> egui::Color32 {
    let (x, y) = (at.x.round() as usize, at.y.round() as usize);
    img.pixels.get(y * img.size[0] + x).copied().unwrap_or_default()
}

/// Whether a colour near `want` is painted within `r` pixels of `at`.
fn painted_near(img: &egui::ColorImage, at: Pos2, r: f32, want: egui::Color32) -> bool {
    let close = |c: egui::Color32| c.r().abs_diff(want.r()) < 60 && c.g().abs_diff(want.g()) < 60 && c.b().abs_diff(want.b()) < 60;
    let ri = r.ceil() as i32;
    (-ri..=ri).any(|dx| (-ri..=ri).any(|dy| close(pixel(img, at + egui::vec2(dx as f32, dy as f32)))))
}

/// The three reference screenshots, for a person to look at. They are
/// written to `$ECAD_TESTER_SHOTS` only; without it (CI), or without a wgpu adapter, this test only
/// builds the scenes.
#[test]
fn drawing_by_mouse_screenshots() {
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from);
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    // Check E's drawing (terminals typed, as in E), then `zoom e`.
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    view(&mut h);
    let (a, b) = (screen(&h, -15.0, 30.0), screen(&h, 50.0, -10.0));
    click(&mut h, a);
    click(&mut h, b);
    button(&mut h, tools::TAB);
    button(&mut h, "Convert to Device");
    button(&mut h, "Add Connection Point");
    type_enter(&mut h, "40,10");
    type_enter(&mut h, "0,10");
    type_enter(&mut h, "");
    coil_and_wire_by_clicks(&mut h);
    ok(&mut h, r#"wire {"points":[[0,30],[20,30]]}"#);
    h.state_mut().cad.session.set_selection(Vec::new());
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    let away = screen(&h, 60.0, 40.0);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let Some(dir) = out else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let Some(img) = shot(&h, &deltas, &dir.join("008-terminals.png")) else {
        eprintln!("no wgpu adapter: screenshots skipped");
        return;
    };
    // Rings at the four terminals, green dots at the attached ends, neutral squares on the loose wire.
    let cyan = egui::Color32::from_rgb(0, 255, 255);
    let green = egui::Color32::from_rgb(0, 255, 0);
    for (x, y) in [(40.0, 10.0), (0.0, 10.0), (95.0, 0.0), (105.0, 0.0)] {
        assert!(painted_near(&img, screen(&h, x, y), 5.0, cyan), "ring at {x},{y}");
    }
    for (x, y) in [(40.0, 10.0), (95.0, 0.0)] {
        assert!(painted_near(&img, screen(&h, x, y), 2.0, green), "dot at {x},{y}");
    }
    for (x, y) in [(0.0, 30.0), (20.0, 30.0)] {
        assert!(!painted_near(&img, screen(&h, x, y), 4.0, egui::Color32::from_rgb(255, 0, 0)), "no red at {x},{y}");
    }
    // 2. Wire started at 40,10; the cursor within the aperture of A1.
    button(&mut h, "Wire");
    let s = screen(&h, 40.0, 10.0);
    click(&mut h, s);
    let near = screen(&h, 95.0, 0.0) + egui::vec2(4.0, -3.0);
    pointer_to(&mut h, near);
    h.run_steps(3);
    let img = shot(&h, &deltas, &dir.join("008-wire-snap.png")).unwrap();
    let ring = screen(&h, 95.0, 0.0) + egui::vec2(8.0, 0.0);
    assert!(painted_near(&img, ring, 2.0, green), "attach ring around A1");
    h.key_press(Key::Escape);
    h.run_steps(2);
    // 3. Place Symbol after one R, cursor at 100,0 before the click.
    button(&mut h, "Place Symbol");
    type_enter(&mut h, "R");
    let at = screen(&h, 100.0, 0.0);
    pointer_to(&mut h, at);
    h.run_steps(3);
    shot(&h, &deltas, &dir.join("008-place-preview.png")).unwrap();
    h.key_press(Key::Escape);
    h.run_steps(2);
}

/// A bare name in the banner's Command field or at CADCraft's command line starts the
/// interactive form; `name {json}` in the banner runs the JSON form with no prompt.
#[test]
fn bare_names_start_the_forms_in_both_fields_and_json_lines_do_not_prompt() {
    let mut h = harness_with_panels();
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    view(&mut h);
    for name in ["convertcomponent", "addconnectionpoint", "place", "wire", "connect", "disconnect"] {
        let e = h.state_mut().submit_command(name);
        h.run_steps(2);
        assert!(e.is_none(), "banner {name}: {e:?}");
        assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some(name), "banner {name}");
        h.key_press(Key::Escape);
        h.run_steps(2);
        type_enter(&mut h, name);
        assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some(name), "command line {name}");
        h.key_press(Key::Escape);
        h.run_steps(2);
    }
    let before = head(&mut h);
    ok(&mut h, r#"wire {"points":[[0,40],[30,40]]}"#);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), before + 1);
}

/// The overlay marks are drawn in model coordinates; in a paper-space layout of an ECAD page they
/// must not be painted at the model positions over the sheet.
#[test]
fn marks_are_not_painted_over_a_paper_space_layout_at_model_positions() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    ok(&mut h, "line 0,0 40,0 40,20 0,20 c");
    let lines: Vec<String> = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .map(|e| e.handle.hex())
        .collect();
    ok(&mut h, &format!("convertcomponent {}", json!({ "handles": lines })));
    ok(&mut h, r#"place {"at":[100,0],"rotation":90}"#);
    view(&mut h);
    let cyan = egui::Color32::from_rgb(0x0a, 0x8f, 0x94);
    assert!(overlay_shapes(&h).iter().any(|s| s.2 == cyan), "rings in model space");
    h.get_by_label("Layout1").click();
    h.run_steps(5);
    let in_paper = h.state().cad.session.space();
    if format!("{in_paper:?}").contains("Model") {
        eprintln!("could not switch to Layout1; skipped");
        return;
    }
    // In paper space the model is seen through a viewport (if any) at another scale: rings painted
    // at the paper transform of model coordinates would not sit on the terminals.
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) {
        let _ = shot(&h, &deltas, &dir.join("008-layout1-marks.png"));
    }
    let xf = h.state().cad.canvas.xf.unwrap();
    let ring_at_model_pos = overlay_shapes(&h).iter().any(|s| s.2 == cyan && (s.0 - xf.to_screen(Vec2::new(95.0, 0.0))).length() < 0.5);
    assert!(!ring_at_model_pos, "a terminal ring is painted at the model position 95,0 on the paper sheet");
}

/// A click with `modifiers` held at `at`: press and release in frames of their own, as a hand
/// does.
fn click_with(h: &mut Harness<'static, App>, at: Pos2, modifiers: Modifiers) {
    pointer_to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers });
        h.run_steps(2);
    }
}

/// ECAD's selection rule, whatever CADCraft's own settings: a plain click replaces the selection,
/// Shift+click adds an object or takes a selected one out; a drag draws a window, which replaces
/// the selection (Shift+drag adds); a plain click on empty paper clears the selection and never
/// leaves a window following the pointer.
#[test]
fn a_plain_click_replaces_the_selection_and_shift_adds_or_toggles() {
    let mut h = harness();
    for y in [0, 30, 60] {
        assert!(h.state_mut().submit_command(&format!("line 0,{y} 40,{y}")).is_none());
        // Esc ends LINE; its segment stays.
        h.state_mut().cad.session.cancel();
    }
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-20, -20], "p2": [60, 80]})).unwrap();
    h.run_steps(3);
    // CADCraft's own default (picks add) is overruled.
    h.state_mut().cad.session.settings.pickadd = true;
    let sel = |h: &Harness<'static, App>| h.state().cad.session.selection().len();
    // Off the grips (ends and midpoint): Shift+click on a grip makes it hot instead.
    let (a, b) = (screen(&h, 10.0, 0.0), screen(&h, 10.0, 30.0));
    click_with(&mut h, a, Modifiers::NONE);
    assert_eq!(sel(&h), 1);
    click_with(&mut h, b, Modifiers::NONE);
    assert_eq!(sel(&h), 1, "a plain click replaces the selection");
    click_with(&mut h, a, Modifiers::SHIFT);
    assert_eq!(sel(&h), 2, "Shift+click adds");
    click_with(&mut h, a, Modifiers::SHIFT);
    assert_eq!(sel(&h), 1, "Shift+click on a selected object takes it out");
    // A drag around the top two lines replaces the selection (the middle one was selected).
    let (w1, w2) = (screen(&h, -10.0, 70.0), screen(&h, 50.0, 20.0));
    common::drag(&mut h, w1, w2);
    assert_eq!(sel(&h), 2, "a window replaces the selection");
    click_with(&mut h, a, Modifiers::NONE);
    assert_eq!(sel(&h), 1);
    common::drag_with(&mut h, w1, w2, Modifiers::SHIFT);
    assert_eq!(sel(&h), 3, "Shift+drag adds");
    // A plain click on empty paper clears, and leaves no window behind.
    let empty = screen(&h, 25.0, 45.0);
    click_with(&mut h, empty, Modifiers::NONE);
    assert_eq!(sel(&h), 0, "a click on empty paper clears the selection");
    assert!(h.state().cad.session.pending_window.is_none(), "no window follows the pointer");
}

/// A tool's result line ("Placed -K01") leaves the intent line after its few seconds, while the
/// tool's prompt stays; it never sits there for minutes.
#[test]
fn a_result_line_leaves_after_its_lifetime() {
    use ecad_app::shell::intent::RESULT_SECONDS;
    let mut h = common::harness(Opts::new().panels().chrome(false));
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-50, -50], "p2": [50, 50]})).unwrap();
    h.run_steps(2);
    assert!(h.state_mut().submit_command("place").is_none());
    h.run_steps(2);
    type_enter(&mut h, "coil");
    type_enter(&mut h, "0,0");
    let said = h.state().intent_text();
    assert!(said.contains("-K01"), "the result shows: {said}");
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + RESULT_SECONDS * 0.5);
    h.run_steps(2);
    assert!(h.state().intent_text().contains("-K01"), "still there halfway");
    h.input_mut().time = Some(now + RESULT_SECONDS + 1.0);
    h.run_steps(2);
    let after = h.state().intent_text();
    assert!(!after.contains("-K01") && after.contains("insertion point"), "gone, the prompt shows again: {after}");
}

/// Each new result of the same command replaces the one shown: after -K01 is placed by the tool
/// and -K02 by a typed line (a command that starts and ends within one frame), the line says
/// -K02, never still -K01.
#[test]
fn a_new_result_of_the_same_command_replaces_the_one_shown() {
    let mut h = common::harness(Opts::new().panels().chrome(false));
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-50, -50], "p2": [80, 50]})).unwrap();
    h.run_steps(2);
    assert!(h.state_mut().submit_command("place").is_none());
    h.run_steps(2);
    type_enter(&mut h, "coil");
    type_enter(&mut h, "0,0");
    assert!(h.state().intent_text().contains("-K01"), "{}", h.state().intent_text());
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    ok(&mut h, r#"place {"symbol":"coil","at":[40,0]}"#);
    let said = h.state().intent_text();
    assert!(said.contains("-K02") && !said.contains("-K01"), "the newest result: {said}");
}
