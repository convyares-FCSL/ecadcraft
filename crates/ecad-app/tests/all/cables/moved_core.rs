//! A cable's core moved to a device in another place, on the demo (docs/user/cables.md, "A core moved away from its
//! cable"): the command line says so at once and Checks keeps the row, naming the wire, the core and the cable. The
//! move is made and the cable stays as it was. What still belongs to the cable says nothing.

use ecad_model::{CableId, ConnectionPointId, End, Route, RouteId, WireId};
use serde_json::{Value, json};

use crate::common::points_at;
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

/// The command line's lines about a core that runs apart from its cable.
fn told(h: &H) -> Vec<String> {
    h.state().cad.session.log.iter().filter(|l| l.contains("the cable's other cores run")).cloned().collect()
}

/// The Checks rows about where the cores of `k` run.
fn rows(h: &mut H, k: CableId) -> Vec<String> {
    let v = run(h, "checks", json!({"kinds": ["cable-end-places"], "limit": 500}));
    v["checks"].as_array().unwrap().iter().filter(|r| r["object"]["cable"] == json!(k.hex())).map(|r| r["which"].as_str().unwrap().into()).collect()
}

/// The line that ends at `(x, y)` on the last page, and which end does.
fn end_at(h: &mut H, x: f64, y: f64) -> (RouteId, End) {
    let d = doc(h);
    let page = d.page_order()[d.page_order().len() - 1];
    let near = |p: Option<&ecad_model::Pt>| p.is_some_and(|p| (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6);
    let on = |r: &ecad_model::Route| if near(r.points.first()) { Some(End::A) } else { near(r.points.last()).then_some(End::B) };
    d.routes().iter().filter(|(_, r)| r.page == page).find_map(|(id, r)| Some((*id, on(r)?))).unwrap_or_else(|| panic!("no line ends at {x},{y}"))
}

fn connect(h: &mut H, (route, end): (RouteId, End), to: ConnectionPointId) {
    let end = if end == End::A { "A" } else { "B" };
    run(h, "connect", json!({"route": route.hex(), "end": end, "connection_point": to.hex()}));
}

/// A page with rows of points, each a device of its own: -X91 in +L1 at the top; below it -X92 in +L2, then
/// -X93 in +L3, -X94 in +L2 again, and -X95 in +L1.
struct Bench {
    far: Vec<ConnectionPointId>,
    third: Vec<ConnectionPointId>,
    beside: Vec<ConnectionPointId>,
    home: Vec<ConnectionPointId>,
}

const XS: [f64; 4] = [100.0, 110.0, 120.0, 130.0];

fn bench(h: &mut H) -> Bench {
    let page: ecad_model::PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Moved cores"}))["page"].clone()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut device = |tag: &str, location: &str, y: f64, dx: f64| {
        let points = points_at(h.state_mut(), &XS.map(|x| (x + dx, y)));
        let d = doc(h).connection_points()[&points[0]].device().unwrap();
        for (key, value) in [("tag", tag), ("location", location)] {
            run(h, "setprop", json!({"device": d.hex(), "key": key, "value": value}));
        }
        points
    };
    device("X91", "+L1", 230.0, 0.0);
    Bench {
        far: device("X92", "+L2", 150.0, 0.0),
        third: device("X93", "+L3", 150.0, 50.0),
        beside: device("X94", "+L2", 150.0, 100.0),
        home: device("X95", "+L1", 150.0, 150.0),
    }
}

/// `n` wires from -X91 down to -X92 and a cable across them, its cores labelled by its count.
fn cable(h: &mut H, n: usize) -> CableId {
    for x in &XS[..n] {
        run(h, "wire", json!({"points": [[x, 230.0], [x, 150.0]]}));
    }
    slash(h, n)
}

fn slash(h: &mut H, n: usize) -> CableId {
    let k = run(h, "cablenew", json!({"tag": "-W91", "cores": "4"}))["cable"].clone();
    run(h, "cableslash", json!({"from": [95, 200], "to": [XS[n - 1] + 5.0, 200], "cable": k}));
    let k: CableId = serde_json::from_value(k).unwrap();
    assert_eq!(cores(h, k), n, "{n} cores on wires");
    k
}

fn cores(h: &mut H, k: CableId) -> usize {
    doc(h).cables()[&k].cores.iter().filter(|c| c.wire().is_some()).count()
}

fn wire_of(h: &mut H, k: CableId, core: &str) -> WireId {
    doc(h).cables()[&k].cores.iter().find(|c| c.label_str() == Some(core)).unwrap().wire().unwrap()
}

/// -W01's core 1, moved on page 4 from the motor terminals in +JB1 to a lamp.
#[test]
fn a_core_of_the_demo_cable_moved_to_another_place_is_said_and_checked() {
    let (_tmp, mut h, _) = demo("moved-core");
    let page = doc(&mut h).page_order()[3];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let k = doc(&mut h).cables_tagged("-W01")[0];
    let d = doc(&mut h);
    // Its line there, from the cable's reference down.
    let core = wire_of(&mut h, k, "1");
    let on_page = |id: &RouteId, r: &Route| r.page == page && ecad_electrical::wires::routes::wire_of_route(&d, *id) == Some(core);
    let (route, line) = d.routes().iter().filter(|(id, r)| on_page(id, r)).max_by(|a, b| a.1.points[0].y.total_cmp(&b.1.points[0].y)).unwrap();
    let (route, beside) = (*route, line.points[0].x + 70.0);
    assert!(rows(&mut h, k).is_empty());
    // To +FIELD or back into the cabinet: said. To another device in +JB1: still the cable's two places.
    for (location, two_steps, apart) in [("+FIELD", false, true), ("+CP1", false, true), ("+JB1", false, false), ("+FIELD", true, true)] {
        run(&mut h, "place", json!({"symbol": "lamp", "at": [beside, 235], "tag": "H77"}));
        let d = doc(&mut h);
        let lamp = d.components_tagged("-H77")[0];
        run(&mut h, "setlocation", json!({"device": lamp.hex(), "value": location}));
        let to = d.connection_points_of(lamp).next().unwrap().0;
        if two_steps {
            run(&mut h, "disconnect", json!({"route": route.hex(), "end": "B"}));
        }
        let (n, before) = (head(&mut h), told(&h).len());
        let was = doc(&mut h).cables()[&k].clone();
        connect(&mut h, (route, End::B), to);
        assert_eq!(head(&mut h), n + 1, "{location}: the move is one step");
        let now = doc(&mut h).cables()[&k].clone();
        let labels = |c: &ecad_model::Cable| c.cores.iter().map(|m| (m.label.clone(), m.purpose)).collect::<Vec<_>>();
        assert_eq!(labels(&was), labels(&now), "{location}: the cable keeps its cores");
        let said = told(&h).split_off(before);
        let checked = rows(&mut h, k);
        if apart {
            assert_eq!(said, checked, "{location}: the command line and Checks say the same");
            let shown = run(&mut h, "checks", json!({"kinds": ["cable-end-places"]}));
            assert_eq!(shown["checks"][0]["page"], json!("4"), "{location}: the row goes to the end that moved: {shown}");
            let [line] = said.as_slice() else { panic!("{location}: one core is named: {said:?}") };
            for word in ["-W01 core 1", "-F11:2 (+CP1)", "-H77:", &format!("({location})"), "+CP1 to +JB1", "back", "off the cable"] {
                assert!(line.contains(word), "{location}: {word:?} in {line}");
            }
        } else {
            assert!(said.is_empty() && checked.is_empty(), "{location}: {said:?} {checked:?}");
        }
        for _ in 0..if two_steps { 4 } else { 3 } {
            run(&mut h, "undo", json!({}));
        }
        assert!(rows(&mut h, k).is_empty(), "{location}: undone");
    }
}

/// What the words advise works: moved back, or erased and drawn again, the cable has no row.
#[test]
fn moving_the_core_back_or_drawing_its_wire_again_clears_it() {
    let (_tmp, mut h, _) = demo("moved-core-back");
    let b = bench(&mut h);
    let k = cable(&mut h, 3);
    let line = end_at(&mut h, 120.0, 150.0);
    connect(&mut h, line, b.third[2]);
    assert_eq!((told(&h).len(), rows(&mut h, k).len()), (1, 1));
    connect(&mut h, line, b.far[2]);
    assert_eq!((told(&h).len(), rows(&mut h, k).len()), (1, 0), "back in its place");
    connect(&mut h, line, b.third[2]);
    let w = wire_of(&mut h, k, "3");
    run(&mut h, "ecaddelete", json!({"wire": w.hex()}));
    run(&mut h, "wire", json!({"points": [[120.0, 230.0], [170.0, 150.0]]}));
    assert_eq!((cores(&mut h, k), told(&h).len(), rows(&mut h, k).len()), (2, 2, 0), "drawn again, the wire is on no cable");
}

/// The line names the wire by its number, and leaves it out when it has none: a person never reads an internal id.
#[test]
fn the_line_names_the_wire_by_its_number_or_not_at_all() {
    let (_tmp, mut h, _) = demo("moved-core-number");
    let b = bench(&mut h);
    let k = cable(&mut h, 3);
    let line = end_at(&mut h, 120.0, 150.0);
    connect(&mut h, line, b.third[2]);
    let w = wire_of(&mut h, k, "3");
    let said = told(&h).pop().unwrap();
    assert!(said.contains("core 3 runs") && !said.contains(&w.hex()[..8]), "{said}");
    run(&mut h, "wirenumber", json!({"wire": w.hex(), "value": "77"}));
    connect(&mut h, line, b.far[2]);
    connect(&mut h, line, b.third[2]);
    let said = told(&h).pop().unwrap();
    assert!(said.contains("core 3, wire 77, runs"), "{said}");
}

/// The wire's end dragged by its grip rather than moved by `connect`: the command line says it as well.
#[test]
fn a_core_dragged_to_another_place_is_said() {
    let (_tmp, mut h, _) = demo("moved-core-drag");
    bench(&mut h);
    let k = cable(&mut h, 3);
    let (route, end) = end_at(&mut h, 120.0, 150.0);
    let d = doc(&mut h);
    let (page, item) = (d.routes()[&route].page, d.representations_of(ecad_model::Subject::Route(route)).next().unwrap().1.items[0]);
    let p = h.state_mut().project().unwrap().clone();
    let handle = p.read(&mut h.state_mut().cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().expect("the wire is drawn");
    // A line's grips: its start, its middle, its end.
    let index = if end == End::A { 0 } else { 2 };
    run(&mut h, "grip.stretch", json!({"handle": handle.hex(), "index": index, "to": [170, 150]}));
    assert_eq!((told(&h).len(), rows(&mut h, k).len()), (1, 1), "{:?}", told(&h));
    // In the window, where the command line is hidden, the intent line says it.
    assert!(h.state().intent_text().contains(&told(&h)[0]), "{:?}", h.state().intent_text());
}

/// A cable that branches: cores to +L2 and to +L3. One moved from a branch to the other says nothing; one moved out of
/// both does, against the branch it left.
#[test]
fn a_cable_that_branches_is_told_only_of_a_core_that_leaves_both_branches() {
    let (_tmp, mut h, _) = demo("moved-core-branch");
    let b = bench(&mut h);
    for (x, to) in [(100.0, 100.0), (110.0, 110.0), (120.0, 170.0), (130.0, 180.0)] {
        run(&mut h, "wire", json!({"points": [[x, 230.0], [x, 190.0], [to, 170.0], [to, 150.0]]}));
    }
    let k = slash(&mut h, 4);
    assert!(told(&h).is_empty(), "making the cable moves nothing");
    let line = end_at(&mut h, 110.0, 150.0);
    connect(&mut h, line, b.third[1]);
    assert!(told(&h).is_empty(), "to the other branch: {:?}", told(&h));
    connect(&mut h, line, b.far[1]);
    assert!(told(&h).is_empty(), "and back: {:?}", told(&h));
    connect(&mut h, line, b.home[1]);
    let said = told(&h);
    assert!(said.len() == 1 && said[0].contains("core 2") && said[0].contains("run +L1 to +L2"), "{said:?}");
    // Four cores in three places: Checks can't tell which one is out of place, and names none.
    assert!(rows(&mut h, k).iter().all(|r| !r.contains("core 2")), "{:?}", rows(&mut h, k));
}

/// A cable with one core goes where its core goes; a core moved to a device beside the old one stays in its cable; a
/// drain landing on another core's line, and the spare core, are no core that left.
#[test]
fn a_lone_core_a_device_beside_a_spare_and_a_drain_are_not_told() {
    let (_tmp, mut h, _) = demo("moved-core-quiet");
    let b = bench(&mut h);
    let k = cable(&mut h, 1);
    let line = end_at(&mut h, 100.0, 150.0);
    connect(&mut h, line, b.third[0]);
    assert!(told(&h).is_empty() && rows(&mut h, k).is_empty(), "a lone core: {:?} {:?}", told(&h), rows(&mut h, k));
    run(&mut h, "ecaddelete", json!({"cable": k.hex()}));
    connect(&mut h, line, b.far[0]);
    for x in [110.0, 120.0] {
        run(&mut h, "wire", json!({"points": [[x, 230.0], [x, 150.0]]}));
    }
    let k = slash(&mut h, 3);
    let line = end_at(&mut h, 120.0, 150.0);
    connect(&mut h, line, b.beside[2]);
    assert!(told(&h).is_empty() && rows(&mut h, k).is_empty(), "beside: {:?} {:?}", told(&h), rows(&mut h, k));
    // A screened cable of two cores in its place, its drain landing on core 2's line, then that line moved with its end.
    run(&mut h, "ecaddelete", json!({"cable": k.hex()}));
    let drawn = doc(&mut h).routes()[&line.0].ends;
    let w = doc(&mut h).wires().iter().find(|(_, w)| drawn.iter().all(|e| w.ends.iter().any(|t| e.point() == Some(*t)))).map(|(w, _)| *w).unwrap();
    run(&mut h, "ecaddelete", json!({"wire": w.hex()}));
    run(&mut h, "wire", json!({"points": [[120.0, 230.0], [120.0, 180.0], [110.0, 180.0]]}));
    let k: CableId = serde_json::from_value(run(&mut h, "cablenew", json!({"tag": "-W92", "cores": "2"}))["cable"].clone()).unwrap();
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}}));
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "drain.SLD", "value": "yes"}));
    run(&mut h, "cableslash", json!({"from": [95, 210], "to": [125, 210], "cable": k.hex()}));
    let line = end_at(&mut h, 110.0, 150.0);
    connect(&mut h, line, b.beside[1]);
    let d = doc(&mut h);
    let cores = &d.cables()[&k].cores;
    assert!(cores.iter().any(|c| c.is_drain() && c.wire().is_some()), "the drain is on its line: {cores:?}");
    assert!(told(&h).is_empty() && rows(&mut h, k).is_empty(), "a drain: {:?} {:?}", told(&h), rows(&mut h, k));
    connect(&mut h, line, b.third[1]);
    assert_eq!(told(&h).len(), 1, "with a drain on it, the core still says when it leaves: {:?}", told(&h));
}
