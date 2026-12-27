//! What a connector is built with: any listed type in any pin count, a type of one's own, what each pin carries, and the
//! pieces to buy with each half (docs/user/connectors.md).

use ecad_electrical::connectors::{connector_of, drawn};
use ecad_model::objects::parts::Half;
use ecad_model::objects::report::CONNECTOR_PLAN;
use ecad_model::{DeviceId, Document};
use serde_json::{Value, json};

use crate::common::{H, id};

fn build(h: &mut H, with: Value) -> DeviceId {
    let mut p = json!({"halves": "both", "layout": "row", "at": [100, 150]});
    p.as_object_mut().unwrap().extend(with.as_object().unwrap().clone());
    id(&h.run("connector", p).unwrap(), "device")
}

fn socket_pins(d: &Document, c: DeviceId) -> Vec<String> {
    drawn(d, c).socket.keys().cloned().collect()
}

/// The texts drawn at the pins of `c`.
fn labels(h: &mut H, c: DeviceId) -> Vec<String> {
    let (doc, page) = (h.doc(), h.first_page());
    ecad_electrical::devices::texts::all_texts_measured(&doc, page, None, &ecad_engine::styles::draw::LOOK)
        .into_iter()
        .filter(
            |t| matches!(t.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(p) if doc.connection_points()[&p].device() == Some(c)),
        )
        .map(|t| t.text.value.to_string())
        .collect()
}

#[test]
fn a_type_is_placed_with_its_usual_names_and_in_any_pin_count() {
    let mut h = H::new(0x5133_0001);
    let c = build(&mut h, json!({"family": "iec60309", "pins": 5}));
    assert_eq!(socket_pins(&h.doc(), c), ["L1", "L2", "L3", "N", "PE"]);
    let c = build(&mut h, json!({"family": "dsub", "pins": 10, "at": [100, 50]}));
    let d = drawn(&h.doc(), c);
    assert_eq!((d.socket.len(), d.plug.len()), (10, 10), "a count with no ready-drawn half is drawn pin by pin");
    let c = build(&mut h, json!({"family": "custom:Hopper plug", "pins": 6, "at": [100, 250]}));
    let doc = h.doc();
    assert_eq!(ecad_electrical::connectors::FamilyRules::name(&connector_of(&doc, c).unwrap().family), "Hopper plug");
    h.check();
}

#[test]
fn a_pins_description_is_in_the_plan_and_on_the_drawing_only_when_asked() {
    let mut h = H::new(0x5133_0002);
    let c = build(&mut h, json!({"family": "m12a", "pins": 5, "descriptions": {"4": "CAN H"}}));
    h.run("setprop", json!({"device": c.hex(), "key": "pin.5.description", "value": "CAN L"})).unwrap();
    let doc = h.doc();
    let l = h.cfg(|p| p.reports().listed(&doc, CONNECTOR_PLAN)).unwrap();
    let at = l.table.headers.iter().position(|x| *x == "Description").unwrap();
    assert_eq!(l.table.rows.iter().map(|r| r[at].text.to_string()).collect::<Vec<_>>(), ["", "", "", "CAN H", "CAN L"]);
    assert!(!labels(&mut h, c).iter().any(|t| t.contains("CAN")), "off until asked for");
    h.run("setdefault", json!({"key": "connector.pin.descriptions", "level": "project", "value": "yes"})).unwrap();
    let shown = labels(&mut h, c);
    assert!(shown.iter().any(|t| t == "4  CAN H") && shown.iter().any(|t| t == "3"), "{shown:?}");
    // It goes with its pin's new name, and a blank takes it off.
    h.run("pinlabel", json!({"device": c.hex(), "pin": "4", "to": "H"})).unwrap();
    h.run("setprop", json!({"device": c.hex(), "key": "pin.5.description", "value": null})).unwrap();
    let doc = h.doc();
    let x = connector_of(&doc, c).unwrap();
    assert_eq!((x.pin_description("H"), x.pin_description("4"), x.pin_description("5")), (Some("CAN H"), None, None));
    h.check();
}

#[test]
fn the_pieces_ticked_are_parts_of_their_half_and_nothing_else_is_added() {
    let mut h = H::new(0x5133_0003);
    let bare = build(&mut h, json!({"family": "dsub", "pins": 9}));
    assert!(h.doc().devices()[&bare].accessories.is_empty(), "nothing is added unless asked for");
    let c =
        build(&mut h, json!({"family": "dsub", "pins": 9, "at": [100, 50], "parts": {"socket": ["dust_cap"], "plug": ["hood", "crimp_contacts"]}}));
    let doc = h.doc();
    let lines: Vec<_> = doc.devices()[&c]
        .accessories
        .iter()
        .map(|a| {
            (a.half, a.line.description.as_ref().map(ToString::to_string).unwrap_or_default(), a.line.pieces(), a.line.manufacturer_part_no.is_none())
        })
        .collect();
    assert_eq!(
        lines,
        [
            (Some(Half::Socket), "Dust cap".to_string(), 1, true),
            (Some(Half::Plug), "Hood".to_string(), 1, true),
            (Some(Half::Plug), "Crimp contact".to_string(), 9, true),
        ]
    );
    h.check();
}
