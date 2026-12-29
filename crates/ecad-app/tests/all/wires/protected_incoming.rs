//! What the incoming supply is protected at, on a page added to the demo: the wires and cables from it are sized for that up
//! to the first protective device drawn (docs/user/checks/ratings.md, "Wire or cable rated below its protective device").

use ecad_app::settings::potentials::INCOMING_PROTECTED_AT;
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::fed_by_supply::manual;
use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::{clamps, lamp, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;
use crate::common::ById;

/// What the incoming supply is protected at.
fn incoming(h: &mut H, at: &str) {
    run(h, "setdefault", json!({"key": "wiring.incoming_protected_at", "value": at}));
}

/// Potential `name` given `fields`.
pub(super) fn potential(h: &mut H, name: &str, fields: &Value) -> Result<Value, String> {
    with_potentials(h, name, fields, &[])
}

/// Potential `name` given `fields`, and the potentials `more` added.
pub(super) fn with_potentials(h: &mut H, name: &str, fields: &Value, more: &[Value]) -> Result<Value, String> {
    let mut rows = run(h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["follows_incoming"] == json!(true) {
            r.remove("supply");
        }
        if r["name"] == json!(name) {
            r.extend(fields.as_object().unwrap().clone());
            r.retain(|_, v| !v.is_null());
        }
    }
    rows.as_array_mut().unwrap().extend(more.iter().cloned());
    h.state_mut().cad.run("wiresettings", json!({"potentials": rows})).map_err(|e| e.to_string())
}

fn under(h: &mut H, amps: &str) -> Vec<String> {
    rows(h, "rating-under").into_iter().filter(|r| r.contains(&format!("carries {amps} A"))).collect()
}

/// L1 feeds the terminal -X92:1, that the 6 A breaker -Q95, and it a lamp. The wires carry 24 A, 23 A and 5 A.
#[test]
fn wires_from_the_incoming_supply_are_sized_for_what_it_is_protected_at() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    run(h, "setdefault", json!({"key": "wiring.incoming_supply", "value": "400/230 V 3~ 50 Hz"}));
    let page: ecad_model::PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Incoming"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let ([fed, out], _) = clamps(h, page, "terminal_block_disconnect", [70.0, 230.0]);
    run(h, "place", json!({"symbol": "mcb1", "at": [70.0, 190.0], "tag": "Q95"}));
    let q95 = device(h, "Q95");
    run(h, "setprop", json!({"device": q95.hex(), "key": "rating", "value": "C6"}));
    let up = [fed[0], fed[1] + 25.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    let (line_side, load_side) = (pin(h, page, "Q95", "1"), pin(h, page, "Q95", "2"));
    let first = line(h, &[up, fed], Some("L1")).unwrap();
    let second = line(h, &[out, line_side], None).unwrap();
    let x1 = lamp(h, page, "H95", [70.0, 140.0], "1");
    let past = line(h, &[load_side, x1], None).unwrap();
    for (w, amps) in [(first, "24"), (second, "23"), (past, "5")] {
        manual(h, w, amps);
    }

    // Blank: nothing is judged by it, and the wires are counted as before.
    assert!(under(h, "24").is_empty() && under(h, "23").is_empty());
    let count = |h: &mut H| rows(h, "rating-no-device");
    let blank = count(h);
    assert!(!blank.is_empty());

    // 32 A in full, though a 6 A breaker follows; past the breaker its own 6 A counts.
    incoming(h, "32 A");
    let row = under(h, "24");
    assert!(row.len() == 1 && row[0].ends_with("carries 24 A; the incoming supply is protected at 32 A"), "{row:?}");
    assert_eq!(under(h, "23").len(), 1, "through the terminal");
    let row = under(h, "5");
    assert!(row.len() == 1 && row[0].ends_with("carries 5 A; -Q95 is 6 A"), "{row:?}");
    assert_ne!(count(h), blank, "they have a protective device upstream");
    incoming(h, "20");
    assert!(under(h, "24").is_empty() && under(h, "23").is_empty());

    // A core of a cable is judged as a wire is.
    let y = (up[1] + fed[1]) / 2.0;
    let v = run(h, "cableslash", json!({"from": [fed[0] - 2.0, y], "to": [fed[0] + 2.0, y], "tag": "-W95"}));
    run(h, "rating", json!({"cable": v["cable"], "basis": "manual", "manual": "19"}));
    let row = under(h, "19");
    assert!(row.len() == 1 && row[0].ends_with("the incoming supply is protected at 20 A"), "{row:?}");

    incoming(h, "none");
    assert!(under(h, "19").is_empty() && under(h, "23").is_empty());

    // L1 on a supply of its own goes by its own, whatever the incoming supply is protected at.
    incoming(h, "20 A");
    let refused = potential(h, "L1", &json!({"protected_at": "50 A"})).unwrap_err();
    assert!(refused.contains("follows the incoming supply"), "{refused}");
    potential(h, "L1", &json!({"follows_incoming": null, "supply": "230 V 1~ 50 Hz"})).unwrap();
    h.run_steps(2);
    assert!(under(h, "19").is_empty(), "its own is not typed");
    potential(h, "L1", &json!({"protected_at": "50 A"})).unwrap();
    h.run_steps(2);
    let row = under(h, "23");
    assert!(row.len() == 1 && row[0].ends_with("L1 is protected at 50 A"), "{row:?}");

    // With no rating of its own a wire is counted while something says what it is sized for.
    let unrated = |h: &mut H| rows(h, "rating-no-data").iter().filter_map(|r| r.split(' ').next()?.parse::<usize>().ok()).sum::<usize>();
    incoming(h, "32 A");
    let rated = unrated(h);
    run(h, "rating", json!({"wire": second.hex(), "basis": null, "manual": null}));
    assert_eq!(unrated(h), rated + 1);
    incoming(h, "none");
    let blank = unrated(h);
    incoming(h, "32 A");
    assert_eq!(unrated(h), rated + 1);
    assert!(blank <= rated, "nothing says what it is sized for: {blank}");
}

/// Typed over the potentials table: one undo step, shown again as a current, and a word that is none is refused there.
#[test]
fn what_the_incoming_supply_is_protected_at_is_typed_beside_it() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    h.state_mut().open_potentials();
    h.run_steps(6);
    let shown = |h: &mut H| run(h, "wiresettings", json!({}))["incoming"]["protected_at"].clone();
    assert_eq!(shown(h), Value::Null, "blank by default");
    let typed = |h: &mut H, text: &str| {
        h.get_by_id(INCOMING_PROTECTED_AT).click();
        h.run_steps(2);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
        h.get_by_id(INCOMING_PROTECTED_AT).type_text(text);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(6);
    };
    typed(h, "32");
    assert_eq!(shown(h), json!(32.0));
    typed(h, "lots");
    assert_eq!(shown(h), json!(32.0));
    assert!(h.query_all_by_label_contains("Protected at is a current above 0 A").next().is_some(), "refused under it");
}
