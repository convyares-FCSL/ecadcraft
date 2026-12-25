//! A cable's screen drawn onto another line on the demo (docs/user/cables.md, "Drain core"): three connectors in a row,
//! the second cable's screen landing in a T on the first cable's, nearer the first connector or through a pair of
//! arrows. The wire list, the cable's core table and the cable list all give the screen the second cable's own two
//! ends, its line prints its own number, and a plain wire drawn the same way keeps the pair it has.

use ecad_model::{CableId, ConnectionPointId, PageId, WireId};
use serde_json::{Value, json};

use crate::common::points_at;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

fn wire(h: &mut H, points: &[(i32, i32)]) {
    let points: Vec<[i32; 2]> = points.iter().map(|(x, y)| [*x, *y]).collect();
    run(h, "wire", json!({ "points": points }));
}

/// A new page with connectors `{row}1`, `{row}2` and `{row}3` at locations of their own, a core and a screen from each to the next.
/// The second screen, from the third, lands on the first at height `tee`, through a pair of arrows with `arrows`. Returns
/// the page and the three points the screens land on.
fn screens(h: &mut H, row: &str, tee: i32, arrows: bool) -> (PageId, [ConnectionPointId; 3]) {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Screens"}))["page"].clone()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let pins = [vec![(100.0, 230.0), (105.0, 230.0)], vec![(100.0, 150.0), (105.0, 150.0), (125.0, 150.0)], vec![(125.0, 80.0), (130.0, 80.0)]];
    let shells = [1, 2, 3].map(|n| {
        let points = points_at(h.state_mut(), &pins[n - 1]);
        let device = doc(h).connection_points()[&points[0]].device().unwrap();
        for (key, value) in [("tag", format!("{row}{n}")), ("location", format!("+L{n}"))] {
            run(h, "setprop", json!({"device": device.hex(), "key": key, "value": value}));
        }
        points[1]
    });
    wire(h, &[(100, 230), (100, 150)]);
    wire(h, &[(105, 230), (105, 150)]);
    wire(h, &[(125, 150), (125, 80)]);
    if arrows {
        wire(h, &[(160, tee), (105, tee)]);
        wire(h, &[(160, 100), (130, 100), (130, 80)]);
        for y in [tee, 100] {
            run(h, "place", json!({"symbol": "continuation", "at": [160, y], "name": format!("SCR{row}")}));
        }
    } else {
        wire(h, &[(130, 80), (130, tee), (105, tee)]);
    }
    (page, shells)
}

/// The wires as the pairs of points they join.
fn pairs(h: &mut H, of: &[ConnectionPointId]) -> Vec<[ConnectionPointId; 2]> {
    let mut v: Vec<[ConnectionPointId; 2]> = doc(h).wires().values().map(|w| w.ends).filter(|e| of.contains(&e[0]) && of.contains(&e[1])).collect();
    v.iter_mut().for_each(|e| e.sort());
    v.sort();
    v
}

fn sorted(mut v: Vec<[ConnectionPointId; 2]>) -> Vec<[ConnectionPointId; 2]> {
    v.iter_mut().for_each(|e| e.sort());
    v.sort();
    v
}

/// A cable across `from`-`to`: a core and a screen, the screen ticked as its drain.
fn screened_cable(h: &mut H, tag: &str, from: [i32; 2], to: [i32; 2]) -> CableId {
    let k: CableId = serde_json::from_value(run(h, "cablenew", json!({"tag": tag, "cores": "1"}))["cable"].clone()).unwrap();
    run(h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}}));
    run(h, "setprop", json!({"cable": k.hex(), "key": "drain.SLD", "value": "yes"}));
    run(h, "cableslash", json!({"from": from, "to": to, "cable": k.hex()}));
    k
}

/// A cable slashed only on the line between an arrow and a T, has its core on the wire, with both ends.
#[test]
fn a_slash_between_an_arrow_and_a_tee_gives_the_core_both_ends() {
    let (_tmp, mut h, _) = demo("arrow-tee");
    let (_, [_, _, x3]) = screens(&mut h, "-X8", 200, true);
    let k: CableId = serde_json::from_value(run(&mut h, "cablenew", json!({"tag": "-W81", "cores": "1"}))["cable"].clone()).unwrap();
    // Between the arrow at x = 160 and the T at x = 105.
    run(&mut h, "cableslash", json!({"from": [140, 195], "to": [140, 205], "cable": k.hex()}));
    let on = |h: &mut H| doc(h).cables()[&k].cores.iter().find_map(|m| m.wire()).map(|w| doc(h).wires()[&w].ends);
    let ends = on(&mut h).expect("the core is on a wire");
    assert!(ends.contains(&x3), "it ends where the arrow's partner lands: {ends:?}");
    let listed = run(&mut h, "cablecores", json!({"cable": k.hex()}));
    assert!(listed["cores"][0]["from"].is_string() && listed["cores"][0]["to"].is_string(), "{listed}");
}

fn drain(h: &mut H, k: CableId) -> WireId {
    doc(h).cables()[&k].cores.iter().find(|m| m.is_drain()).and_then(|m| m.wire()).expect("the screen is on a wire")
}

/// The row of `list` whose `key` is `id`.
fn row(h: &mut H, list: &str, key: &str, id: String) -> Value {
    let rows = run(h, list, json!({}))["rows"].clone();
    rows.as_array().unwrap().iter().find(|r| r[key] == json!(id)).cloned().unwrap_or_else(|| panic!("{list}: no row {id}"))
}

#[test]
fn a_screen_landing_on_another_line_lists_its_own_cables_two_ends() {
    let (_tmp, mut h, _) = demo("screen-tee");
    run(&mut h, "wiresettings", json!({"number_by": "conductor"}));
    for (key, value) in [("wiring.number_auto", "yes"), ("wiring.number_cores", "yes"), ("wiring.label_rule", "each")] {
        run(&mut h, "setdefault", json!({"key": key, "value": value}));
    }
    for (n, (tee, arrows)) in [(200, false), (160, false), (200, true), (160, true)].into_iter().enumerate() {
        let case = format!("the T at {tee}, arrows {arrows}");
        let connector = format!("-X9{n}");
        let (page, [x1, x2, x3]) = screens(&mut h, &connector, tee, arrows);
        let plain = pairs(&mut h, &[x1, x2, x3]);
        let first = screened_cable(&mut h, &format!("-W9{n}1"), [95, 220], [110, 220]);
        let second = screened_cable(&mut h, &format!("-W9{n}2"), [120, 95], [135, 95]);
        let own = sorted(vec![[x1, x2], [x2, x3]]);
        assert_eq!(pairs(&mut h, &[x1, x2, x3]), own, "{case}: each screen between its own cable's connectors");
        let w = drain(&mut h, second);
        // The three lists agree.
        let listed = row(&mut h, "wirelist", "wire", w.hex());
        let ends = |v: &Value| {
            let mut e = ["from", "to"].map(|k| v[k].as_str().unwrap_or_default().to_string());
            e.sort();
            e
        };
        let [a, b] = ends(&listed);
        assert!(a.ends_with(&format!("{connector}2:2")) && b.ends_with(&format!("{connector}3:2")), "{case}: {listed}");
        let table = run(&mut h, "cablecores", json!({"cable": second.hex()}));
        let core = ["cores", "over"].iter().flat_map(|k| table[*k].as_array().unwrap()).find(|c| c["wire"] == json!(w.hex())).unwrap().clone();
        assert_eq!(ends(&core), [a, b], "{case}: the core table");
        let cable = row(&mut h, "cablelist", "cable", second.hex());
        let at = |k: &str| cable[k].as_array().unwrap().iter().map(|d| d.as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((at("from_devices").len(), at("to_devices").len()), (1, 1), "{case}: one connector at each end: {cable}");
        assert!([at("from_devices"), at("to_devices")].concat().iter().all(|d| !d.ends_with(&format!("{connector}1"))), "{case}: {cable}");
        // Every line of the screen prints the screen's number; the first cable's screen prints its own.
        let d = doc(&mut h);
        let on_first = drain(&mut h, first);
        assert_ne!(d.wires()[&w].number_text(), d.wires()[&on_first].number_text(), "{case}: a number each");
        for l in ecad_engine::wires::draw::labels_on_page(&d, page) {
            let ecad_model::Subject::Route(r) = d.representations()[&l.rep].subject else { continue };
            let route = &d.routes()[&r];
            let lands = |t| route.points_landed().any(|x| x == t);
            let of = if lands(x1) {
                on_first
            } else if lands(x3) || route.ends.iter().any(|e| e.route().is_some()) {
                w
            } else {
                continue;
            };
            assert_eq!(l.conductor, of, "{case}: {}", l.text);
        }
        // One undo takes the cable's cores and the new pair back.
        run(&mut h, "undo", json!({}));
        assert_eq!(pairs(&mut h, &[x1, x2, x3]), plain, "{case}: as drawn again");
        // With no cable, a T keeps the pair the drawing gives it.
        let near = if tee == 160 && !arrows { x2 } else { x1 };
        assert_eq!(plain, sorted(vec![[x1, x2], [near, x3]]), "{case}: a plain wire at a T");
    }
}
