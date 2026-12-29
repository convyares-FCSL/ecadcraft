//! The click-based forms of the ECAD commands.
//!
//! - Every interactive form records **exactly** the transaction its JSON form records for the same
//!   resolved values: the same scene is built twice from the same seed, once by prompts and
//!   once by JSON, and the two histories must be equal apart from wall-clock times.
//! - JSON forms and programmatic calls never prompt.
//! - Esc at any prompt leaves the document, head and selection as before that input; one undo
//!   removes the last committed object.
//! - Capture works within the aperture and not outside it, and the preview shows the difference
//!   before the click.
//! - Hostile input is refused at the prompt with a message; nothing panics or commits.

use crate::common;

use common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::doc::color::Color as CColor;
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_canvas::ext::MarkShape;
use ecad_canvas::geom::Vec2;
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_engine::pointer::pick::NOT_OWNED;
use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, RouteEnd, RouteId, Transaction, WireId};
use serde_json::{Value, json};

const SEED: u64 = 8;

fn new_h() -> H {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    h
}

/// The history without wall-clock times (the only thing allowed to differ).
fn history(h: &mut H) -> Vec<Transaction> {
    h.p(|p| p.ledger.log().iter().map(|t| Transaction { time_ms: None, ..t.clone() }).collect())
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

/// A click: the cursor is there, and the point is given at it.
fn click(h: &mut H, at: Vec2) {
    h.s.cursor = at;
    h.s.input(Input::Point(at)).unwrap();
    h.check();
}

/// Typed at the command line (a point, a keyword, Enter as an empty line).
fn typed(h: &mut H, text: &str) {
    if text.is_empty() {
        h.s.input(Input::Enter).unwrap();
    } else {
        h.s.cmdline(text).unwrap();
    }
    h.check();
}

fn start(h: &mut H, id: &str) {
    h.s.start(id).unwrap();
    h.check();
}

fn px(h: &H) -> f64 {
    h.s.pixel_size()
}

fn line_at(h: &mut H, x0: f64, y0: f64, x1: f64, y1: f64) -> Handle {
    h.s.doc()
        .unwrap()
        .model
        .iter()
        .find(|e| {
            matches!(&e.kind, EntityKind::Line(l)
                if (l.a.x, l.a.y, l.b.x, l.b.y) == (x0, y0, x1, y1) || (l.b.x, l.b.y, l.a.x, l.a.y) == (x0, y0, x1, y1))
        })
        .map(|e| e.handle)
        .expect("line")
}

fn rectangle(h: &mut H) -> Vec<Handle> {
    h.cmdline("line 0,0 40,0 40,20 0,20 c");
    h.s.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).map(|e| e.handle).collect()
}

fn page(h: &mut H) -> PageId {
    h.first_page()
}

fn connection_point_at(d: &Document, page: PageId, x: f64, y: f64) -> ConnectionPointId {
    ecad_model::connectivity::derive::connection_point_positions(d, page)
        .into_iter()
        .find(|(_, _, p)| p.near(ecad_model::Pt::new(x, y), 1e-9))
        .map(|(t, _, _)| t)
        .expect("terminal there")
}

/// The one conductor (IDs do not follow creation order, so scenes needing one have only one).
fn only_conductor(d: &Document) -> WireId {
    assert_eq!(d.wires().len(), 1);
    *d.wires().keys().next().expect("a conductor")
}

fn only_route(d: &Document) -> RouteId {
    assert_eq!(d.routes().len(), 1);
    *d.routes().keys().next().expect("a route")
}

/// The quick-start scene with one more loose wire, connected and disconnected, built either by
/// prompts or by the JSON forms with the values the prompts resolve.
fn scene(h: &mut H, by_prompts: bool) {
    let lines = rectangle(h);
    let pg = page(h);
    // Convert to Device, by "Select objects" (nothing selected first).
    if by_prompts {
        start(h, "convertcomponent");
        assert_eq!(prompt(h), "Select objects to convert to a component:");
        h.s.input(Input::Pick(lines.clone())).unwrap();
        assert!(h.s.selection().is_empty(), "picks are not the selection");
        typed(h, "");
    } else {
        let hs: Vec<String> = lines.iter().map(|x| x.hex()).collect();
        h.run("convertcomponent", json!({ "handles": hs })).unwrap();
    }
    let right = line_at(h, 40.0, 0.0, 40.0, 20.0);
    let left = line_at(h, 0.0, 20.0, 0.0, 0.0);
    // Add Connection Point: a click 2 pixels off the right edge lands on it; a typed point is literal.
    if by_prompts {
        start(h, "addconnectionpoint");
        assert_eq!(prompt(h), "Specify point for connection point 1 on a component or [Name]:");
        let p = px(h);
        click(h, Vec2::new(40.0 + 2.0 * p, 10.0));
        assert_eq!(prompt(h), "Specify point for connection point 2 on a component or [Name]:");
        typed(h, "0,10");
        typed(h, "N");
        assert_eq!(prompt(h), "Enter connection point name <3>:");
        h.s.cmdline("X1").unwrap();
        assert_eq!(prompt(h), "Specify point for connection point X1 on a component or [Name]:");
        typed(h, "0,5");
        typed(h, "");
        assert!(h.s.running.is_none());
    } else {
        h.run("addconnectionpoint", json!({"handle": right.hex(), "at": [40.0, 10.0], "label": "1"})).unwrap();
        h.run("addconnectionpoint", json!({"handle": left.hex(), "at": [0.0, 10.0], "label": "2"})).unwrap();
        h.run("addconnectionpoint", json!({"handle": left.hex(), "at": [0.0, 5.0], "label": "X1"})).unwrap();
    }
    // Place Symbol: rotated once, then a mirrored one.
    if by_prompts {
        start(h, "place");
        // The symbol first (Enter takes the default), then where.
        assert_eq!(prompt(h), "Enter symbol or [List/Rotate/Mirror] <coil>:");
        typed(h, "");
        assert_eq!(prompt(h), "Specify insertion point (new device -K01, rotation 0) or [Rotate/Mirror/Device/Tag/Contacts]:");
        typed(h, "R");
        assert_eq!(prompt(h), "Specify insertion point (new device -K01, rotation 90) or [Rotate/Mirror/Device/Tag/Contacts]:");
        typed(h, "100,0");
        typed(h, "M");
        typed(h, "R");
        assert_eq!(prompt(h), "Specify insertion point (new device -K02, rotation 180, mirrored) or [Rotate/Mirror/Device/Tag/Contacts]:");
        typed(h, "100,60");
        typed(h, "");
    } else {
        h.run("place", json!({"symbol": "coil", "at": [100.0, 0.0], "rotation": 90.0, "mirror": false})).unwrap();
        h.run("place", json!({"symbol": "coil", "at": [100.0, 60.0], "rotation": 180.0, "mirror": true})).unwrap();
    }
    // Wire: captured first point, two bends typed, a click 3 pixels from the coil's A1 finishes.
    if by_prompts {
        start(h, "wire");
        assert_eq!(prompt(h), "Specify first point of wire or [Potential/Wire type/Join] <auto>:");
        let p = px(h);
        click(h, Vec2::new(40.0 + 3.0 * p, 10.0 - 2.0 * p));
        assert_eq!(prompt(h), "Specify next point or [Potential/Undo/Join]:");
        typed(h, "70,10");
        typed(h, "70,0");
        click(h, Vec2::new(95.0, 3.0 * p));
        assert!(prompt(h).starts_with("Specify next point"), "a click on a connection point finishes the wire; the next starts there");
        h.s.cancel();
    } else {
        // The coil's A1 is where its rotated placement puts it (95, 0 up to rounding).
        let d = h.doc();
        let a1 = ecad_model::connectivity::derive::connection_point_positions(&d, pg)
            .into_iter()
            .find(|(_, _, p)| p.near(ecad_model::Pt::new(95.0, 0.0), 1e-9))
            .map(|(_, _, p)| p)
            .unwrap();
        h.run("wire", json!({"points": [[40.0, 10.0], [70.0, 10.0], [70.0, 0.0], [a1.x, a1.y]]})).unwrap();
    }
    let d = h.doc();
    assert!(d.routes()[&only_route(&d)].ends.iter().all(|e| e.point().is_some()), "both ends attached");
    only_conductor(&d);
    // A loose wire, typed (both ways the same JSON), then Connect and Disconnect.
    h.run("wire", json!({"points": [[0.0, 30.0], [20.0, 30.0]]})).unwrap();
    let d = h.doc();
    let loose = *d.routes().iter().find(|(_, r)| r.ends.iter().all(|e| *e == RouteEnd::Free)).unwrap().0;
    let t2 = connection_point_at(&d, pg, 0.0, 10.0);
    if by_prompts {
        start(h, "connect");
        assert_eq!(prompt(h), "Select wire near the end to connect:");
        click(h, Vec2::new(2.0, 30.0));
        assert_eq!(prompt(h), "Select connection point for end A:");
        let p = px(h);
        click(h, Vec2::new(-2.0 * p, 10.0 + 2.0 * p));
        assert_eq!(prompt(h), "Select wire near the end to connect:");
        typed(h, "");
        start(h, "disconnect");
        assert_eq!(prompt(h), "Select wire near the end to disconnect:");
        // End A now sits on the terminal at 0,10: the wire runs from there to 20,30.
        click(h, Vec2::new(18.0, 28.0));
        assert_eq!(h.s.log.last().map(String::as_str), Some("that end is not connected"), "end B never was");
        click(h, Vec2::new(2.0, 12.0));
        typed(h, "");
    } else {
        h.run("connect", json!({"route": loose.hex(), "end": "A", "connection_point": t2.hex()})).unwrap();
        h.run("disconnect", json!({"route": loose.hex(), "end": "A"})).unwrap();
    }
}

#[test]
fn every_form_records_exactly_the_json_forms_transactions() {
    let mut by_prompts = new_h();
    scene(&mut by_prompts, true);
    let mut by_json = new_h();
    scene(&mut by_json, false);
    let (a, b) = (history(&mut by_prompts), history(&mut by_json));
    assert_eq!(a.len(), b.len(), "one transaction per placed object, as the JSON forms");
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x, y, "transaction #{} differs", x.seq);
    }
    assert_eq!(by_prompts.doc(), by_json.doc());
}

#[test]
fn the_pickfirst_selection_converts_at_once_like_the_json_form() {
    let mut a = new_h();
    let lines = rectangle(&mut a);
    a.s.set_selection(lines.clone());
    start(&mut a, "convertcomponent");
    assert!(a.s.running.is_none(), "no prompt with a selection");
    let mut b = new_h();
    let lines_b = rectangle(&mut b);
    b.s.set_selection(lines_b);
    b.run("convertcomponent", json!({})).unwrap();
    assert_eq!(history(&mut a), history(&mut b));
    assert_eq!(a.s.selection(), lines, "the selection is kept, as by the JSON form");
}

#[test]
fn json_forms_never_prompt() {
    let mut h = new_h();
    let lines = rectangle(&mut h);
    let calls: Vec<(&str, Value)> = vec![
        ("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})),
        ("addconnectionpoint", json!({"handle": lines[1].hex(), "at": [40, 10]})),
        ("place", json!({"at": [100, 0], "rotation": 90})),
        ("wire", json!({"points": [[40, 10], [95, 0]]})),
    ];
    for (cmd, params) in calls {
        h.run(cmd, params.clone()).unwrap();
        assert!(h.s.running.is_none(), "{cmd} JSON form left a prompt");
    }
    let w = only_route(&h.doc());
    h.run("disconnect", json!({"route": w.hex(), "end": "A"})).unwrap();
    assert!(h.s.running.is_none());
    let t = connection_point_at(&h.doc(), page(&mut h), 40.0, 10.0);
    h.run("connect", json!({"route": w.hex(), "end": "A", "connection_point": t.hex()})).unwrap();
    assert!(h.s.running.is_none());
    // `name {json}` at the command line runs the JSON form too.
    h.cmdline(r#"wire {"points":[[0,40],[10,40]]}"#);
    assert!(h.s.running.is_none());
    // And a bad JSON call is refused without a prompt.
    assert!(h.s.execute("wire", &json!({})).is_err());
    assert!(h.s.running.is_none());
}

#[test]
fn every_tool_names_its_first_prompt_and_refuses_off_an_ecad_page() {
    let mut h = new_h();
    let firsts = [
        ("convertcomponent", "Select objects to convert to a component:"),
        // No component on the page yet: the prompt promises no number.
        ("addconnectionpoint", "Specify point for a connection point on a component or [Name]:"),
        ("place", "Enter symbol or [List/Rotate/Mirror] <coil>:"),
        ("wire", "Specify first point of wire or [Potential/Wire type/Join] <auto>:"),
        ("connect", "Select wire near the end to connect:"),
        ("disconnect", "Select wire near the end to disconnect:"),
    ];
    for (cmd, first) in firsts {
        start(&mut h, cmd);
        assert_eq!(prompt(&h), first, "{cmd}");
        h.s.cancel();
        assert!(h.s.running.is_none());
    }
    // A drawing without a project: nothing starts.
    h.s.new_drawing();
    for (cmd, _) in firsts {
        let e = h.s.start(cmd).unwrap_err().to_string();
        assert!(e.contains(NOT_OWNED), "{cmd}: {e}");
        assert!(h.s.running.is_none());
    }
}

/// What can change, compared before and after an Esc.
fn state(h: &mut H) -> (u64, Document, Vec<Handle>) {
    (h.head(), h.doc(), h.s.selection())
}

#[test]
fn esc_at_every_prompt_drops_only_the_pending_input_and_undo_takes_one_object() {
    let mut h = new_h();
    let lines = rectangle(&mut h);
    let hs: Vec<String> = lines.iter().map(|x| x.hex()).collect();
    h.run("convertcomponent", json!({ "handles": hs })).unwrap();
    h.run("place", json!({"at": [100, 0], "rotation": 90})).unwrap();
    h.run("wire", json!({"points": [[0, 30], [20, 30]]})).unwrap();
    let p = px(&h);
    type Steps = fn(&mut H, f64);
    let cases: Vec<(&str, Steps)> = vec![
        ("convert after picks", |h, _| {
            start(h, "convertcomponent");
            let all: Vec<Handle> =
                h.s.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).map(|e| e.handle).collect();
            h.s.input(Input::Pick(all)).unwrap();
        }),
        ("terminal name pending", |h, _| {
            start(h, "addconnectionpoint");
            typed(h, "N");
            h.s.cmdline("Q9").unwrap();
        }),
        ("place rotated", |h, _| {
            start(h, "place");
            typed(h, "R");
            typed(h, "M");
        }),
        ("wire with points", |h, p| {
            start(h, "wire");
            click(h, Vec2::new(40.0 + 50.0 * p, 50.0));
            typed(h, "60,50");
            typed(h, "60,70");
        }),
        ("connect with an end chosen", |h, _| {
            start(h, "connect");
            click(h, Vec2::new(2.0, 30.0));
        }),
        ("disconnect", |h, _| start(h, "disconnect")),
    ];
    for (what, steps) in cases {
        let before = state(&mut h);
        steps(&mut h, p);
        assert!(h.s.running.is_some(), "{what}: still prompting");
        h.s.cancel();
        assert!(h.s.running.is_none(), "{what}");
        assert!(state(&mut h) == before, "{what}: Esc changed something");
        h.check();
    }
    // Committed objects stay through Esc; one undo removes the last one only.
    start(&mut h, "addconnectionpoint");
    typed(&mut h, "40,5");
    typed(&mut h, "40,15");
    let two = state(&mut h);
    h.s.cancel();
    assert!(state(&mut h) == two, "terminals added before Esc stay");
    let c = only_component_drawn(&h.doc());
    assert_eq!(h.doc().connection_points_of(c).count(), 2);
    h.s.undo().unwrap();
    h.check();
    assert_eq!(h.doc().connection_points_of(c).count(), 1, "one undo, one terminal");
    assert_eq!(h.head(), two.0 + 1, "undo appends one transaction");
}

fn only_component_drawn(d: &Document) -> DeviceId {
    *d.representations()
        .values()
        .find_map(|r| match (&r.form, r.subject) {
            (ecad_model::Form::Drawn, ecad_model::Subject::Device(c)) => Some(c),
            _ => None,
        })
        .as_ref()
        .expect("a drawn component")
}

/// Quick-start objects: a component with a terminal at 40,10 and a coil whose A1 is at 95,0.
fn quick(h: &mut H) {
    let lines = rectangle(h);
    let hs: Vec<String> = lines.iter().map(|x| x.hex()).collect();
    h.run("convertcomponent", json!({ "handles": hs })).unwrap();
    let right = line_at(h, 40.0, 0.0, 40.0, 20.0);
    h.run("addconnectionpoint", json!({"handle": right.hex(), "at": [40, 10], "label": "1"})).unwrap();
    h.run("place", json!({"at": [100, 0], "rotation": 90})).unwrap();
}

fn rings(ents: &[ecad_canvas::doc::Entity], aci: u8) -> usize {
    ents.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_)) && e.common.color == CColor::Index(aci)).count()
}

#[test]
fn capture_is_within_the_aperture_only_and_the_preview_says_so_first() {
    for (pixels, attaches) in [(5.0, true), (20.0, false)] {
        let mut h = new_h();
        quick(&mut h);
        assert_eq!(h.s.settings.aperture, 10.0);
        let p = px(&h);
        start(&mut h, "wire");
        typed(&mut h, "60,-20");
        let near = Vec2::new(95.0 - pixels * p, 0.0);
        let preview = h.s.preview(near);
        let ring = rings(&preview, 3) > 0;
        assert_eq!(ring, attaches, "{pixels} px: the attach ring shows only when the click will attach");
        assert_eq!(h.s.says(near).map(|w| w.text).as_deref(), attaches.then_some("-> A1"));
        click(&mut h, near);
        if !attaches {
            typed(&mut h, "");
        }
        let d = h.doc();
        let r = only_route(&d);
        assert_eq!(d.routes()[&r].ends[1].point().is_some(), attaches, "{pixels} px");
        let end = d.routes()[&r].end_points().unwrap()[1];
        if attaches {
            let t = d.routes()[&r].ends[1].point().unwrap();
            let at = ecad_model::connectivity::derive::connection_point_positions(&d, page(&mut h)).into_iter().find(|x| x.0 == t).unwrap().2;
            assert_eq!(end, at, "the end is the terminal's point exactly");
        }
        // After the commit the end shows a dot when attached, a square when loose.
        let uid = h.s.state().unwrap().uid;
        let marks = h.p(|p| ecad_engine::pointer::marks::overlay_marks(p, uid));
        let at_end = marks.iter().filter(|m| m.at.near(Vec2::new(end.x, end.y), 1e-9)).map(|m| m.shape).collect::<Vec<_>>();
        assert!(at_end.contains(if attaches { &MarkShape::Dot } else { &MarkShape::Square }), "{at_end:?}");
    }
}

#[test]
fn typed_points_are_literal() {
    let mut h = new_h();
    quick(&mut h);
    let p = px(&h);
    // The cursor is on A1, but a typed point near (not on) it does not attach.
    h.s.cursor = Vec2::new(95.0, 0.0);
    start(&mut h, "wire");
    typed(&mut h, "60,-20");
    let near = format!("{},0", 95.0 - 2.0 * p);
    typed(&mut h, &near);
    typed(&mut h, "");
    let d = h.doc();
    assert!(d.routes()[&only_route(&d)].ends[1].point().is_none());
}

#[test]
fn errors_are_shown_and_the_prompt_repeats() {
    let mut h = new_h();
    quick(&mut h);
    h.run("line", json!({"points": [[0, 60], [30, 60]]})).unwrap();
    h.run("wire", json!({"points": [[0, 80], [30, 80]]})).unwrap();
    // Zoomed in on the objects (the first view fits the whole A3 sheet, where the pick box would
    // reach the coil's tag text).
    h.cmdline("zoom w -20,-20 220,120");
    let head = h.head();
    let cases: &[(&str, Vec2, &str)] = &[
        ("addconnectionpoint", Vec2::new(200.0, 200.0), "No component outline there. Click on a component's outline."),
        ("addconnectionpoint", Vec2::new(15.0, 60.0), "That object is not part of a component. Convert it to a component first."),
        ("addconnectionpoint", Vec2::new(100.0, 2.5), "connection points of placed symbols come from their definition"),
        ("addconnectionpoint", Vec2::new(15.0, 80.0), "That is not a component outline."),
        ("connect", Vec2::new(15.0, 60.0), "That is not a wire."),
        ("disconnect", Vec2::new(200.0, 200.0), "That is not a wire."),
    ];
    for (cmd, at, msg) in cases {
        start(&mut h, cmd);
        // The Add Connection Point prompt names the default of the component under the cursor: compare
        // it with the cursor already where the click goes.
        h.s.cursor = *at;
        let first = prompt(&h);
        click(&mut h, *at);
        assert_eq!(h.s.log.last().map(String::as_str), Some(*msg), "{cmd} at {at:?}");
        assert_eq!(prompt(&h), first, "{cmd}: the prompt repeats");
        h.s.cancel();
    }
    // Connect: a click with no terminal captured.
    start(&mut h, "connect");
    click(&mut h, Vec2::new(2.0, 80.0));
    click(&mut h, Vec2::new(200.0, 200.0));
    assert_eq!(h.s.log.last().unwrap(), "No connection point there. Move onto a connection point until the green ring shows.");
    assert_eq!(prompt(&h), "Select connection point for end A:");
    h.s.cancel();
    // Wire: Enter with one point; Convert: Enter with nothing.
    start(&mut h, "wire");
    typed(&mut h, "0,90");
    typed(&mut h, "");
    assert_eq!(h.s.log.last().unwrap(), "A wire needs at least two points; nothing was drawn.");
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the tool stays on");
    h.s.cancel();
    start(&mut h, "convertcomponent");
    typed(&mut h, "");
    assert_eq!(h.s.log.last().unwrap(), "Nothing selected; nothing converted.");
    // Convert: a refusal ends the command (the selection is wrong).
    start(&mut h, "convertcomponent");
    let wire_handle = h.s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::LwPolyline(_))).unwrap().handle;
    h.s.input(Input::Pick(vec![wire_handle])).unwrap();
    typed(&mut h, "");
    assert!(h.s.log.last().unwrap().contains("only plain geometry can be converted"));
    assert!(h.s.running.is_none());
    assert_eq!(h.head(), head, "no error committed anything");
}

#[test]
fn hostile_input_is_refused_without_a_commit() {
    let mut h = new_h();
    quick(&mut h);
    let head = h.head();
    for cmd in ["addconnectionpoint", "place", "wire", "connect", "disconnect"] {
        start(&mut h, cmd);
        for text in ["nan,0", "1e309,0", "@1e300<0", "2e12,0"] {
            h.s.cmdline(text).unwrap();
            assert_eq!(h.s.log.last().map(String::as_str), Some(OUT_OF_RANGE), "{cmd}: {text}");
            assert!(h.s.running.is_some(), "{cmd}: {text}: still prompting");
        }
        for bad in [Vec2::new(f64::NAN, 0.0), Vec2::new(f64::INFINITY, 1.0), Vec2::new(-1e13, 0.0)] {
            h.s.cursor = bad;
            assert!(h.s.preview(bad).is_empty(), "{cmd}: no preview at a non-finite cursor");
            h.s.input(Input::Point(bad)).unwrap();
            assert!(h.s.running.is_some());
        }
        h.s.cancel();
    }
    // A name of 10 000 characters, or with a control character.
    start(&mut h, "addconnectionpoint");
    typed(&mut h, "N");
    h.s.input(Input::Text("x".repeat(10_000))).unwrap();
    assert_eq!(h.s.log.last().unwrap(), ecad_electrical::devices::BAD_CONNECTION_POINT_NAME);
    h.s.input(Input::Text("a\u{7}b".into())).unwrap();
    assert_eq!(h.s.log.last().unwrap(), ecad_electrical::devices::BAD_CONNECTION_POINT_NAME);
    h.s.cancel();
    assert_eq!(h.head(), head);
    // 4 097 wire points: the last is refused; Esc commits nothing.
    start(&mut h, "wire");
    for i in 0..4_097u32 {
        h.s.input(Input::Point(Vec2::new(f64::from(i), 500.0 + f64::from(i % 2)))).unwrap();
    }
    assert_eq!(h.s.log.last().unwrap(), "A wire has at most 4096 points; press Enter to finish.");
    h.s.cancel();
    assert_eq!(h.head(), head);
    h.check();
}

#[test]
fn the_overlay_marks_connection_points_and_wire_ends_and_hover_names_them() {
    let mut h = new_h();
    h.number_as_drawn();
    quick(&mut h);
    h.run("wire", json!({"points": [[40, 10], [70, 10], [70, 0], [95, 0]]})).unwrap();
    h.run("wire", json!({"points": [[0, 30], [20, 30]]})).unwrap();
    let uid = h.s.state().unwrap().uid;
    let marks = h.p(|p| ecad_engine::pointer::marks::overlay_marks(p, uid));
    let count = |s: MarkShape| marks.iter().filter(|m| m.shape == s).count();
    assert_eq!(count(MarkShape::Ring), 3, "the drawn terminal and the coil's two");
    assert_eq!(count(MarkShape::Dot), 2, "both ends of the connected wire");
    assert_eq!(count(MarkShape::Square), 2, "both ends of the loose one");
    assert!(marks.iter().all(|m| m.size > 0.0 && m.at.is_finite()));
    // The session passes them to the UI unchanged.
    assert_eq!(h.s.owner_overlay(), marks);
    // Hover: the coil, the terminal marker and the wire.
    let pg = page(&mut h);
    let d = h.doc();
    let coil = d.devices().iter().find(|(_, c)| c.definition.is_some()).map(|(c, _)| *c).unwrap();
    let item = h.symbol_item(coil);
    let coil_handle = h.handle_of(pg, item);
    let lines = h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, coil_handle)).unwrap();
    assert_eq!(lines[0], "Device (no tag)");
    let no_id = |lines: &[ecad_electrical::hover::HoverLine]| assert!(lines.iter().all(|l| !l.starts_with("id ")), "{lines:?}");
    no_id(&lines);
    assert_eq!(lines[1], "Connection points: 2");
    assert!(lines.iter().any(|l| l == "  A1 — 1 wire end"), "{lines:?}");
    let w = *d.wires().keys().next().unwrap();
    let wh = h.route_handle(pg, w);
    let lines = h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, wh)).unwrap();
    assert_eq!(lines[0], "Wire 01", "a wire is named by its number");
    no_id(&lines);
    assert!(lines[1].starts_with("End A: connection point 1 of "), "{lines:?}");
    assert!(lines[2].starts_with("End B: connection point A1 of "), "{lines:?}");
    let drawn = only_component_drawn(&d);
    let (rid, rep) = d.representations_of(ecad_model::Subject::Device(drawn)).next().unwrap();
    let t = *rep.connection_points.keys().next().unwrap();
    let marker = h.p(|p| p.pages[&pg].map.marker(rid, t)).unwrap();
    let lines = h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, marker)).unwrap();
    assert_eq!(lines[0], "Connection point 1");
    assert_eq!(lines[1], "of component (no tag)");
    no_id(&lines);
    assert_eq!(lines[3], "  wire 01");
    // Plain geometry: nothing.
    h.run("line", json!({"points": [[0, 60], [30, 60]]})).unwrap();
    let plain = h.s.doc().unwrap().model.iter().last().unwrap().handle;
    assert!(h.p(|p| ecad_engine::pointer::hover::hover_lines(p, uid, plain)).is_none());
    // Reading them changed nothing.
    let before = h.head();
    let _ = h.p(|p| (ecad_engine::pointer::marks::overlay_marks(p, uid), ecad_engine::pointer::hover::hover_lines(p, uid, wh)));
    assert_eq!(h.head(), before);
}

#[test]
fn default_connection_point_names_are_the_smallest_unused_number() {
    let mut h = new_h();
    let lines = rectangle(&mut h);
    let hs: Vec<String> = lines.iter().map(|x| x.hex()).collect();
    let c: DeviceId = id(&h.run("convertcomponent", json!({ "handles": hs })).unwrap(), "device");
    let right = line_at(&mut h, 40.0, 0.0, 40.0, 20.0);
    for (at, label) in [([40, 2], "2"), ([40, 4], "A")] {
        h.run("addconnectionpoint", json!({"handle": right.hex(), "at": at, "label": label})).unwrap();
    }
    assert_eq!(h.p(|p| ecad_electrical::devices::next_connection_point_name(p.ledger.document(), c)), "1");
    h.run("addconnectionpoint", json!({"handle": right.hex(), "at": [40, 6], "label": "1"})).unwrap();
    assert_eq!(h.p(|p| ecad_electrical::devices::next_connection_point_name(p.ledger.document(), c)), "3");
}

#[test]
fn a_click_lands_on_the_outline_nearest_the_cursor() {
    use ecad_model::{Primitive, Pt};
    let line = Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(10.0, 0.0) };
    assert_eq!(ecad_model::geometry::geom::nearest_on(&line, Pt::new(4.0, 1.0)), Some(Pt::new(4.0, 0.0)));
    assert_eq!(ecad_model::geometry::geom::nearest_on(&line, Pt::new(-4.0, 1.0)), Some(Pt::new(0.0, 0.0)));
    let square = Primitive::Polyline {
        vertices: vec![Pt::new(0.0, 0.0), Pt::new(10.0, 0.0), Pt::new(10.0, 10.0), Pt::new(0.0, 10.0)],
        closed: true,
        bulges: ecad_model::Bulges::STRAIGHT,
    };
    assert_eq!(ecad_model::geometry::geom::nearest_on(&square, Pt::new(-1.0, 5.0)), Some(Pt::new(0.0, 5.0)), "the closing side");
    let circle = Primitive::Circle { center: Pt::new(0.0, 0.0), radius: 5.0 };
    assert_eq!(ecad_model::geometry::geom::nearest_on(&circle, Pt::new(0.0, 7.0)), Some(Pt::new(0.0, 5.0)));
    assert_eq!(ecad_model::geometry::geom::nearest_on(&circle, Pt::new(0.0, 0.0)), None, "the centre has no nearest point");
    let arc = Primitive::Arc { center: Pt::new(0.0, 0.0), radius: 5.0, start: 0.0, end: std::f64::consts::FRAC_PI_2 };
    let q = ecad_model::geometry::geom::nearest_on(&arc, Pt::new(-6.0, -1.0)).unwrap();
    assert!(q.near(Pt::new(0.0, 5.0), 1e-9) || q.near(Pt::new(5.0, 0.0), 1e-9), "an end of the arc: {q:?}");
    let hostile = Primitive::Line { a: Pt::new(f64::MAX, 0.0), b: Pt::new(-f64::MAX, 0.0) };
    let _ = ecad_model::geometry::geom::nearest_on(&hostile, Pt::new(0.0, 1.0));
    assert_eq!(ecad_electrical::devices::valid_connection_point_name("  K1 "), Some("K1".parse().unwrap()));
    assert_eq!(ecad_electrical::devices::valid_connection_point_name(""), None);
    assert_eq!(ecad_electrical::devices::valid_connection_point_name(&"x".repeat(65)), None);
}

/// A panic in a form's prompt or preview (injected) gives a plain prompt and no preview; the run
/// goes on, and nothing it committed vanishes from the page (the engine's guard would otherwise end
/// the form at the next input by putting back the drawing from before it).
#[cfg(feature = "fault-injection")]
#[test]
fn a_panic_in_a_prompt_or_preview_keeps_what_the_run_committed() {
    let mut h = new_h();
    quick(&mut h);
    start(&mut h, "addconnectionpoint");
    typed(&mut h, "0,10");
    let one = h.head();
    h.cfg(|p| p.faults.panic_in_form_preview = true);
    let shown = prompt(&h);
    assert!(shown.starts_with("Internal error in this prompt"), "{shown}");
    assert!(h.s.preview(Vec2::new(0.0, 5.0)).is_empty(), "no preview, no panic");
    // The next input still works and adds to the run; the earlier terminal stays.
    typed(&mut h, "0,5");
    assert!(h.s.running.is_some(), "the form was not ended as broken");
    assert_eq!(h.head(), one + 1);
    h.cfg(|p| p.faults.panic_in_form_preview = false);
    typed(&mut h, "");
    assert!(h.s.running.is_none());
    let c = only_component_drawn(&h.doc());
    assert_eq!(h.doc().connection_points_of(c).count(), 3, "40,10 from the scene, then 0,10 and 0,5");
    h.check();
}

/// Rested on a point of another symbol, the pointer finds paths and ends to keep to; a symbol being placed stays on the grid.
#[test]
fn a_symbol_is_placed_on_the_grid_after_the_pointer_rested_on_another() {
    let mut h = H::new(0x4301);
    h.s.viewport_px = (1280.0, 800.0);
    h.s.settings.snapmode = true;
    h.run("place", json!({"symbol": "no", "at": [100.4, 100.3]})).unwrap();
    h.s.cmdline("place no").unwrap();
    let unit = h.s.drafting_settings().snapunit;
    let on_grid = |v: f64, step: f64| (v / step - (v / step).round()).abs() < 1e-6;
    // Rests on its upper point, then goes across and along the paths from there.
    for step in 0..20 {
        h.s.move_cursor(Vec2::new(100.4, 105.3), f64::from(step) * 0.1, false);
    }
    for (i, to) in [(100.4, 105.3), (140.2, 105.35), (160.1, 105.2), (100.45, 150.2), (100.3, 170.1)].into_iter().enumerate() {
        let at = h.s.move_cursor(Vec2::new(to.0, to.1), 3.0 + i as f64 * 0.05, false).point;
        assert!(on_grid(at.x, unit.x) && on_grid(at.y, unit.y), "at {to:?} the symbol stands at {at:?}, off the grid of {unit:?}");
    }
    h.s.cancel();
    // Moved, copied and pasted from a point beside it, it goes from grid to grid.
    let page = h.first_page();
    let v = h.run("place", json!({"symbol": "no", "at": [200.0, 100.0]})).unwrap();
    let handles = h.rep_handles(page, id(&v, "device"));
    for tool in ["move", "grab", "copy", "pasteclip"] {
        h.run("copyclip", json!({"handles": handles})).unwrap();
        let from = if tool == "pasteclip" { h.s.clipboard.as_ref().unwrap().base } else { Vec2::new(200.7, 101.2) };
        h.s.set_selection(handles.iter().filter_map(|x| Handle::parse_hex(x)).collect());
        h.s.start(tool).unwrap();
        if tool != "pasteclip" {
            h.s.input(Input::Point(from)).unwrap();
        }
        for step in 0..20 {
            h.s.move_cursor(Vec2::new(100.4, 105.3), 10.0 + f64::from(step) * 0.1, false);
        }
        for (i, to) in [(100.4, 105.3), (140.2, 105.35), (100.45, 150.2)].into_iter().enumerate() {
            let c = h.s.move_cursor(Vec2::new(to.0, to.1), 13.0 + i as f64 * 0.05, false).point;
            let at = Vec2::new(200.0, 100.0) + (c - from);
            assert!(on_grid(at.x, unit.x) && on_grid(at.y, unit.y), "{tool} to {to:?} puts the symbol at {at:?}, off the grid of {unit:?}");
        }
        h.s.cancel();
    }
}
