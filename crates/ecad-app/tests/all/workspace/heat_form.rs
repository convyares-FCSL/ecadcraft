//! What is typed of an enclosure's heat, in its Properties (docs/user/power.md, "Heat"): one section, the same in Panels,
//! on the layout page and beside a Heat card; the temperature it gives, what that rests on and which temperature the panel
//! wires are rated at; the diversity groups in Settings, and a heater's power on its device. Every value is made up.

use ecad_app::power::list::PowerView;
use ecad_app::settings::Section;
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_model::objects::power::{Climate, EnclosureHeat};
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc, shot};
use crate::common::{ById, get_by_key, has_key};
use crate::wires::power_lines::painted;
use crate::wires::rating::{H, show};
use crate::wires::volt_drop::{demo, device, run, wire};

const FIELD: &str = "ecad.project.detail.field";

fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = shot(h, deltas, &out.join(name));
    }
}

/// Type `text` in the field `id` over what it has, and leave it with Tab.
fn type_into(h: &mut H, id: &str, text: &str) {
    get_by_key(h, id).scroll_to_me();
    h.run_steps(3);
    get_by_key(h, id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    if !text.is_empty() {
        get_by_key(h, id).type_text(text);
    }
    h.run_steps(1);
    h.key_press(Key::Tab);
    h.run_steps(5);
}

fn field(h: &mut H, key: &str, text: &str) {
    type_into(h, &format!("{FIELD}.{key}"), text);
}

fn press(h: &mut H, id: &str) {
    get_by_key(h, id).scroll_to_me();
    h.run_steps(3);
    get_by_key(h, id).click();
    h.run_steps(5);
}

/// The heat typed for the demo's one enclosure.
fn heat(h: &mut H) -> EnclosureHeat {
    doc(h).enclosures().values().next().and_then(|e| e.heat.clone()).unwrap_or_default()
}

/// Panels ▸ Panels, with the demo's enclosure picked.
fn panels(h: &mut H) {
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
}

/// The demo with a tall window, so that a whole form shows, and its enclosure of 2.16 m² of free surface.
fn project(deltas: Deltas) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = demo(deltas);
    run(&mut h, "enclosure", json!({"location": "+CP1", "size": "800x1200x300"}));
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(4);
    (tmp, h)
}

#[test]
fn heat_typed_on_the_enclosure_says_what_its_wires_are_rated_at() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = project(deltas.clone());
    let w = wire(&mut h, "Q03:2", "S01:11");
    let fields = json!({"size": 2.5, "rated_current": 20, "rated_at": 30, "max_temperature": 70});
    let made = run(&mut h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Made up", "fields": fields}));
    run(&mut h, "wiretype", json!({"wire": w.hex(), "value": made["id"]}));
    panels(&mut h);

    // The project's values are faint, not typed; with no heat transfer nothing is worked out and nothing is asked for.
    assert_eq!(heat(&mut h), EnclosureHeat::default());
    assert_eq!(h.get_by_id(&format!("{FIELD}.ambient")).accesskit_node().value().unwrap_or_default(), "", "the project's ambient is not its own");
    assert!(!painted(&h, "surface") && !painted(&h, "are rated at"), "nothing said yet");

    field(&mut h, "ambient", "35");
    field(&mut h, "transfer", "11.88 W/K");
    // 0 W: as warm as the air around it, and the wires at the project's 40 °C.
    assert!(painted(&h, "35 \u{b0}C, from 0 W and +CP1's surface; "), "what it rests on");
    assert!(painted(&h, "devices have no heat loss typed"));
    assert!(painted(&h, "are rated at the panel temperature, 40 \u{b0}C"), "the typed one is the higher");

    // Two loads that are no device: 178.2 W make it 35 + 178.2 / 11.88 = 50 °C.
    type_into(&mut h, "ecad.heat.load.what.0", "Customer's drive");
    assert!(heat(&mut h).other_loads.is_empty(), "a name with no watts waits");
    type_into(&mut h, "ecad.heat.load.watts.0", "170");
    type_into(&mut h, "ecad.heat.load.watts.1", "8.2 W");
    let loads: Vec<(Option<String>, f64)> =
        heat(&mut h).other_loads.iter().map(|l| (l.what.as_ref().map(ToString::to_string), l.heat_loss.0)).collect();
    assert_eq!(loads, [(Some("Customer's drive".to_string()), 170.0), (None, 8.2)]);
    assert!(painted(&h, "50 \u{b0}C, from 178.2 W and +CP1's surface; "));
    assert!(painted(&h, "are rated at the temperature worked out, 50 \u{b0}C. It is above the panel temperature, 40 \u{b0}C"));
    picture(&h, &deltas, "panels-heat.png");

    // It is what the wire's rating uses, and the rating says so.
    let r = run(&mut h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    let panel = r["factors"].as_array().unwrap().iter().find(|f| f["name"] == "panel").unwrap().clone();
    assert_eq!((&panel["input"], &panel["from"]), (&json!("50 \u{b0}C"), &json!("Heat, +CP1")));
    show(&mut h, ListsView::Wires);
    let k = h.state().dialogs.reports.as_ref().unwrap().wires.source.ids.iter().position(|c| *c == w).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.run_steps(8);
    assert!(painted(&h, "Rated at 50 \u{b0}C, from 178.2 W and +CP1's surface; "), "on the wire's rating");
    picture(&h, &deltas, "wire-rating.png");

    // The same fields beside the Heat card and on the layout page, where nothing else is typed of its heat.
    show(&mut h, ListsView::Power);
    h.state_mut().shell.state.set_tab(Tab::Heat);
    h.run_steps(4);
    let e = h.state().dialogs.reports.as_ref().unwrap().power.cards[0].0;
    PowerView::select_enclosure(&mut h.state_mut().dialogs.reports.as_mut().unwrap().power, e);
    h.run_steps(8);
    assert_eq!(crate::common::all_by_key(&h, &format!("{FIELD}.ambient")).len(), 1);
    assert!(has_key(&h, "ecad.heat.load.what.2"), "two loads and a blank line");
    get_by_key(&h, "ecad.heat.load.what.2").scroll_to_me();
    h.run_steps(5);
    picture(&h, &deltas, "heat-card.png");
    assert!(painted(&h, "50 \u{b0}C, from 178.2 W"));
    let page = ecad_electrical::panel::page_of(&doc(&mut h), e).unwrap();
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::Layout);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(10);
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Page);
    get_by_key(&h, "ecad.heat.load.what.2").scroll_to_me();
    h.run_steps(5);
    picture(&h, &deltas, "layout-page.png");
    assert!(has_key(&h, &format!("{FIELD}.ambient")), "on its layout page");

    // A higher one typed for the project wins, as every wire takes the higher.
    panels(&mut h);
    run(&mut h, "setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": "55"}));
    h.run_steps(4);
    assert!(painted(&h, "are rated at the panel temperature, 55 \u{b0}C"));

    // A load removed is one step to undo; a word where a number goes is refused and stays as typed.
    press(&mut h, "ecad.heat.load.remove.0");
    assert_eq!(heat(&mut h).other_loads.len(), 1);
    run(&mut h, "undo", json!({}));
    h.run_steps(4);
    assert_eq!(heat(&mut h).other_loads.len(), 2);
    // The list beside it says the same project: 178.2 W of the 11.88 × 5 = 59.4 W it can lose.
    assert!(painted(&h, "300 %"), "its heat load in the list");
    field(&mut h, "ambient", "warm");
    assert_eq!(heat(&mut h).ambient.map(|t| t.0), Some(35.0));
    picture(&h, &deltas, "refused.png");
    assert!(painted(&h, "warm is not a temperature"));
}

#[test]
fn a_heated_enclosure_needs_both_its_minimums() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = project(deltas.clone());
    panels(&mut h);
    run(&mut h, "enclosure", json!({"location": "+CP1", "ambient": 35, "transfer": "11.88 W/K"}));
    h.run_steps(4);
    field(&mut h, "min_ambient", "-10");
    assert_eq!(heat(&mut h).heater, None, "one waits for the other");
    assert!(painted(&h, "needs both"));
    field(&mut h, "min_inside", "5");
    let need = heat(&mut h).heater.map(|n| (n.min_ambient.0, n.min_inside.0));
    assert_eq!(need, Some((-10.0, 5.0)));
    // 11.88 × 15 = 178.2 W, and no heater stands in it.
    assert!(painted(&h, "Needs 178.2 W of heating; its heaters give 0 W."));

    field(&mut h, "min_inside", "");
    assert_eq!(heat(&mut h).heater, None, "one cleared: heated no more");
}

#[test]
fn a_heater_and_a_diversity_group_are_set_in_the_app() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = project(deltas.clone());
    // The groups: a blank line adds one, once it has a name and a number.
    h.state_mut().open_settings(Section::Panel);
    h.run_steps(6);
    type_into(&mut h, "ecad.power_groups.name.0", "Valves");
    assert!(doc(&mut h).settings().power.groups.is_empty(), "a name alone waits");
    type_into(&mut h, "ecad.power_groups.on.0", "4");
    type_into(&mut h, "ecad.power_groups.name.1", "Lamps");
    type_into(&mut h, "ecad.power_groups.on.1", "70 %");
    let groups = |h: &mut H| doc(h).settings().power.groups.iter().map(|g| (g.name.to_string(), g.on.shown())).collect::<Vec<_>>();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(groups(&mut h), [pair("Valves", "4"), pair("Lamps", "70 %")]);
    let k = device(&mut h, "K01");
    run(&mut h, "powergroup", json!({"devices": [k.hex()], "group": "Valves"}));
    h.run_steps(4);
    picture(&h, &deltas, "settings-groups.png");

    // Renamed, its loads follow; what is no number is refused; removed, its loads leave it.
    type_into(&mut h, "ecad.power_groups.name.0", "Solenoids");
    assert_eq!(doc(&mut h).devices()[&k].datasheet.power.diversity_group.as_ref().map(ToString::to_string).as_deref(), Some("Solenoids"));
    type_into(&mut h, "ecad.power_groups.on.0", "some");
    assert_eq!(groups(&mut h)[0], pair("Solenoids", "4"));
    assert!(h.state().settings.power_groups.error().is_some_and(|e| e.contains("some is not a count")));
    press(&mut h, "ecad.power_groups.remove.1");
    assert_eq!(groups(&mut h), [pair("Solenoids", "4")]);
    h.state_mut().close_settings();

    // On the device: its group, how many of it are on at once, and what it is of a heater and a fan.
    let rep = ecad_electrical::symbols::reps::head(&doc(&mut h), k).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Device);
    let sheet = ecad_app::inspector::section_name("panel");
    press(&mut h, &sheet);
    h.state_mut().settings.inspector.folded.set_folded("rating", false, false);
    h.run_steps(4);
    assert!(painted(&h, "On at once") && painted(&h, "Solenoids"), "its group and how many of it are on");
    type_into(&mut h, "ecad.props.device.climate", "heater");
    type_into(&mut h, "ecad.props.device.heater_power", "150");
    let climate = |h: &mut H| doc(h).devices()[&k].datasheet.power.climate.clone();
    assert!(matches!(climate(&mut h), Some(Climate::Heater { power: Some(power) }) if power.0 == 150.0), "{:?}", climate(&mut h));
    picture(&h, &deltas, "device-heater.png");
    type_into(&mut h, "ecad.props.device.climate", "Filter fan");
    assert!(!has_key(&h, "ecad.props.device.heater_power"), "a fan has no heater power");
    type_into(&mut h, "ecad.props.device.airflow", "100");
    assert!(matches!(climate(&mut h), Some(Climate::FilterFan { airflow: Some(air) }) if air == 100.0), "{:?}", climate(&mut h));
    type_into(&mut h, "ecad.props.device.climate", "");
    assert_eq!(climate(&mut h), None);
}

/// Show device `c` in the right panel, what it is on the panel open.
fn on_device(h: &mut H, c: ecad_model::DeviceId) {
    let rep = ecad_electrical::symbols::reps::head(&doc(h), c).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    crate::inspector::tabs::only(h, ecad_app::shell::cards::Card::Device);
    h.run_steps(4);
    if !has_key(h, "ecad.props.device.climate") {
        press(h, &ecad_app::inspector::section_name("panel"));
    }
    h.state_mut().settings.inspector.folded.set_folded("rating", false, false);
    h.run_steps(4);
}

/// Coolers are devices: what each is and its figures are typed on it, and the enclosure's Heat names what it counted, with
/// what, and what it left out for want of a figure.
#[test]
fn coolers_count_in_the_enclosures_heat_and_a_blank_one_says_so() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = project(deltas.clone());
    run(
        &mut h,
        "enclosure",
        json!({"location": "+CP1", "ambient": 35, "inside_limit": 40, "transfer": "11.88 W/K",
        "other_loads": [{"what": "Drives", "heat_loss": 920}]}),
    );
    let page: ecad_model::PageId = serde_json::from_value(run(&mut h, "newpage", json!({"title": "Climate"}))["page"].clone()).unwrap();
    run(&mut h, "openpage", json!({"page": page.hex()}));
    let mut placed = Vec::new();
    for (symbol, tag, x) in [("motor1", "E10", 60.0), ("heater", "E11", 120.0), ("heater", "E12", 180.0)] {
        run(&mut h, "place", json!({"symbol": symbol, "at": [x, 150.0], "tag": tag}));
        let d = device(&mut h, tag);
        run(&mut h, "setprop", json!({"device": d.hex(), "key": "location", "value": "+CP1"}));
        placed.push(d);
    }
    let [fan, cooler, own] = placed[..] else { panic!("three devices") };
    let has_group = |h: &H| has_key(h, "ecad.props.device.diversity_group");

    on_device(&mut h, fan);
    assert!(!has_key(&h, "ecad.props.device.airflow"), "no figure before what it is");
    type_into(&mut h, "ecad.props.device.climate", "Filter fan");
    assert!(has_group(&h), "a fan is a load: its diversity group is on it");
    picture(&h, &deltas, "device-filter-fan.png");
    on_device(&mut h, cooler);
    type_into(&mut h, "ecad.props.device.climate", "Air conditioner");
    for (key, v) in [("cooling_power", "800 W"), ("cooling_inside", "35"), ("cooling_ambient", "35")] {
        type_into(&mut h, &format!("ecad.props.device.{key}"), v);
    }
    assert!(has_group(&h));
    picture(&h, &deltas, "device-air-conditioner.png");
    on_device(&mut h, own);
    type_into(&mut h, "ecad.props.device.climate", "Custom");
    type_into(&mut h, "ecad.props.device.climate_name", "Water cooler");
    picture(&h, &deltas, "device-custom.png");

    // 920 W, 800 of them taken out: 35 + 120 / 11.88 = 45.1 °C. The other two have nothing typed.
    panels(&mut h);
    get_by_key(&h, "ecad.heat.load.what.1").scroll_to_me();
    h.run_steps(5);
    picture(&h, &deltas, "panels-one-counted.png");
    for words in [
        "45.1 \u{b0}C with the cooling running all the time, from 920 W, +CP1's surface and -E11 (800 W at 35 \u{b0}C inside and 35 \u{b0}C ambient)",
        "-E10 not counted: no airflow typed",
        "-E12 not counted: no cooling per kelvin or cooling power typed",
        "are rated at the temperature worked out, 45.1 \u{b0}C",
    ] {
        assert!(painted(&h, words), "{words}");
    }
    // 120 / (11.88 + 33.5 + 20) = 1.8 K above the ambient with all three.
    run(&mut h, "setprop", json!({"device": fan.hex(), "key": "airflow", "value": "100"}));
    run(&mut h, "setprop", json!({"device": own.hex(), "key": "cooling_per_kelvin", "value": "20"}));
    h.run_steps(5);
    assert!(painted(&h, "36.8 \u{b0}C with the cooling running all the time") && painted(&h, "-E10 (100 m\u{b3}/h)") && painted(&h, "-E12 (20 W/K)"));
    assert!(!painted(&h, "not counted"));
    // More cooling than heat: cooler than its power is stated at, and no figure is made up for that.
    run(&mut h, "enclosure", json!({"location": "+CP1", "other_loads": [{"what": "Drives", "heat_loss": 500}]}));
    h.run_steps(5);
    assert!(painted(&h, "35 \u{b0}C or below with the cooling running"));
    picture(&h, &deltas, "panels-all-counted.png");

    // The card says how many count, and lists each.
    run(&mut h, "setprop", json!({"device": fan.hex(), "key": "airflow", "value": null}));
    show(&mut h, ListsView::Power);
    h.state_mut().shell.state.set_tab(Tab::Heat);
    h.run_steps(4);
    let e = h.state().dialogs.reports.as_ref().unwrap().power.cards[0].0;
    PowerView::select_enclosure(&mut h.state_mut().dialogs.reports.as_mut().unwrap().power, e);
    h.run_steps(8);
    assert!(painted(&h, "2 cooling devices") && painted(&h, "35.0 \u{b0}C or below, limit 40"), "on the card");
    h.query_all_by_label("Result").last().unwrap().scroll_to_me();
    h.run_steps(5);
    picture(&h, &deltas, "heat-card.png");
    assert!(painted(&h, "a thermostat is not worked out"));
}
