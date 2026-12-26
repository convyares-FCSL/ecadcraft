//! A potential's Minimum size, on a page added to the demo: its panel wires are no smaller unless a size is typed, past a
//! contact too (docs/user/wires.md, "The smallest size of a potential's wires").

use std::collections::BTreeSet;

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::protected_incoming::potential;
use super::rating::H;
use super::volt_drop::{demo, rows, run};
use super::ways_to_a_load::{contact, lamp, line};
use crate::canvas::mouse::{Deltas, doc};

const KIND: &str = "wire-under-minimum";

/// The size a wire is drawn, listed and rated with.
fn size(h: &mut H, w: WireId) -> String {
    ecad_electrical::styles::wire::wire_draw(&doc(h), w).cross_section.map(|c| c.0).unwrap_or_default()
}

fn typed(h: &mut H, w: WireId, size: Value) {
    run(h, "setprop", json!({"wire": w.hex(), "key": "size", "value": size}));
}

/// A new page, with a terminal at the top: 24V to the contact -K95, and past it the lamp -H95. The two wires.
fn circuit(h: &mut H) -> (PageId, [f64; 2], [WireId; 2]) {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Sizes"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let up = [70.0, 250.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    let k = contact(h, page, "K95", [70.0, 200.0]);
    let x1 = lamp(h, page, "H95", [70.0, 140.0], "1");
    let fed = line(h, &[up, k[0]], Some("24V")).unwrap();
    let past = line(h, &[k[1], x1], None).unwrap();
    (page, x1, [fed, past])
}

/// The rows of the check on `page`: the demo's own wires have sizes of their own.
fn found(h: &mut H, wires: [WireId; 2]) -> Vec<String> {
    let v = run(h, "checks", json!({"kinds": [KIND], "limit": 500}));
    let ours = wires.map(|w| json!(w));
    let on = |c: &&Value| ours.iter().any(|w| c.to_string().contains(w.as_str().unwrap()));
    v["checks"].as_array().unwrap().iter().filter(on).map(|c| c["which"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn a_new_wire_is_no_smaller_and_a_smaller_size_typed_has_a_row() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (_, _, [fed, past]) = circuit(h);
    // Past the contact the wire has no potential, so its type is one chosen for it.
    run(h, "wiretype", json!({"wire": past.hex(), "value": "Signal"}));
    assert_eq!((size(h, fed).as_str(), size(h, past).as_str()), ("0.5", "0.5"));
    typed(h, fed, json!("0.5"));
    assert!(rows(h, KIND).is_empty(), "blank is no minimum");

    // The type's size is raised, past the contact too; the typed one is kept, and said.
    potential(h, "24V", &json!({"minimum_size": 0.75})).unwrap();
    h.run_steps(2);
    assert_eq!((size(h, fed).as_str(), size(h, past).as_str()), ("0.5", "0.75"));
    let row = found(h, [fed, past]);
    assert!(row.len() == 1 && row[0].ends_with("is 0.5 mm\u{b2}; 24V takes 0.75 mm\u{b2} or more"), "{row:?}");

    // Its fix sets the size, and the row goes.
    let fix = {
        let d = doc(h);
        let all = ecad_engine::checks::all(&d, 0.01);
        all.into_iter()
            .find(|c| c.object == ecad_electrical::checks::Object::Wire(fed) && c.kind == ecad_electrical::checks::Kind::WireUnderMinimum)
            .unwrap()
            .fix
            .unwrap()
    };
    assert_eq!(fix, ecad_electrical::checks::Fix::UseSize(fed, 0.75));
    typed(h, fed, json!("0.75"));
    assert!(found(h, [fed, past]).is_empty());

    // Past the contact a typed size is judged by 24V, and by what 24V takes as that changes.
    typed(h, past, json!("0.5"));
    let row = found(h, [fed, past]);
    assert!(row.len() == 1 && row[0].contains("24V takes 0.75"), "{row:?}");
    potential(h, "24V", &json!({"minimum_size": 1.5})).unwrap();
    h.run_steps(2);
    assert_eq!(found(h, [fed, past]).len(), 2);
    let refused = potential(h, "24V", &json!({"minimum_size": "18 AWG"})).unwrap_err();
    assert!(refused.contains("24V: Minimum size is a cross-section"), "{refused}");

    // An ordinary check: switched off, it says nothing.
    run(h, "checkrule", json!({"check": KIND, "on": "no"}));
    assert!(found(h, [fed, past]).is_empty());
}

#[test]
fn a_wire_past_a_contact_follows_what_feeds_it() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, x1, [fed, past]) = circuit(h);
    potential(h, "24V", &json!({"minimum_size": 0.75})).unwrap();
    potential(h, "L1", &json!({"minimum_size": 1.5})).unwrap();
    typed(h, past, json!("0.5"));
    assert!(found(h, [fed, past])[0].contains("24V takes 0.75"));

    // The feed on the other side of the contact is another: the row follows, though its own net did not change.
    run(h, "potential", json!({"wire": fed.hex(), "value": "L1"}));
    assert!(found(h, [fed, past])[0].contains("L1 takes 1.5"));
    run(h, "potential", json!({"wire": fed.hex(), "value": "24V"}));
    assert!(found(h, [fed, past])[0].contains("24V takes 0.75"));

    // Fed from two, by contacts one and two deep: the larger.
    let up = [130.0, 250.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    let (k, m) = (contact(h, page, "K96", [130.0, 215.0]), contact(h, page, "K97", [130.0, 175.0]));
    line(h, &[up, k[0]], Some("L1")).unwrap();
    line(h, &[k[1], m[0]], None).unwrap();
    line(h, &[m[1], [m[1][0], x1[1]], x1], None).unwrap();
    assert!(found(h, [fed, past])[0].contains("L1 takes 1.5"));

    // A cable's core is left out.
    let ends = doc(h).wires()[&past].ends;
    let at = ends.map(|t| ecad_model::connectivity::derive::connection_point_position(&doc(h), page, t).unwrap());
    let (x, y) = (at[0].x, (at[0].y + at[1].y) / 2.0);
    run(h, "cableslash", json!({"from": [x - 2.0, y], "to": [x + 2.0, y], "tag": "-W95"}));
    assert!(!doc(h).cables_of(past).is_empty());
    assert!(found(h, [fed, past]).is_empty());
}

/// The pages the last change could redraw.
fn redrawn<R>(h: &mut H, change: impl FnOnce(&mut H) -> R) -> Option<BTreeSet<PageId>> {
    let of = |h: &mut H, n: u64| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| (p.change_count(), p.changes_since(n))).unwrap()
    };
    let n = of(h, 0).0;
    change(h);
    of(h, n).1
}

/// The wire past a contact goes on to another page: that page is redrawn when what feeds the wire changes its size, and only
/// then.
#[test]
fn only_pages_where_a_size_changed_are_redrawn() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let feed: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Feed"}))["page"].clone()).unwrap();
    let load: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Load"}))["page"].clone()).unwrap();
    // The wire past the contact goes on to the lamp of the other page.
    run(h, "openpage", json!({"page": load.hex()}));
    run(h, "place", json!({"symbol": "continuation", "at": [70.0, 200.0], "name": "SIZES"}));
    let x1 = lamp(h, load, "H95", [70.0, 140.0], "1");
    line(h, &[[70.0, 200.0], x1], None);
    run(h, "openpage", json!({"page": feed.hex()}));
    let up = [70.0, 250.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    let k = contact(h, feed, "K95", [70.0, 200.0]);
    run(h, "place", json!({"symbol": "continuation", "at": [70.0, 150.0], "name": "SIZES"}));
    let fed = line(h, &[up, k[0]], Some("24V")).unwrap();
    let past = line(h, &[k[1], [70.0, 150.0]], None).unwrap();
    assert_eq!(ecad_electrical::wires::routes::wire_pages(&doc(h), past), [feed, load].into());
    run(h, "wiretype", json!({"wire": past.hex(), "value": "Signal"}));
    run(h, "setdefault", json!({"key": "wiring.minimum_sizes", "level": "project", "value": "24V = 0.75, L1 = 0.75, N = 1.5"}));
    assert_eq!(size(h, past), "0.75");

    // One wire more on the potential that feeds it: its own page.
    let more = |h: &mut H, y: f64, potential: &str| {
        for x in [120.0, 160.0] {
            run(h, "place", json!({"symbol": "terminal_block", "at": [x, y]}));
        }
        let line = json!({"points": [[120.0, y], [160.0, y]], "potential": potential});
        redrawn(h, |h| run(h, "wire", line))
    };
    assert_eq!(more(h, 250.0, "24V"), Some([feed].into()));
    let from_it = json!({"points": [[70.0, 250.0], [70.0, 270.0], [120.0, 270.0]]});
    assert_eq!(redrawn(h, |h| run(h, "wire", from_it)), Some([feed].into()), "on the very net that feeds it");

    // A feed with another minimum reaches the page past the contact; its undo too.
    let to = |h: &mut H, p: &str| run(h, "potential", json!({"wire": fed.hex(), "value": p}));
    assert!(redrawn(h, |h| to(h, "N")).is_some_and(|p| p.contains(&load) && p.len() == 2));
    assert_eq!(size(h, past), "1.5");
    assert!(redrawn(h, |h| run(h, "u", json!({}))).is_some_and(|p| p.contains(&load) && p.len() == 2));
    assert_eq!(size(h, past), "0.75");
    // Its own size typed, no minimum reaches it.
    typed(h, past, json!("1"));
    let v = json!({"wire": fed.hex(), "value": "N"});
    run(h, "potential", v);
    assert_eq!(size(h, past), "1");
}

/// The company's minimum counts until the row has one of its own.
#[test]
fn a_standard_gives_minimum_sizes_by_potential() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (_, _, [fed, _]) = circuit(h);
    run(h, "standard", json!({"new": "House"}));
    let set = |h: &mut H, value: &str| {
        let v = json!({"key": "wiring.minimum_sizes", "level": "standard", "value": value});
        h.state_mut().cad.run("setdefault", v).map_err(|e| e.to_string())
    };
    set(h, "24V = 0.75, L1 = 1.5").unwrap();
    h.run_steps(2);
    assert_eq!(size(h, fed), "0.75");
    let row = |h: &mut H| {
        let v = run(h, "wiresettings", json!({}));
        v["potentials"].as_array().unwrap().iter().find(|p| p["name"] == json!("24V")).unwrap().clone()
    };
    let all = run(h, "wiresettings", json!({}));
    assert_eq!(all["minimum_sizes_by_default"], json!({"24V": 0.75, "L1": 1.5}));
    assert_eq!(row(h)["minimum_size"], Value::Null, "not the row's own");
    typed(h, fed, json!("0.5"));
    assert_eq!(rows(h, KIND).iter().filter(|r| r.contains("24V takes 0.75")).count(), 1);
    set(h, "24V = 1").unwrap();
    h.run_steps(2);
    assert_eq!(rows(h, KIND).iter().filter(|r| r.contains("24V takes 1 mm")).count(), 1, "the list follows the default");
    typed(h, fed, Value::Null);
    potential(h, "24V", &json!({"minimum_size": "2.5 mm2"})).unwrap();
    h.run_steps(2);
    assert_eq!(size(h, fed), "2.5");
    assert!(set(h, "24V").is_err());
}
