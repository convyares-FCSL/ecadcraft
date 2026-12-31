//! User fields in the lists on the demo: a list's value is picked in its cell, and Devices has one column for a name whichever
//! type of device has it (`docs/user/properties.md`, "User fields").

use eframe::egui::{Modifiers, PointerButton, Pos2, accesskit::Role, pos2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::save_both;
use crate::pages::project_panel::doc;
use crate::reports::part_lines::run;
use crate::shell::on_the_demo::H;
use crate::terminal_strips::menus_on_the_demo::five;
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_electrical::references::devices::table::Shape;
use ecad_model::objects::fields::Object;
use ecad_model::{DeviceId, DeviceType, UserFieldNo as No, UserValues};

/// Tick column `title` in the chooser of the table that has a column `beside`.
fn tick(h: &mut H, beside: &str, title: &str) {
    h.query_all_by_role_and_label(Role::ColumnHeader, beside).next().unwrap_or_else(|| panic!("a column {beside}")).click_secondary();
    h.run_steps(4);
    h.get_by_role_and_label(Role::CheckBox, title).click();
    h.run_steps(3);
    h.get_by_label("Done").click();
    h.run_steps(4);
}

/// Click the cell at `at`, and open it with Enter.
fn open(h: &mut H, at: Pos2) {
    h.event(eframe::egui::Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
}

/// Open the cell under `title` in the row that says `row`, and pick `value` in the list that opens there.
fn pick_in(h: &mut H, deltas: &Deltas, title: &str, row: &str, value: &str) {
    let x = h.get_by_role_and_label(Role::ColumnHeader, title).rect().center().x;
    let rows = h.query_all_by_role(Role::Row).filter(|n| n.accesskit_node().label().is_some_and(|l| l.contains(row)));
    let y = rows.map(|n| n.rect().center().y).next().unwrap_or_else(|| panic!("a row {row}"));
    open(h, pos2(x, y));
    save_both(h, deltas, "cell-location");
    h.get_by_role_and_label(Role::ListBoxOption, value).click();
    h.run_steps(5);
}

fn list(h: &mut H, field: &str, name: &str, choices: Value) {
    run(h, "fieldrule", json!({"field": field, "name": name, "kind": "list", "choices": choices}));
}

fn holding<'a>(all: impl Iterator<Item = &'a UserValues>, value: &str) -> usize {
    all.filter(|u| u.get(&No::One).is_some_and(|v| v.as_str() == value)).count()
}

/// Wires, cables, terminals and locations each pick a list's value in the cell of its column; the list has the values it has now.
#[test]
fn a_list_s_value_is_picked_in_its_cell() {
    let deltas = Deltas::default();
    let (_tmp, mut h, strip) = five(&deltas);
    let h = &mut h;
    for object in ["wire", "cable", "terminal_block", "location"] {
        list(h, &format!("{object}.user_1"), "Fitted", json!(["Shop", "Site"]));
    }
    h.run_steps(4);

    // A terminal, on the plan that is open.
    tick(h, "Level", "Fitted");
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connection_points;
    let key = v.table.view.visible_keys()[0];
    let col = ecad_widgets::table::TableSource::columns(&v.source).iter().find(|c| c.title == "Fitted").unwrap().id;
    assert!(v.table.start_edit(&v.source, key, col));
    h.run_steps(4);
    save_both(h, &deltas, "cell-list");
    h.get_by_role_and_label(Role::ListBoxOption, "Shop").click();
    h.run_steps(5);
    let d = doc(h);
    let DeviceType::TerminalStrip(s) = &d.devices()[&strip].device_type else { panic!("a strip") };
    assert_eq!(holding(s.blocks().map(|(_, b)| &b.user), "Shop"), 1);

    h.state_mut().set_workspace(Workspace::Wiring);
    h.state_mut().shell.state.set_tab(Tab::Wires);
    h.run_steps(8);
    tick(h, "Colour", "Fitted");
    // Its list has what the field's has now.
    list(h, "wire.user_1", "Fitted", json!(["Shop", "Yard"]));
    h.run_steps(6);
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let key = v.table.view.visible_keys()[0];
    assert!(v.table.start_edit(&v.source, key, col));
    h.run_steps(4);
    h.get_by_role_and_label(Role::ListBoxOption, "Yard").click();
    h.run_steps(5);
    assert_eq!(holding(doc(h).wires().values().map(|w| &w.user), "Yard"), 1);

    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(8);
    tick(h, "Glands", "Fitted");
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables;
    assert!(v.table.start_edit(&v.source, 0, col));
    h.run_steps(4);
    h.get_by_role_and_label(Role::ListBoxOption, "Site").click();
    h.run_steps(5);
    assert_eq!(holding(doc(h).cables().values().map(|c| &c.user), "Site"), 1);

    h.state_mut().set_workspace(Workspace::Devices);
    h.state_mut().shell.state.set_tab(Tab::Structure);
    h.run_steps(8);
    tick(h, "Pages", "Fitted");
    let tag = doc(h).project().locations[0].tag.to_string();
    pick_in(h, &deltas, "Fitted", &tag, "Site");
    assert_eq!(holding(doc(h).project().locations.iter().map(|l| &l.user), "Site"), 1);
}

/// Devices has a column for a name a connector's or a slot's field has, typed or picked there as its own type's field is, and one
/// column where several types have the name.
#[test]
fn devices_has_a_column_for_a_connector_s_and_a_slot_s_field() {
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = crate::terminal_strips::strip_tags_on_the_demo::demo_page_with(Some(deltas.clone()));
    let h = &mut h;
    let id = |v: &Value, k: &str| -> DeviceId { serde_json::from_value(v[k].clone()).unwrap() };
    let connector = id(&run(h, "connector", json!({"halves": "both", "pins": 2, "layout": "row", "at": [100, 100]})), "device");
    let node = id(&run(h, "plcadd", json!({"plc_type": "CPU"})), "node");
    let slot = id(&run(h, "plcadd", json!({"plc_type": "DI", "node": node.hex(), "slot_number": 1})), "device");
    run(h, "plcplace", json!({"slot": slot.hex(), "at": [40, 200]}));
    list(h, "connector.user_2", "Hood", json!(["Grey", "Black"]));
    run(h, "fieldrule", json!({"field": "plc.user_3", "name": "Firmware"}));
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(8);
    let titles = |h: &H| -> Vec<String> {
        let cols = ecad_widgets::table::TableSource::columns(&h.state().panel.devices.source);
        cols.iter().filter(|c| ["Hood", "Firmware"].contains(&&*c.title)).map(|c| c.title.to_string()).collect()
    };
    assert_eq!(titles(h), ["Hood", "Firmware"]);
    let edit = |h: &mut H, d: DeviceId, title: &str| {
        let v = &mut h.state_mut().panel.devices;
        let col = ecad_widgets::table::TableSource::columns(&v.source).iter().find(|c| c.title == title).unwrap().id;
        v.table.go_to(&v.source, &[d]);
        let started = v.table.start_edit(&v.source, d, col);
        h.run_steps(5);
        started
    };
    tick(h, "Location", "Hood");
    tick(h, "Location", "Firmware");
    let other = *doc(h)
        .devices()
        .iter()
        .find(|(_, d)| ecad_model::objects::user::object_of(&d.device_type) == Object::Device)
        .expect("a device of the demo")
        .0;
    assert!(!edit(h, other, "Hood"), "it has no field of that name");
    assert!(edit(h, connector, "Hood"));
    h.get_by_role_and_label(Role::ListBoxOption, "Grey").click();
    h.run_steps(5);
    assert_eq!(doc(h).devices()[&connector].user[&No::Two].as_str(), "Grey");
    assert!(edit(h, slot, "Firmware"));
    h.state_mut().panel.devices.table.edit.as_mut().unwrap().text = "4.2".into();
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(5);
    assert_eq!(doc(h).devices()[&slot].user[&No::Three].as_str(), "4.2");
    save_both(h, &deltas, "devices");

    // Each has them in its panel, and prints them beside its symbol.
    h.set_size(eframe::egui::vec2(1920.0, 2000.0));
    h.state_mut().panel.devices.table.selection.set([connector]);
    h.state_mut().show_device_row(connector);
    h.run_steps(6);
    save_both(h, &deltas, "connector-panel");
    crate::plc::set_in_properties_on_the_demo::show_slot(h, node, slot);
    save_both(h, &deltas, "slot-panel");
    for field in ["connector.user_2", "plc.user_3"] {
        run(h, "fieldrule", json!({"field": field, "prints": "yes"}));
    }
    h.set_size(eframe::egui::vec2(1920.0, 1200.0));
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(6);
    let d = doc(h);
    let page = d.representations_of(ecad_model::Subject::Device(slot)).next().expect("it is drawn").1.page;
    assert!(ecad_engine::devices::draw::texts_on_page(&d, page).iter().any(|t| t.value == "Grey"), "beside the connector");
    let says = |s: &Shape| matches!(s, Shape::Text { value, .. } if value == "4.2");
    assert!(ecad_engine::plc::draw::slot::parts_on_page(&d, page).iter().any(|p| says(&p.shape)), "in the slot's frame");
    save_both(h, &deltas, "printed");
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);

    // A device's field of that name: one column, and each writes its own type's field.
    run(h, "fieldrule", json!({"field": "device.user_1", "name": "Hood"}));
    h.run_steps(5);
    assert_eq!(titles(h), ["Hood", "Firmware"]);
}
