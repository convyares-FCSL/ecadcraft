//! What is drawn on a single-line page is never a wire: nets, lists, checks and the simulation read the same with the page and
//! without it (`docs/user/single-line.md`, "What it is not").

use ecad_model::{CableId, DeviceId, Document};
use serde_json::{Value, json};

use super::{BREAKER, MOTOR, TRANSFORMER, busbar, feed, page, symbol, symbols};
use crate::common::{H, id};
use crate::simulation::trial::Starter;

/// Everything that is worked out of the wiring, and the lists.
fn lists(h: &mut H) -> Vec<(&'static str, Value)> {
    let doc = h.doc();
    let open = h.first_page();
    h.activate(open);
    let mut out = vec![("nets", nets(&doc))];
    for (command, params) in [
        ("wirelist", json!({})),
        ("bom", json!({})),
        ("cablelist", json!({})),
        ("devices", json!({})),
        ("checks", json!({})),
        ("power", json!({})),
        ("heat", json!({})),
    ] {
        out.push((command, h.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"))));
    }
    out
}

/// The points that are joined, the wires, the lines and their ends.
fn nets(doc: &Document) -> Value {
    json!({
        "nets": format!("{:?}", ecad_model::connectivity::derive::nets(doc)),
        "points": format!("{:?}", doc.connection_points()),
        "wires": format!("{:?}", doc.wires()),
        "routes": format!("{:?}", doc.routes()),
    })
}

/// What a trial works out of the project: the circuit it read, and each page's picture once the motor was started.
fn tried(s: &mut Starter) -> Vec<String> {
    let (power, control, start) = (s.power, s.control, s.start);
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    let read = s.h.p(|p| format!("{:?}", p.trial().unwrap().read()));
    s.click(control, start);
    let pictures = [power, control].map(|page| s.h.cfg(|p| format!("{:?}", p.trial_picture(page).unwrap())));
    assert!(pictures[0].contains("forward 100 %"), "the motor turns");
    s.h.cfg(|p| p.stop_trial());
    [vec![read], pictures.to_vec()].concat()
}

fn same(before: &[(&'static str, Value)], after: &[(&'static str, Value)]) {
    for ((what, a), (_, b)) in before.iter().zip(after) {
        assert_eq!(a, b, "{what}");
    }
}

/// A motor starter with a cable, wired on its schematic pages.
fn starter(seed: u64) -> (Starter, CableId) {
    let mut s = Starter::drawn(seed);
    symbols(&mut s.h);
    let k = id(&s.h.run("cablenew", json!({"tag": "-W1", "cable_type": "H07RN-F 4G1.5"})).unwrap(), "cable");
    (s, k)
}

#[test]
fn a_page_of_devices_the_project_has_changes_nothing_that_is_worked_out() {
    let (mut s, k) = starter(0x2401);
    let (motor, breaker) = (s.motor, s.breaker);
    // The page itself is there on both sides, empty before.
    let single = page(&mut s.h);
    let (was, was_tried) = (lists(&mut s.h), tried(&mut s));
    let h = &mut s.h;
    h.activate(single);
    busbar(h);
    symbol(h, BREAKER, (100., 180.), Some(breaker));
    symbol(h, MOTOR, (100., 100.), Some(motor));
    feed(h, (100., 220.), (100., 190.), json!({"conductors": "3+N+PE"}));
    feed(h, (100., 170.), (100., 110.), json!({"cable": k.hex()}));
    // The incoming supply and a way are no devices.
    h.run("singlelinesupply", json!({"at": [200, 260], "name": "Site supply"})).unwrap();
    feed(h, (200., 250.), (200., 220.), json!({}));
    h.run("singlelineway", json!({"at": [250, 180], "name": "Workshop", "power": "15 kW", "current": "32 A"})).unwrap();
    feed(h, (250., 220.), (250., 190.), json!({}));
    h.check();
    assert_eq!(h.doc().aids().values().filter(|a| a.as_single_line().is_some()).count(), 9);
    same(&was, &lists(&mut s.h));
    assert_eq!(was_tried, tried(&mut s));
}

#[test]
fn new_devices_and_cables_are_all_that_a_page_adds() {
    let (mut s, _) = starter(0x2402);
    let single = page(&mut s.h);
    let (was, was_tried) = (lists(&mut s.h), tried(&mut s));
    let h = &mut s.h;
    h.activate(single);
    busbar(h);
    let transformer: DeviceId = id(&symbol(h, TRANSFORMER, (60., 260.), None), "device");
    let breaker: DeviceId = id(&symbol(h, BREAKER, (150., 180.), None), "device");
    let motor: DeviceId = id(&symbol(h, MOTOR, (150., 100.), None), "device");
    feed(h, (60., 245.), (60., 220.), json!({}));
    feed(h, (150., 220.), (150., 190.), json!({}));
    let cable: CableId = id(&feed(h, (150., 170.), (150., 110.), json!({"new_cable": {"cable_type": "H07RN-F 4G1.5", "length": 12}})), "cable");
    // Two pictures of one device are one device.
    symbol(h, MOTOR, (250., 100.), Some(motor));
    h.check();
    let now = lists(&mut s.h);
    assert_eq!(was[0], now[0], "no net, no point, no wire, no line");
    assert_eq!(was[1], now[1], "no row of the wire list");
    let rows = |lists: &[(&str, Value)], what: &str| {
        let (_, v) = lists.iter().find(|(w, _)| *w == what).unwrap();
        v.as_object().unwrap().values().filter_map(Value::as_array).map(Vec::len).max().unwrap_or(0)
    };
    assert_eq!(rows(&now, "devices"), rows(&was, "devices") + 3, "each new device once");
    assert_eq!(rows(&now, "cablelist"), rows(&was, "cablelist") + 1, "the new cable once");
    assert_eq!(was_tried, tried(&mut s), "nothing new is in the circuit");
    // Without the page's devices and cable, all is as it was.
    for d in [transformer, breaker, motor] {
        s.h.run("devicedelete", json!({"device": d.hex()})).unwrap();
    }
    s.h.run("cableremove", json!({"cable": cable.hex()})).unwrap();
    same(&was, &lists(&mut s.h));
}

#[test]
fn a_single_line_symbol_joins_no_wire_it_lies_on() {
    let mut h = H::new(0x2403);
    symbols(&mut h);
    page(&mut h);
    h.run("wire", json!({"points": [[100, 200], [100, 100]]})).unwrap();
    let was = nets(&h.doc());
    symbol(&mut h, BREAKER, (100., 150.), None);
    symbol(&mut h, MOTOR, (100., 100.), None);
    feed(&mut h, (100., 140.), (100., 110.), json!({}));
    assert_eq!(was, nets(&h.doc()));
    // As one of the schematic it would have points: it is refused there.
    let e = h.run("place", json!({"symbol": BREAKER, "at": [200, 200]})).unwrap_err();
    assert!(e.contains("single-line drawing"), "{e}");
    h.check();
}
