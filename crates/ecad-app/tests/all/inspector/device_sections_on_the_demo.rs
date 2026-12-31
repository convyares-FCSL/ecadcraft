//! The sections of a device on the demo project (docs/user/properties.md, "A device"): the same for one selected on a
//! page and one picked in the Devices list, a rating under Rating, and what only some devices have under **Add**.

use ecad_app::inspector::{ADD, TAG_FIXED, section_name};
use ecad_app::shell::Workspace;
use ecad_app::shell::cards::Card;
use ecad_model::DeviceId;
use eframe::egui::vec2;
use egui_kittest::kittest::NodeT as _;
use serde_json::json;

use crate::canvas::mouse::{Deltas, shot};
use crate::common::{ById as _, get_by_key, has_key};
use crate::pages::project_panel::{doc, head, shots};
use crate::reports::part_lines::{run, type_into};
use crate::shell::on_the_demo::{H, demo};

/// The sections a device can have, by their id.
const SECTIONS: [&str; 9] = ["parts", "rating", "panel", "drawn", "texts-all", "notes", "network", "images", "links"];

/// Pick `id` under **Add**: a section the device has nothing in yet.
pub(crate) fn add(h: &mut H, id: &str) {
    for id in [ADD.to_string(), format!("{ADD}.{id}")] {
        h.get_by_id(&id).scroll_to_me();
        h.run_steps(4);
        h.get_by_id(&id).click();
        h.run_steps(4);
    }
}

/// `c` selected on its page, the Device card alone.
pub(crate) fn in_draw(h: &mut H, c: DeviceId) {
    let rep = ecad_electrical::symbols::reps::goto(&doc(h), c, None).unwrap();
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    super::tabs::only(h, Card::Device);
    h.run_steps(5);
}

fn in_devices(h: &mut H, c: DeviceId) {
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(c);
    h.run_steps(6);
}

/// What the panel has of [`SECTIONS`].
fn sections(h: &H) -> Vec<&'static str> {
    SECTIONS.into_iter().filter(|id| h.query_by_id(&section_name(id)).is_some()).collect()
}

/// Open section `id` where it is folded; `row` is a row of it.
pub(crate) fn open(h: &mut H, id: &str, row: &str) {
    if !has_key(h, row) {
        h.get_by_id(&section_name(id)).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&section_name(id)).click();
        h.run_steps(5);
    }
}

#[test]
fn a_device_has_the_same_sections_in_draw_and_in_devices() {
    let (_tmp, mut h, _) = demo("same-sections");
    h.set_size(vec2(1920.0, 1600.0));
    let k = doc(&mut h).components_tagged("-K01")[0];
    let top = ["tag", "description", "location", "function"].map(|key| format!("ecad.props.device.{key}"));
    in_draw(&mut h, k);
    let draw = sections(&h);
    assert!(["parts", "rating", "panel", "drawn"].iter().all(|id| draw.contains(id)), "{draw:?}");
    assert!(["network", "images", "links"].iter().all(|id| !draw.contains(id)), "it has none of these: {draw:?}");
    assert!(top.iter().all(|id| has_key(&h, id)), "the top rows in Draw");
    in_devices(&mut h, k);
    assert_eq!(sections(&h), draw, "Devices has what Draw has");
    let places = h.state().settings.inspector.device.as_ref().unwrap().drawn.iter().map(|r| r.at.clone()).collect::<Vec<_>>();
    assert!(places.iter().all(|at| !at.contains('?')), "each symbol says where it is: {places:?}");
    assert!(top.iter().all(|id| has_key(&h, id)), "the top rows in Devices");
    // What is typed in Devices is the device's, in Draw too.
    type_into(&mut h, "ecad.props.device.description", "Pump contactor");
    open(&mut h, "panel", "ecad.props.device.heat_loss");
    type_into(&mut h, "ecad.props.device.heat_loss", "7");
    in_draw(&mut h, k);
    assert_eq!(get_by_key(&h, "ecad.props.device.description").accesskit_node().value().as_deref(), Some("Pump contactor"));
    open(&mut h, "panel", "ecad.props.device.heat_loss");
    assert_eq!(get_by_key(&h, "ecad.props.device.heat_loss").accesskit_node().value().as_deref(), Some("7"));
}

/// The device picked in the list is the one shown and edited, whatever is selected on the page behind it.
#[test]
fn the_device_picked_in_the_list_is_the_one_edited() {
    let (_tmp, mut h, _) = demo("listed-not-selected");
    h.set_size(vec2(1920.0, 1600.0));
    let d = doc(&mut h);
    let (k, g) = (d.components_tagged("-K01")[0], d.components_tagged("-G01")[0]);
    in_draw(&mut h, k);
    in_devices(&mut h, g);
    let before = doc(&mut h).devices()[&k].clone();
    type_into(&mut h, "ecad.props.device.description", "Control supply");
    let d = doc(&mut h);
    assert_eq!(d.devices()[&g].description.as_deref(), Some("Control supply"));
    assert_eq!(d.devices()[&k].description, before.description);
}

#[test]
fn a_rating_stands_under_rating_and_never_among_notes() {
    use ecad_electrical::properties::{DevicePlace, device_section};
    let (_tmp, mut h, _) = demo("rating-place");
    let d = doc(&mut h);
    let mut seen = 0;
    for c in d.devices().keys() {
        let s = device_section(&d, &ecad_drawing_style::REGISTRY, None, &std::collections::BTreeSet::from([*c]), None);
        for r in
            s.rows.iter().filter(|r| r.key.starts_with("rating.") || ["inrush", "boost", "derating", "diversity_group"].contains(&r.key.as_str()))
        {
            assert_eq!(r.place, DevicePlace::Rating, "{} of {:?}", r.key, d.devices()[c].tag());
            seen += 1;
        }
    }
    assert!(seen > 0, "the demo's devices have ratings");
}

/// A motor's speed reads in the unit of the language shown, and is typed in it.
#[test]
fn a_speed_is_shown_and_typed_in_the_unit_of_the_language() {
    for (language, unit) in [("de", "1/min"), ("fr", "tr/min"), ("en", "rpm")] {
        let (_tmp, mut h, _) = demo("speed-unit");
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.set_size(vec2(1920.0, 1600.0));
        let m = doc(&mut h).components_tagged("-M01")[0];
        in_devices(&mut h, m);
        let field = "ecad.props.device.rating.speed";
        assert_eq!(get_by_key(&h, field).accesskit_node().value(), Some(format!("1450 {unit}")));
        type_into(&mut h, field, &format!("2900 {unit}"));
        assert_eq!(get_by_key(&h, field).accesskit_node().value(), Some(format!("2900 {unit}")), "{language}");
    }
}

/// The **Fixed** tick beside the tag keeps it through a renumbering, in one step.
#[test]
fn the_tag_is_fixed_by_its_tick() {
    let (_tmp, mut h, _) = demo("tag-fixed");
    h.set_size(vec2(1920.0, 1600.0));
    let k = doc(&mut h).components_tagged("-K01")[0];
    in_devices(&mut h, k);
    let fixed = |h: &mut H| doc(h).devices()[&k].tag.is_fixed();
    let (was, before) = (fixed(&mut h), head(&mut h));
    h.get_by_id(TAG_FIXED).click();
    h.run_steps(5);
    assert_eq!((fixed(&mut h), head(&mut h)), (!was, before + 1));
}

/// A device has a network, a picture or a linked device only when it has one; **Add** opens the section to give it one,
/// and another device's panel does not have it.
#[test]
fn a_section_only_some_devices_have_is_asked_for_under_add() {
    let (_tmp, mut h, _) = demo("add-section");
    h.set_size(vec2(1920.0, 1600.0));
    let d = doc(&mut h);
    let (k, g) = (d.components_tagged("-K01")[0], d.components_tagged("-G01")[0]);
    in_devices(&mut h, k);
    let before = head(&mut h);
    add(&mut h, "network");
    assert!(sections(&h).contains(&"network"));
    assert_eq!(head(&mut h), before, "nothing is written until something is typed");
    in_devices(&mut h, g);
    assert!(!sections(&h).contains(&"network"), "-G01's own panel");
    run(&mut h, "networkconnection", json!({"device": g.hex(), "network": "profinet", "name": "Line 1", "address": "192.168.0.10"}));
    h.run_steps(5);
    assert!(sections(&h).contains(&"network"), "it has one now");
}

/// A relay, a device on a network and one with a tag alone, in Draw and in Devices, dark, as pictures.
#[test]
fn look_check_the_device_sections() {
    let Some(out) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let tmp = tempfile::Builder::new().prefix("ecad-look-sections-").tempdir().unwrap();
        let path = crate::checks::ui::demo_file(tmp.path());
        let deltas = Deltas::default();
        let mut h = crate::shell::look::window(w, high, deltas.clone());
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(4);
        let k = doc(&mut h).components_tagged("-K01")[0];
        run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "AB-1NO", "description": "Auxiliary contact block"}}));
        let place = |h: &mut H, symbol: &str, tag: &str, at: [i32; 2]| {
            let made = run(h, "place", json!({"symbol": symbol, "at": at, "tag": tag}));
            DeviceId::parse(made["device"].as_str().unwrap()).unwrap()
        };
        let drive = place(&mut h, "motor3", "T01", [300, 60]);
        let bare = place(&mut h, "coil", "K90", [340, 60]);
        run(&mut h, "setprop", json!({"device": drive.hex(), "key": "description", "value": "Pump drive"}));
        run(
            &mut h,
            "networkconnection",
            json!({"device": drive.hex(), "network": "profinet", "name": "Line 1", "address": "192.168.0.20", "ports": ["X1 P1", "X1 P2"]}),
        );
        for (c, name) in [(k, "relay"), (drive, "network"), (bare, "tag-alone")] {
            for at in ["draw", "devices"] {
                if at == "draw" {
                    in_draw(&mut h, c)
                } else {
                    in_devices(&mut h, c)
                }
                h.get_by_id("ecad.props.device.tag").scroll_to_me();
                h.event(eframe::egui::Event::PointerMoved((w * 0.4, high * 0.9).into()));
                h.run_steps(20);
                drop(shot(&h, &deltas, &out.join(format!("{name}-{at}-{high}.png"))));
                if c == k || c == drive {
                    let last = if c == k { "ecad.inspector.drawn.row.0" } else { "ecad.inspector.network.add" };
                    if let Some(n) = h.query_by_id(last) {
                        n.scroll_to_me();
                        h.run_steps(20);
                        drop(shot(&h, &deltas, &out.join(format!("{name}-{at}-{high}-below.png"))));
                    }
                }
            }
        }
        crate::reports::part_lines::in_parts_list(&mut h, "AB-1NO");
        h.run_steps(20);
        drop(shot(&h, &deltas, &out.join(format!("quantity-in-parts-list-{high}.png"))));
    }
}
