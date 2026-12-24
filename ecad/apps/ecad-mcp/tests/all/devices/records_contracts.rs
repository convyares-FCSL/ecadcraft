//! `place` through MCP records the device with the type
//! its symbol declares, as the agent.

use ecad_mcp::{EcadMcp, Options};
use ecad_model::objects::devices::DeviceGroup;
use ecad_model::{Author, Op};
use serde_json::json;

use crate::mcp_contracts::{AGENT, Client, reader};

#[test]
fn place_records_the_device_with_its_symbol_s_type() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b", 72, Options { write: true, agent: None }).unwrap());
    let before = c.log().len();
    c.exec("place", json!({"symbol": "mcb1", "at": [50, 50]}));
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    let types: Vec<DeviceGroup> = last
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::CreateDevice { device, .. } => Some(device.device_type.group()),
            _ => None,
        })
        .collect();
    assert_eq!(types, [DeviceGroup::Protection], "{:?}", last.ops);

    let mut r = reader();
    r.refused("execute", json!({"command": "place", "params": {"symbol": "mcb1", "at": [50, 50]}}));
}

/// `setprop` of a device's description or maker through MCP records one `ModifyDevice` as the
/// agent.
#[test]
fn setprop_of_a_text_field_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-text", 73, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    c.exec("partset", json!({"device": id, "made_by": {"company": "Siemens", "part_number": "3RT2016"}}));
    // With its part chosen, each half is edited on its own, the other kept.
    for (key, value) in [("description", "Main pump"), ("maker", "Siemens AG"), ("part_number", "3RT2016-1")] {
        let before = c.log().len();
        c.exec("setprop", json!({"device": id, "key": key, "value": value}));
        let log = c.log();
        assert_eq!(log.len(), before + 1, "{key}");
        let last = log.last().unwrap();
        assert_eq!(last.author, Author::Agent(AGENT.into()));
        match last.ops.as_slice() {
            [Op::ModifyDevice { after, .. }] => assert_eq!(after.get(key), Some(value), "{key}"),
            other => panic!("{key}: {other:?}"),
        }
    }
}

/// Making a part's repeated lines one line through MCP records one `ModifyDevice` as the agent and answers with the
/// line kept; it is refused, recording nothing, with writes off, with no repeat there and beside another edit.
#[test]
fn partline_repeats_records_one_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("part-repeats", 74, Options { write: true, agent: None }).unwrap());
    let id = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}))["device"].as_str().unwrap().to_string();
    c.exec("partset", json!({"device": id, "made_by": {"company": "Generic", "part_number": "CT-9A"}}));
    c.exec("partline", json!({"device": id, "add": {"part_number": "CT-9A", "maker": "Generic"}}));
    let before = c.log().len();
    c.refused("execute", json!({"command": "partline", "params": {"device": id, "line": 0, "repeats": "merge", "remove": true}}));
    assert_eq!(c.log().len(), before);
    let v = c.exec("partline", json!({"device": id, "line": 0, "repeats": "merge"}));
    assert_eq!((&v["changed"], &v["lines"]), (&json!(true), &json!([0])), "{v}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    assert!(matches!(last.ops.as_slice(), [Op::ModifyDevice { .. }]), "{:?}", last.ops);
    c.refused("execute", json!({"command": "partline", "params": {"device": id, "line": 0, "repeats": "merge"}}));

    let mut r = reader();
    r.refused("execute", json!({"command": "partline", "params": {"device": id, "line": 0, "repeats": "merge"}}));
}

/// `setlocation` through MCP records one `ModifyDevice` (with the new list entry) as the agent, the
/// location fixed.
#[test]
fn setlocation_records_modify_device_with_fixed() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-loc", 74, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    c.exec("setlocation", json!({"device": id, "value": "+CP1"}));
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyProject { .. }, Op::ModifyDevice { after, .. }] => {
            assert!(matches!(after.location, ecad_model::document::book::Place::Manual(_)), "{after:?}")
        }
        other => panic!("{other:?}"),
    }
}

/// `setprop` of a connector's pin count through MCP records one `ModifyDevice` as the agent.
#[test]
fn setprop_of_a_connector_field_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-conn", 75, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "socket4", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    c.exec("setprop", json!({"device": id, "key": "pins", "value": "6"}));
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("pins").as_deref(), Some("6")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` through MCP records one `ModifyDevice` with the typed rating as the agent,
/// answers what it read.
#[test]
fn setprop_of_a_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-rating", 76, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "mcb1", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "C10"}));
    assert_eq!(r["message"], json!("Read: curve C, 10 A."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("curve C, 10 A")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a coil through MCP records one `ModifyDevice` with the typed coil voltage
/// and AC-3 rating as the agent, answers what it read.
#[test]
fn setprop_of_a_switching_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-switching", 77, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "230 V AC, AC-3 12 A"}));
    assert_eq!(r["message"], json!("Read: coil 230 V AC, AC-3 12 A."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("coil 230 V AC, AC-3 12 A")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a PNP sensor through MCP records one `ModifyDevice` with the typed supply as
/// the agent, answers what it read.
#[test]
fn setprop_of_a_sensor_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-sensor", 78, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "prox3", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "24 V DC"}));
    assert_eq!(r["message"], json!("Read: 24 V DC."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("24 V DC")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating.<p>` on a strip's fuse position through MCP records one `ModifyDevice` with the
/// typed fuse as the agent, answers what it read.
#[test]
fn setprop_of_a_strip_fuse_position_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-strip", 79, Options { write: true, agent: None }).unwrap());
    for i in 1..=2 {
        let x = 10 * i;
        c.exec("wire", json!({"points": [[x, 0], [x, 40]]}));
    }
    let f = c.exec("terminalblocks", json!({"type": "FUSE", "level": "1", "from": [0, 20], "to": [30, 20]}));
    let id = f["strip"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating.1", "value": "4A"}));
    assert_eq!(r["message"], json!("Read: 4 A."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating.1").as_deref(), Some("4 A")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a motor through MCP records one `ModifyDevice` with the typed nameplate as
/// the agent, answers what it read.
#[test]
fn setprop_of_a_motor_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-motor", 79, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "motor3", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "4 kW 8.2 A DOL"}));
    assert_eq!(r["message"], json!("Read: 4 kW, 8.2 A, DOL."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("4 kW, 8.2 A, DOL")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a heater through MCP records one `ModifyDevice` with the typed power as the
/// agent, answers what it read.
#[test]
fn setprop_of_a_load_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-load", 80, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "heater", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "2,5 kW"}));
    assert_eq!(r["message"], json!("Read: 2.5 kW."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("2.5 kW")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a lamp through MCP records one `ModifyDevice` with the typed colour and
/// voltage as the agent, answers what it read.
#[test]
fn setprop_of_an_indicator_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-lamp", 81, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "lamp", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "GN 230 V AC"}));
    assert_eq!(r["message"], json!("Read: green, 230 V AC."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("green, 230 V AC")),
        other => panic!("{other:?}"),
    }
}

/// `setprop rating` on a power supply through MCP records one `ModifyDevice` with the typed
/// voltages as the agent, answers what it read.
#[test]
fn setprop_of_a_power_supply_rating_records_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-psu", 82, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "psu", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    let r = c.exec("setprop", json!({"device": id, "key": "rating", "value": "in 230 V AC out 24 V DC 10 A"}));
    assert_eq!(r["message"], json!("Read: 230 V AC / 24 V DC, 10 A."), "{r}");
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    let last = log.last().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    match last.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.value("rating").as_deref(), Some("230 V AC / 24 V DC, 10 A")),
        other => panic!("{other:?}"),
    }
}

/// `userfield` records one `ModifyProject` and `setprop user.<name>` one `ModifyDevice` with the
/// typed value, as the agent.
#[test]
fn user_fields_record_modify_project_and_modify_device() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-user", 86, Options { write: true, agent: None }).unwrap());
    let placed = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}));
    let id = placed["device"].as_str().unwrap().to_string();
    let before = c.log().len();
    c.exec("userfield", json!({"name": "Row", "kind": "number", "unit": "mm"}));
    c.exec("setprop", json!({"device": id, "key": "user.Row", "value": "3"}));
    let log = c.log();
    assert_eq!(log.len(), before + 2);
    let (field, value) = (&log[before], &log[before + 1]);
    assert_eq!(field.author, Author::Agent(AGENT.into()));
    assert_eq!(value.author, Author::Agent(AGENT.into()));
    let fid = match field.ops.as_slice() {
        [Op::ModifyProject { after, .. }] => after.user_fields[0].id,
        other => panic!("{other:?}"),
    };
    match value.ops.as_slice() {
        [Op::ModifyDevice { after, .. }] => assert_eq!(after.user.get(&fid), Some(&ecad_model::UserValue::Number(3.0))),
        other => panic!("{other:?}"),
    }
}

/// `linkdevices` records one `AddDeviceLink` and `unlinkdevices` one `RemoveDeviceLink`, as the
/// agent.
#[test]
fn device_links_record_add_and_remove_device_link() {
    let mut c = Client::new(EcadMcp::in_memory("lane072b-link", 87, Options { write: true, agent: None }).unwrap());
    let a = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}))["device"].as_str().unwrap().to_string();
    let b = c.exec("place", json!({"symbol": "coil", "at": [90, 50]}))["device"].as_str().unwrap().to_string();
    let v = c.exec("linkdevices", json!({"kind": "mechanical_interlock", "devices": [a, b]}));
    let link = v["link"].as_str().unwrap().to_string();
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    assert!(matches!(last.ops.as_slice(), [Op::AddDeviceLink { link: l, .. }] if l.kind == ecad_model::LinkKind::MechanicalInterlock));
    c.exec("unlinkdevices", json!({"link": link}));
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    assert!(matches!(last.ops.as_slice(), [Op::RemoveDeviceLink { .. }]));
}

/// The device commands describe their params and reply, and answer as their reply types.
#[test]
fn the_device_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::devices::commands::device_links::{LinkReply, UnlinkReply, UserFieldReply};
    use ecad_electrical::devices::commands::devices::{DevicedeleteReply, EcaddeleteReply, TagsettingsReply};
    use ecad_electrical::devices::json::{DeviceProps, DevicesReply, SymbolsReply};
    use ecad_engine::devices::commands::{AddConnectionPointReply, ConvertcomponentReply};
    use serde_json::Value;
    fn read<T: ecad_electrical::commands::run::Reply>(v: Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let mut c = Client::new(EcadMcp::in_memory("typed-devices", 88, Options { write: true, agent: None }).unwrap());
    for id in [
        "symbols",
        "devices",
        "deviceprops",
        "ecaddelete",
        "devicedelete",
        "tagsettings",
        "linkdevices",
        "unlinkdevices",
        "userfield",
        "convertcomponent",
        "addconnectionpoint",
    ] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    let a = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}))["device"].as_str().unwrap().to_string();
    let b = c.exec("place", json!({"symbol": "coil", "at": [90, 50]}))["device"].as_str().unwrap().to_string();
    let found: SymbolsReply = read(c.exec("symbols", json!({"query": "coil"})));
    assert!(found.symbols.iter().any(|s| s.key == "coil") && found.more.is_none(), "{found:?}");
    let listed: DevicesReply = read(c.exec("devices", json!({})));
    assert_eq!(listed.devices.len(), 2, "{listed:?}");
    let props: DeviceProps = read(c.exec("deviceprops", json!({"device": a})));
    assert!(props.device.hex() == a && props.representations.len() == 1 && props.tag_shown.is_some(), "{props:?}");
    let tags: TagsettingsReply = read(c.exec("tagsettings", json!({})));
    assert!(!tags.changed && tags.prefixes.get("coil").map(String::as_str) == Some("-K"), "{tags:?}");
    let field: UserFieldReply = read(c.exec("userfield", json!({"name": "Row", "kind": "number"})));
    assert!(matches!(field, UserFieldReply::Added { ref name, .. } if name == "Row"), "{field:?}");
    let removed: UserFieldReply = read(c.exec("userfield", json!({"name": "Row", "remove": true})));
    assert_eq!(removed, UserFieldReply::Removed { removed: "Row".into(), cleared: 0 });
    let link: LinkReply = read(c.exec("linkdevices", json!({"kind": "mechanical_interlock", "devices": [a, b]})));
    let unlinked: UnlinkReply = read(c.exec("unlinkdevices", json!({"link": link.link.hex()})));
    assert!(unlinked.unlinked);
    let frame = drawn(&mut c);
    c.exec("line", json!({"points": [[0, 150], [20, 150]]}));
    let line: Vec<String> = drawn(&mut c).into_iter().filter(|h| !frame.contains(h)).collect();
    assert_eq!(line.len(), 1);
    let made: ConvertcomponentReply = read(c.exec("convertcomponent", json!({"handles": line})));
    let point: AddConnectionPointReply = read(c.exec("addconnectionpoint", json!({"handle": line[0], "at": [0, 150], "label": "1"})));
    let owner = c.doc().connection_points().get(&point.connection_point).map(|t| t.owner);
    assert_eq!(owner, Some(ecad_model::ConnectionPointOwner::Device(made.device)));
    let gone: DevicedeleteReply = read(c.exec("devicedelete", json!({"device": b})));
    assert_eq!(gone.message, "Deleted -K02.");
    let gone: EcaddeleteReply = read(c.exec("ecaddelete", json!({"device": a})));
    assert_eq!(gone, EcaddeleteReply::Deleted);
}

/// The handles of the lines on the page.
fn drawn(c: &mut Client) -> Vec<String> {
    let r = c.exec("entities", json!({"type": "line"}));
    r["entities"].as_array().into_iter().flatten().filter_map(|e| e["handle"].as_str().map(str::to_string)).collect()
}

/// `place` answers each of its forms as its part of `PlaceReply`, named in `placed`.
#[test]
fn place_answers_each_form_as_its_type() {
    use ecad_electrical::devices::commands::place::PlaceReply;
    use serde_json::Value;
    fn read(v: Value) -> PlaceReply {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let mut c = Client::new(EcadMcp::in_memory("typed-place", 89, Options { write: true, agent: None }).unwrap());
    let d = c.ok("describe_command", json!({"id": "place"}));
    assert!(d["params"].is_object() && d["reply"].is_object(), "{d}");
    let coil = c.exec("place", json!({"symbol": "coil", "at": [50, 50]}));
    assert_eq!(coil["placed"], "symbol", "{coil}");
    let k = match read(coil) {
        PlaceReply::Symbol(x) => {
            assert!(!x.joined && x.tag == "-K01" && x.connection_points.len() == 2 && x.pages == vec![1], "{x:?}");
            x.device
        }
        other => panic!("{other:?}"),
    };
    match read(c.exec("place", json!({"symbol": "no", "at": [90, 50], "device": k.hex()}))) {
        PlaceReply::Symbol(x) => assert!(x.joined && x.device == k, "{x:?}"),
        other => panic!("{other:?}"),
    }
    match read(c.exec("place", json!({"symbol": "continuation", "at": [0, 100], "name": "24V"}))) {
        PlaceReply::Continuation(x) => assert_eq!(x.name.as_deref(), Some("24V")),
        other => panic!("{other:?}"),
    }
    match read(c.exec("place", json!({"symbol": "terminal_block2", "at": [0, 150], "tag": "X1"}))) {
        PlaceReply::Level(x) => assert!(x.tag == "-X01" && x.position == "1" && !x.message.is_empty(), "{x:?}"),
        other => panic!("{other:?}"),
    }
    let card = c.exec("place", json!({"symbol": "plcdi", "at": [100, 300]}));
    let card = card["device"].as_str().unwrap().to_string();
    match read(c.exec("place", json!({"symbol": "chdi", "at": [200, 200], "device": card}))) {
        PlaceReply::Channel(x) => assert!(x.joined && x.device.hex() == card && !x.connection_points.is_empty(), "{x:?}"),
        other => panic!("{other:?}"),
    }
    match read(c.exec("place", json!({"symbol": "socket4", "at": [300, 50]}))) {
        PlaceReply::Half(x) => assert!(!x.joined && x.connection_points.len() == 4 && x.split.is_empty(), "{x:?}"),
        other => panic!("{other:?}"),
    }
    c.exec(
        "symbolnew",
        json!({"name": "Sensor", "key": "s1", "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
            "points": [{"key": "1", "at": [-5, 0]}], "slots": [{"text": "tag", "at": [0, 4]}], "defaults": {"prefix": "B"}}),
    );
    match read(c.exec("place", json!({"symbol": "s1", "at": [200, 100], "tag": "B07"}))) {
        PlaceReply::ProjectSymbol(x) => assert!(x.tag == "-B07" && x.connection_points.len() == 1, "{x:?}"),
        other => panic!("{other:?}"),
    }
    match read(c.exec("place", json!({"at": [400, 100]}))) {
        PlaceReply::Definition(x) => assert_eq!(x.connection_points.len(), 2),
        other => panic!("{other:?}"),
    }
}
