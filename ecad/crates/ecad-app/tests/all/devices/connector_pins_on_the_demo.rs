//! Connector pins on the demo, as a pack draws a device's plug: pins on leads that a terminal's wire tees onto, also
//! after the project is reopened, and a second group of pins named as the part marks them.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn opened(path: &str) -> H {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    h
}

fn new_page(h: &mut H, title: &str) {
    ok(h, &format!(r#"newpage {{"title":"{title}"}}"#));
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
}

/// The pin names a `connector` reply drew, in order (one per crossing).
fn pins(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in v["connection_points"].as_array().unwrap() {
        let n = p["pin"].as_str().unwrap().to_string();
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Four leads, the first two joined by a wire teed onto both (they share one terminal), the last two likewise.
fn leads_with_tees(h: &mut H, y: i32) {
    for x in [100, 110, 120, 130] {
        ok(h, &format!(r#"wire {{"points":[[{x},220],[{x},100]]}}"#));
    }
    ok(h, &format!(r#"wire {{"points":[[100,{y}],[110,{y}]]}}"#));
    ok(h, &format!(r#"wire {{"points":[[120,{y}],[130,{y}]]}}"#));
}

#[test]
fn pins_on_leads_a_wire_tees_onto_are_placed_also_after_a_reopen() {
    let tmp = tempfile::Builder::new().prefix("ecad-connector-tee-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    // The tee on either side of the pins, on a page each; the same pages again for after the reopen.
    let mut later = Vec::new();
    for y in [200, 120] {
        new_page(&mut h, "Vacuum pump");
        leads_with_tees(&mut h, y);
        let placed = h.state_mut().cad.run("connector", json!({"layout": "pins", "line": [[95, 150], [135, 150]]}));
        let placed = placed.unwrap_or_else(|e| panic!("pins on leads teed at y={y}: {e}"));
        assert_eq!(pins(&placed).len(), 4, "{placed}");
        // The tee still lands on both leads: no open or loose end where it meets them (the leads' own ends are open).
        let d = doc(&mut h);
        let number = ecad_model::document::book::page_number(&d, *d.page_order().last().unwrap());
        let loose = h.state_mut().cad.run("checks", json!({"kinds": ["open-end", "loose-wire", "drawn-away"]})).unwrap();
        let here: Vec<&Value> =
            loose["checks"].as_array().unwrap().iter().filter(|c| c["page"] == json!(number) && c["at"][1].as_f64() == Some(f64::from(y))).collect();
        assert!(here.is_empty(), "no loose ends at y={y}: {here:?}");
        new_page(&mut h, "Vacuum pump, later");
        leads_with_tees(&mut h, y);
        later.push((y, *doc(&mut h).page_order().last().unwrap()));
    }
    h.state_mut().save_as(&path).unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    drop(h);
    let mut h = opened(&path);
    for (y, page) in later {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        let again = h.state_mut().cad.run("connector", json!({"layout": "pins", "line": [[95, 150], [135, 150]]}));
        let again = again.unwrap_or_else(|e| panic!("pins on leads teed at y={y}, after a reopen: {e}"));
        assert_eq!(pins(&again).len(), 4, "{again}");
    }
}

#[test]
fn a_second_group_of_pins_takes_the_names_given() {
    let tmp = tempfile::Builder::new().prefix("ecad-connector-names-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    new_page(&mut h, "Vacuum pump");
    for x in [100, 110, 120, 130, 140, 150, 160, 170, 180, 190] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},220],[{x},100]]}}"#));
    }
    let first = h.state_mut().cad.run("connector", json!({"layout": "pins", "pins": 12, "line": [[95, 150], [155, 150]]})).unwrap();
    assert_eq!(pins(&first), ["1", "2", "3", "4", "5", "6"], "{first}");
    let device = first["device"].clone();
    // The part marks the next four 7, 11, 9 and 12; `pin` is the first, `names` the group.
    let want: Vec<String> = ["7", "11", "9", "12"].map(String::from).to_vec();
    let second = h
        .state_mut()
        .cad
        .run("connector", json!({"device": device, "layout": "pins", "line": [[155, 150], [195, 150]], "pin": want[0], "names": want}))
        .unwrap();
    assert_eq!(pins(&second), want, "the group takes the names given, in order: {second}");
}

/// Where a pin of `side` in a `connector` reply is drawn: its connection points, in the order of the wires.
fn drawn_at(h: &mut H, v: &Value, side: &str) -> Vec<ecad_model::Pt> {
    let d = doc(h);
    let of = |p: &Value| {
        let t = ecad_model::ConnectionPointId::parse(p["connection_point"].as_str().unwrap()).unwrap();
        let (_, r) = d.representations().iter().find(|(_, r)| r.connection_points.contains_key(&t)).expect("the pin is drawn");
        let ecad_model::ItemKind::Symbol(s) = &d.items()[&r.items[0]].kind else { panic!("a pin is a symbol") };
        s.placement.apply(r.connection_points[&t])
    };
    v["connection_points"].as_array().unwrap().iter().filter(|p| p["side"] == json!(side)).map(of).collect()
}

/// Two wires down the page and one across it, clear of the demo's drawing.
fn wires_both_ways(h: &mut H, title: &str) {
    new_page(h, title);
    for w in ["[[100,220],[100,100]]", "[[110,220],[110,100]]", "[[150,150],[250,150]]"] {
        ok(h, &format!(r#"wire {{"points":{w}}}"#));
    }
}

/// `swap` and `rotation` 180 each put the plug where the socket was on every wire the line cuts, wires down the page
/// and across it alike; both together leave the halves as they were. The wires still land on the pins.
#[test]
fn pins_on_wires_are_placed_swapped_and_turned() {
    let tmp = tempfile::Builder::new().prefix("ecad-connector-turn-").tempdir().unwrap();
    let mut h = opened(&demo_file(tmp.path()));
    let (down, across) = (json!([[95, 150], [115, 150]]), json!([[200, 160], [200, 140]]));
    for (extra, reversed) in
        [(json!({}), false), (json!({"swap": true}), true), (json!({"rotation": 180}), true), (json!({"rotation": 180, "swap": true}), false)]
    {
        wires_both_ways(&mut h, "Pump lead");
        for line in [&down, &across] {
            let mut p = json!({"halves": "both", "family": "plain", "pins": 2, "layout": "pins", "line": line});
            p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let v = h.state_mut().cad.run("connector", p).unwrap();
            h.run_steps(2);
            let (sockets, plugs) = (drawn_at(&mut h, &v, "socket"), drawn_at(&mut h, &v, "plug"));
            assert_eq!(sockets.len(), plugs.len(), "{v}");
            assert!(!sockets.is_empty(), "{v}");
            for (s, p) in sockets.iter().zip(&plugs) {
                // The socket reads first (above, or on the left) unless reversed.
                let first = if s.near(ecad_model::Pt::new(p.x, s.y), 1e-6) { s.y > p.y } else { s.x < p.x };
                assert_eq!(first, !reversed, "{extra} on {line}: socket {s:?}, plug {p:?}");
            }
        }
        let d = doc(&mut h);
        let number = ecad_model::document::book::page_number(&d, *d.page_order().last().unwrap());
        let loose = h.state_mut().cad.run("checks", json!({"kinds": ["loose-wire", "drawn-away"]})).unwrap();
        let here: Vec<&Value> = loose["checks"].as_array().unwrap().iter().filter(|c| c["page"] == json!(number)).collect();
        assert!(here.is_empty(), "{extra}: the wires land on the pins: {here:?}");
    }
    // A quarter turn would take a pin off its wire.
    wires_both_ways(&mut h, "Pump lead");
    let before = doc(&mut h).devices().len();
    let e = h.state_mut().cad.run("connector", json!({"layout": "pins", "line": down, "rotation": 90})).unwrap_err().to_string();
    assert!(e.contains("180"), "the refusal says what a pin on a wire takes: {e}");
    assert_eq!(doc(&mut h).devices().len(), before);
}

/// In the tool, X swaps the halves and R turns the pins before the line across the wires is drawn, or half way.
#[test]
fn the_connector_tool_swaps_and_turns_pins_while_placing() {
    use ecad_canvas::{Input, geom::Vec2};
    let tmp = tempfile::Builder::new().prefix("ecad-connector-tool-").tempdir().unwrap();
    let mut h = opened(&demo_file(tmp.path()));
    for (keys, half_way, reversed) in [(vec![], vec![], false), (vec!["X"], vec![], true), (vec![], vec!["R"], true), (vec!["R"], vec!["X"], false)] {
        wires_both_ways(&mut h, "Pump lead");
        let known: Vec<_> = doc(&mut h).devices().keys().copied().collect();
        let s = &mut h.state_mut().cad.session;
        s.start("connector").unwrap();
        // A new connector, both halves, Plain, 4 pins, numbers, then pin by pin.
        for k in ["New", "Both", "Plain", "4", "Numbers", "Pins"].into_iter().chain(keys.iter().copied()) {
            s.input(Input::Keyword(k.into())).unwrap();
        }
        s.input(Input::Point(Vec2::new(95.0, 150.0))).unwrap();
        for k in &half_way {
            s.input(Input::Keyword((*k).into())).unwrap();
        }
        // While the line is drawn, each half's name stands at its end of the pin.
        let marks = s.preview(Vec2::new(115.0, 150.0));
        let mark = |name: &str| {
            let y = marks.iter().find_map(|e| match &e.kind {
                ecad_canvas::doc::EntityKind::Text(t) if t.value == name => Some(t.insert.y),
                _ => None,
            });
            y.unwrap_or_else(|| panic!("{name} is not shown"))
        };
        assert_eq!(mark("S") < mark("P"), reversed, "the preview shows it: {keys:?} then {half_way:?}");
        // What the line cuts is said under the pointer: the prompt stands above it.
        let said = marks.iter().find_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if t.value.contains("wires") => Some(t.insert.y),
            _ => None,
        });
        assert!(said.is_some_and(|y| y < 150.0), "{said:?}");
        s.input(Input::Point(Vec2::new(115.0, 150.0))).unwrap();
        s.input(Input::Enter).unwrap();
        h.run_steps(2);
        let d = doc(&mut h);
        let made = d.devices().keys().find(|c| !known.contains(c)).copied().expect("a connector was placed");
        let points: Vec<Value> = d
            .connection_points_of(made)
            .filter_map(|(t, _)| Some(json!({"connection_point": t.hex(), "side": ecad_electrical::connectors::side_of(&d, t)?})))
            .collect();
        let v = json!({"connection_points": points});
        let top = |ps: Vec<ecad_model::Pt>| ps.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let (socket, plug) = (top(drawn_at(&mut h, &v, "socket")), top(drawn_at(&mut h, &v, "plug")));
        assert_eq!(socket < plug, reversed, "{keys:?} then {half_way:?}: socket at {socket}, plug at {plug}");
    }
}
