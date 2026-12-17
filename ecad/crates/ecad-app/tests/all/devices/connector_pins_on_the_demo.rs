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
