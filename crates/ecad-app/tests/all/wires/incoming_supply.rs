//! The project's incoming supply on the demo (docs/user/wires.md, "The potentials table"): picked over the potentials
//! table, it fills the mains potentials in one step; a potential with a voltage of its own keeps it; the volt drops and
//! the loaded conductors follow; a company's standard carries one into a new project.
//!
//! **Every resistance and capacity here is made up** ([`super::volt_drop`]).

use ecad_app::settings::potentials::INCOMING;
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{close, demo, draws, rows, run, wire};
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, head};

const EUROPE: &str = "400/230 V 3~ 50 Hz";
const US: &str = "480/277 V 3~ 60 Hz";

fn pick(h: &mut H, supply: &str) -> Value {
    run(h, "setdefault", json!({"key": "wiring.incoming_supply", "value": supply}))
}

/// Potential `name`'s voltage, as shown, and whether it follows the incoming supply.
fn row(h: &mut H, name: &str) -> (Option<String>, bool) {
    let d = doc(h);
    let voltage = d.settings().wiring.potential(name).unwrap_or_else(|| panic!("{name}")).supply.map(|s| s.to_string());
    let shown = run(h, "wiresettings", json!({}));
    let follows = shown["incoming"]["followed_by"].as_array().unwrap().contains(&json!(name));
    (voltage, follows)
}

fn on(supply: &str) -> (Option<String>, bool) {
    (Some(supply.into()), true)
}

/// Types `voltage` in potential `name`'s row.
fn own(h: &mut H, name: &str, voltage: &str) {
    let mut rows = run(h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == json!(name) {
            r.insert("supply".into(), json!(voltage));
            r.remove("follows_incoming");
        }
    }
    run(h, "wiresettings", json!({"potentials": rows}));
}

/// Picked in the list over the table: the lines, neutral and earth have it in one step, one Undo takes it back, and a
/// voltage typed in a row stays that row's.
#[test]
fn an_incoming_supply_fills_the_mains_and_leaves_a_voltage_of_ones_own() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    own(&mut h, "24V", "24 V DC");
    h.state_mut().open_potentials();
    h.run_steps(6);
    assert_eq!(row(&mut h, "L1"), (None, false), "none is chosen until it is picked");
    let shot = |h: &H, name: &str| {
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
        }
    };
    shot(&h, "wires-w44-none.png");
    let n = head(&mut h);
    h.get_by_label("Usual supplies").click();
    h.run_steps(20);
    shot(&h, "wires-w44-list.png");
    h.get_by_label(EUROPE).click();
    h.run_steps(6);
    assert_eq!(head(&mut h), n + 1, "one step");
    for p in ["L1", "L2", "L3", "N"] {
        assert_eq!(row(&mut h, p), on(EUROPE), "{p}");
    }
    assert_eq!(row(&mut h, "PE"), (None, false), "an earth is at 0 V");
    assert_eq!(row(&mut h, "24V"), (Some("24 V DC".into()), false));
    assert_eq!(row(&mut h, "0V"), (None, false), "the control supply's return is not the mains'");
    run(&mut h, "undo", json!({}));
    h.run_steps(4);
    assert_eq!(row(&mut h, "L1"), (None, false), "one Undo");
    pick(&mut h, EUROPE);

    // L2 on a supply of its own keeps it when another incoming supply is typed.
    own(&mut h, "L2", "110 V 1~ 50 Hz");
    h.run_steps(4);
    shot(&h, "wires-w44-after.png");
    h.get_by_id(INCOMING).click();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
    h.get_by_id(INCOMING).type_text("415/240 V 3~ 50 Hz");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(row(&mut h, "L1"), on("415/240 V 3~ 50 Hz"));
    assert_eq!(row(&mut h, "L2"), (Some("110 V 1~ 50 Hz".into()), false));
    // One that does not read is refused, and nothing changes.
    let n = head(&mut h);
    let e = h.state_mut().cad.run("setdefault", json!({"key": "wiring.incoming_supply", "value": "400 V"})).unwrap_err().to_string();
    assert!(e.contains("say the phases"), "{e}");
    assert_eq!(head(&mut h), n);
    // None chosen any more: the rows that followed have none again.
    pick(&mut h, "none");
    assert_eq!((row(&mut h, "L1"), row(&mut h, "L2").0), ((None, false), Some("110 V 1~ 50 Hz".into())));
}

/// The cell `col` of potential `name`, opened for typing as a double-click does.
fn open_cell(h: &mut H, name: &str, col: ecad_widgets::table::ColumnId) {
    let p = &mut h.state_mut().settings.potentials;
    let k = p.source.rows.iter().position(|r| r.name.as_str() == name).unwrap();
    assert!(p.table.start_edit(&p.source, k, col), "{name}");
    h.run_steps(3);
}

/// Following is what the row says, not that the voltages are the same: the very voltage of the incoming supply typed in a
/// row is that row's own, and **Supply from** puts the row back to following.
#[test]
fn a_voltage_typed_by_hand_is_the_rows_own_even_when_it_is_the_same() {
    use ecad_app::settings::potentials::{FROM, SUPPLY};
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    pick(&mut h, EUROPE);
    h.state_mut().open_potentials();
    h.run_steps(6);
    // Entered with nothing typed, it still follows.
    open_cell(&mut h, "L2", SUPPLY);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(row(&mut h, "L2"), on(EUROPE));
    open_cell(&mut h, "L2", SUPPLY);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
    h.get_by_label("Edit Supply").type_text(EUROPE);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(row(&mut h, "L2"), (Some(EUROPE.into()), false), "its own");
    pick(&mut h, US);
    h.run_steps(4);
    assert_eq!((row(&mut h, "L1"), row(&mut h, "L2")), (on(US), (Some(EUROPE.into()), false)));
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wires-w44-own.png"));
    }
    // Back to following: the word above Own.
    let n = head(&mut h);
    open_cell(&mut h, "L2", FROM);
    h.key_press(Key::ArrowUp);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!((row(&mut h, "L2"), head(&mut h)), (on(US), n + 1));
    // None chosen, then one again: it still follows.
    pick(&mut h, "none");
    assert_eq!(row(&mut h, "L2").0, None);
    pick(&mut h, EUROPE);
    assert_eq!(row(&mut h, "L2"), on(EUROPE));
    // A PEN follows whatever its name is; it is a plain earth once it is said not to follow.
    run(&mut h, "renamepotential", json!({"from": "L2", "to": "PEN"}));
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == "PEN" {
            r.insert("kind".into(), json!("earth"));
        }
    }
    run(&mut h, "wiresettings", json!({"potentials": rows}));
    assert_eq!(row(&mut h, "PEN"), on(EUROPE));
    run(&mut h, "renamepotential", json!({"from": "PEN", "to": "PE2"}));
    pick(&mut h, US);
    assert_eq!(row(&mut h, "PE2"), on(US));
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == "PE2" {
            r.insert("follows_incoming".into(), json!(false));
            r.remove("supply");
        }
    }
    run(&mut h, "wiresettings", json!({"potentials": rows}));
    pick(&mut h, EUROPE);
    assert_eq!(row(&mut h, "PE2"), (None, false), "an earth is given no supply");
}

/// Nothing on the tab but typing in its own row takes a typed voltage away: not the incoming supply chosen, changed or
/// taken off, not **Check**, and not **Supply from** set to nothing or to an incoming supply nobody chose.
#[test]
fn a_typed_voltage_is_never_cleared_by_another_choice() {
    use ecad_app::settings::potentials::FROM;
    let (_tmp, mut h) = demo(Deltas::default());
    own(&mut h, "24V", "24 V DC");
    h.state_mut().open_potentials();
    h.run_steps(6);
    let kept = (Some("24 V DC".to_string()), false);
    // From Own up to Incoming supply, and up again to nothing.
    for (ups, says) in [(1, "Choose the incoming supply first"), (2, "clear it under Supply")] {
        open_cell(&mut h, "24V", FROM);
        for _ in 0..ups {
            h.key_press(Key::ArrowUp);
            h.run_steps(2);
        }
        h.key_press(Key::Enter);
        h.run_steps(6);
        assert_eq!(row(&mut h, "24V"), kept, "{says}");
        assert!(h.query_all_by_label_contains(says).next().is_some(), "{says}");
        h.key_press(Key::Escape);
        h.run_steps(4);
    }
    for supply in [EUROPE, US, "none", EUROPE] {
        pick(&mut h, supply);
        h.run_steps(4);
        assert_eq!(row(&mut h, "24V"), kept, "{supply}");
    }
    let k = h.state().settings.potentials.source.rows.iter().position(|r| r.name.as_str() == "24V").unwrap();
    let mut ticks: Vec<_> = h.get_all_by_label("Tick").map(|n| n.rect()).collect();
    ticks.sort_by(|a, b| a.top().total_cmp(&b.top()));
    for on in [false, true] {
        crate::common::click(&mut h, ticks[k].center());
        h.run_steps(6);
        let p = &h.state().settings.potentials.source;
        assert_eq!(p.rows[k].checked, on);
        assert_eq!(row(&mut h, "24V"), kept, "Check {on}");
    }
}

/// **Check** is a tick in the table, one undo step, and the row shows it.
#[test]
fn a_potential_is_left_out_of_the_checks_in_the_table() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    pick(&mut h, EUROPE);
    h.state_mut().open_potentials();
    h.run_steps(6);
    let n = head(&mut h);
    let k = h.state().settings.potentials.source.rows.iter().position(|r| r.name.as_str() == "L2").unwrap();
    let mut ticks: Vec<_> = h.get_all_by_label("Tick").map(|n| n.rect()).collect();
    ticks.sort_by(|a, b| a.top().total_cmp(&b.top()));
    crate::common::click(&mut h, ticks[k].center());
    h.run_steps(6);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wires-w44-check.png"));
    }
    let shown = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    let left_out: Vec<_> = shown.as_array().unwrap().iter().filter(|p| p["checked"] == json!(false)).map(|p| p["name"].clone()).collect();
    assert_eq!((left_out, head(&mut h)), (vec![json!("L2")], n + 1));
    assert_eq!(row(&mut h, "L2"), on(EUROPE), "it still follows the incoming supply");
}

/// An earth is given no voltage; one typed on it by hand is its own and stays, the same as the incoming supply or not. A
/// PEN is the neutral too, so it has the supply. An earth wire is still looked up in the rating table.
#[test]
fn an_earth_has_no_voltage_unless_one_is_typed() {
    let (_tmp, mut h) = demo(Deltas::default());
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
    }
    rows.as_array_mut().unwrap().push(json!({"name": "PEN", "prefix": "", "kind": "earth"}));
    run(&mut h, "wiresettings", json!({"potentials": rows}));
    let t = run(&mut h, "ratingtable", json!({"name": "Loaded", "csv": "capacity,B1,pvc,2,2.5,24\ncapacity,B1,pvc,3,2.5,21\n"}));
    run(&mut h, "setdefault", json!({"key": "rating.table", "value": t["id"]}));
    let d = doc(&mut h);
    let pe = d.wires().keys().copied().find(|w| {
        let n = d.connectivity().net_of_conductor(*w).and_then(|n| d.connectivity().net(n)).unwrap();
        d.cables_of(*w).is_empty() && ecad_model::connectivity::wiring::net_potential(&d, n).name.as_deref() == Some("PE")
    });
    let pe = pe.expect("the demo has an earth wire");
    run(&mut h, "rating", json!({"wire": pe.hex(), "basis": "table", "bundling": 1.0}));
    run(&mut h, "setprop", json!({"wire": pe.hex(), "key": "size", "value": "2.5"}));
    pick(&mut h, EUROPE);
    assert_eq!((row(&mut h, "PE"), row(&mut h, "PEN")), ((None, false), on(EUROPE)));
    let r = run(&mut h, "ratings", json!({"wire": pe.hex()}))["ratings"][0].clone();
    assert_eq!(r["table_value"]["amps"].as_f64(), Some(21.0), "three loaded on a three-phase supply: {r}");
    for typed in [EUROPE, "110 V 1~ 50 Hz"] {
        own(&mut h, "PE", typed);
        assert_eq!(row(&mut h, "PE"), (Some(typed.into()), false), "typed by hand");
        for supply in [US, "none", EUROPE] {
            pick(&mut h, supply);
            assert_eq!(row(&mut h, "PE"), (Some(typed.into()), false), "{typed} is kept on {supply}");
        }
    }
}

/// The demo on 480/277 V: the motor's wire at 480 V, the power supply's at 277 V.
#[test]
fn a_us_supply_gives_us_volt_drops() {
    let (_tmp, mut h) = demo(Deltas::default());
    draws(&mut h, "M01", Some("3"));
    let motor = wire(&mut h, "Q11:2", "K01:1");
    let psu = wire(&mut h, "Q02:2", "G01:L");
    for w in [motor, psu] {
        run(&mut h, "setprop", json!({"wire": w.hex(), "key": "length", "value": "5"}));
    }
    run(&mut h, "rating", json!({"wire": psu.hex(), "current_drawn": "2"}));
    let drop = |h: &mut H, w: ecad_model::WireId| run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    assert_eq!(drop(&mut h, motor)["voltdrop"], Value::Null, "nothing is assumed");
    pick(&mut h, US);
    // √3 × 9.572 Ω/km × 3 A × 5 m / 1000 = 0.24869 V; of 480 V, 0.0518 %.
    let v = drop(&mut h, motor)["voltdrop"].clone();
    close(v["volts"].as_f64().unwrap(), 0.24869);
    assert_eq!((v["shown"].as_str(), v["supply"].as_str()), (Some("0.05 %"), Some("480 V 3~")));
    // 2 × 9.572 Ω/km × 2 A × 5 m / 1000 = 0.19144 V; of 277 V, 0.0691 %.
    let v = drop(&mut h, psu)["voltdrop"].clone();
    close(v["volts"].as_f64().unwrap(), 0.19144);
    assert_eq!((v["shown"].as_str(), v["supply"].as_str()), (Some("0.07 %"), Some("277 V 1~")));
}

/// The motor's cable is looked up with three loaded conductors because its lines are three-phase, and has no value
/// while they do not say.
#[test]
fn a_cables_loaded_conductors_come_from_its_potentials() {
    let (_tmp, mut h) = demo(Deltas::default());
    let t = run(&mut h, "ratingtable", json!({"name": "Loaded", "csv": "capacity,E,pvc,2,1.5,22\ncapacity,E,pvc,3,1.5,20\n"}));
    run(&mut h, "setdefault", json!({"key": "rating.table", "value": t["id"]}));
    let k = doc(&mut h).cables_tagged("-W01")[0].hex();
    run(&mut h, "rating", json!({"cable": k, "basis": "table", "method": "E", "ambient": 30}));
    let iz = |h: &mut H| run(h, "ratings", json!({"cable": k}))["ratings"][0]["iz"].as_f64();
    assert_eq!(iz(&mut h), None);
    let said = rows(&mut h, "rating-no-table");
    assert!(said.iter().any(|r| r.contains("how many conductors are loaded is not known, no supply typed")), "{said:?}");
    pick(&mut h, EUROPE);
    assert_eq!(iz(&mut h), Some(20.0), "three lines of a three-phase supply");
    run(&mut h, "rating", json!({"cable": k, "system": "ac1"}));
    assert_eq!(iz(&mut h), Some(22.0), "its own system wins");
}

/// A company's standard carries its supply: a new project that starts on it has its voltages, in the one step.
#[test]
fn a_new_project_starts_with_its_standards_supply() {
    let (tmp, mut h) = demo(Deltas::default());
    if doc(&mut h).standard().is_none() {
        run(&mut h, "standard", json!({"new": "Works standard"}));
    }
    run(&mut h, "setdefault", json!({"key": "wiring.incoming_supply", "level": "standard", "value": US}));
    assert_eq!(row(&mut h, "L1"), on(US), "the project has none of its own");
    let house = tmp.path().join("House.ecadproj").display().to_string();
    h.state_mut().save_as(&house).unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().new_project().unwrap();
    h.run_steps(2);
    assert_eq!(row(&mut h, "L1"), (None, false), "ECAD ships none chosen");
    let n = head(&mut h);
    run(&mut h, "standard", json!({"from": house}));
    assert_eq!(head(&mut h), n + 1, "one step");
    assert_eq!((row(&mut h, "L1"), row(&mut h, "24V")), (on(US), (Some("24 V DC".into()), false)));
    // The project's own wins.
    pick(&mut h, EUROPE);
    assert_eq!(row(&mut h, "L1"), on(EUROPE));
}

/// A cell typed in one row keeps what the table does not show of the rows: a potential's wire, its look and its test pulse.
#[test]
fn an_edit_in_the_table_keeps_what_it_does_not_show() {
    use ecad_app::settings::potentials::SUPPLY;
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == "24V" {
            let more = json!({"kind": "safety", "wire_type": "signal", "colour": "OG", "smallest_size": "18 AWG",
                "look": {"line_type": "dashed"}, "test_pulse": {"name": "T1", "from": "-K01"}});
            r.extend(more.as_object().unwrap().clone());
        }
    }
    run(&mut h, "wiresettings", json!({"potentials": rows}));
    let def = |h: &mut H| doc(h).settings().wiring.potential("24V").cloned().unwrap();
    let before = def(&mut h);
    assert!(before.wire_type.is_some() && before.test_pulse.as_ref().is_some_and(|t| t.from.is_some()));
    h.state_mut().open_potentials();
    h.run_steps(6);
    open_cell(&mut h, "L1", SUPPLY);
    h.get_by_label("Edit Supply").type_text(EUROPE);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(row(&mut h, "L1").0.as_deref(), Some(EUROPE), "the edit was made");
    assert_eq!(def(&mut h), before);
}
