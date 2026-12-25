//! A device is named in a command by any tag the app prints for it (docs/user/devices.md, "Naming a device in a
//! command"): a card named by its slot (`-N01 Slot03`, as `plcracks` lists it) and the demo sensor's plug sub-part
//! (`-B01 X01`) are found by every command that takes a device, not only by their IDs.

use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(id, params).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

/// `r` did not fail to find the device it was given by name.
fn found(id: &str, name: &str, r: &Result<Value, String>) {
    if let Err(e) = r {
        for refusal in ["No device", "no spaces", "is not an ID", "32 hex digits"] {
            assert!(!e.contains(refusal), "{id} with {name:?} did not find it: {e}");
        }
    }
}

#[test]
fn a_slot_card_and_a_sub_part_are_found_by_their_printed_tags() {
    let (_tmp, mut h, _) = demo("printed-tags");
    // A station -N01 with a card in a slot, the project naming cards by their slot.
    run(&mut h, "newpage", json!({"title": "PLC"})).unwrap();
    let r = run(&mut h, "place", json!({"symbol": "plccpu", "at": [100, 200]})).unwrap();
    let rack = r["device"].as_str().unwrap().to_string();
    let r = run(&mut h, "place", json!({"symbol": "plcdi", "at": [200, 200]})).unwrap();
    let card = DeviceId::parse(r["device"].as_str().unwrap()).unwrap();
    run(&mut h, "setprop", json!({"device": rack, "key": "tag", "value": "-N01"})).unwrap();
    run(&mut h, "setdefault", json!({"key": "plc.card.tag", "value": "slot"})).unwrap();
    let racks = run(&mut h, "plcracks", json!({})).unwrap();
    let printed = racks.to_string();
    let name = ecad_electrical::devices::tags::tag_shown_of(&doc(&mut h), card).unwrap();
    assert!(name.starts_with("-N01 ") && printed.contains(&name), "plcracks lists the card as {name}: {printed}");
    let bare = name.trim_start_matches('-').to_string();

    // The panel: the bench's row, by the name as plcracks prints it and as typed bare.
    run(&mut h, "setprop", json!({"device": card.hex(), "key": "location", "value": "+CP1"})).unwrap();
    run(&mut h, "setprop", json!({"device": card.hex(), "key": "size", "value": "45x90x75"})).unwrap();
    let page = run(&mut h, "newpage", json!({"location": "+CP1"})).unwrap()["page"].as_str().unwrap().to_string();
    let r = run(&mut h, "placefootprint", json!({"device": bare, "page": page, "face": "plate", "at": [100, 300]}));
    assert_eq!(r.map(|v| v["device"].clone()), Ok(json!(card.hex())), "placefootprint by {bare}");
    let r = run(&mut h, "panelmove", json!({"device": name, "at": [120, 300]}));
    found("panelmove", &name, &r);
    let r = run(&mut h, "removefootprint", json!({"device": name.to_lowercase()}));
    found("removefootprint", &name, &r);

    // A channel joins the card by `device` and by `tag`.
    let first = doc(&mut h).page_order()[0];
    run(&mut h, "openpage", json!({"page": first.hex()})).unwrap();
    for key in ["device", "tag"] {
        let r = run(&mut h, "place", json!({"symbol": "chdi", "at": [300, 100], key: name}));
        assert_eq!(r.map(|v| v["device"].clone()), Ok(json!(card.hex())), "place chdi {key}: {name}");
    }

    // The card-taking and device-taking commands.
    for (id, params) in [
        ("iolist", json!({"card": name})),
        ("plcaddress", json!({"card": name})),
        ("plcmaketags", json!({"card": name})),
        ("plcpage", json!({"card": name})),
        ("partset", json!({"device": name, "description": "Input card"})),
        ("powergroup", json!({"name": "Cards", "devices": [name]})),
        ("plccardtype", json!({"card": name, "type": "DQ"})),
        // Last: a new slot is a new name.
        ("plcslot", json!({"card": name, "slot": 9})),
    ] {
        let r = run(&mut h, id, params);
        found(id, &name, &r);
    }

    // The demo sensor's plug, a sub-part.
    let plug = "-B01 X01";
    for (id, params) in [
        ("connector", json!({"device": plug, "layout": "pins", "line": [[95, 150], [135, 150]]})),
        ("pinlabel", json!({"device": plug, "pin": "1", "to": "9"})),
        ("pointrole", json!({"device": plug, "point": "1", "role": "signal"})),
        ("partset", json!({"device": plug, "description": "M12 plug"})),
    ] {
        let r = run(&mut h, id, params);
        found(id, plug, &r);
    }
}

/// Every device and every connection point of the demo is found by the name the app prints for it, by commands
/// that take one by its ID.
#[test]
fn every_device_and_pin_of_the_demo_is_found_by_its_printed_name() {
    let (_tmp, mut h, _) = demo("printed-names");
    let d = doc(&mut h);
    let mut missed = Vec::new();
    for c in d.devices().keys() {
        let Some(name) = ecad_electrical::devices::tags::tag_shown_of(&d, *c) else { continue };
        match run(&mut h, "deviceprops", json!({"device": name})) {
            Ok(r) if r["device"] == json!(c.hex()) => {}
            r => missed.push(format!("{name}: {r:?}")),
        }
    }
    assert!(missed.is_empty(), "devices not found by name: {missed:#?}");
    let (mut asked, mut strips, mut connectors) = (0, 0, 0);
    for (t, x) in d.connection_points() {
        let Some(c) = x.device() else { continue };
        if ecad_electrical::devices::tags::tag_shown_of(&d, c).is_none() {
            continue;
        }
        let name = ecad_electrical::terminal_strips::connection_point_words(&d, *t);
        asked += 1;
        strips += usize::from(ecad_electrical::terminal_strips::strip_of(&d, c).is_some());
        connectors += usize::from(ecad_electrical::connectors::pin_name(&d, *t).is_some());
        // The sides of one terminal print one name, so the net, not the point, is compared.
        let (by_name, by_id) = (run(&mut h, "net", json!({"connection_point": name})), run(&mut h, "net", json!({"connection_point": t.hex()})));
        if by_name != by_id {
            missed.push(format!("{name}: {by_name:?}, by ID {by_id:?}"));
        }
    }
    assert!(asked > 0 && strips > 0 && connectors > 0, "the demo has devices, strips and connectors: {asked} {strips} {connectors}");
    assert!(missed.is_empty(), "{} of {asked} connection points not found by name: {missed:#?}", missed.len());
}

/// The demo sensor's plug, a connector on its device: a command that takes an ID takes its printed name, its half's
/// and its pin's; so does a list of devices, and a name with its function and location in front.
#[test]
fn a_connector_on_its_device_and_its_pins_are_named_as_printed() {
    let (_tmp, mut h, _) = demo("printed-pins");
    let d = doc(&mut h);
    let plug = ecad_electrical::devices::tags::device_named(&d, "-B01 X01").unwrap();
    let sensor = ecad_electrical::devices::tags::device_named(&d, "-B01").unwrap();
    let (pin, printed) =
        d.connection_points_of(plug).find_map(|(t, _)| Some((t, ecad_electrical::connectors::pin_name(&d, t)?))).expect("the plug has a drawn pin");
    assert!(printed.starts_with("-B01 X01"), "{printed}");
    let half = printed.split(':').next().unwrap().to_string();

    for name in ["-B01 X01", "b01 x01"] {
        run(&mut h, "setprop", json!({"device": name, "key": "description", "value": format!("Plug by {name}")})).unwrap();
        let said = doc(&mut h).devices()[&plug].description.as_ref().map(ToString::to_string);
        assert_eq!(said, Some(format!("Plug by {name}")), "setprop by {name}");
    }
    // The half has a description of its own.
    run(&mut h, "setprop", json!({"device": half, "key": "description", "value": "The half"})).unwrap();
    let side = ecad_electrical::connectors::side_of(&doc(&mut h), pin).unwrap();
    assert_eq!(ecad_electrical::connectors::half_prop(&doc(&mut h), plug, side, "description").as_deref(), Some("The half"));
    assert_eq!(doc(&mut h).devices()[&plug].description.as_ref().map(ToString::to_string), Some("Plug by b01 x01".into()));
    let found = ecad_electrical::devices::tags::point_named(&d, &printed.to_lowercase());
    assert_eq!(found, Ok(pin), "{printed} in lower case");

    // A list of devices, and the tag as it prints outside its location's box.
    run(&mut h, "setlocation", json!({"devices": ["-B01"], "value": "+CP7"})).unwrap();
    run(&mut h, "setprop", json!({"device": "+CP7-B01", "key": "description", "value": "Sensor by its place"})).unwrap();
    assert_eq!(doc(&mut h).devices()[&sensor].description.as_ref().map(ToString::to_string), Some("Sensor by its place".into()));

    // A name the project does not have, or a device named in another place, is refused by that name and changes nothing.
    let before = doc(&mut h).devices().clone();
    for wrong in ["-B99", "+CP8-B01", "-B01 X99"] {
        let e = run(&mut h, "setprop", json!({"device": wrong, "key": "description", "value": "Wrong"})).unwrap_err();
        assert!(e.contains(wrong), "{wrong}: {e}");
    }
    let e = run(&mut h, "net", json!({"connection_point": "-B01 X01:99"})).unwrap_err();
    assert!(e.contains("99"), "{e}");
    assert_eq!(doc(&mut h).devices(), &before);
}

/// A connector's half named by its own tag, in a command with a value per half, is that half alone: its location, its
/// part and a part line added to it. The other half and the connector keep theirs. A command with nothing per half
/// takes the connector.
#[test]
fn a_connector_half_named_by_its_tag_is_that_half_alone() {
    use ecad_electrical::symbols::Side;
    let (_tmp, mut h, _) = demo("named-halves");
    run(&mut h, "newpage", json!({"title": "Pump"})).unwrap();
    let made = run(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [100, 100]})).unwrap();
    let tag = made["tag"].as_str().unwrap().to_string();
    let c = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    let (socket, plug) = (format!("{tag}.S"), format!("{tag}.P"));
    let at = |h: &mut H, side| ecad_electrical::locations::half_location(&doc(h), c, side).value;
    let part = |h: &mut H, side, field| ecad_electrical::connectors::half_prop(&doc(h), c, side, field);

    run(&mut h, "setlocation", json!({"device": tag, "value": "+CP1"})).unwrap();
    run(&mut h, "setlocation", json!({"device": plug, "value": "+FIELD"})).unwrap();
    assert_eq!((at(&mut h, Side::Socket), at(&mut h, Side::Plug)), (Some("+CP1".into()), Some("+FIELD".into())), "setlocation");
    run(&mut h, "setprop", json!({"device": socket, "key": "location", "value": "+CP2"})).unwrap();
    assert_eq!((at(&mut h, Side::Socket), at(&mut h, Side::Plug)), (Some("+CP2".into()), Some("+FIELD".into())), "setprop");
    // Both halves, and the connector with one of them, in one list.
    run(&mut h, "setlocation", json!({"devices": [socket, plug], "value": "+CP3"})).unwrap();
    assert_eq!((at(&mut h, Side::Socket), at(&mut h, Side::Plug)), (Some("+CP3".into()), Some("+CP3".into())), "a list of halves");
    run(&mut h, "setprop", json!({"devices": [plug, "-B01"], "key": "location", "value": null})).unwrap();
    assert_eq!(
        (at(&mut h, Side::Socket), at(&mut h, Side::Plug)),
        (Some("+CP3".into()), Some("+CP1".into())),
        "the plug follows the connector again"
    );

    run(&mut h, "setprop", json!({"device": plug, "key": "manufacturer", "value": "Example Ltd"})).unwrap();
    run(&mut h, "setprop", json!({"devices": [plug], "key": "description", "value": "Field plug"})).unwrap();
    run(&mut h, "partset", json!({"device": plug, "manufacturer_part_no": "EX-2P"})).unwrap();
    run(&mut h, "setprop", json!({"device": plug, "key": "supplier", "value": "Example Supplies"})).unwrap();
    for (field, value) in
        [("manufacturer", "Example Ltd"), ("description", "Field plug"), ("manufacturer_part_no", "EX-2P"), ("supplier", "Example Supplies")]
    {
        assert_eq!(part(&mut h, Side::Plug, field), Some(value.into()), "{field}");
        assert_eq!(part(&mut h, Side::Socket, field), None, "{field}");
    }
    assert!(doc(&mut h).devices()[&c].main.is_none() && doc(&mut h).devices()[&c].description.is_none(), "the connector has no part of its own");

    run(&mut h, "partline", json!({"device": plug, "add": {"manufacturer_part_no": "HOOD-1"}})).unwrap();
    let line = doc(&mut h).devices()[&c].accessories[0].clone();
    assert_eq!(line.half, Some(ecad_model::objects::parts::Half::Plug), "the part line is the plug's");

    // Pins added to a half are that half's.
    run(&mut h, "wire", json!({"points": [[200, 200], [200, 100]]})).unwrap();
    let r = run(&mut h, "connector", json!({"device": plug, "layout": "pins", "line": [[195, 150], [205, 150]]})).unwrap();
    let sides: Vec<_> = r["connection_points"].as_array().unwrap().iter().map(|p| p["side"].clone()).collect();
    assert_eq!(sides, [json!("plug")], "{r}");

    // What a half does not have is refused, and so is a half other than the one named; nothing changes.
    let before = doc(&mut h).devices().clone();
    for (id, p) in [
        ("partset", json!({"device": plug, "qty": "2", "unit": "m"})),
        ("setlocation", json!({"device": plug, "type": "socket", "value": "+CP1"})),
        ("setprop", json!({"device": plug, "key": "half.s.manufacturer", "value": "Example Ltd"})),
    ] {
        let e = run(&mut h, id, p.clone()).unwrap_err();
        assert!(e.contains(&tag), "{id} {p}: {e}");
    }
    assert_eq!(doc(&mut h).devices(), &before);
    // Nothing per half: the connector.
    run(&mut h, "setfunction", json!({"device": plug, "value": "=F7"})).unwrap();
    assert_eq!(ecad_electrical::locations::resolve_function(&doc(&mut h), c).value.as_deref(), Some("=F7"));
}
