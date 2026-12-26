//! The canvas's own commands on an ECAD page: each is recorded by the project or refused, and leaves the project consistent.
//! The session keeps no undo step of its own for a page; the project keeps the history. Also undo and redo mixed with plain
//! drawing, a command run inside another, and picking after edits.

use crate::common;
use common::small_project;
use common::{H, pts};
use ecad_canvas::Input;
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_model::{PageId, TxKind, WireId};
use serde_json::Value;
use serde_json::json;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A page holding a component (four converted lines and a terminal), a placed symbol, a wire and
/// a loose line, as in the command census.
fn fixture() -> H {
    let mut h = H::new(7);
    h.cmdline("line 0,0 40,0 40,20 0,20 c");
    let first = h.first_page();
    let lines = h.lines_on(first);
    h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap();
    h.run("addconnectionpoint", json!({"handle": lines[1].hex(), "at": [40, 10]})).unwrap();
    h.run("place", json!({"at": [100, 0]})).unwrap();
    h.run("wire", json!({"points": pts(&[(40.0, 10.0), (100.0, 10.0)])})).unwrap();
    h.cmdline("line 0,40 10,40 ");
    h
}

/// The harness checks (`H::check`), as a result rather than a panic, so a table can report every row.
fn consistent(h: &mut H) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| h.check()))
        .map_err(|p| p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}

/// Engine undo and redo steps on the active (owned) page: there must be none.
fn engine_steps(h: &H) -> usize {
    h.s.state().map(|st| st.undo.len() + st.redo.len()).unwrap_or(0)
}

#[test]
fn every_command_started_interactively_and_answered_with_enter_leaves_the_project_consistent() {
    // The census runs each command's JSON form; this starts each one as typed, accepts the
    // defaults with Enter twice and cancels, looking for any other path around the owner or an
    // engine undo step left on an ECAD page.
    const SKIP: &[&str] = &["close"];
    ecad_engine::install();
    let ours: Vec<&str> = ecad_engine::commands::specs().iter().map(|c| c.id).collect();
    let mut broken = Vec::new();
    for spec in ecad_canvas::command_specs().iter().filter(|c| !SKIP.contains(&c.id) && !ours.contains(&c.id)) {
        let mut h = fixture();
        let page = h.first_page();
        let all: Vec<_> = h.pv(|p, pg| pg.entities_of(p, page)).iter().map(|e| e.handle).collect();
        h.s.set_selection(all);
        let _ = h.s.start(spec.id);
        for _ in 0..2 {
            if h.s.running.is_some() {
                let _ = h.s.cmdline("");
            }
        }
        if h.s.running.is_some() {
            h.s.cancel();
        }
        if let Err(e) = consistent(&mut h) {
            broken.push(format!("{}: {}", spec.id, e.lines().next().unwrap_or_default()));
        } else if engine_steps(&h) > 0 {
            broken.push(format!("{}: left an undo step of its own", spec.id));
        }
    }
    assert!(broken.is_empty(), "{} commands broke the project:\n  {}", broken.len(), broken.join("\n  "));
}

fn active_page(h: &mut H) -> PageId {
    let uid = h.s.docs[h.s.active].uid;
    h.p(|p| p.page_of(uid).unwrap())
}

/// The page as drawn.
fn model(h: &mut H, page: PageId) -> ecad_canvas::doc::EntityStore {
    h.pv(|p, pg| pg.drawing_of(p, page).unwrap().model.clone())
}

/// The small project plus a plain line from (50, 30) to (80, 30) and its handle.
fn fixture_seams(seed: u64) -> (H, Handle, WireId) {
    let (mut h, _, _, w) = small_project(seed);
    let page = h.first_page();
    h.run("line", json!({"points": pts(&[(50.0, 30.0), (80.0, 30.0)])})).unwrap();
    let plain = h.lines_on(page).into_iter().last().unwrap();
    (h, plain, w)
}

#[test]
fn a_copied_page_pasted_beside_itself_is_recorded_or_refused() {
    let mut h = fixture();
    let page = h.first_page();
    let all: Vec<_> = h.pv(|p, pg| pg.entities_of(p, page)).iter().map(|e| e.handle.hex()).collect();
    h.s.execute("copybase", &json!({"handles": all, "base": [0, 0]})).unwrap();
    let _ = h.s.execute("pasteclip", &json!({"at": [200, 200]}));
    assert_eq!(engine_steps(&h), 0, "PASTECLIP left an undo step of its own on a page");
    consistent(&mut h).unwrap();
}

/// What stands where a command is expected and is none (a routine in brackets, a command of another program) says so and
/// changes nothing, at the command line and at a prompt.
#[test]
fn words_that_are_no_command_change_nothing() {
    for line in ["(command \"line\" \"0,90\" \"9,90\" \"\")", "bedit", "line (list 0 90) "] {
        let mut h = fixture();
        let (doc, head, said) = (h.doc(), h.head(), h.s.log.len());
        let r = h.s.cmdline(line);
        h.s.cancel();
        assert!(r.is_err() || h.s.log.len() > said, "{line}: nothing was said");
        assert!(h.doc() == doc && h.head() == head, "{line}: the project changed");
        consistent(&mut h).unwrap();
    }
}

struct Probe {
    name: &'static str,
    cmd: &'static str,
    params: fn(&mut H, Handle, WireId) -> Value,
}

fn symbol_handle(h: &mut H) -> String {
    let doc = h.doc();
    let item = doc.items().iter().find(|(_, i)| matches!(i.kind, ecad_model::ItemKind::Symbol(_))).map(|(id, _)| *id).expect("a placed symbol");
    let page = h.first_page();
    h.handle_of(page, item).hex()
}

fn wire_handle(h: &mut H, w: WireId) -> String {
    let page = h.first_page();
    h.route_handle(page, w).hex()
}

fn component_line(h: &mut H) -> String {
    let c1 = *h.doc().devices().keys().next().unwrap();
    let page = h.first_page();
    h.rep_handles(page, c1)[0].clone()
}

/// Every text-like entity on the first page (device tags, reference texts, title block).
fn texts(h: &mut H) -> Vec<String> {
    let page = h.first_page();
    h.pv(|p, pg| pg.entities_of(p, page)).iter().filter(|e| matches!(e.kind, EntityKind::Text(_))).map(|e| e.handle.hex()).collect()
}

#[derive(Debug)]
#[allow(dead_code)]
struct OutcomeSeams {
    name: &'static str,
    result: Result<String, String>,
    appended: u64,
    problem: Option<String>,
}

fn probes() -> Vec<Probe> {
    vec![
        Probe { name: "FIND and replace letters", cmd: "find", params: |_, _, _| json!({"find": "K", "replace": "Z"}) },
        Probe { name: "FIND and replace digits", cmd: "find", params: |_, _, _| json!({"find": "1", "replace": "9"}) },
        Probe {
            name: "TEXTEDIT of a text of the page",
            cmd: "textedit",
            params: |h, _, _| json!({"handle": texts(h).first().cloned().unwrap_or_default(), "text": "EDITED"}),
        },
        Probe { name: "EXTEND a wire", cmd: "extend", params: |h, _, w| json!({"handle": wire_handle(h, w), "pick": [42, 10]}) },
        Probe { name: "EXPLODE a symbol", cmd: "explode", params: |h, _, _| json!({"handles": [symbol_handle(h)]}) },
        Probe { name: "BREAK a line of a device", cmd: "breakatpoint", params: |h, _, _| json!({"handle": component_line(h), "at": [5, 0]}) },
        Probe {
            name: "MATCHPROP from a plain line to a wire",
            cmd: "matchprop",
            params: |h, plain, w| json!({"source": plain.hex(), "handles": [wire_handle(h, w)]}),
        },
        Probe { name: "a grip of a symbol", cmd: "grip.stretch", params: |h, _, _| json!({"handle": symbol_handle(h), "index": 0, "to": [150, 60]}) },
        Probe { name: "a grip of a wire", cmd: "grip.stretch", params: |h, _, w| json!({"handle": wire_handle(h, w), "index": 0, "to": [45, 50]}) },
        Probe {
            name: "a grip of a wire taken away",
            cmd: "grip.option",
            params: |h, _, w| json!({"handle": wire_handle(h, w), "index": 0, "option": "removeVertex"}),
        },
        Probe {
            name: "a grip of a plain line",
            cmd: "grip.stretch",
            params: |_, plain, _| json!({"handle": plain.hex(), "index": 0, "to": [90, 40], "copy": true}),
        },
    ]
}

/// Run one probe on a fresh project: either refused with nothing changed, or recorded with the
/// project consistent, at most one transaction, no engine undo step, and one UNDO taking
/// the project back.
fn run_probe(seed: u64, p: &Probe) -> OutcomeSeams {
    let (mut h, plain, w) = fixture_seams(seed);
    let page = h.first_page();
    let doc = h.doc();
    let head = h.head();
    let drawing = model(&mut h, page);
    let params = (p.params)(&mut h, plain, w);
    let r = h.s.execute(p.cmd, &params).map(|v| v.to_string()).map_err(|e| e.to_string());
    if h.s.running.is_some() {
        h.s.cancel();
    }
    let appended = h.head() - head;
    let mut problem = None;
    let consistent = catch_unwind(AssertUnwindSafe(|| h.check()))
        .map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
    if let Err(e) = consistent {
        problem = Some(format!("inconsistent: {e}"));
    } else if appended > 1 {
        problem = Some(format!("{appended} transactions"));
    } else if !h.s.state().unwrap().undo.is_empty() {
        problem = Some("engine undo step on an owned page".into());
    } else if r.is_err() || appended == 0 {
        if h.doc() != doc {
            problem = Some("document changed without a transaction".into());
        } else if model(&mut h, page) != drawing {
            problem = Some("drawing changed but nothing was recorded (silent)".into());
        }
    } else {
        h.s.cmdline("u").unwrap();
        if h.doc() != doc {
            problem = Some("UNDO does not bring the document back".into());
        } else if catch_unwind(AssertUnwindSafe(|| h.check())).is_err() {
            problem = Some("inconsistent after UNDO".into());
        }
    }
    OutcomeSeams { name: p.name, result: r, appended, problem }
}

/// A command on what the page draws for the project is refused with nothing changed, or recorded so that the drawing shows
/// the document and UNDO takes it back. Never a silent change of the drawing alone.
#[test]
fn editing_commands_on_a_page_are_recorded_or_refused() {
    let outcomes: Vec<OutcomeSeams> = probes().iter().enumerate().map(|(i, p)| run_probe(2300 + i as u64, p)).collect();
    let report: String = outcomes.iter().map(|o| format!("  {o:?}\n")).collect();
    println!("{report}");
    let bad: Vec<&OutcomeSeams> = outcomes.iter().filter(|o| o.problem.is_some()).collect();
    assert!(bad.is_empty(), "{} command(s) left an ECAD page wrong:\n{}", bad.len(), bad.iter().map(|o| format!("  {o:?}\n")).collect::<String>());
}

/// Undo and redo on an ECAD page, mixed with plain drawing, typed `U`, `UNDO n`, `REDO`, `MREDO n`: each step returns exactly
/// the document after the matching earlier edit, and the session keeps no undo history of its own.
#[test]
fn undo_and_redo_on_an_ecad_page_mixed_with_plain_drawing_walk_the_ledger() {
    let (mut h, _, w) = fixture_seams(2350);
    let page = h.first_page();
    let mut trail = vec![h.doc()];
    let edits: [(&str, Value); 5] = [
        ("line", json!({"points": pts(&[(0.0, 60.0), (30.0, 60.0)])})),
        ("place", json!({"at": [160, 0]})),
        ("circle", json!({"center": [120, 60], "radius": 5})),
        ("wire", json!({"points": pts(&[(0.0, 80.0), (30.0, 80.0)])})),
        ("move", json!({"handles": [], "from": [0, 0], "to": [0, 0]})),
    ];
    for (cmd, params) in edits.iter().take(4) {
        h.run(cmd, params.clone()).unwrap();
        trail.push(h.doc());
    }
    // Move the plain line drawn first, by handle.
    let first = h
        .lines_on(page)
        .into_iter()
        .find(|l| h.s.doc().unwrap().entity(*l).is_some_and(|e| matches!(&e.kind, EntityKind::Line(x) if x.a.y == 60.0 && x.b.y == 60.0)));
    h.run("move", json!({"handles": [first.unwrap().hex()], "from": [0, 0], "to": [0, 5]})).unwrap();
    trail.push(h.doc());
    let _ = &edits[4];
    let n = trail.len() - 1;
    // U one at a time down to the start, REDO back up.
    for i in (0..n).rev() {
        h.cmdline("u");
        assert_eq!(h.doc(), trail[i], "U to step {i}");
        assert!(h.s.state().unwrap().undo.is_empty());
    }
    for (i, t) in trail.iter().enumerate().skip(1) {
        h.cmdline("redo");
        assert_eq!(&h.doc(), t, "REDO to step {i}");
    }
    // UNDO 3, then MREDO 2, then UNDO 1.
    h.s.cmdline("undo 3").unwrap();
    h.check();
    assert_eq!(h.doc(), trail[n - 3], "UNDO 3");
    h.s.cmdline("mredo 2").unwrap();
    h.check();
    assert_eq!(h.doc(), trail[n - 1], "MREDO 2");
    h.cmdline("undo 1");
    assert_eq!(h.doc(), trail[n - 2], "UNDO 1");
    // A new edit after undo drops the redo branch.
    h.run("line", json!({"points": pts(&[(200.0, 0.0), (210.0, 0.0)])})).unwrap();
    let after = h.doc();
    h.cmdline("redo");
    assert_eq!(h.doc(), after, "nothing to redo after a new edit");
    h.cmdline("u");
    assert_eq!(h.doc(), trail[n - 2]);
    assert!(h.doc().wires().contains_key(&w));
    h.check();
}

/// The same with a plain drawing open beside the project: undo there uses the session's own
/// stack, and does not reach into the ECAD page, nor the other way round.
#[test]
fn undo_in_a_plain_drawing_and_on_an_ecad_page_stay_apart() {
    let (mut h, _, _) = fixture_seams(2351);
    let page = h.first_page();
    let doc = h.doc();
    h.s.new_drawing();
    let plain_uid = h.s.docs[h.s.active].uid;
    assert!(h.p(|p| p.page_of(plain_uid)).is_none(), "the new drawing is not a page");
    h.s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
    h.s.execute("line", &json!({"points": [[0, 5], [10, 5]]})).unwrap();
    assert_eq!(h.s.state().unwrap().undo.len(), 2, "a plain drawing keeps its own undo");
    h.s.cmdline("u").unwrap();
    assert_eq!(h.s.state().unwrap().undo.len(), 1);
    assert_eq!(h.doc(), doc, "undo in the plain drawing leaves the project alone");
    // Back on the page: undo takes back the page's last edit (the plain line), not the drawing's.
    h.activate(page);
    assert_eq!(active_page(&mut h), page);
    let head = h.head();
    h.cmdline("u");
    assert_eq!(h.head(), head + 1);
    assert!(matches!(h.p(|p| p.ledger.log().last().map(|t| t.kind)), Some(TxKind::Undo { .. })));
    let other = h.s.docs.iter().find(|d| d.uid == plain_uid).unwrap();
    assert_eq!(other.undo.len(), 1, "the page's undo does not touch the plain drawing's stack");
    h.cmdline("redo");
    assert_eq!(h.doc(), doc);
}

/// A `'zoom` or `'pan` (left with Enter) typed while Wire
/// or Place prompts belongs to that command: the command goes on, commits one transaction, the engine
/// pushes no undo step, and the view change records nothing.
#[test]
fn transparent_zoom_and_pan_inside_wire_and_place_leave_one_transaction() {
    for (tool, transparent) in [("wire", "'zoom"), ("wire", "'pan"), ("place", "'zoom")] {
        let (mut h, _, _) = fixture_seams(2360);
        let head = h.head();
        let lines = h.doc().routes().len();
        let devices = h.doc().devices().len();
        h.s.start(tool).unwrap();
        if tool == "wire" {
            h.s.cmdline("0,100").unwrap();
        }
        let r = h.s.cmdline(transparent);
        assert!(r.is_ok(), "{tool} {transparent}: {r:?}");
        // Answer the transparent command's prompt: extents for ZOOM, Enter to leave realtime PAN,
        // two points for -PAN.
        match transparent {
            "'zoom" => h.s.cmdline("e").unwrap(),
            "'pan" => h.s.input(Input::Enter).unwrap(),
            _ => {}
        }
        assert_eq!(h.head(), head, "{tool} {transparent}: nothing recorded mid-command");
        assert!(h.s.running.is_some(), "{tool} {transparent}: {tool} still running; log {:?}", h.s.log.iter().rev().take(4).collect::<Vec<_>>());
        match tool {
            "wire" => {
                h.s.cmdline("40,100").unwrap();
                h.s.input(Input::Enter).unwrap();
            }
            _ => h.s.cmdline("160,60").unwrap(),
        }
        if h.s.running.is_some() {
            h.s.cancel();
        }
        assert_eq!(h.head(), head + 1, "{tool} {transparent}: one transaction");
        let d = h.doc();
        match tool {
            // A line to nowhere is a route without a wire.
            "wire" => assert_eq!(d.routes().len(), lines + 1, "{tool} {transparent}"),
            _ => assert_eq!(d.devices().len(), devices + 1, "{tool} {transparent}"),
        }
        assert!(h.s.state().unwrap().undo.is_empty());
        h.check();
        h.cmdline("u");
        assert_eq!(h.doc().routes().len(), lines);
        assert_eq!(h.doc().devices().len(), devices);
    }
}

/// Picking on an ECAD page after a run of edits, undos and redos: the wire, the symbol and the plain line are found where they are drawn, and the
/// connection point is offered as an endpoint snap.
#[test]
fn picking_and_snapping_on_an_ecad_page_after_edits_find_what_is_drawn() {
    let (mut h, plain, w) = fixture_seams(2380);
    let page = h.first_page();
    let ap = 1.0;
    for round in 0..12 {
        // Edits that remove and insert entities in the page drawing.
        h.run("line", json!({"points": pts(&[(10.0 * f64::from(round), 70.0), (10.0 * f64::from(round) + 5.0, 75.0)])})).unwrap();
        h.run("wire", json!({"points": pts(&[(10.0 * f64::from(round), 90.0), (10.0 * f64::from(round) + 5.0, 90.0)])})).unwrap();
        if round % 3 == 0 {
            h.cmdline("u");
        }
        if round % 4 == 0 {
            h.cmdline("redo");
        }
        let wire = h.route_handle(page, w);
        let (a, b) = h.route_ends(page, w);
        let mid = Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let got = h.s.pick_object(mid, ap).unwrap();
        assert_eq!(got, Some(wire), "round {round}: the wire is picked at its middle");
        let got = h.s.pick_object(Vec2::new(65.0, 30.0), ap).unwrap();
        assert_eq!(got, Some(plain), "round {round}: the plain line");
        assert!(h.s.pick_candidates(mid).contains(&wire), "round {round}: hover candidates hold the wire");
        // Endpoint snap at the component's connection point (40, 10).
        let d = h.s.doc().unwrap().clone();
        let hit = ecad_canvas::snap::osnap(
            &d,
            &ecad_canvas::snap::Look { cursor: Vec2::new(40.3, 10.2), aperture: ap, osmode: 1, base: None, deferred: false },
        );
        let hit = hit.map(|s| s.point);
        assert!(hit.is_some_and(|p| (p.x - 40.0).abs() < 1e-9 && (p.y - 10.0).abs() < 1e-9), "round {round}: endpoint snap {hit:?}");
        // Every pick result is a mapped handle of the page.
        for x in [mid, Vec2::new(65.0, 30.0), Vec2::new(20.0, 0.0), Vec2::new(100.0, 5.0)] {
            if let Some(found) = h.s.pick_object(x, ap).unwrap() {
                assert!(h.mapped(page, found).is_some(), "round {round}: picked {found:?} at {x:?} is not on the page");
            }
        }
    }
    h.check();
}

/// OOPS edge cases: OOPS twice brings nothing back the second time and records nothing; the Delete
/// key (ERASE of the selection) counts as an erase; a plain erase followed by an erase of a wire leaves
/// OOPS refused (the stash now holds the wire), never the plain line back in the wire's place; and
/// after any of them the project stays consistent.
#[test]
fn oops_twice_after_the_delete_key_and_after_a_later_erase_of_a_wire() {
    // OOPS twice.
    let (mut h, plain, _) = fixture_seams(2390);
    let page = h.first_page();
    h.run("erase", json!({"handles": [plain.hex()]})).unwrap();
    h.run("oops", json!({})).unwrap();
    let head = h.head();
    let doc = h.doc();
    let r = h.run("oops", json!({}));
    assert_eq!(h.head(), head, "a second OOPS records nothing: {r:?}");
    assert_eq!(h.doc(), doc);
    assert!(h.mapped(page, plain).is_some());
    h.check();

    // The Delete key, then OOPS.
    let (mut h, plain, _) = fixture_seams(2391);
    let page = h.first_page();
    h.s.set_selection(vec![plain]);
    h.s.execute("erase", &json!({})).unwrap();
    h.check();
    assert!(h.mapped(page, plain).is_none(), "Delete removed the line");
    let head = h.head();
    h.run("oops", json!({})).unwrap();
    assert_eq!(h.head(), head + 1, "OOPS after the Delete key brings the line back");
    assert!(h.mapped(page, plain).is_some());

    // A plain erase, then a wire erased: OOPS must not bring the wire back as a loose line.
    let (mut h, plain, w) = fixture_seams(2392);
    let page = h.first_page();
    h.run("erase", json!({"handles": [plain.hex()]})).unwrap();
    let wire = h.route_handle(page, w);
    h.s.set_selection(vec![wire]);
    h.s.execute("erase", &json!({})).unwrap();
    h.check();
    let head = h.head();
    let doc = h.doc();
    let r = h.run("oops", json!({}));
    assert!(r.as_ref().is_err_and(|e| e.contains("use UNDO")), "OOPS after a wire's erase: {r:?}");
    assert_eq!((h.head(), h.doc()), (head, doc));
    h.check();
}

#[test]
fn a_note_of_several_lines_is_kept_as_one_text_and_goes_with_one_undo() {
    let mut h = fixture();
    let before = h.s.doc().unwrap().model.len();
    h.cmdline("note 10,60 2.5 0");
    for line in ["first line", "second line", ""] {
        h.cmdline(line);
    }
    let words = |h: &H| -> Vec<String> {
        let texts = h.s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.value.clone()) } else { None });
        texts.filter(|t| t.contains('\n')).collect()
    };
    assert_eq!(words(&h), ["first line\nsecond line"]);
    consistent(&mut h).unwrap();
    h.run("u", json!({})).unwrap();
    assert_eq!(h.s.doc().unwrap().model.len(), before);
}

#[test]
fn a_fill_is_refused_on_a_page_and_changes_nothing() {
    let mut h = fixture();
    h.run("circle", json!({"center": [50, 80], "radius": 5})).unwrap();
    let circle = h.s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Circle(_))).unwrap().handle;
    let refused = h.run("fill", json!({"handles": [circle.hex()], "fill": "solid"})).unwrap_err();
    assert!(refused.to_string().contains("Fills can't be kept"), "{refused}");
    assert!(h.s.doc().unwrap().model.iter().all(|e| e.kind.fill().is_none()));
    consistent(&mut h).unwrap();
}

/// Mirror by direction swaps the two sides of a coil, its terminal and their wire where they stand: the wire stays on both
/// connection points, a text still reads from the left, the points stay on the symbols' grid, and a second one puts it back.
#[test]
fn mirror_by_direction_keeps_the_wire_joined_and_the_text_readable() {
    for direction in ["top_bottom", "left_right"] {
        let mut h = H::new(8);
        let page = h.first_page();
        let coil: ecad_model::DeviceId = common::id(&h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap(), "device");
        let ends = |h: &mut H| {
            let doc = h.doc();
            let mut at: Vec<(String, ecad_model::Pt)> = ecad_model::connectivity::derive::connection_point_positions(&doc, page)
                .into_iter()
                .filter_map(|(t, _, p)| {
                    doc.connection_points_of(coil)
                        .find(|(x, _)| *x == t)
                        .map(|(_, x)| (x.label.as_ref().map(|l| l.to_string()).unwrap_or_default(), p))
                })
                .collect();
            at.sort_by(|a, b| a.0.cmp(&b.0));
            at
        };
        let a1 = ends(&mut h)[0].1;
        h.run("place", json!({"symbol": "terminal_block", "at": [a1.x + 60.0, a1.y]})).unwrap();
        let w: WireId = common::id(&h.run("wire", json!({"points": pts(&[(a1.x, a1.y), (a1.x + 60.0, a1.y)])})).unwrap(), "wire");
        h.run("text", json!({"at": [100, 130], "height": 5, "text": "Pump"})).unwrap();
        let drawn = |h: &mut H| h.pv(|p, pg| pg.entities_of(p, page));
        let handles: Vec<String> = drawn(&mut h).iter().map(|e| e.handle.hex()).collect();
        let (before, was, steps) = (h.doc(), ends(&mut h), h.head());

        let mirror = json!({"handles": handles, "direction": direction, "erase": true});
        h.run("mirror", mirror.clone()).unwrap();
        assert_eq!(h.head(), steps + 1, "{direction}: one step");
        h.check();
        let now = ends(&mut h);
        assert_ne!(now, was, "{direction}");
        let (from, to) = h.route_ends(page, w);
        assert!([from, to].iter().any(|p| p.x == now[0].1.x && p.y == now[0].1.y), "{direction}: the wire is on A1: {from:?} {to:?} {now:?}");
        if direction == "top_bottom" {
            assert_eq!((now[0].1.y > now[1].1.y, now[0].1.x), (was[0].1.y < was[1].1.y, was[0].1.x), "A1 and A2 changed places");
        }
        let off = |v: f64| (v / 5.0 - (v / 5.0).round()).abs();
        assert!(now.iter().all(|(_, p)| off(p.x) < 1e-6 && off(p.y) < 1e-6), "{direction}: {now:?} on the symbols' grid, as before: {was:?}");
        let texts = drawn(&mut h);
        let text = texts.iter().find_map(|e| match &e.kind {
            EntityKind::Text(t) if t.value == "Pump" => Some(t),
            _ => None,
        });
        let text = text.expect("the text");
        assert!(text.rotation.sin().abs() < 1e-9 && text.rotation.cos() > 0.0 && !text.backwards && !text.upside_down, "{direction}: {text:?}");

        h.run("undo", json!({})).map(drop).unwrap_or_else(|_| h.cmdline("u"));
        assert!(h.doc() == before, "{direction}: undo");
        assert!(h.run("mirror", json!({"handles": handles, "direction": "sideways"})).is_err());
    }
}
