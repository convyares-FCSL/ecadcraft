//! Headless in the app: the demo project's labels,
//! the Checks tab with its go-to, a T not joined fixed by **Join**, and labels at
//! 0, 90, 45 and 135°. Screenshots are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu
//! adapter exists; they are never committed.

use crate::common::ById;
use std::path::PathBuf;
use std::sync::Arc;

use ecad_app::checks::panel;
use ecad_electrical::checks::Kind;
use ecad_model::PageId;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, screen, shot};
use crate::common::pointer_to;

type H = Harness<'static, ecad_app::shell::app::App>;

fn out() -> Option<PathBuf> {
    let dir = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn save(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = out()
        && shot(h, deltas, &dir.join(name)).is_none()
    {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

/// The demo project (`cargo xtask demo`), written to `dir`: a copy of the one [`built_demo`] makes.
pub(crate) fn demo_file(dir: &std::path::Path) -> String {
    let path = dir.join("demo.ecadproj").to_string_lossy().into_owned();
    // A folder that already holds a demo (a test that builds it twice in one folder) keeps that project's
    // journal: it would be refused on open with a notice that blocks every click and key.
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("demo.ecadproj") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    ecad_engine::install();
    std::fs::write(&path, demo_bytes()).unwrap();
    path
}

/// The demo's file, built once. Hundreds of tests start from it, and building it is most of what such a test
/// costs. The tests of one process share it in memory; those that run in a process each (nextest) share it
/// on disk, under the name of this very test program, so that a program built anew never reads an old one.
fn demo_bytes() -> &'static [u8] {
    static DEMO: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    DEMO.get_or_init(|| {
        let program = std::env::current_exe().and_then(|p| p.metadata()).unwrap();
        let built = program.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let shared = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("demo-{built}-{}.ecadproj", program.len()));
        if let Ok(bytes) = std::fs::read(&shared) {
            return bytes;
        }
        // On a thread of its own: the language a test has set does not reach it.
        let tmp = tempfile::Builder::new().prefix("ecad-demo-built-").tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let dir = tmp.path().to_path_buf();
        let path = std::thread::spawn(move || built_demo(&dir)).join().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        // Moved into place whole: another process sees all of it or none.
        let _ = std::fs::rename(&path, &shared);
        bytes
    })
}

/// The checked-in command list run through the app's own command path, recorded as the agent `ecad-demo`
/// like the MCP build does: a project of its own, with other ids than [`demo_file`]'s.
pub(crate) fn built_demo(dir: &std::path::Path) -> String {
    use serde_json::{Map, Value, json};
    const COMMANDS: &str = include_str!("../../../../../examples/demo/commands.jsonl");
    let path = dir.join("demo.ecadproj").to_string_lossy().into_owned();
    ecad_engine::install();
    let mut t = ecad_app::shell::app::App::new(None).unwrap();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.caller.author = ecad_model::Author::Agent("ecad-demo".into())).unwrap();
    let page1 = p.read(&mut t.cad.session, |p, _| p.ledger.document().page_order().first().map(|x| x.hex())).unwrap().unwrap();
    let mut vars: Map<String, Value> = Map::new();
    vars.insert("page1".into(), Value::String(page1));
    fn lookup(s: &str, vars: &Map<String, Value>) -> Value {
        let mut parts = s.trim_start_matches('$').split('.');
        let name = parts.next().unwrap_or_default();
        let mut v = vars.get(name).unwrap_or_else(|| panic!("unknown {s}"));
        if name != "page1" {
            for part in parts {
                v = match part.parse::<usize>() {
                    Ok(i) => v.get(i),
                    Err(_) => v.get(part),
                }
                .unwrap_or_else(|| panic!("{s}: no `{part}`"));
            }
        }
        v.clone()
    }
    fn substitute(v: Value, vars: &Map<String, Value>) -> Value {
        match v {
            Value::String(s) if s.starts_with('$') => lookup(&s, vars),
            Value::Array(a) => Value::Array(a.into_iter().map(|x| substitute(x, vars)).collect()),
            Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, substitute(x, vars))).collect()),
            other => other,
        }
    }
    for (n, line) in COMMANDS.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let step: Value = serde_json::from_str(line).unwrap();
        let command = step["command"].as_str().unwrap();
        let params = substitute(step.get("params").cloned().unwrap_or(json!({})), &vars);
        let reply = t.cad.run(command, params).unwrap_or_else(|e| panic!("line {}: {command}: {e}", n + 1));
        if let Some(name) = step.get("as").and_then(Value::as_str) {
            vars.insert(name.to_string(), reply);
        }
    }
    t.save_as(&path).unwrap();
    path
}

#[test]
fn the_demo_opens_without_a_notice_where_an_earlier_demo_was_built() {
    let tmp = tempfile::Builder::new().prefix("ecad-demo-again-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    // An earlier run that ended with its demo open and edited leaves that project's journal beside it.
    let earlier = demo_file(&dir);
    let mut t = ecad_app::shell::app::App::new(None).unwrap();
    t.close_project();
    t.open_project(&earlier).unwrap();
    t.cad.run("projectprops", serde_json::json!({ "location": "+CP2" })).unwrap();
    drop(t);
    assert!(std::path::Path::new(&format!("{earlier}.journal")).exists(), "the earlier run's journal stays");
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().notice(), None, "a notice would block every click and key in the tests that use the demo");
}

fn page(h: &mut H, n: usize) -> PageId {
    doc(h).page_order()[n]
}

fn show(h: &mut H, p: PageId) {
    h.state_mut().show_page(p).unwrap();
    h.run_steps(2);
    ok(h, "zoom e");
    h.run_steps(3);
}

/// Show the box (x0, y0)-(x1, y1) in the part of the window the panels leave visible (about
/// 520 px wide, its centre 70 px right of the window's).
fn view(h: &mut H, x0: f64, y0: f64, x1: f64, y1: f64) {
    let height = (y1 - y0).max((x1 - x0) * 800.0 / 520.0);
    let per_px = height / 800.0;
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let centre = ecad_canvas::geom::Vec2::new((x0 + x1) / 2.0 - 70.0 * per_px, (y0 + y1) / 2.0);
        let _ = st.set_view(ecad_canvas::View { center: centre, height });
    }
    h.run_steps(3);
}

fn click(h: &mut H, label: &str) {
    // The panels' tabs are reached through the strip and the inspector.
    crate::pages::project_panel::click(h, label);
}

#[test]
fn the_demo_labels_and_the_checks_tab_go_to_a_row() {
    let tmp = tempfile::Builder::new().prefix("ecad-022-ui-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);

    // Pages 2 and 1: every net labelled.
    let (p1, p2, p3, p4) = (page(&mut h, 0), page(&mut h, 1), page(&mut h, 2), page(&mut h, 3));
    show(&mut h, p2);
    let labels = h.state().cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer == ecad_electrical::wires::LABEL_LAYER).count();
    let d = doc(&mut h);
    let nets: std::collections::BTreeSet<_> = d
        .representations_on(p2)
        .filter_map(|(_, r)| match r.subject {
            // A cable core shows no label while cores are not numbered (the demo's): its net is labelled where it runs on.
            ecad_model::Subject::Route(x) => ecad_electrical::wires::routes::wire_of_route(&d, x)
                .filter(|c| !ecad_model::connectivity::wiring::is_core(&d, *c))
                .and_then(|c| d.connectivity().net_of_conductor(c)),
            _ => None,
        })
        .collect();
    assert!(nets.len() > 1 && labels >= nets.len(), "{labels} labels for {} nets on page 2", nets.len());
    // The circuit, not the whole sheet: labels are small.
    view(&mut h, 190.0, 70.0, 310.0, 285.0);
    save(&h, &deltas, "022-demo-page2.png");
    show(&mut h, p1);
    view(&mut h, 20.0, 70.0, 390.0, 275.0);
    save(&h, &deltas, "022-demo-page1.png");

    // The hover lens on the wire under the coil (page 3) names its net.
    show(&mut h, p3);
    view(&mut h, 10.0, 90.0, 345.0, 288.0);
    let at = {
        // On the lamp's line to 0 V, in the middle of its longest run.
        let d = doc(&mut h);
        let lamp = d.components_tagged("-H01")[0];
        let (x2, _) = d.connection_points_of(lamp).find(|(_, p)| p.label.as_deref() == Some("X2")).unwrap();
        let x2 = ecad_model::connectivity::derive::connection_point_position(&d, p3, x2).unwrap();
        let line = d.routes().values().find(|r| r.page == p3 && r.points.iter().any(|p| p.dist(x2) < 1e-6)).unwrap();
        let run = line.points.windows(2).max_by(|a, b| a[0].dist(a[1]).total_cmp(&b[0].dist(b[1]))).unwrap();
        screen(&h, (run[0].x + run[1].x) / 2.0, (run[0].y + run[1].y) / 2.0)
    };
    pointer_to(&mut h, at);
    h.run_steps(3);
    let lines = h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>()).unwrap_or_default();
    assert!(lines.iter().any(|l| l.starts_with("Net 0V-01")), "{lines:?}");
    assert!(lines.iter().any(|l| l == "Wire number 0V-01"), "{lines:?}");
    // What the lens lists for that wire, word for word.
    for want in [
        // The lamp's line ends on the coil's (a T, no junction device).
        "End B: connection point X2 of -H01",
        "Potential 0V (reference)",
        "Size 0.5 (from 0V) \u{b7} Colour BU (from 0V)",
        // Continuations are named points, so twelve points take eleven wires, page to page.
        "Net 0V-01 \u{b7} 11 wires \u{b7} -B01:3, -G01:-, -H01:X2, -H02:X2, -H11:X2, -K01:A2 +6",
    ] {
        assert!(lines.iter().any(|l| l == want), "{want} missing from {lines:?}");
    }
    save(&h, &deltas, "022-hover-wire.png");

    // The same wire selected: the Properties palette's ECAD · WIRE section
    // shows its number, potential, label values and the Net block.
    let wire = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let w = doc
                .wires()
                .iter()
                .find(|(c, _)| {
                    ecad_model::connectivity::wiring::label(doc, **c).is_some_and(|l| l.text.starts_with("0V-01"))
                        && ecad_model::connectivity::derive::route_on_page(doc, **c, p3).is_some()
                })
                .map(|(c, _)| *c)
                .unwrap();
            let (item, _) = ecad_model::connectivity::derive::route_on_page(doc, w, p3).unwrap();
            p.pages[&p3].map.item(item).unwrap()
        })
        .unwrap()
    };
    h.state_mut().cad.session.set_selection(vec![wire]);
    h.run_steps(4);
    let rows: Vec<(String, String)> =
        h.state().props.lock().unwrap().view.sections.iter().flat_map(|s| s.rows.iter().map(|r| (r.label.clone(), r.value.clone()))).collect();
    assert!(rows.iter().any(|(l, v)| l == "Wire number" && v == "0V-01"), "{rows:?}");
    assert!(rows.iter().any(|(l, v)| l == "Potential" && v == "0V (reference)"), "{rows:?}");
    save(&h, &deltas, "022-props-wire.png");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);

    // The Checks tab: -B01 with no part, a click goes to page 4, centres it, selects the sensor, rings it.
    // Tall enough for its row, below the project's others.
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    h.run_steps(3);
    click(&mut h, panel::CHECKS_TAB);
    // The project's checks are the Checks screen.
    assert!(h.state().checks_shown());
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(3);
    let rows = h.state().panel.checks.rows().to_vec();
    // The required fields the demo leaves blank (seventeen
    // count rows: parts without a maker, part number, quantity or unit, devices without a function or a description,
    // wires without a size or colours, -W01 without a run length, a maker, a part number or an end location, its
    // cable type without a maker or part number, strips without a terminal maker or part number, locations
    // and functions without a description), -K01's function row (it is
    // =PUMP, which no page or box says),
    // -W01's rating rows (its cable type makes it rated: no rating table chosen, the project rows, and no volt drop for
    // want of a length). -W01 continues on page 4: no orphan reference, no loose
    // lines, no open core, every core landed at both ends. Every device has a rating, so there is no `no-rating` row. Two
    // power rows: the supply's own input has no current typed, so its breaker -Q02 is not checked against its capacity and one load
    // has no current data. Eleven `no-part` rows: the demo
    // buys parts for its supply, motor,
    // starter and PLC only, so -B01 and its plug, -F11, -H01, -H02, -Q03, -S01 and -S02 have none (and no BOM row), nor do
    // +CP1's enclosure, upper rail and trunking. -W01's ends list no gland: a standard size has no diameters to choose it by.
    assert_eq!(rows.len(), 34, "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.check.kind.name().starts_with("power-")).count(), 2, "{rows:?}");
    // Their fixes: Show in Power on the source, Open potentials on the potential.
    assert!(
        rows.iter().any(|r| r.check.kind == Kind::PowerLoadMissing
            && r.check.which().starts_with("-Q02")
            && matches!(r.check.fix, Some(ecad_electrical::checks::Fix::ShowPower(_)))),
        "{rows:?}"
    );
    // The project says what comes in, so no line lacks its supply; without that each of the three does.
    let unfed = |rows: &[panel::Row]| {
        rows.iter().filter(|r| r.check.kind == Kind::PowerNoSupply && r.check.fix == Some(ecad_electrical::checks::Fix::OpenPotentials)).count()
    };
    assert_eq!(unfed(&rows), 0, "{rows:?}");
    crate::wires::volt_drop::no_incoming(&mut h);
    h.run_steps(3);
    assert_eq!(unfed(h.state().panel.checks.rows()), 3);
    ok(&mut h, "u");
    ok(&mut h, "u");
    h.run_steps(3);
    assert_eq!(rows.iter().filter(|r| r.check.kind == Kind::NoRating).count(), 0, "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.check.kind == Kind::CoreOneEnd).count(), 0, "{rows:?}");
    // No gland is chosen for -W01, and nothing is said of it; it is rated, and no rating table is chosen yet.
    assert_eq!(rows.iter().filter(|r| r.check.kind == Kind::NoGland).count(), 0, "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.check.kind == Kind::RatingNoTable).count(), 1, "{rows:?}");
    assert!(rows.iter().any(|r| r.check.kind == Kind::FunctionUnused), "{rows:?}");
    let blank = |end: &str| rows.iter().any(|r| r.check.kind == Kind::RequiredBlank && r.check.which().ends_with(end));
    assert!(blank("no Function"), "{rows:?}");
    assert!(rows.iter().all(|r| r.check.kind != Kind::CoreOpen), "{rows:?}");
    assert!(blank("no Manufacturer Part No"), "{rows:?}");
    let pin = rows.iter().find(|r| r.check.kind == Kind::NoPart && r.check.which() == "-B01").unwrap().clone();
    assert_eq!(pin.locator, "4/B6");
    // It is one of several notes of its kind: their row is opened first.
    super::notes::open_notes_of(&mut h, &pin);
    click(&mut h, &panel::row_label(&pin));
    assert_eq!(h.state().panel.active, Some(p4));
    assert!(!h.state().cad.session.selection().is_empty(), "the sensor is selected");
    let ring = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.display.goto_ring).unwrap()
    };
    assert!(ring.is_some_and(|(pg, at, _)| pg == p4 && Some(at) == pin.check.at), "{ring:?}");
    save(&h, &deltas, "022-checks.png");
    // The ring clears on Esc, and on a click on empty space.
    let ring_of = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.display.goto_ring).unwrap()
    };
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(ring_of(&mut h), None, "Esc clears the ring");
    click(&mut h, &panel::row_label(&pin));
    assert!(ring_of(&mut h).is_some());
    // The page is shown in Draw (Lists ▸ Check list went to the row).
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(3);
    let empty = screen(&h, pin.check.at.unwrap().x + 40.0, pin.check.at.unwrap().y + 40.0);
    pointer_to(&mut h, empty);
    assert!(h.state().cad.canvas.hover.is_none(), "nothing under the pointer");
    crate::common::click(&mut h, empty);
    h.run_steps(3);
    assert_eq!(ring_of(&mut h), None, "a click on empty space clears the ring");
    // The click left no selection window behind.
    assert!(h.state().cad.session.pending_window.is_none());
    h.run_steps(3);
    // Back to Lists ▸ Check list for the rows.
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(3);
    click(&mut h, &panel::row_label(&pin));

    // -B01:1 without its line: a click on its row goes to page 4, selects the sensor and rings the pin, not the symbol. The demo
    // wires every pin, so the line is taken away here.
    let (point, at, line) = {
        let d = doc(&mut h);
        let name = |t| ecad_electrical::wires::words::point_words(&d, t);
        let drawn = ecad_model::connectivity::derive::connection_point_positions(&d, p4);
        let (point, _, at) = drawn.into_iter().find(|(t, ..)| name(*t) == "-B01:1").expect("the sensor's first pin");
        let route = d.routes_at(point).next().expect("the demo wires it");
        let rep = d.representations_of(ecad_model::Subject::Route(route)).map(|(_, r)| r.clone()).find(|r| r.page == p4).unwrap();
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let line = p.read(&mut t.cad.session, |p, _| p.pages[&p4].map.item(rep.items[0])).unwrap().unwrap();
        (point, at, line)
    };
    let unwired = |h: &H| {
        let of_pin = |r: &&panel::Row| r.check.kind == Kind::Unconnected && r.check.object == ecad_electrical::checks::Object::ConnectionPoint(point);
        h.state().panel.checks.rows().iter().find(of_pin).cloned()
    };
    assert_eq!(unwired(&h), None);
    h.state_mut().cad.run("erase", serde_json::json!({"handles": [line.hex()]})).unwrap();
    h.state_mut().show_page(p1).unwrap();
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(3);
    let open = unwired(&h).expect("a row of the pin");
    assert_eq!((open.check.which().as_str(), open.locator.as_str(), ring_of(&mut h)), ("-B01:1", "4/B6", None));
    super::notes::open_notes_of(&mut h, &open);
    click(&mut h, &panel::row_label(&open));
    assert_eq!(h.state().panel.active, Some(p4));
    let sensor = {
        let c = doc(&mut h).connection_points()[&point].device().unwrap();
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| ecad_engine::checks::handles_of(p, p4, ecad_electrical::checks::Object::Device(c))).unwrap()
    };
    assert!(!sensor.is_empty() && h.state().cad.session.selection() == sensor, "the sensor is selected");
    let ring = ring_of(&mut h).expect("a ring");
    assert!(ring.0 == p4 && ring.1.near(at, 1e-6) && !ring.1.near(pin.check.at.unwrap(), 1.0), "{ring:?} is not on the pin at {at:?}");
    save(&h, &deltas, "022-checks-pin.png");
    ok(&mut h, "u");
    h.run_steps(3);
    assert_eq!(unwired(&h), None, "the line is there again");

    // A T not joined on a new page: its row, then Join (the line's end lands on the
    // other line, a T; no junction device).
    ok(&mut h, r#"newpage {"title":"Tee"}"#);
    ok(&mut h, r#"wire {"points":[[0,0],[60,0]]}"#);
    ok(&mut h, r#"wire {"points":[[30,30],[30,0]],"join":false}"#);
    ok(&mut h, "zoom e");
    h.run_steps(3);
    let rows = h.state().panel.checks.rows().to_vec();
    let tee = rows.iter().find(|r| r.check.kind == Kind::LooksConnected).expect("a looks-connected row").clone();
    click(&mut h, &panel::row_label(&tee));
    save(&h, &deltas, "022-tee.png");
    // The row's Join (a menu item is called Join too: the Checks button comes first).
    let before = h.query_all_by_label(panel::JOIN).count();
    assert!(before >= 1);
    if let Some(n) = h.query_all_by_label(panel::JOIN).next() {
        n.click();
    }
    h.run_steps(3);
    let rows = h.state().panel.checks.rows().to_vec();
    assert!(rows.iter().all(|r| r.check.kind != Kind::LooksConnected), "{rows:?}");
    let d = doc(&mut h);
    assert!(d.routes().values().any(|r| r.ends.iter().any(|e| e.route().is_some())), "the end lands on the line");
    save(&h, &deltas, "022-tee-fixed.png");
    ok(&mut h, "u");
    let rows = h.state().panel.checks.rows().to_vec();
    assert!(rows.iter().any(|r| r.check.kind == Kind::LooksConnected), "u brings the row back");

    // Labels at 0, 90, 45 and 135°: never upside down.
    ok(&mut h, r#"newpage {"title":"Labels"}"#);
    // Each wire runs between two connection points.
    let ends = [(0.0, 0.0), (40.0, 0.0), (60.0, 0.0), (60.0, 40.0), (80.0, 0.0), (110.0, 30.0), (150.0, 0.0), (120.0, 30.0)];
    crate::common::points_at(h.state_mut(), &ends);
    ok(&mut h, r#"wire {"points":[[0,0],[40,0]],"potential":"24V"}"#);
    ok(&mut h, r#"wire {"points":[[60,0],[60,40]],"potential":"24V"}"#);
    ok(&mut h, r#"wire {"points":[[80,0],[110,30]],"potential":"L1"}"#);
    ok(&mut h, r#"wire {"points":[[150,0],[120,30]],"potential":"N"}"#);
    ok(&mut h, "zoom e");
    h.run_steps(3);
    save(&h, &deltas, "022-labels.png");

    // Project settings popout, Wires: colours code3, label height 1.5 to 3;
    // one transaction, labels follow, `u` takes both back.
    crate::pages::project_panel::project_settings(&mut h, ecad_app::settings::Section::Wires);
    {
        let d = h.state_mut().dialogs.project_props.as_mut().unwrap();
        assert_eq!((d.colour_style, d.label_height.as_str()), (ecad_model::geometry::colour::ColourWords::Code2, "1.5"));
        d.label_height = "3".into();
    }
    h.run_steps(2);
    // The settings scroll since the Text section was added; bring the row into view.
    h.get_by_id("ecad.projectsettings.colours.code3").scroll_to_me();
    h.run_steps(3);
    click(&mut h, "ecad.projectsettings.colours.code3");
    save(&h, &deltas, "022-wire-settings.png");
    let before = crate::canvas::mouse::head(&mut h);
    click(&mut h, "ecad.projectprops.ok");
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert_eq!(d.settings().wiring.colour_style(), ecad_model::geometry::colour::ColourWords::Code3);
    assert!(d.settings().wiring.label_height.is_some_and(|x| (x - 3.0).abs() < 1e-9));
    // The control page's 24 V labels now read BLU.
    let labels = ecad_engine::wires::draw::labels_on_page(&d, p3);
    assert!(labels.iter().any(|l| l.text == "24V-04  0.5  BLU") && labels.iter().all(|l| (l.height - 3.0).abs() < 1e-9));
    ok(&mut h, "u");
    let d = doc(&mut h);
    assert_eq!(d.settings().wiring.colour_style(), ecad_model::geometry::colour::ColourWords::Code2);

    // The label rule rows by element name; Every wire and 10 mm run one
    // `wiresettings` line.
    crate::pages::project_panel::project_settings(&mut h, ecad_app::settings::Section::Wires);
    h.get_by_id("ecad.projectsettings.label_rule.each").scroll_to_me();
    h.run_steps(3);
    assert!(h.query_by_id("ecad.projectsettings.label_rule.net").is_some());
    click(&mut h, "ecad.projectsettings.label_rule.each");
    h.state_mut().dialogs.project_props.as_mut().unwrap().labels.as_mut().unwrap().min_length = "10".into();
    h.run_steps(2);
    assert!(h.query_by_id("ecad.projectsettings.label_min_length").is_some());
    let line = h.state().dialogs.project_props.as_ref().unwrap().line().unwrap().unwrap();
    assert_eq!(line, r#"wiresettings {"label_min_length":10.0,"label_rule":"each"}"#);
    let before = crate::canvas::mouse::head(&mut h);
    click(&mut h, "ecad.projectprops.ok");
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert_eq!(d.settings().wiring.label_rule, Some(ecad_model::connectivity::wiring::LabelRule::Each));
    assert!(d.settings().wiring.label_min_length.is_some_and(|x| (x - 10.0).abs() < 1e-9));
}
