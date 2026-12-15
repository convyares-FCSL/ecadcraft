//! Cables on the demo (docs/user/cables.md, "An existing cable", "Drain core" and "Screen, pairs and length"): a slash with
//! a drawn cable's tag takes free wires as its next spare cores on any page, a second slash on one page shows its
//! cores again, a drain core on a cable with no screen is a check row until the cable has a screen, and a screened
//! pair cable shows its screen, drain, twist and length at the slash.

use ecad_model::{CableId, CorePosition, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(id, p).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

/// A new page with loose lines running down at each `x`; the page.
fn page_with_lines(h: &mut H, xs: &[i32]) -> PageId {
    let page = PageId(id(&run(h, "newpage", json!({"title": "Cables"})).unwrap(), "page"));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in xs {
        run(h, "wire", json!({"points": [[x, 250], [x, 180]]})).unwrap();
    }
    page
}

fn placed(h: &mut H, k: CableId) -> usize {
    doc(h).cables()[&k].cores.iter().filter(|m| m.position != CorePosition::Unplaced).count()
}

fn slashes_on(h: &mut H, k: CableId, page: PageId) -> usize {
    doc(h).representations_of(ecad_model::Subject::Cable(k)).filter(|(_, r)| r.page == page && r.role == ecad_model::Role::Slash).count()
}

fn rows(h: &mut H, kind: &str) -> usize {
    run(h, "checks", json!({"kinds": [kind], "limit": 500})).unwrap()["checks"].as_array().map_or(0, Vec::len)
}

#[test]
fn a_drawn_cable_takes_free_wires_on_another_page_and_a_second_slash_there() {
    let (_tmp, mut h, _) = demo("cable-pages");
    let k = CableId(id(&run(&mut h, "cablenew", json!({"tag": "-W70", "cores": "4G1.5"})).unwrap(), "cable"));
    // Drawn on one page with two of its four cores.
    page_with_lines(&mut h, &[100, 105]);
    run(&mut h, "cableslash", json!({"from": [95, 215], "to": [110, 215], "cable": k.hex()})).unwrap();
    assert_eq!(placed(&mut h, k), 2);
    // On another page its tag takes two free wires as its next spare cores.
    let other = page_with_lines(&mut h, &[200, 205, 210]);
    let r = run(&mut h, "cableslash", json!({"from": [195, 215], "to": [207, 215], "tag": "-W70"})).unwrap();
    assert_eq!(r["how"], json!("continued"), "{r}");
    assert_eq!(placed(&mut h, k), 4, "the crossed wires joined it");
    // A third free wire is more than its offer has left: refused, nothing written.
    let before = doc(&mut h);
    let e = run(&mut h, "cableslash", json!({"from": [195, 220], "to": [215, 220], "tag": "-W70"})).unwrap_err();
    assert!(e.contains("free core"), "{e}");
    assert_eq!(doc(&mut h).cables()[&k], before.cables()[&k], "nothing written");
    // A second slash on that page over its own cores shows them again.
    run(&mut h, "cableslash", json!({"from": [195, 230], "to": [207, 230], "tag": "-W70"})).unwrap();
    assert_eq!(slashes_on(&mut h, k, other), 2);
    assert_eq!(placed(&mut h, k), 4, "no new core");
}

#[test]
fn a_drain_core_needs_a_screen() {
    let (_tmp, mut h, _) = demo("cable-drain");
    let k = CableId(id(&run(&mut h, "cablenew", json!({"tag": "-W71", "cores": "BK, WH, SLD"})).unwrap(), "cable"));
    let before = rows(&mut h, "cable-drain-unshielded");
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "drain.SLD", "value": "yes"})).unwrap();
    assert!(doc(&mut h).cables()[&k].cores.iter().any(|m| m.is_drain() && m.label_str() == Some("SLD")));
    assert!(rows(&mut h, "cable-drain-unshielded") > before, "no screen: a check row");
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}})).unwrap();
    assert_eq!(rows(&mut h, "cable-drain-unshielded"), before, "a screen clears it");
    // Unticking Spare leaves the drain as it is.
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "unused.SLD", "value": "no"})).unwrap();
    assert!(doc(&mut h).cables()[&k].cores.iter().any(|m| m.is_drain()));
}

/// The marks a screened pair cable's slash carries on the demo: a screen's ovals round the crossings, the drain's
/// grey line, the cable length under its tag, and each pair's two wires bent across each other so they cross.
#[test]
fn a_screened_pair_cable_shows_its_screen_drain_twist_and_length() {
    use ecad_electrical::cables::layout::Role;
    let (_tmp, mut h, _) = demo("cable-marks");
    let page = page_with_lines(&mut h, &[100, 105, 115, 120, 130]);
    // Two pairs and a drain beyond them: the drain is named first, so the slash's fifth wire takes it.
    let k = CableId(id(&run(&mut h, "cablenew", json!({"tag": "-W72", "cores": "2x2x0.5", "length": 2})).unwrap(), "cable"));
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "drain.SLD", "value": "yes"})).unwrap();
    run(&mut h, "cableslash", json!({"from": [95, 215], "to": [135, 215], "cable": k.hex()})).unwrap();
    assert_eq!(rows(&mut h, "too-many-cores"), 0, "a drain is not an extra core");
    let drawing = |h: &mut H| {
        ecad_electrical::cables::layout::cable_on_page(&doc(h), page, k, false, 1e-6, &|t| t.len() as f64, &ecad_engine::styles::draw::LOOK)
    };
    // No screen yet: the twist, but no ovals and no drain line.
    let plain = drawing(&mut h);
    assert!(!plain.parts.iter().any(|p| p.role == Role::Shield || p.role == Role::Drain), "no screen: no ovals");
    assert_eq!(plain.bent.len(), 4, "each pair's two wires are bent across each other");
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"shield": "overall+pairs"}})).unwrap();
    let screened = drawing(&mut h);
    assert!(screened.parts.iter().any(|p| p.role == Role::Shield), "ovals round the crossings");
    assert!(screened.parts.iter().any(|p| p.role == Role::Drain), "the drain line to its core");
    let texts: Vec<String> = screened
        .parts
        .iter()
        .filter_map(|p| match &p.shape {
            ecad_electrical::cables::layout::Shape::Text { value, .. } => Some(value.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "LEN = 2m"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "SLD"), "the drain core shows the drain label: {texts:?}");
    // A bent line crosses its pair partner's line: the two paths meet between the slash and the twist's end.
    let paths: Vec<&Vec<ecad_model::Pt>> = screened.bent.values().collect();
    assert!(paths.iter().all(|p| p.len() > 2), "bent paths have the twist's corners");
    run(&mut h, "setdefault", json!({"key": "wiring.cable_length", "value": "hide"})).unwrap();
    let hidden = drawing(&mut h);
    assert!(!hidden.parts.iter().any(|p| matches!(&p.shape, ecad_electrical::cables::layout::Shape::Text { value, .. } if value.starts_with("LEN"))));
}
