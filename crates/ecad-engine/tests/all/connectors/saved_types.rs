//! A connector saved as a type, and connectors made from it: the type is a pattern each one takes a copy of
//! (docs/user/connectors.md, "A type of your own").

use ecad_electrical::connectors::{connector_of, drawn, saved};
use ecad_model::objects::parts::Half;
use ecad_model::objects::styles::ConnectorLayout;
use ecad_model::{DeviceId, StyleRef};
use serde_json::{Value, json};

use crate::common::{H, id};

fn place(h: &mut H, at: [i32; 2], with: Value) -> DeviceId {
    let mut p = json!({"halves": "both", "at": at});
    p.as_object_mut().unwrap().extend(with.as_object().unwrap().clone());
    id(&h.run("connector", p).unwrap(), "device")
}

/// What the builder saves: an M12 of five pins with two of them described, and a hood on the plug.
fn save(h: &mut H) -> StyleRef {
    let v = h
        .run(
            "connectortype",
            json!({"name": "CAN bus", "family": "m12a", "pins": 5, "names": ["1", "2", "3", "H", "L"],
                "descriptions": {"H": "CAN H", "L": "CAN L"}, "parts": {"plug": ["hood"], "socket": ["dust_cap"]}, "layout": "row"}),
        )
        .unwrap();
    StyleRef::parse(v["id"].as_str().unwrap()).unwrap()
}

fn pieces(h: &mut H, c: DeviceId) -> Vec<(Option<Half>, String)> {
    h.doc().devices()[&c].accessories.iter().map(|a| (a.half, a.line.named())).collect()
}

#[test]
fn a_connector_made_from_a_saved_type_takes_all_of_it() {
    let mut h = H::new(0x5133_0101);
    save(&mut h);
    // By its name in any case; nothing else is said, not even how it is drawn.
    let c = place(&mut h, [100, 150], json!({"family": "can BUS"}));
    let doc = h.doc();
    let x = connector_of(&doc, c).unwrap();
    assert_eq!(x.family.word(), "m12a");
    assert_eq!((x.pin_description("H"), x.pin_description("L"), x.pin_description("1")), (Some("CAN H"), Some("CAN L"), None));
    let d = drawn(&doc, c);
    assert_eq!(d.socket.len(), 5);
    assert!(d.socket.contains_key("H"));
    assert_eq!(pieces(&mut h, c), [(Some(Half::Socket), "Dust cap".to_string()), (Some(Half::Plug), "Hood".to_string())]);
    h.check();
}

#[test]
fn what_the_call_says_wins_over_the_type() {
    let mut h = H::new(0x5133_0102);
    save(&mut h);
    let c = place(
        &mut h,
        [100, 150],
        json!({"family": "CAN bus", "halves": "plug", "descriptions": {"H": "Bus high"}, "parts": {"plug": ["coding_pin"]}}),
    );
    let doc = h.doc();
    let x = connector_of(&doc, c).unwrap();
    assert_eq!((x.pin_description("H"), x.pin_description("L")), (Some("Bus high"), None));
    assert_eq!(pieces(&mut h, c), [(Some(Half::Plug), "Hood".to_string()), (Some(Half::Plug), "Coding pin".to_string())], "the plug's alone");
    // A piece left out, and another number of pins: the type's own names no longer fit, its descriptions do where a pin has the name.
    let c = place(&mut h, [100, 50], json!({"family": "CAN bus", "pins": 4, "leave_out": [1]}));
    let doc = h.doc();
    assert_eq!(drawn(&doc, c).socket.keys().cloned().collect::<Vec<_>>(), ["1", "2", "3", "4"]);
    assert!(connector_of(&doc, c).unwrap().pin_descriptions.is_empty());
    assert_eq!(pieces(&mut h, c), [(Some(Half::Plug), "Hood".to_string())]);
    h.check();
}

#[test]
fn changing_or_deleting_a_type_changes_no_connector_drawn() {
    let mut h = H::new(0x5133_0103);
    let own = save(&mut h);
    let c = place(&mut h, [100, 150], json!({"family": "CAN bus"}));
    let before = h.doc().devices()[&c].clone();
    let e = h.run("connectortype", json!({"name": "can bus", "family": "m8", "pins": 3})).unwrap_err().to_string();
    assert!(e.contains("already called"), "{e}");
    h.run("connectortype", json!({"name": "CAN bus", "replace": true, "family": "m8", "pins": 3})).unwrap();
    assert_eq!(saved::list(&h.doc()), [(own.clone(), "CAN bus".to_string())], "in its place, under its id");
    assert_eq!(saved::get(&h.doc(), &own).unwrap().pins(), ["1", "3", "4"]);
    h.run("setstyle", json!({"catalogue": "connector", "name": "CAN bus", "rename": "Sensor"})).unwrap();
    assert_eq!(saved::list(&h.doc())[0].1, "Sensor");
    h.run("deletestyle", json!({"catalogue": "connector", "name": "Sensor"})).unwrap();
    assert!(saved::list(&h.doc()).is_empty());
    assert_eq!(h.doc().devices()[&c], before);
    h.check();
}

#[test]
fn a_drawn_connector_is_saved_with_the_parts_it_is_bought_as() {
    let mut h = H::new(0x5133_0104);
    let c = place(&mut h, [100, 150], json!({"family": "dsub", "pins": 9, "layout": "row", "parts": {"plug": ["hood"]}}));
    h.run("partset", json!({"device": c.hex(), "manufacturer": "Example Works", "manufacturer_part_no": "EX-9"})).unwrap();
    h.run("setprop", json!({"device": c.hex(), "key": "pin.2.description", "value": "RXD"})).unwrap();
    h.run("connectortype", json!({"name": "Serial", "device": c.hex()})).unwrap();
    let doc = h.doc();
    let own = saved::list(&doc)[0].0.clone();
    let t = saved::get(&doc, &own).unwrap();
    assert_eq!(t.layout, Some(ConnectorLayout::Row));
    assert_eq!(t.connector.pins, None, "its names say how many");
    let made = place(&mut h, [100, 50], json!({"family": "Serial"}));
    let doc = h.doc();
    let (was, is) = (&doc.devices()[&c], &doc.devices()[&made]);
    assert_eq!(is.accessories, was.accessories);
    assert_eq!(ecad_electrical::reports::bom::part_rows(&doc, made).len(), ecad_electrical::reports::bom::part_rows(&doc, c).len());
    assert_eq!(connector_of(&doc, made).unwrap().pin_description("2"), Some("RXD"));
    let number = |d: &ecad_model::Device| {
        let x = d.device_type.as_connector().unwrap();
        [d.main.as_deref(), Some(&x.socket), Some(&x.plug)].into_iter().flatten().find_map(|l| l.manufacturer_part_no().map(str::to_string))
    };
    assert_eq!((number(is), number(was)), (Some("EX-9".to_string()), Some("EX-9".to_string())));
    let e = h.run("connectortype", json!({"name": "Both", "device": c.hex(), "pins": 3})).unwrap_err().to_string();
    assert!(e.contains("not both"), "{e}");
    h.check();
}

#[test]
fn names_that_are_types_already_are_refused() {
    let mut h = H::new(0x5133_0105);
    for name in ["M12 A-coded", "m12", "Custom", "custom:Mine", "Plain"] {
        let e = h.run("connectortype", json!({"name": name, "pins": 3})).unwrap_err().to_string();
        assert!(e.contains("connector type already"), "{name}: {e}");
    }
    save(&mut h);
    let e = h.run("setstyle", json!({"catalogue": "connector", "name": "CAN bus", "rename": "Plain"})).unwrap_err().to_string();
    assert!(e.contains("connector type already"), "{e}");
    let e = h.run("setstyle", json!({"catalogue": "connector", "name": "Empty", "new": true})).unwrap_err().to_string();
    assert!(e.contains("has its pins"), "{e}");
    let e = h.run("connectortype", json!({"name": "Aerial", "family": "rj45"})).unwrap_err().to_string();
    assert!(e.contains("one piece"), "{e}");
    let e = h.run("connector", json!({"family": "no such", "at": [100, 100]})).unwrap_err().to_string();
    assert!(e.contains("Saved in this project: CAN bus."), "{e}");
}

#[test]
fn the_default_type_may_be_a_saved_one_and_goes_with_it() {
    let mut h = H::new(0x5133_0106);
    let own = save(&mut h);
    h.run("setdefault", json!({"key": "connector.builder.family", "level": "project", "value": own.text()})).unwrap();
    assert_eq!(saved::shown(&h.doc(), &own.text()), "CAN bus");
    let c = place(&mut h, [100, 150], json!({}));
    assert_eq!(connector_of(&h.doc(), c).unwrap().pin_description("H"), Some("CAN H"));
    h.run("deletestyle", json!({"catalogue": "connector", "id": own.text()})).unwrap();
    assert!(!h.doc().display().contains_key("connector.builder.family"), "it is not left naming a type that is gone");
    let c = place(&mut h, [100, 50], json!({}));
    assert_eq!(connector_of(&h.doc(), c).unwrap().family.word(), "plain");
    h.check();
}

#[test]
fn the_hover_says_what_a_pin_carries() {
    let mut h = H::new(0x5133_0107);
    save(&mut h);
    let c = place(&mut h, [100, 150], json!({"family": "CAN bus"}));
    let doc = h.doc();
    let point = |pin: &str| doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(pin)).unwrap().0;
    let lines = |pin| ecad_electrical::devices::hover::connection_point_lines(&doc, point(pin));
    let words = |pin| lines(pin).iter().map(|l| l.text.to_string()).collect::<Vec<_>>();
    assert!(words("H").iter().any(|l| l == "Description: CAN H"), "{:?}", words("H"));
    assert!(!words("1").iter().any(|l| l.starts_with("Description")), "nothing said, nothing shown");
}
