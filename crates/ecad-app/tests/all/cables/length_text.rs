//! A cable drawn as text shows its length (docs/user/cables.md, "Drawn as text"): `LEN = 1m` beside its core line, on
//! the other side of the wire, from the cable's typed length; none while it has no length. The project's **Cable length**
//! setting hides it, as it hides the length at a slash.

use ecad_canvas::doc::EntityKind;
use ecad_model::{PageId, WireId};
use serde_json::json;

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// The texts drawn on `page` that start with `start`, with their insert x.
fn texts(h: &mut H, page: PageId, start: &str) -> Vec<(String, f64)> {
    let p = h.state_mut().project().unwrap().clone();
    let ents = p.read(&mut h.state_mut().cad.session, |p, pg| pg.entities_of(p, page)).unwrap();
    ents.iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) if t.value.starts_with(start) => Some((t.value.clone(), t.insert.x)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_text_cable_shows_its_length_beside_its_core_line_until_the_project_hides_lengths() {
    let (_tmp, mut h, _) = demo("cable-length-text");
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    // One wire, clear of the demo's drawing, made a one-core cable drawn as text.
    crate::common::points_at(h.state_mut(), &[(150.0, 150.0), (150.0, 175.0)]);
    let before: Vec<WireId> = doc(&mut h).wires().keys().copied().collect();
    ok(&mut h, r#"wire {"points":[[150,150],[150,175]]}"#);
    let w = doc(&mut h).wires().keys().find(|w| !before.contains(w)).copied().unwrap();
    h.state_mut().cad.run("cableadd", json!({"wires": [w.hex()], "tag": "W73"})).unwrap();
    let k = doc(&mut h).cables_of(w)[0];
    h.state_mut().cad.run("cableview", json!({"cable": k.hex(), "view": "text"})).unwrap();
    h.run_steps(2);
    assert!(texts(&mut h, page, "LEN").is_empty(), "no length typed: no length text");

    h.state_mut().cad.run("cableedit", json!({"cable": k.hex(), "set": {"length": "1"}})).unwrap();
    h.run_steps(2);
    let len = texts(&mut h, page, "LEN");
    assert_eq!(len.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["LEN = 1m"], "the typed metres, once");
    let line = texts(&mut h, page, "-W73");
    let [(_, lx)] = line.as_slice() else { panic!("the core line: {line:?}") };
    assert!((len[0].1 - 150.0) * (lx - 150.0) < 0.0, "the length sits on the other side of the wire from the core line: {len:?} {line:?}");

    // One cable's length text can be hidden alone: its core lines stay, another cable's length stays.
    h.state_mut().cad.run("showtext", json!({"kind": "cable_length", "show": "no", "cable": k.hex()})).unwrap();
    h.run_steps(2);
    assert!(texts(&mut h, page, "LEN").is_empty(), "hidden for the cable");
    assert_eq!(texts(&mut h, page, "-W73").len(), 1, "the core line stays");
    h.state_mut().cad.run("showtext", json!({"kind": "cable_length", "show": null, "cable": k.hex()})).unwrap();
    h.run_steps(2);
    assert_eq!(texts(&mut h, page, "LEN").len(), 1, "back when the cable inherits again");

    // The project's Cable length setting hides it too.
    h.state_mut().cad.run("setdefault", json!({"key": "wiring.cable_length", "value": "hide"})).unwrap();
    h.run_steps(2);
    assert!(texts(&mut h, page, "LEN").is_empty(), "hidden for the project");
}

/// The length goes beside the core nearest to where it is put, by command or dragged, stays there, and goes back.
#[test]
fn a_cables_length_is_moved_along_its_cores() {
    let (_tmp, mut h, _) = demo("cable-length-moved");
    ok(&mut h, r#"newpage {"title":"Lengths"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let before: Vec<WireId> = doc(&mut h).wires().keys().copied().collect();
    for x in [150.0, 180.0] {
        crate::common::points_at(h.state_mut(), &[(x, 100.0), (x, 200.0)]);
        h.state_mut().cad.run("wire", json!({"points": [[x, 100.0], [x, 200.0]]})).unwrap();
    }
    let made: Vec<String> = doc(&mut h).wires().keys().filter(|w| !before.contains(w)).map(|w| w.hex()).collect();
    let k = h.state_mut().cad.run("cableadd", json!({"wires": made, "tag": "W74"})).unwrap()["cable"].clone();
    h.state_mut().cad.run("cableview", json!({"cable": k, "view": "text"})).unwrap();
    h.state_mut().cad.run("cableedit", json!({"cable": k, "set": {"length": "1"}})).unwrap();
    h.run_steps(2);
    let length = |h: &mut H| {
        let p = h.state_mut().project().unwrap().clone();
        let ents = p.read(&mut h.state_mut().cad.session, |p, pg| pg.entities_of(p, page)).unwrap();
        let found: Vec<_> = ents
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Text(t) if t.value.starts_with("LEN") => Some((e.handle, t.insert.x, t.insert.y)),
                _ => None,
            })
            .collect();
        assert_eq!(found.len(), 1, "once a page");
        found[0]
    };
    let (_, x0, y0) = length(&mut h);
    // Beside the other core, further down.
    let near = if x0 > 165.0 { 150.0 } else { 180.0 };
    h.state_mut().cad.run("textplace", json!({"kind": "cable_length", "cable": k, "at": [near, 120.0]})).unwrap();
    h.run_steps(2);
    let (handle, x1, y1) = length(&mut h);
    assert!((x1 - near).abs() < 8.0 && y1 < y0 - 10.0, "beside the core it was put at: {x1}, {y1}");
    // Dragged up along that core: one change.
    let head = crate::canvas::mouse::head(&mut h);
    ok(&mut h, &format!("move {{\"handles\":[{}],\"delta\":[0,50]}}", handle.0));
    h.run_steps(2);
    let (_, x2, y2) = length(&mut h);
    assert!((x2 - x1).abs() < 0.1 && (y2 - y1 - 50.0).abs() < 0.1, "dropped 50 mm further up: {x2}, {y2}");
    assert_eq!(crate::canvas::mouse::head(&mut h), head + 1);
    h.state_mut().cad.run("textplace", json!({"kind": "cable_length", "cable": k, "reset": true})).unwrap();
    h.run_steps(2);
    let (_, x3, y3) = length(&mut h);
    assert!((x3 - x0).abs() < 1e-6 && (y3 - y0).abs() < 1e-6, "the automatic place is back");
}
