//! Sub-parts on the demo (docs/user/devices.md, "Sub-parts"): the sump sensor -B01's own M12 plug is its
//! sub-part X01. It prints with its device on the drawing, the BOM and the strip plan, follows a rename of its device,
//! goes with its device when that is deleted, and is refused a tag of its own.

use ecad_model::{DeviceId, Document};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(id, params).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

/// The device printed as `shown`.
fn shown(d: &Document, shown: &str) -> Option<DeviceId> {
    d.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_shown_of(d, *c).as_deref() == Some(shown))
}

/// The BOM's tag cells, in order.
fn bom_tags(h: &mut H) -> Vec<String> {
    let bom = run(h, "bom", json!({"limit": 500})).unwrap();
    bom["rows"].as_array().unwrap().iter().filter_map(|r| r["tags"].as_str().map(str::to_string)).collect()
}

/// The texts drawn on the page that shows device `c`.
fn texts_by(d: &Document, c: DeviceId) -> Vec<String> {
    let page = d.representations_of(ecad_model::Subject::Device(c)).map(|(_, r)| r.page).next().expect("drawn");
    ecad_engine::devices::draw::texts_on_page(d, page).into_iter().map(|t| t.value).collect()
}

#[test]
fn a_connector_of_the_demo_sensor_prints_with_its_device_everywhere() {
    let (_tmp, mut h, _) = demo("sub-part-prints");
    let d = doc(&mut h);
    let x = shown(&d, "-B01 X01").expect("the demo's sensor plug prints as -B01 X01");
    let b = shown(&d, "-B01").expect("the sensor");
    assert_eq!(d.devices()[&x].part_of.as_ref().map(|p| p.device), Some(b));
    assert!(d.devices()[&x].tag.is_none(), "a sub-part has no tag of its own");
    // On the drawing: the plug's tag text is its half's, under its device's tag.
    assert!(texts_by(&d, x).iter().any(|t| t.starts_with("-B01 X01")), "{:?}", texts_by(&d, x));
    // In the BOM (once bought), right after its device.
    run(&mut h, "partset", json!({"device": b.hex(), "made_by": {"part_number": "PROX-M12"}})).unwrap();
    run(&mut h, "setprop", json!({"device": x.hex(), "key": "half.p.part_number", "value": "M12-PLUG-4"})).unwrap();
    let tags = bom_tags(&mut h);
    let at = |t: &str| tags.iter().position(|x| x.split(", ").any(|y| y.starts_with(t))).unwrap_or_else(|| panic!("{t} in {tags:?}"));
    assert!(at("-B01 X01") > at("-B01"), "{tags:?}");
    // Commands find it by its printed name.
    let r = run(&mut h, "subpart", json!({"device": "-B01 X01", "of": "-B01", "name": "X01"})).unwrap();
    assert_eq!(r["changed"], json!(false));

    // Renaming the sensor renames its plug on the page and in the BOM.
    run(&mut h, "setprop", json!({"device": b.hex(), "key": "tag", "value": "-B07"})).unwrap();
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&d, x).as_deref(), Some("-B07 X01"));
    assert!(texts_by(&d, x).iter().any(|t| t.starts_with("-B07 X01")), "{:?}", texts_by(&d, x));
    assert!(bom_tags(&mut h).iter().any(|t| t.contains("-B07 X01")), "the BOM follows the rename");

    // The project's separator.
    run(&mut h, "setdefault", json!({"key": "tags.sub.separator", "value": "/"})).unwrap();
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), x).as_deref(), Some("-B07/X01"));
    assert!(bom_tags(&mut h).iter().any(|t| t.contains("-B07/X01")), "the BOM follows the separator");
    assert!(run(&mut h, "setdefault", json!({"key": "tags.sub.separator", "value": ":"})).is_err(), "a colon reads as a pin");
}

#[test]
fn a_wire_to_the_sensor_plug_lands_on_the_strip_plan_by_its_printed_name() {
    let (_tmp, mut h, _) = demo("sub-part-strip");
    let d = doc(&mut h);
    let x = shown(&d, "-B01 X01").unwrap();
    let page = d.representations_of(ecad_model::Subject::Device(x)).map(|(_, r)| r.page).next().unwrap();
    // Pin 1 of the plug, wired down through a new terminal strip.
    let (pin, at) = ecad_model::connectivity::derive::connection_point_positions(&d, page)
        .into_iter()
        .find(|(t, _, _)| d.connection_points().get(t).is_some_and(|c| c.device() == Some(x) && c.label.as_ref().is_some_and(|l| l.as_str() == "1")))
        .map(|(t, _, p)| (t, p))
        .expect("pin 1 is drawn");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(&mut h, "wire", json!({"points": [[at.x, at.y], [at.x, at.y - 40.0]]})).unwrap();
    run(&mut h, "terminalblocks", json!({"strip": null, "from": [at.x - 5.0, at.y - 20.0], "to": [at.x + 5.0, at.y - 20.0]})).unwrap();
    let d = doc(&mut h);
    assert!(!d.ends_at(pin).is_empty(), "the wire lands on pin 1");
    let plan = run(&mut h, "stripplan", json!({})).unwrap();
    assert!(plan.to_string().contains("-B01 X01"), "the strip plan names the plug by its device: {plan}");
}

#[test]
fn deleting_the_sensor_takes_its_plug_and_undo_brings_both_back() {
    let (_tmp, mut h, _) = demo("sub-part-delete");
    let d = doc(&mut h);
    let (b, x) = (shown(&d, "-B01").unwrap(), shown(&d, "-B01 X01").unwrap());
    let r = run(&mut h, "devicedelete", json!({"device": b.hex()})).unwrap();
    assert!(r.to_string().contains("-B01 X01"), "the echo names the sub-part: {r}");
    let d = doc(&mut h);
    assert!(!d.devices().contains_key(&b) && !d.devices().contains_key(&x), "one delete takes both");
    run(&mut h, "u", Value::Null).unwrap();
    let d = doc(&mut h);
    assert!(d.devices().contains_key(&b) && d.devices().contains_key(&x), "one undo brings both back");
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&d, x).as_deref(), Some("-B01 X01"));
}

#[test]
fn a_sub_part_keeps_to_its_rules() {
    let (_tmp, mut h, _) = demo("sub-part-rules");
    let d = doc(&mut h);
    let (b, x) = (shown(&d, "-B01").unwrap(), shown(&d, "-B01 X01").unwrap());
    let refused = |h: &mut H, id: &str, p: Value| {
        let what = format!("{id} {p} is refused");
        run(h, id, p).expect_err(&what)
    };
    // No tag of its own.
    says(refused(&mut h, "setprop", json!({"device": x.hex(), "key": "tag", "value": "-X09"})), "no tag of its own");
    // One name per device: a second plug cannot be X01 too.
    let r = run(&mut h, "connector", json!({"halves": "plug", "pins": 2, "layout": "row", "at": [260, 195]})).unwrap();
    let y = r["device"].as_str().unwrap().to_string();
    says(refused(&mut h, "subpart", json!({"device": y, "of": "-B01", "name": "x01"})), "already has a sub-part x01: -B01 X01");
    // Not its own device, not under a sub-part, no spaces.
    says(refused(&mut h, "subpart", json!({"device": b.hex(), "of": "-B01", "name": "A"})), "itself");
    says(refused(&mut h, "subpart", json!({"device": y, "of": x.hex(), "name": "A"})), "itself a sub-part");
    says(refused(&mut h, "subpart", json!({"device": y, "of": "-B01", "name": "X 2"})), "no spaces");
    // A device with sub-parts is not one itself.
    says(refused(&mut h, "subpart", json!({"device": b.hex(), "of": "-M01", "name": "B1"})), "sub-parts of its own");
    // The inspector's keys: a second plug joins by Part of, named by its own tag, and is renamed there.
    run(&mut h, "setprop", json!({"device": y, "key": "part_of", "value": "-B01"})).unwrap();
    let d = doc(&mut h);
    let yid = DeviceId::parse(&y).unwrap();
    let name = d.devices()[&yid].part_of.as_ref().unwrap().name.to_string();
    assert!(name.starts_with('X'), "named by its own tag: {name}");
    run(&mut h, "setprop", json!({"device": y, "key": "part_name", "value": "X02"})).unwrap();
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), yid).as_deref(), Some("-B01 X02"));
    // Clearing Part of makes it a device of its own again, with no tag until one is given.
    run(&mut h, "subpart", json!({"device": y})).unwrap();
    let d = doc(&mut h);
    assert!(d.devices()[&yid].part_of.is_none() && d.devices()[&yid].tag.is_none());
    // Renumber leaves the sub-part alone.
    run(&mut h, "renumber", json!({})).ok();
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), x).as_deref(), Some("-B01 X01"));
}

#[test]
fn a_card_named_by_its_slot_prints_as_its_station_and_slot() {
    let (_tmp, mut h, _) = demo("sub-part-card");
    run(&mut h, "newpage", json!({"title": "PLC"})).unwrap();
    let r = run(&mut h, "place", json!({"symbol": "plccpu", "at": [100, 200]})).unwrap();
    let rack = DeviceId::parse(r["device"].as_str().unwrap()).unwrap();
    let r = run(&mut h, "place", json!({"symbol": "plcdi", "at": [200, 200]})).unwrap();
    let card = DeviceId::parse(r["device"].as_str().unwrap()).unwrap();
    let rack_tag = ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), rack).unwrap();
    let own = ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), card).unwrap();
    assert!(!own.starts_with(&rack_tag), "by its own tag first: {own}");
    run(&mut h, "setdefault", json!({"key": "plc.card.tag", "value": "slot"})).unwrap();
    let d = doc(&mut h);
    let slot = d.devices()[&card].device_type.clone();
    let ecad_model::DeviceType::PlcModule(m) = slot else { panic!("a card") };
    let want = format!("{rack_tag} Slot{:02}", m.slot.expect("in a slot"));
    assert_eq!(ecad_electrical::devices::tags::tag_shown_of(&d, card), Some(want.clone()));
    run(&mut h, "partset", json!({"device": card.hex(), "made_by": {"part_number": "DI-16"}})).unwrap();
    assert!(bom_tags(&mut h).iter().any(|t| t.contains(&want)), "listed so");
    // The station renamed: its card follows.
    run(&mut h, "setprop", json!({"device": rack.hex(), "key": "tag", "value": "-N01"})).unwrap();
    assert!(bom_tags(&mut h).iter().any(|t| t.contains("-N01 Slot")), "the BOM follows the station's tag");
}

/// With cards named by their slot, the Devices lists name a card as the drawing does, find it by that name, and follow
/// what the name is made of: its slot, its rack's tag, and the project's words and separator.
#[test]
fn the_devices_lists_name_a_card_as_the_drawing_does() {
    let (_tmp, mut h, _) = demo("card-in-the-lists");
    run(&mut h, "newpage", json!({"title": "PLC"})).unwrap();
    let place = |h: &mut H, symbol: &str, x: i32| {
        let r = run(h, "place", json!({"symbol": symbol, "at": [x, 200]})).unwrap();
        DeviceId::parse(r["device"].as_str().unwrap()).unwrap()
    };
    let rack = place(&mut h, "plccpu", 100);
    let card = place(&mut h, "plcdi", 200);
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);
    let listed = |h: &mut H, step: &str| {
        use ecad_widgets::table::{TableSource as _, Words};
        h.run_steps(3);
        let drawn = ecad_electrical::devices::tags::tag_shown_of(&doc(h), card).unwrap();
        let s = &h.state().panel.devices.source;
        assert_eq!(s.cell(card, ecad_app::devices::list::TAG).text(&Words::default()), drawn, "{step}");
        assert_eq!(s.row(card).unwrap().entry.shown().as_ref(), Some(&drawn), "Draw's list: {step}");
        drawn
    };
    let own = listed(&mut h, "its own tag");
    run(&mut h, "setdefault", json!({"key": "plc.card.tag", "value": "slot"})).unwrap();
    let by_slot = listed(&mut h, "named by its slot");
    assert_ne!(own, by_slot);
    let keys = ecad_widgets::table::TableSource::keys(&h.state().panel.devices.source).to_vec();
    assert_eq!(keys.iter().position(|c| *c == card), keys.iter().position(|c| *c == rack).map(|i| i + 1), "listed after its node");
    let filter = |h: &H, q: &str| ecad_electrical::devices::device_list::matches(&h.state().panel.devices.source.row(card).unwrap().entry, q);
    assert!(filter(&h, &by_slot) && filter(&h, &own), "found by the name shown and by its own tag");
    run(&mut h, "setprop", json!({"device": rack.hex(), "key": "tag", "value": "-N01"})).unwrap();
    assert!(listed(&mut h, "its rack renamed").starts_with("-N01 "));
    run(&mut h, "plcslot", json!({"card": card.hex(), "rack": "-N01", "slot": 5})).unwrap();
    assert!(listed(&mut h, "in another slot").contains("05"));
    run(&mut h, "setdefault", json!({"key": "tags.sub.separator", "value": "/"})).unwrap();
    assert!(listed(&mut h, "another separator").starts_with("-N01/"));
    run(&mut h, "setdefault", json!({"key": "plc.card.slot_name", "value": "M{slot}"})).unwrap();
    assert_eq!(listed(&mut h, "another word for the slot"), "-N01/M5");
    run(&mut h, "setdefault", json!({"key": "plc.card.tag", "value": "own"})).unwrap();
    assert_eq!(listed(&mut h, "by its own tag again"), own);
}

/// `e` says `words`.
fn says(e: String, words: &str) {
    assert!(e.contains(words), "{e:?} says {words:?}");
}

#[test]
fn a_sub_part_is_where_its_device_is_unless_set_by_hand() {
    let (_tmp, mut h, _) = demo("sub-part-location");
    let d = doc(&mut h);
    let (b, x) = (shown(&d, "-B01").unwrap(), shown(&d, "-B01 X01").unwrap());
    let located = |h: &mut H, c: DeviceId| ecad_electrical::locations::resolve(&doc(h), c);
    let row = |h: &mut H| {
        let d = doc(h);
        let s = ecad_electrical::properties::device_section(&d, &ecad_drawing_style::REGISTRY, None, &std::collections::BTreeSet::from([x]), None);
        s.rows.into_iter().find(|r| r.key == "location").expect("a Location row")
    };
    // The plug drawn inside a box that proposes the panel, as a plug drawn on a panel page is.
    run(&mut h, "setlocation", json!({"device": x.hex(), "value": null})).unwrap();
    let d = doc(&mut h);
    let page = d.representations_of(ecad_model::Subject::Device(x)).map(|(_, r)| r.page).next().unwrap();
    let at: Vec<_> = d.representations_of(ecad_model::Subject::Device(x)).filter_map(|(_, r)| ecad_electrical::locations::anchor(&d, r)).collect();
    let (lo, hi) =
        at.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(l, u), p| ((l.0.min(p.x), l.1.min(p.y)), (u.0.max(p.x), u.1.max(p.y))));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(&mut h, "locationbox", json!({"location": "+CP1", "corners": [[lo.0 - 6.0, lo.1 - 6.0], [hi.0 + 6.0, hi.1 + 6.0]]})).unwrap();
    assert!(doc(&mut h).devices()[&x].location.is_proposed(), "the box proposes the panel for the plug");
    // Its device is in the field: the plug is where its device is.
    run(&mut h, "setlocation", json!({"device": b.hex(), "value": "+SUMP"})).unwrap();
    let plug = located(&mut h, x);
    assert_eq!((plug.value.as_deref(), plug.source), (Some("+SUMP"), ecad_electrical::locations::Source::Parent(b)), "{plug:?}");
    let r = row(&mut h);
    assert!(r.inherited && r.value.contains("+SUMP"), "shown as its device's: {r:?}");
    // The device moves: its plug follows.
    run(&mut h, "setlocation", json!({"device": b.hex(), "value": "+PUMP"})).unwrap();
    assert_eq!(located(&mut h, x).value.as_deref(), Some("+PUMP"));
    // One set on the plug by hand wins.
    run(&mut h, "setlocation", json!({"device": x.hex(), "value": "+CP1"})).unwrap();
    let plug = located(&mut h, x);
    assert_eq!((plug.value.as_deref(), plug.source), (Some("+CP1"), ecad_electrical::locations::Source::Device));
    let r = row(&mut h);
    assert!(!r.inherited && r.value.contains("+CP1"), "its own: {r:?}");
}

/// Draw's Devices panel and Devices ▸ Devices name a sub-part in full, next to its device, find it by that name, and follow
/// its device's new tag, place and separator.
#[test]
fn the_devices_lists_name_a_sub_part_in_full_and_follow_its_device() {
    use ecad_widgets::table::{Cell, TableSource};
    use egui_kittest::kittest::{NodeT, Queryable};
    let (_tmp, mut h, _) = demo("sub-part-lists");
    // The demo sets the plug's own location by hand: without it, the plug is where its device is.
    run(&mut h, "setlocation", json!({"device": "-B01 X01", "value": null})).unwrap();
    let d = doc(&mut h);
    let (b, x) = (shown(&d, "-B01").unwrap(), shown(&d, "-B01 X01").unwrap());
    let row = |h: &H, name: &str| {
        let of = format!("Device {name}: ");
        h.query_all_by_role(eframe::egui::accesskit::Role::Button).any(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(&of)))
    };
    let tag = |h: &H| h.state().panel.devices.source.cell(x, ecad_app::devices::list::TAG);
    let place = |h: &H| h.state().panel.devices.source.row(x).unwrap().location.clone();
    h.state_mut().set_left_tab(ecad_app::shell::LeftTab::Devices);
    h.run_steps(6);
    assert!(row(&h, "-B01 X01") && !row(&h, "(no tag)"));
    assert_eq!(tag(&h), Cell::read("-B01 X01"), "read, not typed: it is named by its device");
    let entries = h.state().panel.devices.entries();
    let at = |c: DeviceId| entries.iter().position(|e| e.id == c).unwrap();
    assert_eq!(at(x), at(b) + 1, "listed with its device");
    assert!(ecad_electrical::devices::device_list::matches(&entries[at(x)], "b01 x01"));

    run(&mut h, "setprop", json!({"device": b.hex(), "key": "tag", "value": "-B07"})).unwrap();
    h.run_steps(4);
    assert!(row(&h, "-B07 X01") && !row(&h, "-B01 X01"), "Draw's panel follows");
    assert_eq!(tag(&h), Cell::read("-B07 X01"), "the table follows");
    run(&mut h, "setlocation", json!({"device": b.hex(), "value": "+SUMP"})).unwrap();
    h.run_steps(4);
    assert!(place(&h).contains("+SUMP"), "{}", place(&h));
    run(&mut h, "setdefault", json!({"key": "tags.sub.separator", "value": "/"})).unwrap();
    h.run_steps(4);
    assert_eq!(tag(&h), Cell::read("-B07/X01"));
    assert!(row(&h, "-B07/X01"));
    h.state_mut().cad.run("u", json!({})).unwrap();
    h.state_mut().cad.run("u", json!({})).unwrap();
    h.state_mut().cad.run("u", json!({})).unwrap();
    h.run_steps(4);
    assert!(row(&h, "-B01 X01"), "undo too");
}
