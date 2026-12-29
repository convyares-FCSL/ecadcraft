//! The right panel on a panel layout page: the Enclosure section with nothing selected, a rail's and a trunking
//! run's sections when one is selected, each edit one transaction; and a device's Datasheet values fold.

use crate::common::ById;
use crate::pages::project_panel::{doc, head, new_app};
use ecad_app::inspector::panel_page::{ON, RAIL, TRUNKING};
use ecad_app::inspector::section_name;
use ecad_app::shell::app::App;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn shell() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// Type into the field named `label` (replacing its text) and press Enter.
fn type_into(h: &mut H, label: &str, text: &str) {
    crate::common::get_by_key(h, label).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    // Select all, then nothing typed: the text is taken out.
    if text.is_empty() {
        h.key_press(Key::Backspace);
    }
    crate::common::get_by_key(h, label).type_text(text);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// +CP1's panel layout page open with one device of +CP1.
fn panel_page() -> (H, String) {
    let mut h = shell();
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().unwrap().to_string();
    crate::common::to_panels(&mut h);
    // Only the Page card open, so its rows have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(3);
    (h, page)
}

/// Select every handle of panel item `item` on the open page.
pub(crate) fn select_item(h: &mut H, item: &str) {
    let id = ecad_model::PanelItemId::parse(item).unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let handles = p
        .read(&mut t.cad.session, |p, _| {
            let page = p.active_page().unwrap();
            p.pages[&page].map.panel_handles(ecad_engine::panel::draw::PanelObject::Item(id))
        })
        .unwrap();
    assert!(!handles.is_empty());
    h.state_mut().cad.session.set_selection(handles);
    h.run_steps(4);
}

/// Properties on Panels ▸ Layout with nothing selected: the enclosure, a bought part.
const SIZE: &str = "W x H x D (mm)";
const DOOR: &str = "Door";

#[test]
fn the_enclosure_section_edits_its_size_door_and_scale_one_transaction_each() {
    let (mut h, _) = panel_page();
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Panels, "a layout page shows in Panels");
    assert!(h.query_by_label(SIZE).is_some(), "the enclosure with nothing selected");
    let before = head(&mut h);
    let e = doc(&mut h).enclosures().values().next().unwrap().clone();
    type_into(&mut h, SIZE, &format!("700x{}x{}", e.size.height.0, e.size.depth.0));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(doc(&mut h).enclosures().values().next().unwrap().size.width.0, 700.0);
    // The door taken away, by its selector.
    h.get_by_label(DOOR).click();
    h.run_steps(3);
    h.get_by_label("No door").click();
    h.run_steps(4);
    assert!(doc(&mut h).enclosures().values().next().unwrap().door.is_none(), "the door taken away");
    assert_eq!(head(&mut h), before + 2);
    // A size that does not read is refused in words and writes nothing.
    type_into(&mut h, SIZE, "tall");
    assert_eq!(head(&mut h), before + 2, "nothing written");
    assert!(h.state().panel.devices.store.refusal().is_some(), "the refusal is shown");
}

/// The Description of an enclosure is its location's: typed here, it is there, and the other way round.
#[test]
fn an_enclosures_ip_rating_and_its_locations_description_are_typed_in_its_form() {
    let (mut h, _) = panel_page();
    let enclosure = |h: &mut H| doc(h).enclosures().values().next().unwrap().clone();
    let described = |h: &mut H| {
        let d = doc(h);
        d.project().locations.iter().find(|l| l.tag.as_str() == "+CP1").and_then(|l| l.descriptions.values().next().map(ToString::to_string))
    };
    let field = |key: &str| format!("{}.{key}", ecad_app::workspace::detail::DETAIL_FIELD);
    let before = head(&mut h);
    type_into(&mut h, &field("ip_rating"), "ip54");
    assert_eq!(enclosure(&mut h).ip_rating.map(|i| i.to_string()).as_deref(), Some("IP54"));
    type_into(&mut h, &field("english"), "Pump control panel");
    assert_eq!((head(&mut h), described(&mut h).as_deref()), (before + 2, Some("Pump control panel")));
    run(&mut h, "designationedit", json!({"aspect": "location", "tag": "+CP1", "description": "Feed pumps"}));
    assert_eq!(h.get_by_id(&field("english")).value().as_deref(), Some("Feed pumps"));
    type_into(&mut h, &field("english"), "");
    assert_eq!(described(&mut h), None);
    type_into(&mut h, &field("ip_rating"), "54");
    assert_eq!(enclosure(&mut h).ip_rating.map(|i| i.to_string()).as_deref(), Some("IP54"), "refused, nothing written");
    assert!(h.state().panel.devices.store.refusal().is_some_and(|r| r.contains("IP65")));
}

#[test]
fn a_selected_rail_and_trunking_run_show_their_sections() {
    let (mut h, _) = panel_page();
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}))["item"].as_str().unwrap().to_string();
    select_item(&mut h, &rail);
    assert!(h.query_by_id(&section_name(RAIL)).is_some(), "the Rail section");
    let before = head(&mut h);
    type_into(&mut h, "ecad.panel.rail.length", "400");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    let it = &d.panel_items()[&ecad_model::PanelItemId::parse(&rail).unwrap()];
    assert!(matches!(it.kind, ecad_model::objects::panel::PanelItemKind::Rail { length, .. } if length.0 == 400.0));

    let run_id = run(&mut h, "trunking", json!({"location": "+CP1", "from": [20, 700], "length": 500}))["item"].as_str().unwrap().to_string();
    select_item(&mut h, &run_id);
    assert!(h.query_by_id(&section_name(TRUNKING)).is_some(), "the Trunking section");
    use ecad_model::objects::panel::{PanelItemKind, TrunkingType};
    let of = |h: &mut H| match &doc(h).panel_items()[&ecad_model::PanelItemId::parse(&run_id).unwrap()].kind {
        PanelItemKind::Trunking { trunking_type, .. } => trunking_type.clone(),
        other => panic!("{other:?}"),
    };
    let pick = |h: &mut H, word: &str| {
        h.get_by_id("ecad.panel.trunking.type").click();
        h.run_steps(3);
        h.get_by_label(word).click();
        h.run_steps(4);
    };
    pick(&mut h, "Closed");
    assert_eq!(of(&mut h), TrunkingType::Closed);
    // Custom asks for its name, and writes nothing until it has one.
    const NAME: &str = "ecad.panel.trunking.type.name";
    let before = head(&mut h);
    pick(&mut h, "Custom");
    assert!(h.get_by_id(NAME).is_focused(), "the name is typed at once");
    assert_eq!((head(&mut h), of(&mut h)), (before, TrunkingType::Closed));
    type_into(&mut h, NAME, "Halogen-free");
    assert_eq!((head(&mut h), of(&mut h).to_string()), (before + 1, "custom:Halogen-free".to_string()));
    pick(&mut h, "Tray");
    assert_eq!(of(&mut h), TrunkingType::Tray);
    assert!(h.query_by_id(NAME).is_none(), "a built-in type has no name to type");
}

#[test]
fn a_device_shows_its_datasheet_values_as_setprop_takes_them() {
    let mut h = shell();
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "size", "value": "45x90x75"}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "mounting", "value": "rail"}));
    let d = doc(&mut h);
    let id = ecad_model::DeviceId::parse(k["device"].as_str().unwrap()).unwrap();
    let devices = std::collections::BTreeSet::from([id]);
    let s = ecad_electrical::properties::device_section(&d, &ecad_drawing_style::REGISTRY, None, &devices, None);
    let sheet: Vec<(&str, &str)> =
        s.rows.iter().filter(|r| r.place == ecad_electrical::properties::DevicePlace::Panel).map(|r| (r.key.as_str(), r.value.as_str())).collect();
    // A coil: its own current is its control power, so no current drawn; a load, so a diversity group.
    let terminals = [("terminals_top", "A1"), ("terminals_bottom", "A2"), ("terminals_left", ""), ("terminals_right", "")];
    let (lines, sheet): (Vec<_>, Vec<_>) = sheet.into_iter().partition(|(k, _)| k.starts_with("terminals_"));
    assert_eq!(lines, terminals, "what Auto chose");
    assert_eq!(sheet, [("size", "45x90x75"), ("shape", "Plain box"), ("mounting", "rail"), ("cut_out", ""), ("heat_loss", ""), ("climate", "")]);
    let load: Vec<_> = rated(&s).into_iter().filter(|(k, _)| !k.starts_with("rating.")).collect();
    assert_eq!(load, [("diversity_group".to_string(), String::new())]);
}

/// The rows under **Rating**, by their key and value.
fn rated(s: &ecad_electrical::properties::Section) -> Vec<(String, String)> {
    let own = s.rows.iter().filter(|r| r.place == ecad_electrical::properties::DevicePlace::Rating);
    own.map(|r| (r.key.clone(), r.value.clone())).collect()
}

/// A power supply shows the power rows that apply to a source under **Rating**, its heat under **On the panel** (follows "Current" in
/// `docs/user/power.md`), each as `setprop` takes it.
#[test]
fn a_power_supply_shows_its_power_values_under_rating_and_its_heat_on_the_panel() {
    let mut h = shell();
    let g = run(&mut h, "place", json!({"symbol": "psu", "at": [100, 100]}));
    for (k, v) in [("boost", "15 A"), ("derating", "40C 2.5%/K"), ("climate", "fan"), ("airflow", "100")] {
        run(&mut h, "setprop", json!({"device": g["device"], "key": k, "value": v}));
    }
    let id = ecad_model::DeviceId::parse(g["device"].as_str().unwrap()).unwrap();
    let section = |h: &mut H| {
        let d = doc(h);
        ecad_electrical::properties::device_section(&d, &ecad_drawing_style::REGISTRY, None, &std::collections::BTreeSet::from([id]), None)
    };
    let rows = |h: &mut H| -> Vec<(String, String)> {
        section(h)
            .rows
            .iter()
            .filter(|r| r.place == ecad_electrical::properties::DevicePlace::Panel)
            .skip_while(|r| r.key != "heat_loss")
            .map(|r| (r.key.clone(), r.value.clone()))
            .collect()
    };
    let text = |rows: &[(&str, &str)]| rows.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
    assert_eq!(rows(&mut h), text(&[("heat_loss", ""), ("climate", "Fan (no filter)"), ("airflow", "100")]));
    let rating = rated(&section(&mut h));
    for row in text(&[("inrush", ""), ("boost", "15"), ("derating", "40C 2.5%/K")]) {
        assert!(rating.contains(&row), "{row:?} in {rating:?}");
    }
    run(&mut h, "setprop", json!({"device": g["device"], "key": "heat_loss", "value": "12 W"}));
    assert_eq!(rows(&mut h)[0], ("heat_loss".to_string(), "12".to_string()));
}

/// A value that is not a number is refused in words and writes nothing; it is never taken as 0.
#[test]
fn a_rail_start_that_is_not_a_number_is_refused_not_taken_as_zero() {
    let (mut h, _) = panel_page();
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 500}))["item"].as_str().unwrap().to_string();
    select_item(&mut h, &rail);
    let before = head(&mut h);
    type_into(&mut h, "ecad.panel.rail.from.0", "abc");
    assert_eq!(head(&mut h), before, "nothing written");
    let error = h.state().settings.panel_tab.error.clone().unwrap_or_default();
    assert!(error.contains("is a number in mm"), "{error}");
    let d = doc(&mut h);
    let it = &d.panel_items()[&ecad_model::PanelItemId::parse(&rail).unwrap()];
    assert!(matches!(it.kind, ecad_model::objects::panel::PanelItemKind::Rail { from, .. } if from.x.0 == 20.0 && from.y.0 == 600.0));
}

/// A trunking run's Size is a choice of the standard's sizes; picking one is one transaction.
#[test]
fn a_trunking_size_is_picked_from_the_standards_sizes() {
    let (mut h, _) = panel_page();
    let id = run(&mut h, "trunking", json!({"location": "+CP1", "from": [20, 700], "length": 500}))["item"].as_str().unwrap().to_string();
    select_item(&mut h, &id);
    let sizes = ecad_electrical::defaults::panel::sizes(&doc(&mut h));
    assert!(sizes.len() > 1, "{sizes:?}");
    let (w, d) = sizes[1];
    let before = head(&mut h);
    h.get_by_id("ecad.panel.trunking.size").click();
    h.run_steps(3);
    h.get_by_label(&format!("{w} \u{d7} {d}")).click();
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let doc = doc(&mut h);
    let it = &doc.panel_items()[&ecad_model::PanelItemId::parse(&id).unwrap()];
    assert!(matches!(it.kind, ecad_model::objects::panel::PanelItemKind::Trunking { width, depth, .. } if width.0 == w && depth.0 == d));
}

/// The panel layout rows reach Checks (Project) once there is something to say: devices placed past a short
/// rail's end, overlapping it and with no size; a placed device of +CP1 is in +CP1, so no row says otherwise.
#[test]
fn checks_lists_the_panel_rows_of_placed_devices() {
    use ecad_electrical::checks::Kind;
    let (mut h, page) = panel_page();
    let k2 = run(&mut h, "place", json!({"symbol": "coil", "at": [160, 100]}));
    run(&mut h, "setprop", json!({"device": k2["device"], "key": "location", "value": "+CP1"}));
    h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    h.run_steps(6);
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 30}))["item"].as_str().unwrap().to_string();
    let devices: Vec<String> = doc(&mut h).devices().keys().map(|k| k.hex()).collect();
    for (i, d) in devices.iter().enumerate() {
        run(&mut h, "placefootprint", json!({"device": d, "page": page, "at": [30 + i * 5, 600], "rail": rail}));
    }
    h.run_steps(6);
    let kinds: Vec<Kind> = h.state().panel.checks.rows().iter().map(|r| r.check.kind).collect();
    for k in [Kind::RailFull, Kind::RailOverlap, Kind::NoSize] {
        assert!(kinds.contains(&k), "{k:?} in {kinds:?}");
    }
    assert!(!kinds.contains(&Kind::LocationUnused), "placed on +CP1's page, they are in +CP1: {kinds:?}");
}

/// What Checks found on a rail is said in the enclosure's Properties too, on its layout page and at its row in Panels: neither
/// passes it with `No checks on`.
#[test]
fn a_full_rail_is_said_in_the_enclosures_properties() {
    let reads =
        |h: &H, words: &str| h.query_all_by(|n| n.label().is_some_and(|l| l.contains(words)) || n.value().is_some_and(|l| l.contains(words))).count();
    let (mut h, page) = panel_page();
    h.run_steps(6);
    assert_eq!(reads(&h, "of 30 mm used"), 0, "there is no rail yet");
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 30}))["item"].as_str().unwrap().to_string();
    let device = doc(&mut h).devices().keys().next().unwrap().hex();
    run(&mut h, "placefootprint", json!({"device": device, "page": page, "at": [30, 600], "rail": rail}));
    h.state_mut().cad.session.set_selection(vec![]);
    h.run_steps(8);
    assert!(h.state().panel.checks.rows().iter().any(|r| r.check.kind == ecad_electrical::checks::Kind::RailFull), "Checks has it");
    assert_eq!(reads(&h, "No checks on +CP1"), 0, "Properties does not pass a panel that has a check");
    assert_ne!(reads(&h, "of 30 mm used"), 0, "it says which rail, and by how much");
}

/// The enclosure's size box has room for its whole value (`600x800x250`), nothing cut off.
#[test]
fn the_enclosure_size_boxes_show_their_whole_values() {
    let (mut h, _) = panel_page();
    let e = doc(&mut h).enclosures().values().next().unwrap().clone();
    let field = h.get_by_label(SIZE).rect();
    let text = format!("{}x{}x{}", e.size.width.0, e.size.height.0, e.size.depth.0);
    let font = ecad_widgets::fonts::font(&h.ctx, ecad_widgets::tokens::ui_type::BODY);
    let need = h.ctx.fonts_mut(|f| f.layout_no_wrap(text.clone(), font, egui::Color32::WHITE).size().x);
    assert!(field.width() >= need, "the box is {} wide for {text} ({need})", field.width());
}

/// One place to edit the enclosure: with nothing selected on its layout page, Properties shows the standard
/// form whichever right card is open (Layout too), and the old enclosure form and 3D export section are gone.
#[test]
fn the_enclosure_has_one_form_whichever_card_is_open() {
    let (mut h, _) = panel_page();
    h.state_mut().open_inspector();
    h.run_steps(4);
    assert!(h.query_by_label(SIZE).is_some(), "the standard form");
    assert!(h.query_by_id("ecad.panel.enclosure.size.0").is_none(), "no old form");
    assert!(h.query_by_id("ecad.panel.export3d.go").is_none(), "export is Panels ▸ 3D's");
}

/// A size that no longer fits the layout page at its scale steps the page down to the first scale at which it
/// does, in the same transaction: the plate, its dimensions and caption stay in the drawing area, never over
/// the title block.
#[test]
fn a_larger_enclosure_steps_its_page_down_to_a_scale_that_fits() {
    let (mut h, page) = panel_page();
    let page = ecad_model::PageId::parse(&page).unwrap();
    let scale_of = |h: &mut H| match doc(h).pages()[&page].kind {
        ecad_model::PageKind::PanelLayout { scale, .. } => scale,
        other => panic!("{other:?}"),
    };
    let was = scale_of(&mut h);
    let before = head(&mut h);
    type_into(&mut h, SIZE, "1800x2000x500");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let now = scale_of(&mut h);
    assert!(now.n() > was.n(), "{was:?} stepped down, now {now:?}");
    let d = doc(&mut h);
    let e = d.enclosures().values().next().unwrap().clone();
    assert!(ecad_electrical::panel::layout::layout(&d, page, &e).unwrap().fits, "the faces fit the drawing area");
    // A smaller enclosure keeps the page's scale.
    type_into(&mut h, SIZE, "600x800x250");
    assert_eq!(scale_of(&mut h), now, "a smaller size keeps the scale");
}

/// A dimension selected shows what its ends hold on to, its direction, its offset and its text, each changed there in one
/// step; words typed over the measure are said to be, and one click brings the measure back.
#[test]
fn a_selected_dimension_is_edited_in_its_section() {
    use ecad_app::inspector::panel_page::dimension::{DIMENSION, MEASURED};
    use ecad_model::objects::panel::{Anchor, Axis, Face, ItemPoint, PanelItemKind};
    let (mut h, _) = panel_page();
    let rail = run(&mut h, "rail", json!({"location": "+CP1", "from": [20, 400], "length": 300}))["item"].as_str().unwrap().to_string();
    let end = json!({"item": {"item": rail, "point": "start"}});
    let start = json!({"face": {"face": "plate", "point": "bottom-left"}});
    let dim = run(&mut h, "dimension", json!({"location": "+CP1", "a": start, "b": end, "axis": "vertical"}));
    let dim = dim["item"].as_str().unwrap().to_string();
    let id = ecad_model::PanelItemId::parse(&dim).unwrap();
    let kind = |h: &mut H| match doc(h).panel_items()[&id].kind {
        PanelItemKind::Dimension { a, b, axis, offset } => (a, b, axis, offset.0),
        _ => panic!("not a dimension"),
    };
    let text = |h: &mut H| doc(h).panel_items()[&id].note.as_ref().map(|n| n.as_str().to_string());
    select_item(&mut h, &dim);
    assert!(h.query_by_id(&section_name(DIMENSION)).is_some(), "the Dimension section");
    let before = head(&mut h);

    h.get_by_id("ecad.panel.dimension.b.point").click();
    h.run_steps(4);
    h.get_by_label("End").click();
    h.run_steps(4);
    let rail = ecad_model::PanelItemId::parse(&rail).unwrap();
    assert_eq!(kind(&mut h).1, Anchor::Item { item: rail, point: ItemPoint::End });
    h.get_by_id("ecad.panel.dimension.a").click();
    h.run_steps(4);
    h.get_by_label("Rail 1").click();
    h.run_steps(4);
    assert_eq!(kind(&mut h).0, Anchor::Item { item: rail, point: ItemPoint::BottomLeft }, "the other thing, at the same point of it");
    h.get_by_id("ecad.panel.dimension.a").click();
    h.run_steps(4);
    h.get_by_label("Plate").click();
    h.run_steps(4);
    assert_eq!(kind(&mut h).0, Anchor::Face { face: Face::Plate, point: ItemPoint::BottomLeft });
    h.get_by_id("ecad.panel.dimension.axis.horizontal").click();
    h.run_steps(4);
    assert_eq!(kind(&mut h).2, Axis::Horizontal);
    type_into(&mut h, "ecad.panel.dimension.offset", "25");
    assert_eq!(kind(&mut h).3, 25.0);
    assert_eq!(head(&mut h), before + 5, "one step each");

    assert!(h.query_by_id(MEASURED).is_none(), "the measured length is printed");
    type_into(&mut h, "ecad.panel.dimension.text", "320 to suit the duct");
    assert_eq!(text(&mut h).as_deref(), Some("320 to suit the duct"));
    assert!(h.query_by_label("Typed over: it measures 320 mm.").is_some(), "said to be typed over");
    h.get_by_id(MEASURED).click();
    h.run_steps(4);
    assert_eq!(text(&mut h), None);
    assert_eq!(head(&mut h), before + 7);

    // The rail gone: the end that held on to it says so, and is put right there.
    run(&mut h, "deletepanelitem", json!({"item": rail.hex()}));
    select_item(&mut h, &dim);
    assert!(h.query_by_id("ecad.panel.dimension.b").is_some(), "still editable");
    h.get_by_id("ecad.panel.dimension.b").click();
    h.run_steps(4);
    h.get_by_label("Plate").click();
    h.run_steps(4);
    assert!(matches!(kind(&mut h).1, Anchor::Face { face: Face::Plate, point: ItemPoint::Centre }), "a face has no ends");
}

/// Layout ▸ Mount has the Fitted plate button, which starts the form.
#[test]
fn the_ribbon_draws_a_fitted_plate() {
    use ecad_app::commands::{actions, ribbon};
    let (mut h, _) = panel_page();
    let mount: Vec<_> = ribbon::all().filter(|g| g.caption == "Mount").flat_map(|g| g.buttons).map(|b| b.label).collect();
    assert_eq!(mount, ["Rail", "Trunking", "Cut-out", "Fitted plate", "Comb busbar"]);
    h.state_mut().start_tool(actions::find("panel.fitted_plate").unwrap());
    h.run_steps(3);
    let prompt = h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert!(prompt.starts_with("Gland plate 200x100: centre"), "{prompt}");
}

/// A fitted plate's section edits it, carrying what is on it; **On** puts a hole or a device on it and takes it off, each one step.
#[test]
fn a_fitted_plate_has_its_section_and_what_is_on_it_says_so() {
    use ecad_model::objects::panel::{PanelItemKind, PlateUse};
    use ecad_model::objects::parts::OnBom;
    let (mut h, page) = panel_page();
    let at = |x: i32| json!({"location": "+CP1", "face": "plate", "at": [x, 300], "size": "20"});
    let hole = run(&mut h, "cutout", at(150))["item"].as_str().unwrap().to_string();
    select_item(&mut h, &hole);
    assert!(h.query_by_id(ON).is_none(), "nothing to choose with no plate");
    let new = json!({"location": "+CP1", "face": "plate", "at": [200, 300], "size": "200x100", "use": "gland"});
    let plate = run(&mut h, "fittedplate", new)["item"].as_str().unwrap().to_string();
    let id = |hex: &str| ecad_model::PanelItemId::parse(hex).unwrap();
    let choose = |h: &mut H, field: &str, word: &str| {
        let before = head(h);
        h.get_by_id(field).click();
        h.run_steps(3);
        h.get_by_label(word).click();
        h.run_steps(4);
        assert_eq!(head(h), before + 1, "{word}: one transaction");
    };

    select_item(&mut h, &hole);
    choose(&mut h, ON, "Gland plate 1");
    assert_eq!(doc(&mut h).panel_items()[&id(&hole)].plate, Some(id(&plate)));

    select_item(&mut h, &plate);
    assert!(h.query_by_label("Stock length").is_none(), "it is one piece");
    type_into(&mut h, "ecad.panel.fittedplate.at.0", "230");
    choose(&mut h, "ecad.panel.fittedplate.use", "Connector plate");
    let d = doc(&mut h);
    let PanelItemKind::FittedPlate { usage, at, ref part, .. } = d.panel_items()[&id(&plate)].kind else { panic!("a plate") };
    assert_eq!((usage, at.x.0, part.on_bom), (PlateUse::Connector, 230.0, None::<OnBom>));
    assert!(matches!(d.panel_items()[&id(&hole)].kind, PanelItemKind::CutOut { at, .. } if at.x.0 == 180.0), "it went along");
    select_item(&mut h, &hole);
    choose(&mut h, ON, "Plate");
    assert_eq!(doc(&mut h).panel_items()[&id(&hole)].plate, None);

    let device = *doc(&mut h).devices().keys().next().unwrap();
    run(&mut h, "placefootprint", json!({"device": device.hex(), "page": page, "face": "plate", "at": [260, 300]}));
    let p = h.state().project().unwrap().clone();
    let rep = ecad_electrical::panel::footprint_of(&doc(&mut h), device).unwrap().rep;
    let t = h.state_mut();
    let handles = p
        .read(&mut t.cad.session, |p, _| p.pages[&p.active_page().unwrap()].map.panel_handles(ecad_engine::panel::draw::PanelObject::Footprint(rep)))
        .unwrap();
    t.cad.session.set_selection(handles);
    t.shell.state.card_open.open[ecad_app::shell::cards::Card::Device.index()] = true;
    h.run_steps(5);
    choose(&mut h, ON, "Connector plate 1");
    let place = ecad_electrical::panel::footprint_of(&doc(&mut h), device).unwrap().place;
    assert_eq!((place.plate, place.at.x.0), (Some(id(&plate)), 260.0), "where it was");
}
