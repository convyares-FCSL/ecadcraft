//! The volt drop of a single panel wire on the demo project (docs/user/circuits.md, "Volt drop"): worked out as a
//! cable's is, from the wire's length, size, current and supply; with any of them missing, no figure, and the Rating
//! section, `ratings` and Checks say which.
//!
//! **Every resistance here is made up**: 40 Ω/km for 0.5 mm² and 8 Ω/km for 2.5 mm² at 20 °C. At the wire's 70 °C they
//! are × (1 + 0.00393 × 50) = 1.1965: 47.86 and 9.572 Ω/km.

use ecad_app::shell::ListsView;
use ecad_model::{DeviceId, WireId};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::rating::{H, harness, show};
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::doc;

pub(crate) fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

pub(crate) fn device(h: &mut H, tag: &str) -> DeviceId {
    let d = doc(h);
    d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.trim_start_matches('-') == tag)).map(|(id, _)| *id).unwrap()
}

/// The demo's wire between two points, each `tag:label`.
pub(crate) fn wire(h: &mut H, a: &str, b: &str) -> WireId {
    let d = doc(h);
    let at = |t: &ecad_model::ConnectionPointId| {
        let p = &d.connection_points()[t];
        let tag = p.device().and_then(|c| d.devices()[&c].tag()).map(|t| t.trim_start_matches('-').to_string()).unwrap_or_default();
        format!("{tag}:{}", p.label.as_deref().unwrap_or_default())
    };
    d.wires()
        .iter()
        .find(|(_, w)| {
            let ends: Vec<String> = w.ends.iter().map(at).collect();
            ends.iter().any(|e| e == a) && ends.iter().any(|e| e == b)
        })
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("a wire {a} to {b}"))
}

pub(super) fn length(h: &mut H, w: WireId, metres: Option<&str>) {
    run(h, "setprop", json!({"wire": w.hex(), "key": "length", "value": metres}));
}

/// Every line of wire `w` erased from its page.
pub(crate) fn erase(h: &mut H, w: WireId) {
    let d = doc(h);
    let lines: Vec<_> = ecad_electrical::wires::routes::routes_of_wire(&d, w)
        .into_iter()
        .map(|r| (d.routes()[&r].page, ecad_electrical::wires::routes::route_item(&d, r).unwrap().1))
        .collect();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let handles: Vec<String> =
        p.read(&mut t.cad.session, |p, _| lines.iter().map(|(page, item)| p.pages[page].map.item(*item).unwrap().hex()).collect()).unwrap();
    run(h, "erase", json!({"handles": handles}));
}

pub(crate) fn draws(h: &mut H, tag: &str, amps: Option<&str>) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": "current_drawn", "value": amps}));
}

/// The wire's volt drop: volts, percent as shown, supply and why its current; else what is missing.
fn drop_of(h: &mut H, w: WireId) -> Result<(f64, String, String, String), Vec<String>> {
    let r = run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    match &r["voltdrop"] {
        Value::Null => Err(r["no_voltdrop"].as_array().unwrap_or_else(|| panic!("why there is none: {r}")).iter().map(s).collect()),
        v => Ok((v["volts"].as_f64().unwrap(), s(&v["shown"]), s(&v["supply"]), s(&v["why"]))),
    }
}

pub(crate) fn rows(h: &mut H, kind: &str) -> Vec<String> {
    let v = run(h, "checks", json!({"kinds": [kind], "limit": 500}));
    v["checks"].as_array().unwrap().iter().map(|c| c["which"].as_str().unwrap_or_default().to_string()).collect()
}

/// The rows of `voltdrop-missing` that count wires (the demo's cable has rows of its own).
fn wires_missing(h: &mut H) -> Vec<String> {
    rows(h, "voltdrop-missing").into_iter().filter(|r| r.starts_with("Wires")).collect()
}

/// The supplies of the demo's potentials, as Wiring ▸ Potentials takes them.
pub(crate) fn supplies(h: &mut H, set: &[(&str, &str)]) {
    let mut rows = run(h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if let Some((_, s)) = set.iter().find(|(n, _)| r["name"] == json!(n)) {
            r.remove("supply");
            r.remove("follows_incoming");
            if !s.is_empty() {
                r.insert("supply".into(), json!(s));
            }
        }
    }
    run(h, "wiresettings", json!({"potentials": rows}));
}

/// Take off what the demo says of its incoming supply: its lines have none, and follow none.
pub(crate) fn no_incoming(h: &mut H) {
    run(h, "setdefault", json!({"key": "wiring.incoming_supply", "reset": true}));
    supplies(h, &[("L", ""), ("L1", ""), ("L2", ""), ("L3", ""), ("N", "")]);
}

/// Take the ratings off the demo's loads and breakers, so a test types each current it counts with and the rest are not known.
pub(crate) fn unrated(h: &mut H) {
    for tag in ["K01", "M01", "H01", "H02", "Q02", "Q03"] {
        let c = device(h, tag);
        for key in ["rating", "rating.current"] {
            run(h, "setprop", json!({"device": c.hex(), "key": key, "value": null}));
        }
    }
}

/// The demo opened, with the made-up resistances as its rating table, none of its motor starter's loads' currents known, and nothing said of
/// what comes in, so that a test gives the supply it counts with.
pub(crate) fn demo(deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-volt-drop-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = harness(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    unrated(&mut h);
    no_incoming(&mut h);
    // A cable's resistance is in the rating table, a wire's in the size of its wire type.
    run(&mut h, "setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"max_temperature": 70}}));
    for (size, resistance) in [("0.5", 40), ("1.5", 12), ("2.5", 8)] {
        run(&mut h, "wiresize", json!({"wire_type": "Panel wire", "size": size, "resistance": resistance}));
    }
    let t = run(&mut h, "ratingtable", json!({"name": "Made up", "csv": "resistance,5,0.5,40\nresistance,5,1.5,12\nresistance,5,2.5,8\n"}));
    run(&mut h, "setdefault", json!({"key": "rating.table", "level": "project", "value": t["id"]}));
    (tmp, h)
}

const THREE: &str = "400/230 V 3~ 50 Hz";

pub(crate) fn all_supplies(h: &mut H) {
    supplies(h, &[("L1", THREE), ("L2", THREE), ("L3", THREE), ("24V", "24 V DC")]);
}

pub(crate) fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-4, "{got} V, worked out by hand {want} V");
}

/// The 24 V wire from -Q03 feeds the coil -K01 and the lamp -H01. Each value it needs is asked for until it is there.
#[test]
fn a_wire_says_what_is_missing_until_its_drop_can_be_worked_out() {
    let (_tmp, mut h) = demo(Deltas::default());
    let w = wire(&mut h, "Q03:2", "S01:11");
    assert!(wires_missing(&mut h).is_empty(), "a project that rates no wire is not nagged");
    length(&mut h, w, Some("10"));
    assert_eq!(drop_of(&mut h, w), Err(vec!["current".into()]), "24V has the supply its name says");
    supplies(&mut h, &[("24V", "")]);
    assert_eq!(drop_of(&mut h, w), Err(vec!["current".into(), "supply".into()]));
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("0.2"));
    assert_eq!(drop_of(&mut h, w), Err(vec!["current".into()]), "the lamp's current is not known, so the coil's alone is not the wire's");
    assert_eq!(wires_missing(&mut h), ["Wires with no volt drop, current drawn not known: 1"]);
    // At 2 A the coil alone drops 2 × 47.86 × 2 A × 10 m / 1000 = 1.9144 V, 7.98 %: over 5 % whatever the lamp draws.
    draws(&mut h, "K01", Some("2"));
    let (volts, shown, _, why) = drop_of(&mut h, w).unwrap();
    close(volts, 1.9144);
    assert_eq!((shown.as_str(), why.as_str()), ("at least 8.0 %", "known loads only"));
    let over = rows(&mut h, "voltdrop-over");
    assert!(matches!(over.as_slice(), [r] if r.contains("drops at least 8.0 % at 2 A") && !r.contains("would drop")), "{over:?}");
    draws(&mut h, "K01", Some("0.2"));
    draws(&mut h, "H01", Some("0.3"));
    // DC, out and back: 2 × 47.86 Ω/km × 0.5 A × 10 m / 1000 = 0.4786 V; of 24 V, 1.99 %.
    let (volts, shown, supply, why) = drop_of(&mut h, w).unwrap();
    close(volts, 0.4786);
    assert_eq!((shown.as_str(), supply.as_str(), why.as_str()), ("2.0 %", "24 V DC", "from Power"));
    assert!(wires_missing(&mut h).is_empty() && rows(&mut h, "voltdrop-over").is_empty());
    // 40 m: four times that, 7.98 %, over the 5 % limit; 1.5 mm² (12 × 1.1965 = 14.358 Ω/km) would drop 2.39 %.
    length(&mut h, w, Some("40"));
    let over = rows(&mut h, "voltdrop-over");
    assert!(
        matches!(over.as_slice(), [r] if r.contains("drops 8.0 % at 0.5 A; limit 5 %") && r.contains("1.5 mm\u{b2} would drop 2.4 %")),
        "{over:?}"
    );
    // A load typed on the wire wins; no length, no figure.
    run(&mut h, "rating", json!({"wire": w.hex(), "current_drawn": "0.1"}));
    assert_eq!(drop_of(&mut h, w).unwrap().3, "typed");
    length(&mut h, w, None);
    assert_eq!(drop_of(&mut h, w), Err(vec!["length".into()]));
    // The 0 V wire is in its line's figure already, and nothing is missing.
    let back = wire(&mut h, "K01:A2", "H01:X2");
    length(&mut h, back, Some("10"));
    assert_eq!(drop_of(&mut h, back), Err(vec!["return".into()]));
    assert_eq!(wires_missing(&mut h), ["Wires with no volt drop, no length: 1"]);
}

/// On a three-phase supply the wire's loads say how it is counted: the motor on L1, L2 and L3 at 400 V, the power supply
/// on L1 and N at 230 V. Above both, neither.
#[test]
fn a_mains_wire_is_counted_as_its_loads_are_connected() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "M01", Some("3"));
    let motor = wire(&mut h, "Q11:2", "K01:1");
    length(&mut h, motor, Some("5"));
    // √3 × 9.572 Ω/km × 3 A × 5 m / 1000 = 0.24869 V; of 400 V, 0.062 %.
    let (volts, shown, supply, _) = drop_of(&mut h, motor).unwrap();
    close(volts, 0.24869);
    assert_eq!((shown.as_str(), supply.as_str()), ("0.06 %", "400 V 3~"));

    let psu = wire(&mut h, "Q02:2", "G01:L");
    length(&mut h, psu, Some("5"));
    run(&mut h, "rating", json!({"wire": psu.hex(), "current_drawn": "2"}));
    // 2 × 9.572 Ω/km × 2 A × 5 m / 1000 = 0.19144 V; of 230 V, 0.083 %.
    let (volts, shown, supply, _) = drop_of(&mut h, psu).unwrap();
    close(volts, 0.19144);
    assert_eq!((shown.as_str(), supply.as_str()), ("0.08 %", "230 V 1~"));

    let above = wire(&mut h, "Q01:2", "Q02:1");
    length(&mut h, above, Some("5"));
    run(&mut h, "rating", json!({"wire": above.hex(), "current_drawn": "5"}));
    assert_eq!(drop_of(&mut h, above), Err(vec!["phases".into()]), "no default stands in for it");
    // The neutral cut off the power supply: its potentials no longer say (the 0 V is its output's), and the kept result
    // follows.
    let n = wire(&mut h, "Q02:4", "G01:N");
    erase(&mut h, n);
    assert_eq!(drop_of(&mut h, psu), Err(vec!["phases".into()]));
    let missing = wires_missing(&mut h);
    assert!(missing.contains(&"Wires with no volt drop, single- or three-phase not known: 2".to_string()), "{missing:?}");
}

/// The panel wire of `size` given `amps`, continuous at 30 °C in a 70 °C wire: made-up figures.
pub(crate) fn rate_panel_wire(h: &mut H, size: &str, amps: f64) {
    let fields = json!({"amps_are": "continuous", "rated_at": "30", "max_temperature": "70"});
    run(h, "setstyle", json!({"catalogue": "wire", "id": "panel", "fields": fields}));
    run(h, "wiresize", json!({"wire_type": "Panel wire", "size": size, "amps": amps}));
}

/// Wire `w` given a wire type and a size of its own: 2.5 mm² that carries 20 A at 30 °C and may be 70 °C.
pub(crate) fn made_up_wire(h: &mut H, w: ecad_model::WireId) {
    let fields = json!({"amps_are": "continuous", "rated_at": 30, "max_temperature": 70});
    let made = run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Made up", "fields": fields}));
    run(h, "wiresize", json!({"wire_type": "Made up", "size": 2.5, "amps": 20}));
    run(h, "wiretype", json!({"wire": w.hex(), "value": made["id"]}));
    run(h, "setprop", json!({"wire": w.hex(), "key": "size", "value": "2.5"}));
}

/// Wiring ▸ Wires, the Rating section: the length is typed there, and the figure or what is missing for it is shown.
#[test]
fn the_rating_section_takes_the_length_and_shows_the_figure() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("0.2"));
    draws(&mut h, "H01", Some("0.3"));
    // The size of the 24 V wires given a rated current: they show a Rating section.
    rate_panel_wire(&mut h, "0.5", 7.0);
    let w = wire(&mut h, "Q03:2", "S01:11");
    show(&mut h, ListsView::Wires);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let k = r.wires.source.ids.iter().position(|c| *c == w).unwrap();
    r.wires.table.selection.set([k]);
    r.wires.table.reveal(&[k]);
    h.run_steps(8);
    let shot = |h: &H, name: &str| {
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
        }
    };
    shot(&h, "wir15-1.png");
    assert!(h.query_by_label("Volt drop: \u{2014} no length").is_some(), "no figure without a length");
    let field = h.get_by_id("ecad.project.detail.rating.run_length");
    field.click();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
    h.get_by_id("ecad.project.detail.rating.run_length").type_text("10");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    shot(&h, "wir15-2.png");
    assert_eq!(doc(&mut h).wires()[&w].length.map(|l| l.0), Some(10_000));
    assert!(h.query_by_label_contains("Length: 10 m").is_some(), "the length it rests on");
    assert!(h.query_by_label_contains("Supply: 24 V DC from 24V").is_some(), "the supply it rests on");
    assert!(h.query_by_label_contains("Volt drop: 2.0 %").is_some(), "the figure");
}

/// A potential left out of the checks: its wires' volt drops are still shown, and Checks says nothing of them.
#[test]
fn a_potential_left_out_has_its_figures_and_no_volt_drop_row() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    let motor = wire(&mut h, "Q11:2", "K01:1");
    let control = wire(&mut h, "Q03:2", "S01:11");
    for w in [motor, control] {
        length(&mut h, w, Some("500"));
        run(&mut h, "rating", json!({"wire": w.hex(), "current_drawn": "10"}));
    }
    let both = rows(&mut h, "voltdrop-over");
    assert_eq!(both.len(), 2, "{both:?}");
    let mut table = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in table.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == "24V" {
            r.insert("checked".into(), json!(false));
        }
    }
    run(&mut h, "wiresettings", json!({"potentials": table}));
    let left = rows(&mut h, "voltdrop-over");
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(both.contains(&left[0]), "{left:?}");
    assert!(drop_of(&mut h, control).is_ok(), "the figure is still shown");
    length(&mut h, control, None);
    assert!(!wires_missing(&mut h).iter().any(|r| r.contains("no length")), "nor is what is missing for it");
}
