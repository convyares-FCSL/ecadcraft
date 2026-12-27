//! A cable's volt drop on the demo project assumes nothing (docs/user/circuits.md, "Volt drop"): its supply comes from
//! its potentials and loads or what is typed on it, never from the project's default, and loads whose current is not known
//! are never counted as nothing.
//!
//! **Every resistance here is made up**: 12 Ω/km for 1.5 mm² at 20 °C; at the cable's 70 °C × (1 + 0.00393 × 50) =
//! 1.1965: 14.358 Ω/km.

use ecad_app::shell::ListsView;
use ecad_model::CableId;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::wires::rating::{H, show};
use crate::wires::volt_drop::{all_supplies, close, demo, device, draws, erase, rows, run, wire};

/// A 1.5 mm² cable `tag` of `metres` slashed over the demo's one wire from `a` to `b`.
fn cable_over(h: &mut H, a: &str, b: &str, tag: &str, metres: &str) -> CableId {
    let w = wire(h, a, b);
    let d = doc(h);
    let (page, at, along) = ecad_electrical::wires::routes::routes_of_wire(&d, w)
        .into_iter()
        .flat_map(|r| {
            let r = &d.routes()[&r];
            r.points.windows(2).map(|s| (r.page, s[0], s[1])).collect::<Vec<_>>()
        })
        .map(|(page, p, q)| {
            let (p, q) = ((p.x, p.y), (q.x, q.y));
            (page, ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0), (q.0 - p.0, q.1 - p.1))
        })
        .max_by(|a, b| a.2.0.hypot(a.2.1).total_cmp(&b.2.0.hypot(b.2.1)))
        .unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    // Across the line, 2 mm to each side of it.
    let l = along.0.hypot(along.1);
    let (x, y) = (-along.1 / l * 2.0, along.0 / l * 2.0);
    let v = run(h, "cableslash", json!({"from": [at.0 - x, at.1 - y], "to": [at.0 + x, at.1 + y], "tag": tag}));
    let k: CableId = serde_json::from_value(v["cable"].clone()).unwrap();
    assert_eq!(doc(h).cables()[&k].cores.iter().filter(|c| c.wire().is_some()).count(), 1, "one core drawn");
    set(h, k, "cores", "3G1.5");
    set(h, k, "length", metres);
    k
}

fn set(h: &mut H, k: CableId, key: &str, value: &str) {
    run(h, "setprop", json!({"cable": k.hex(), "key": key, "value": value}));
}

/// The cable's volt drop as `ratings` answers it, or what is missing for one.
fn drop_of(h: &mut H, k: CableId) -> Result<Value, Vec<String>> {
    let r = run(h, "ratings", json!({"cable": k.hex()}))["ratings"][0].clone();
    if r["voltdrop"].is_null() {
        return Err(r["no_voltdrop"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect());
    }
    Ok(r["voltdrop"].clone())
}

fn said(v: &Value) -> [&str; 4] {
    ["shown", "supply", "supply_from", "why"].map(|k| v[k].as_str().unwrap_or_default())
}

fn cables_missing(h: &mut H) -> Vec<String> {
    rows(h, "voltdrop-missing").into_iter().filter(|r| r.starts_with("Cables")).collect()
}

/// A cable with the line to the 230 V power supply and no neutral core: the load is on L1 and N, so it is worked out at
/// 230 V single-phase, not at a default 400 V three-phase.
#[test]
fn a_line_with_no_neutral_core_is_counted_as_its_load_is_connected() {
    let (_tmp, mut h) = demo(Deltas::default());
    let k = cable_over(&mut h, "Q02:2", "G01:L", "-W90", "20 m");
    run(&mut h, "rating", json!({"cable": k.hex(), "current_drawn": "2"}));
    assert_eq!(drop_of(&mut h, k), Err(vec!["supply".into()]), "the project's default supply does not stand in");
    assert!(cables_missing(&mut h).contains(&"Cables with no volt drop, no supply typed for the potential: 2".to_string()), "it and -W01");
    all_supplies(&mut h);
    // 2 × 14.358 Ω/km × 2 A × 20 m / 1000 = 1.14864 V; of 230 V, 0.499 %. (At 400 V three-phase it read 0.25 %.)
    let v = drop_of(&mut h, k).unwrap();
    close(v["volts"].as_f64().unwrap(), 1.14864);
    assert_eq!(said(&v), ["0.5 %", "230 V 1~", "from L1", "typed"]);
    // The neutral cut off the power supply: nothing says single- or three-phase any more.
    let n = wire(&mut h, "Q02:4", "G01:N");
    erase(&mut h, n);
    assert_eq!(drop_of(&mut h, k), Err(vec!["phases".into()]));
    assert!(cables_missing(&mut h).contains(&"Cables with no volt drop, single- or three-phase not known: 1".to_string()));
    // Typed on the cable, both together; one alone leaves the other missing.
    run(&mut h, "rating", json!({"cable": k.hex(), "voltage": 230}));
    assert_eq!(drop_of(&mut h, k), Err(vec!["phases".into()]));
    run(&mut h, "rating", json!({"cable": k.hex(), "voltage": null, "system": "ac1"}));
    assert_eq!(drop_of(&mut h, k), Err(vec!["voltage".into()]));
    run(&mut h, "rating", json!({"cable": k.hex(), "voltage": 230}));
    assert_eq!(said(&drop_of(&mut h, k).unwrap()), ["0.5 %", "230 V 1~", "set here", "typed"]);
}

/// The cable from -Q03 feeds the coil -K01 and the lamp -H01, whose current is not known.
#[test]
fn a_load_with_no_current_is_not_counted_as_nothing() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("2"));
    let k = cable_over(&mut h, "Q03:2", "S01:11", "-W91", "10 m");
    // The coil alone: 2 × 14.358 × 2 A × 10 m / 1000 = 0.57432 V, 2.39 % of 24 V: within 5 %, so it proves nothing.
    assert_eq!(drop_of(&mut h, k), Err(vec!["current".into()]));
    assert!(cables_missing(&mut h).iter().any(|r| r.starts_with("Cables with no volt drop, current drawn not known: ")));
    // At 40 m the coil alone drops four times that, 9.572 %: over the limit whatever the lamp draws.
    set(&mut h, k, "length", "40 m");
    let v = drop_of(&mut h, k).unwrap();
    close(v["volts"].as_f64().unwrap(), 2.29728);
    assert_eq!(said(&v), ["at least 9.6 %", "24 V DC", "from 24V", "known loads only"]);
    let over = rows(&mut h, "voltdrop-over");
    assert!(
        matches!(over.as_slice(), [r] if r.contains("-W91 drops at least 9.6 % at 2 A") && r.contains("limit 5 %") && !r.contains("would drop")),
        "{over:?}"
    );
    // The breaker's rating stands for a load that is not all known, and says so: it reads high.
    // 2 × 14.358 × 4 A × 10 m / 1000 = 1.14864 V, 4.786 %; at 15 m half as much again, 7.18 %.
    let q = device(&mut h, "Q03");
    run(&mut h, "setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"}));
    set(&mut h, k, "length", "10 m");
    let v = drop_of(&mut h, k).unwrap();
    close(v["volts"].as_f64().unwrap(), 1.14864);
    assert_eq!(said(&v), ["4.8 %", "24 V DC", "from 24V", "-Q03 rating"]);
    set(&mut h, k, "length", "15 m");
    let over = rows(&mut h, "voltdrop-over");
    assert!(matches!(over.as_slice(), [r] if r.contains("-W91 would drop 7.2 % at 4 A, the rating of -Q03 (current drawn not known)")), "{over:?}");
    // Every load known: 2 × 14.358 × 2.3 A × 10 m / 1000 = 0.660468 V, 2.75 %.
    draws(&mut h, "H01", Some("0.3"));
    set(&mut h, k, "length", "10 m");
    let v = drop_of(&mut h, k).unwrap();
    close(v["volts"].as_f64().unwrap(), 0.660468);
    assert_eq!(said(&v), ["2.8 %", "24 V DC", "from 24V", "from Power"]);
}

/// The motor's cable, three lines and everything known.
#[test]
fn a_three_phase_cable_with_everything_known_is_worked_out() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "M01", Some("3"));
    let k = doc(&mut h).cables_tagged("-W01")[0];
    set(&mut h, k, "length", "12 m");
    // √3 × 14.358 × 3 A × 12 m / 1000 = 0.895277 V; of 400 V, 0.224 %.
    let v = drop_of(&mut h, k).unwrap();
    close(v["volts"].as_f64().unwrap(), 0.895277);
    assert_eq!(said(&v), ["0.2 %", "400 V 3~", "from L1\u{2013}L3", "from Power"]);
    assert!(cables_missing(&mut h).is_empty(), "nothing is missing");
}

/// Wiring ▸ Cables, the Rating section: what is missing, then what a figure rests on.
#[test]
fn the_rating_section_says_what_a_cables_figure_rests_on() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("2"));
    let k = cable_over(&mut h, "Q03:2", "S01:11", "-W91", "10 m");
    // Tall enough for the whole Rating section.
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Cables);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([at]);
    h.run_steps(8);
    let shot = |h: &H, name: &str| {
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
        }
    };
    shot(&h, "wir43-1.png");
    set(&mut h, k, "length", "40 m");
    h.run_steps(6);
    shot(&h, "wir43-2.png");
    let at_least = h.query_by_label_contains("Volt drop: at least 9.6 %").is_some();
    let q = device(&mut h, "Q03");
    run(&mut h, "setprop", json!({"device": q.hex(), "key": "rating", "value": "C4"}));
    set(&mut h, k, "length", "10 m");
    h.run_steps(6);
    shot(&h, "wir43-3.png");
    assert!(at_least, "the known loads alone are over the limit");
    assert!(h.query_by_label_contains("Volt drop: 4.8 %").is_some(), "a figure at the breaker's rating");
    assert!(h.query_by_label("Worked out at: 4 A -Q03 rating").is_some(), "which it says it rests on");
    run(&mut h, "setprop", json!({"device": q.hex(), "key": "rating", "value": null}));
    h.run_steps(6);
    assert!(h.query_by_label("Volt drop: \u{2014} current drawn not known").is_some(), "no figure from some of the loads");
}

/// A cable whose potentials give no supply: its voltage and system typed in its Rating section give the volt drop, and
/// cleared there the potentials say it again. Each is one step of undo.
#[test]
fn a_cables_voltage_and_system_are_typed_in_its_rating_section() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let k = cable_over(&mut h, "Q02:2", "G01:L", "-W90", "20 m");
    run(&mut h, "rating", json!({"cable": k.hex(), "current_drawn": "2"}));
    assert_eq!(drop_of(&mut h, k), Err(vec!["supply".into()]));
    show(&mut h, ListsView::Cables);
    let row = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([row]);
    h.run_steps(8);
    let before = crate::canvas::mouse::head(&mut h);
    let entry = "ecad.project.detail.rating.typed_voltage";
    let enter = |h: &mut H, text: &str| {
        h.get_by_id(entry).focus();
        h.run_steps(1);
        let modifiers = eframe::egui::Modifiers::COMMAND;
        h.event(eframe::egui::Event::Key { key: eframe::egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers });
        if text.is_empty() {
            h.key_press(eframe::egui::Key::Delete);
        } else {
            h.get_by_id(entry).type_text(text);
        }
        h.run_steps(1);
        h.key_press(eframe::egui::Key::Enter);
        h.run_steps(6);
    };
    enter(&mut h, "230 V");
    h.get_by_id("ecad.project.detail.rating.system").scroll_to_me();
    h.run_steps(4);
    h.get_by_id("ecad.project.detail.rating.system").click();
    h.run_steps(4);
    h.get_by_label("Single-phase AC").click();
    h.run_steps(6);
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 2, "one step each");
    let v = drop_of(&mut h, k).unwrap();
    assert_eq!((v["supply"].as_str(), v["supply_from"].as_str()), (Some("230 V 1~"), Some("set here")));
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wires-rating-supply.png"));
    }
    enter(&mut h, "");
    h.get_by_id("ecad.project.detail.rating.system").scroll_to_me();
    h.run_steps(4);
    h.get_by_id("ecad.project.detail.rating.system").click();
    h.run_steps(4);
    h.get_by_label("From the potentials").click();
    h.run_steps(6);
    assert_eq!(drop_of(&mut h, k), Err(vec!["supply".into()]), "the potentials say it again");
}
