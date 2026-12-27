//! A device's front set in Properties: the terminals along its edges as they are printed on it. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::inspector;
use ecad_app::shell::cards::Card;
use ecad_app::shell::state::RightTab;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_electrical::panel::terminals::lines;
use ecad_model::objects::panel::{DepthFrom, Face, FacePt, View};
use ecad_model::{DeviceId, DeviceShape, RepresentationId, Subject};
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, take};
use crate::pages::project_workspace::H;

use super::items_on_the_demo::{layout, run};

/// Three-pole breakers on a page of their own, each with a size, in +CP1.
fn breakers(h: &mut H, code: &str, at: &[i32]) -> Vec<DeviceId> {
    run(h, "newpage", json!({"title": "Feeders"}));
    let schematic = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(schematic).unwrap();
    h.run_steps(3);
    let one = |x: &i32| {
        let id = run(h, "place", json!({"symbol": "mcb3", "at": [x, 200]}))["device"].as_str().unwrap().to_string();
        for (key, value) in [("location", code), ("size", "54x90x70"), ("mounting", "rail")] {
            run(h, "setprop", json!({"device": id, "key": key, "value": value}));
        }
        DeviceId::parse(&id).unwrap()
    };
    at.iter().map(one).collect()
}

/// `devices` selected by their symbols, with what their Device card says of their datasheet open.
fn select(h: &mut H, devices: &[DeviceId]) {
    let d = doc(h);
    let reps: Vec<RepresentationId> = devices.iter().filter_map(|c| Some(d.representations_of(Subject::Device(*c)).next()?.0)).collect();
    h.state_mut().goto_symbols(&reps).unwrap();
    h.state_mut().open_inspector(RightTab::Device);
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Device;
    }
    h.run_steps(5);
    if h.query_by_id(TOP).is_none() {
        h.get_by_id(&inspector::section_name("datasheet")).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&inspector::section_name("datasheet")).click();
        h.run_steps(8);
    }
}

const TOP: &str = "ecad.props.device.terminals_top";

fn shown(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

fn type_into(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    if text.is_empty() {
        h.key_press(Key::Backspace);
    } else {
        h.get_by_id(id).type_text(text);
    }
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(5);
}

/// One typing for two equal devices; what is left out, and what they do not have, is said under the line; emptied it is Auto again.
#[test]
fn a_line_of_terminals_is_typed_once_for_equal_devices() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, _) = layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    let code = ecad_electrical::panel::checks::code(&doc(&mut h), &doc(&mut h).enclosures()[&e]);
    let both = breakers(&mut h, &code, &[100, 160]);
    let auto = lines(&doc(&mut h), both[0])[0].typed();
    let words: Vec<&str> = auto.split(' ').collect();
    select(&mut h, &both);
    let _ = take(&h, &deltas, "1-auto-for-two.png");
    type_into(&mut h, TOP, &format!("{} XX {}", words[0], words[1]));
    let typed = format!("{} - {}", words[0], words[1]);
    for d in &both {
        assert_eq!(lines(&doc(&mut h), *d)[0].typed(), typed);
    }
    assert_eq!(shown(&h, TOP), typed);
    let says = |h: &H, text: &str| h.query_all_by_label_contains(text).next().is_some();
    assert!(says(&h, "XX"), "what they do not have");
    assert!(says(&h, "Not placed"), "what was left out");
    let _ = take(&h, &deltas, "2-typed-for-two.png");
    select(&mut h, &both[..1]);
    assert_eq!(shown(&h, TOP), typed);
    type_into(&mut h, TOP, "");
    assert!(lines(&doc(&mut h), both[0])[0].auto);
    assert!(!lines(&doc(&mut h), both[1])[0].auto, "the other one keeps its line");
}

const SHAPE: &str = "ecad.props.device.shape";

/// The shape is picked in Properties, its lengths come with it, and the panel's own Properties then offer the page's Device detail.
#[test]
fn a_shape_is_picked_and_its_lengths_typed() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, page) = layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    let d = doc(&mut h);
    let code = ecad_electrical::panel::checks::code(&d, &d.enclosures()[&e]);
    let detail = |h: &H| h.query_all_by_label("Device detail").next().is_some();
    assert!(!detail(&h), "a plain box has no lines to leave out");
    let breaker = breakers(&mut h, &code, &[100])[0];
    select(&mut h, &[breaker]);
    h.get_by_id(SHAPE).scroll_to_me();
    h.run_steps(4);
    let field = h.get_by_id(SHAPE).rect();
    let off = |n: &egui_kittest::Node<'_>| (n.rect().center().y - field.center().y).abs();
    h.query_all_by_label("Choose").min_by(|a, b| off(a).total_cmp(&off(b))).unwrap().click();
    h.run_steps(10);
    let _ = take(&h, &deltas, "3-shapes.png");
    h.get_all_by_label("Stepped").last().unwrap().click();
    h.run_steps(10);
    type_into(&mut h, "ecad.props.device.nose", "45");
    type_into(&mut h, "ecad.props.device.shoulder", "44");
    let shape = doc(&mut h).devices()[&breaker].datasheet.shape.clone();
    let mm = |v: f64| Some(ecad_model::geometry::units::Mm(v));
    assert_eq!(shape, Some(DeviceShape::Stepped { nose: mm(45.0), shoulder: mm(44.0) }));
    let _ = take(&h, &deltas, "4-stepped.png");
    run(&mut h, "placefootprint", json!({"device": breaker.hex(), "page": page.hex(), "at": [100, 100]}));
    h.state_mut().show_page(page).unwrap();
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(8);
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Page;
    }
    h.run_steps(8);
    assert!(detail(&h));
}

/// `devices` selected on the page shown by their footprints, their datasheet open.
fn select_fronts(h: &mut H, devices: &[DeviceId]) {
    let d = doc(h);
    let reps: Vec<RepresentationId> = devices.iter().map(|c| ecad_electrical::panel::footprint_of(&d, *c).unwrap().rep).collect();
    h.state_mut().goto_symbols(&reps).unwrap();
    h.state_mut().open_inspector(RightTab::Device);
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Device;
    }
    h.run_steps(8);
    if h.query_by_id(TOP).is_none() {
        h.get_by_id(&inspector::section_name("datasheet")).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&inspector::section_name("datasheet")).click();
        h.run_steps(8);
    }
}

/// The part of the page shown from `a` to `b` of its `view`, as large as it goes between the panels.
fn close_up(h: &mut H, view: View, a: (f64, f64), b: (f64, f64)) {
    let d = doc(h);
    let page = h.state().panel.active.unwrap();
    let e = d.pages()[&page].kind.enclosure().unwrap();
    let l = ecad_electrical::panel::layout::layout(&d, page, &d.enclosures()[&e]).unwrap();
    let at = |(x, y)| l.view_to_page(view, FacePt::new(x, y)).map(|p| Vec2::new(p.x, p.y)).unwrap();
    let room = egui::Rect::from_min_max(egui::pos2(300.0, 160.0), egui::pos2(1570.0, 1000.0));
    h.state_mut().fit_bounds(Bounds2::from_points([at(a), at(b)]), room);
    h.run_steps(8);
}

/// A rail with a stepped breaker on Auto, one with its terminals typed, a device of blocks and a round one; and a device in the door over
/// the shoulder of the first, which clears it.
#[test]
fn a_rail_of_shaped_devices_is_drawn_and_its_door_shuts() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, overview) = layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    let d = doc(&mut h);
    let code = ecad_electrical::panel::checks::code(&d, &d.enclosures()[&e]);
    let depth = d.enclosures()[&e].size.depth.0;
    let all = breakers(&mut h, &code, &[60, 100, 140, 180, 220]);
    let [auto, typed, blocks, round, door] = all[..] else { panic!("five") };
    let mut set = |c: DeviceId, key: &str, value: &str| {
        run(&mut h, "setprop", json!({"device": c.hex(), "key": key, "value": value}));
    };
    for c in [auto, typed] {
        for (key, value) in [("shape", "stepped"), ("nose", "45"), ("shoulder", "44")] {
            set(c, key, value);
        }
    }
    set(typed, "terminals_top", "1 - 3 | 5");
    set(typed, "terminals_bottom", "2 4 6");
    for (key, value) in
        [("size", "60x90x75"), ("shape", "custom"), ("blocks", "60x60 at 0,0 depth 60; 40x30 at 0,60 depth 50; 20x20 at 20,5 depth 75")]
    {
        set(blocks, key, value);
    }
    for (key, value) in [("size", "50x50x60"), ("shape", "round")] {
        set(round, key, value);
    }
    for (key, value) in [("size", "48x24x5"), ("mounting", "door"), ("behind", "60")] {
        set(door, key, value);
    }
    let rail = run(&mut h, "rail", json!({"location": code, "from": [50, 400], "length": 300}))["item"].as_str().unwrap().to_string();
    for (c, x) in [(auto, 90), (typed, 150), (blocks, 215), (round, 280)] {
        run(&mut h, "placefootprint", json!({"device": c.hex(), "page": overview.hex(), "at": [x, 400], "rail": rail}));
    }
    run(&mut h, "newpage", json!({"location": code, "rail": rail}));
    let detail = *doc(&mut h)
        .page_order()
        .iter()
        .find(|p| matches!(doc(&mut h).pages()[p].kind, ecad_model::PageKind::PanelLayout { view, .. } if !view.is_overview()))
        .unwrap();
    h.state_mut().show_page(detail).unwrap();
    h.state_mut().fit_sheet();
    h.run_steps(8);
    let _ = take(&h, &deltas, "5-rail.png");
    close_up(&mut h, View::Face(Face::Plate), (45.0, 340.0), (325.0, 460.0));
    let _ = take(&h, &deltas, "5-rail-close-up.png");
    select_fronts(&mut h, &[typed]);
    let _ = take(&h, &deltas, "6-typed.png");
    select_fronts(&mut h, &[blocks]);
    let _ = take(&h, &deltas, "7-blocks.png");

    // Its shoulder is 44 and the rail 7.5: 60 behind the door clears it, and would not clear the raised middle.
    run(&mut h, "enclosure", json!({"location": code, "room": 125}));
    assert!(depth > 125.0);
    let d = doc(&mut h);
    let enc = &d.enclosures()[&e];
    let shift = |door: f64, plate: f64| (door - plate) / 2.0;
    let own = ecad_electrical::panel::footprint_of(&d, auto).unwrap().place.at;
    let size = enc.door.unwrap();
    let at = [own.x.0 + shift(size.width.0, enc.plate.width.0), own.y.0 + 35.0 + shift(size.height.0, enc.plate.height.0)];
    run(&mut h, "placefootprint", json!({"device": door.hex(), "page": overview.hex(), "face": "door-outside", "at": at}));
    let clashes = |h: &mut H| {
        let d = doc(h);
        let found = ecad_electrical::panel::depth::depth(&d, e, &d.enclosures()[&e]);
        let of = |i: usize| matches!(found.solids[i].of, ecad_electrical::panel::depth::Thing::Device(c, _) if c == auto);
        found.clashes.iter().filter(|c| of(c.a)).count()
    };
    assert_eq!(clashes(&mut h), 0, "over the shoulder");
    run(&mut h, "pageprops", json!({"page": overview.hex(), "views": ["depth-left", "plate"]}));
    h.state_mut().show_page(overview).unwrap();
    h.state_mut().fit_sheet();
    h.run_steps(8);
    let _ = take(&h, &deltas, "8-depth.png");
    let up = shift(size.height.0, d.enclosures()[&e].plate.height.0);
    close_up(&mut h, View::Depth(DepthFrom::Left), (110.0, 330.0 + up), (260.0, 470.0 + up));
    let _ = take(&h, &deltas, "8-depth-close-up.png");
    run(&mut h, "setprop", json!({"device": auto.hex(), "key": "shape", "value": "box"}));
    assert_eq!(clashes(&mut h), 1, "a plain box is in its way");
    h.run_steps(8);
    let _ = take(&h, &deltas, "9-depth-as-a-box.png");
}
