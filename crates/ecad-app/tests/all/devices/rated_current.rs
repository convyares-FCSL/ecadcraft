//! What Project ▸ Devices says of a device's current, on the demo: **Rating**, what a breaker, fuse, contactor or supply
//! is rated or set at, and **Current drawn**, what a device takes, as Project ▸ Power has it.

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_model::objects::report::NOT_APPLICABLE;
use ecad_widgets::table::{ColumnId, Dir, TableSource as _, Words};
use egui_kittest::kittest::Queryable as _;
use serde_json::{Value, json};

const RATING: &str = "Rating";
const DRAWN: &str = "Current drawn";

/// The column headed `title`.
fn column(h: &H, title: &str) -> ColumnId {
    let cols = h.state().panel.devices.source.columns();
    cols.iter().find(|c| c.title == title).unwrap_or_else(|| panic!("a column {title}")).id
}

fn says(h: &mut H, tag: &str, title: &str) -> String {
    let c = doc(h).components_tagged(tag)[0];
    let col = column(h, title);
    h.state().panel.devices.source.cell(c, col).text(&Words::default()).into_owned()
}

/// What resting the pointer on the cell says.
fn tip(h: &mut H, tag: &str, title: &str) -> Option<String> {
    let c = doc(h).components_tagged(tag)[0];
    let col = column(h, title);
    h.state().panel.devices.source.tip(c, col)
}

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(3);
    r
}

fn set(h: &mut H, tag: &str, key: &str, value: &str) {
    run(h, "setprop", json!({"device": tag, "key": key, "value": value}));
}

/// The demo with `devices` (symbol, tag, rating) on a page of their own, and Project ▸ Devices open.
fn with(name: &str, devices: &[(&str, &str, &str)]) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(name);
    run(&mut h, "newpage", json!({"title": "Currents"}));
    for (i, (symbol, tag, rating)) in devices.iter().enumerate() {
        run(&mut h, "place", json!({"symbol": symbol, "at": [60 + 60 * i, 200], "tag": tag}));
        if !rating.is_empty() {
            set(&mut h, tag, "rating", rating);
        }
    }
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);
    (tmp, h)
}

/// The devices `tags` in the order the table shows them, sorted up by column `title`.
fn sorted(h: &mut H, title: &str, tags: &[&str]) -> Vec<String> {
    let ids: Vec<_> = tags.iter().map(|t| (doc(h).components_tagged(t)[0], t.to_string())).collect();
    let col = column(h, title);
    let d = &mut h.state_mut().panel.devices;
    d.table.view.set_sort(&d.source, Some((col, Dir::Asc)));
    let keys = d.table.view.visible_keys();
    keys.into_iter().filter_map(|c| ids.iter().find(|(id, _)| *id == c).map(|(_, t)| t.clone())).collect()
}

/// Each breaker, fuse, overload relay, contactor and supply says what it is rated or set at, in the drawing's words
/// and without the rest of its rating, and draws nothing of its own by it. The column sorts by the current and the
/// filter finds it.
#[test]
fn the_devices_list_shows_sorts_and_finds_what_a_device_is_rated_at() {
    let devices = [
        ("mcb1", "-F50", "B16 6kA"),
        ("mcb1", "-F51", "C6"),
        ("fuse", "-F52", "100 A gG"),
        ("mcb1", "-F53", ""),
        ("fusebank4", "-F54", ""),
        ("coil", "-K50", "24 V DC, 3 W"),
        ("psu", "-G50", "230 V AC / 24 V DC, 10 A"),
    ];
    let (_tmp, mut h) = with("rated-current", &devices);
    for (fuse, rating) in [("rating.1", "2 A"), ("rating.2", "2 A"), ("rating.3", "4 A")] {
        set(&mut h, "-F54", fuse, rating);
    }
    set(&mut h, "-K50", "rating.ac3_current", "9 A");
    h.run_steps(3);

    assert_eq!(says(&mut h, "-F50", RATING), "curve B, 16 A", "no breaking capacity");
    assert_eq!(says(&mut h, "-F52", RATING), "100 A, gG");
    assert_eq!(says(&mut h, "-F54", RATING), "2 A; 4 A", "a bank's fuses, each rating once");
    assert_eq!(says(&mut h, "-F11", RATING), "2.5–4 A, class 10", "an overload relay's setting range");
    assert_eq!(says(&mut h, "-Q11", RATING), "2.5–4 A", "a motor circuit breaker's setting range");
    assert!(says(&mut h, "-K50", RATING).contains("9 A"), "what a contactor switches, not what its coil takes");
    assert_eq!(says(&mut h, "-G50", RATING), "10 A", "a supply's output");
    assert_eq!(says(&mut h, "-F53", RATING), "", "not rated yet");
    assert_eq!((says(&mut h, "-F50", DRAWN), tip(&mut h, "-F50", DRAWN)), (NOT_APPLICABLE.to_string(), None), "a breaker takes no current");

    let order = ["-F54", "-F51", "-K50", "-G50", "-F50", "-F52", "-F53"];
    assert_eq!(sorted(&mut h, RATING, &order), order, "by the current (a bank by its largest fuse), then those without one");

    h.get_by_label("Search Devices").focus();
    h.run_steps(1);
    h.get_by_label("Search Devices").type_text("16A");
    h.run_steps(4);
    let f50 = doc(&mut h).components_tagged("-F50")[0];
    assert_eq!(h.state().panel.devices.table.view.visible_keys(), [f50], "typed with or without the space");
}

/// A motor, a coil and a sensor say the current they take; one worked out from a power says so and from what; one that
/// cannot be known is a dash that says why, with no voltage assumed. The column sorts by the current.
#[test]
fn the_devices_list_shows_what_a_device_draws_or_why_it_is_not_known() {
    let devices =
        [("motor3", "-M50", "4 kW, 8.5 A"), ("motor3", "-M51", "4 kW"), ("coil", "-K50", "24 V DC, 3 W"), ("lamp", "-P51", ""), ("lamp", "-P50", "")];
    let (_tmp, mut h) = with("drawn-current", &devices);
    set(&mut h, "-P51", "rating.power", "2 W");
    assert_eq!(says(&mut h, "-M50", DRAWN), "8.5 A");
    assert_eq!(says(&mut h, "-M50", RATING), "", "a motor's current is drawn, not a rating");

    let coil = says(&mut h, "-K50", DRAWN);
    assert!(coil.contains("0.125 A") && coil != "0.125 A", "worked out, and says so: {coil}");
    let from = tip(&mut h, "-K50", DRAWN).expect("from what");
    assert!(from.contains("3 W") && from.contains("24 V"), "{from}");

    let why = ["-M51", "-P51", "-P50"].map(|t| {
        assert_eq!(says(&mut h, t, DRAWN), "", "{t}");
        tip(&mut h, t, DRAWN).unwrap_or_else(|| panic!("{t} says why"))
    });
    assert!(why[0] != why[1] && why[1] != why[2] && why[0] != why[2], "each its own reason: {why:?}");

    assert_eq!(sorted(&mut h, DRAWN, &["-K50", "-M50", "-M51"]), ["-K50", "-M50", "-M51"], "by the current, then the dashes");
}

/// The list says what Project ▸ Power says of the same device, and follows a change of the potential it is on, which
/// touches no device.
#[test]
fn the_current_drawn_follows_the_supply_the_device_is_on() {
    let (_tmp, mut h) = with("drawn-supply", &[("lamp", "-P50", ""), ("lamp", "-P51", "")]);
    set(&mut h, "-P50", "rating.power", "2 W");
    let d = doc(&mut h);
    let lamps = ["-P50", "-P51"].map(|t| d.components_tagged(t)[0]);
    let page = d.representations_of(ecad_model::Subject::Device(lamps[0])).next().unwrap().1.page;
    let points = ecad_model::connectivity::derive::connection_point_positions(&d, page);
    let ends = lamps.map(|c| {
        let first = d.connection_points_of(c).min_by_key(|(_, p)| p.label.clone()).unwrap().0;
        points.iter().find(|(t, _, _)| *t == first).unwrap().2
    });
    assert_eq!(says(&mut h, "-P50", DRAWN), "", "on nothing yet");

    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    let row = |supply: &str| json!({"name": "S50", "prefix": "", "kind": "dc_plus", "supply": supply});
    let rest = rows.as_array_mut().unwrap();
    rest.iter_mut().for_each(|r| r.as_object_mut().unwrap().retain(|_, v| !v.is_null()));
    rest.iter_mut().for_each(|r| {
        r.as_object_mut().unwrap().entry("prefix").or_insert(json!(""));
    });
    let with = |h: &mut H, supply: &str| {
        let mut all = rest.clone();
        all.push(row(supply));
        run(h, "wiresettings", json!({"potentials": all}));
    };
    with(&mut h, "24 V DC");
    run(&mut h, "wire", json!({"points": ends.map(|p| [p.x, p.y]), "potential": "S50"}));
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);
    assert!(says(&mut h, "-P50", DRAWN).starts_with("0.083 A"), "2 W at 24 V: {}", says(&mut h, "-P50", DRAWN));
    with(&mut h, "48 V DC");
    h.run_steps(3);
    assert!(says(&mut h, "-P50", DRAWN).starts_with("0.042 A"), "2 W at 48 V: {}", says(&mut h, "-P50", DRAWN));
}

/// A motor with its power, power factor and efficiency has its current worked out at the voltage it is fed at: the
/// project's incoming supply until it is wired, then that of the potential its wires come from, through a contactor too.
/// The Device panel, the list and an agent's reading say the same, and a current typed wins.
#[test]
fn a_motors_current_is_worked_out_at_the_voltage_that_feeds_it() {
    let (_tmp, mut h) = with("motor-figures", &[("motor3", "-M50", "7.5 kW"), ("coil", "-K50", ""), ("motor1", "-M51", ""), ("trafo", "-T50", "")]);
    run(&mut h, "setdefault", json!({"key": "wiring.incoming_supply", "value": "400/230 V 3~ 50 Hz"}));
    set(&mut h, "-M50", "rating.power_factor", "0.82");
    assert_eq!(says(&mut h, "-M50", DRAWN), "", "no efficiency is assumed");
    set(&mut h, "-M50", "rating.efficiency", "90 %");
    let at = |h: &mut H, amps: &str, why: &str| {
        let list = says(h, "-M50", DRAWN);
        assert!(list.starts_with(amps) && list != amps, "{why}: {list}");
        let m = doc(h).components_tagged("-M50")[0];
        let d = doc(h);
        let s = ecad_electrical::properties::device_section(&d, &ecad_drawing_style::REGISTRY, None, &std::collections::BTreeSet::from([m]), None);
        let row = s.rows.iter().find(|r| r.key == "rating.current").unwrap();
        assert!(row.inherited && row.value.starts_with(amps), "{why}: {}", row.value);
        let read = run(h, "deviceprops", json!({"device": "-M50"}));
        let field = read["rating_fields"].as_array().unwrap().iter().find(|f| f["key"] == "rating.current").unwrap().clone();
        assert!(field["value"].is_null() && field["worked_out"].as_str().unwrap().starts_with(amps), "{why}: {field}");
    };
    at(&mut h, "14.7 A", "at the incoming 400 V");
    assert!(tip(&mut h, "-M50", DRAWN).unwrap().contains("400 V"));

    let d = doc(&mut h);
    let [m, k] = ["-M50", "-K50"].map(|t| d.components_tagged(t)[0]);
    let page = d.representations_of(ecad_model::Subject::Device(m)).next().unwrap().1.page;
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let point = |h: &mut H, c, label: &str| {
        let d = doc(h);
        let points = ecad_model::connectivity::derive::connection_point_positions(&d, page);
        let t = d.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap().0;
        points.iter().find(|(x, _, _)| *x == t).unwrap().2
    };
    let motor = point(&mut h, m, "U1");
    run(&mut h, "place", json!({"symbol": "power1", "at": [motor.x, motor.y + 40.0], "device": k.hex()}));
    let (load, line) = (point(&mut h, k, "2"), point(&mut h, k, "1"));
    let mut rows = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    let rest = rows.as_array_mut().unwrap();
    for r in rest.iter_mut().filter_map(Value::as_object_mut) {
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
    }
    for (name, supply) in [("S50", "690/400 V 3~"), ("S51", "500 V 3~")] {
        rest.push(json!({"name": name, "prefix": "", "kind": "dc_plus", "supply": supply}));
    }
    run(&mut h, "wiresettings", json!({"potentials": rest}));
    run(&mut h, "wire", json!({"points": [[motor.x, motor.y], [load.x, load.y]]}));
    // A lamp on the line side: the wire there has both its ends.
    run(&mut h, "place", json!({"symbol": "lamp", "at": [line.x, line.y + 30.0], "tag": "-P50"}));
    let lamp = doc(&mut h).components_tagged("-P50")[0];
    let end = point(&mut h, lamp, "X2");
    let up = run(&mut h, "wire", json!({"points": [[line.x, line.y], [end.x, end.y]], "potential": "S50"}));
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);
    at(&mut h, "8.5 A", "at the 690 V behind the contactor");
    run(&mut h, "potential", json!({"wire": up["wire"], "value": "S51"}));
    at(&mut h, "11.7 A", "at the 500 V now there");

    set(&mut h, "-M50", "rating.current", "15 A");
    assert_eq!(says(&mut h, "-M50", DRAWN), "15 A", "what is typed wins");

    // Behind a transformer it is not the incoming supply that feeds it.
    set(&mut h, "-M51", "rating", "0.37 kW");
    set(&mut h, "-M51", "rating.power_factor", "0.7");
    set(&mut h, "-M51", "rating.efficiency", "60 %");
    assert!(says(&mut h, "-M51", DRAWN).starts_with("3.83 A"), "at 230 V: {}", says(&mut h, "-M51", DRAWN));
    let d = doc(&mut h);
    let [m, t] = ["-M51", "-T50"].map(|t| d.components_tagged(t)[0]);
    let out = d.connection_points_of(t).find(|(_, p)| p.role == Some(ecad_model::PointRole::Output)).unwrap().1.label.clone().unwrap();
    let (a, b) = (point(&mut h, m, "U1"), point(&mut h, t, &out));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(&mut h, "wire", json!({"points": [[a.x, a.y], [a.x, b.y], [b.x, b.y]]}));
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);
    assert_eq!(says(&mut h, "-M51", DRAWN), "", "the voltage behind the transformer is not known");
}
