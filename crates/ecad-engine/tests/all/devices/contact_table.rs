//! The contact table under a coil (docs/user/references.md, "Descriptions in the table"): the device's description beside
//! each contact, the project's own row symbols, and the table moved as one.

use crate::common::{H, id};
use ecad_electrical::devices::traits::DeviceKind;
use ecad_model::{DeviceId, RepresentationId};
use serde_json::json;

/// No symbol of a device has a description of its own: the project refuses one, and every contact answers its device's.
#[test]
fn a_devices_symbol_says_its_devices_description() {
    let mut h = H::new(7301);
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap(), "device");
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    h.run("setprop", json!({"device": k.hex(), "key": "description", "value": "Feed pump"})).unwrap();
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    let mine = r["rows"].as_array().unwrap().iter().find(|x| x["representation"] == no.hex()).unwrap();
    assert_eq!(mine["description"], "Feed pump", "{r}");
    let before = h.doc().representations()[&no].clone();
    let after = ecad_model::Representation { description: Some("Stops the pump".parse().unwrap()), ..before.clone() };
    let op = ecad_model::Op::ModifyRepresentation { id: no, before, after };
    assert!(h.project.apply_ops(&mut h.s, "Words", vec![op]).is_err(), "only a reference has words of its own");
}

/// The device `k` described as `text`, and its table showing descriptions, which it starts without.
fn described(h: &mut H, k: DeviceId, text: &str) {
    h.run("setprop", json!({"device": k.hex(), "key": "description", "value": text})).unwrap();
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "shown"})).unwrap();
}

/// The texts on `page` drawn for symbol `of` (a coil: its table): (value, at).
fn table_texts(h: &mut H, page: ecad_model::PageId, of: RepresentationId) -> Vec<(String, ecad_model::Pt)> {
    h.p(|p| {
        ecad_engine::references::draw::devices::parts_on_page(p.ledger.document(), page)
            .into_iter()
            .filter(|part| part.rep == of)
            .filter_map(|part| match part.shape {
                ecad_electrical::references::devices::table::Shape::Text { value, at, .. } => Some((value, at)),
                ecad_electrical::references::devices::table::Shape::Line(..) => None,
            })
            .collect()
    })
}

#[test]
fn the_table_prints_a_description_once_right_of_the_places_level_with_its_middle_pole() {
    let mut h = H::new(7303);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let p3: RepresentationId = id(&h.run("place", json!({"symbol": "power3", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    described(&mut h, k, "Kills supply 1");
    let page = h.doc().representations()[&p3].page;
    let texts = table_texts(&mut h, page, head);
    let mine: Vec<_> = texts.iter().filter(|(v, _)| v == "Kills supply 1").collect();
    assert_eq!(mine.len(), 1, "once for the three poles: {texts:?}");
    let at = mine[0].1;
    // The three poles' far labels 2, 4 and 6: the text is level with 4 and right of every place.
    let label = |v: &str| texts.iter().find(|(x, _)| x == v).map(|(_, p)| *p).unwrap();
    assert!((at.y - label("4").y).abs() < 1e-6, "level with the middle pole");
    assert!(texts.iter().filter(|(v, _)| v.contains('/')).all(|(_, p)| p.x < at.x), "right of the places: {texts:?}");
    // The contacts reply says it too, for agents.
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    assert!(r["rows"].as_array().unwrap().iter().any(|row| row["description"] == "Kills supply 1"), "{r}");
}

#[test]
fn a_change_over_contact_is_one_row_with_its_three_labels_and_one_description() {
    let mut h = H::new(7304);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    h.run("setprop", json!({"device": k.hex(), "key": "contacts", "value": "1CO+1NO"})).unwrap();
    let co: RepresentationId = id(&h.run("place", json!({"symbol": "co", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    described(&mut h, k, "Pump run or stop");
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    let rows = r["rows"].as_array().unwrap();
    let mine: Vec<_> = rows.iter().filter(|x| x["representation"] == co.hex()).collect();
    assert_eq!(mine.len(), 1, "one row for the change-over: {r}");
    assert_eq!((mine[0]["labels"].as_str(), mine[0]["kind"].as_str()), (Some("11/12/14"), Some("CO")), "{r}");
    assert_eq!(mine[0]["state"], "drawn", "it takes the offered CO: {r}");
    let page = h.doc().representations()[&co].page;
    assert_eq!(table_texts(&mut h, page, head).iter().filter(|(v, _)| v == "Pump run or stop").count(), 1);
}

#[test]
fn a_table_or_the_project_can_show_the_descriptions() {
    let mut h = H::new(7305);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    h.run("setprop", json!({"device": k.hex(), "key": "description", "value": "Stops the pump"})).unwrap();
    let page = h.doc().representations()[&no].page;
    let shown = |h: &mut H| table_texts(h, page, head).iter().any(|(v, _)| v == "Stops the pump");
    assert!(!shown(&mut h), "the coil above says it already");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "shown"})).unwrap();
    assert!(shown(&mut h), "this table shows them");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": null})).unwrap();
    assert!(!shown(&mut h));
    h.run("setdefault", json!({"key": "print.contact_table_descriptions", "level": "project", "value": "shown"})).unwrap();
    assert!(shown(&mut h), "the project shows them");
    h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "hidden"})).unwrap();
    assert!(!shown(&mut h), "the table's own choice wins");
    assert!(h.run("setprop", json!({"device": k.hex(), "key": "contact_descriptions", "value": "maybe"})).is_err());
}

#[test]
fn a_projects_own_row_symbol_changes_every_table() {
    let mut h = H::new(7306);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    let no: RepresentationId = id(&h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap(), "representation");
    let page = h.doc().representations()[&no].page;
    let place_x = |h: &mut H| table_texts(h, page, head).iter().find(|(v, _)| v.contains('/')).map(|(_, p)| p.x).unwrap();
    let before = place_x(&mut h);
    // A company's own NO row: the place further right, its labels where it says.
    h.run(
        "symbolnew",
        json!({
            "name": "Our NO row", "key": "contact_no",
            "graphics": [{"kind": "line", "a": [-4, 0], "b": [4, 0]}],
            "slots": [
                {"text": "contact_label.1", "at": [-5, 0]},
                {"text": "contact_label.2", "at": [5, 0]},
                {"text": "contact_place", "at": [20, 0]},
            ],
        }),
    )
    .unwrap();
    assert!(place_x(&mut h) > before, "the table follows the project's own row symbol");
}

#[test]
fn the_table_is_one_group_and_dragging_it_keeps_its_new_place() {
    let mut h = H::new(7307);
    let coil = h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let (k, head): (DeviceId, RepresentationId) = (id(&coil, "device"), id(&coil, "representation"));
    h.run("place", json!({"symbol": "no", "at": [200, 200], "device": k.hex()})).unwrap();
    let page = h.doc().representations()[&head].page;
    let parts: Vec<String> = h.p(|p| (0u32..400).map_while(|i| p.pages[&page].map.reference(head, i)).map(|x| x.hex()).collect());
    assert!(parts.len() > 3, "a bar and a row: {parts:?}");
    // One selectable group holds every part.
    let grouped = h.p(|p| {
        p.pages[&page]
            .last
            .as_ref()
            .expect("drawn")
            .groups
            .iter()
            .any(|g| g.selectable && parts.iter().all(|x| g.members.iter().any(|m| m.hex() == *x)))
    });
    assert!(grouped, "the table's parts are one group");
    let label = |h: &mut H| table_texts(h, page, head).iter().find(|(v, _)| v == "13").map(|(_, p)| *p).unwrap();
    let before = label(&mut h);
    h.run("move", json!({"handles": parts, "delta": [30, -10]})).unwrap();
    let after = label(&mut h);
    assert!((after.x - before.x - 30.0).abs() < 1e-6 && (after.y - before.y + 10.0).abs() < 1e-6, "{before:?} → {after:?}");
    let r = h.run("contacts", json!({"device": k.hex()})).unwrap();
    assert!(r["placement"].as_str().is_some_and(|p| p.starts_with("at ")), "the place is stored: {r}");
}

/// A breaker that protects says where its table goes, which contacts it lists and whether with descriptions, as a relay does.
#[test]
fn a_motor_breaker_places_its_own_table() {
    let mut h = H::new(7311);
    let placed = h.run("place", json!({"symbol": "mpcb3", "at": [60, 120], "contacts": "3P+13/14 NO+21/22 NC"})).unwrap();
    let (q, head): (DeviceId, RepresentationId) = (id(&placed, "device"), id(&placed, "representation"));
    h.run("place", json!({"symbol": "no", "at": [200, 200], "device": q.hex()})).unwrap();
    let page = h.first_page();
    let set = |h: &mut H, key: &str, value: &str| h.run("setprop", json!({"device": q.hex(), "key": key, "value": value})).unwrap();
    let left = |h: &mut H| table_texts(h, page, head).iter().map(|(_, p)| p.x).fold(f64::MAX, f64::min);
    set(&mut h, "mirror", "below");
    let below = left(&mut h);
    set(&mut h, "mirror", "right");
    assert!(left(&mut h) > below && left(&mut h) > 60.0, "{below}, then {}", left(&mut h));
    set(&mut h, "contact_rows", "all");
    let all = table_texts(&mut h, page, head).len();
    set(&mut h, "contact_rows", "used");
    assert!(table_texts(&mut h, page, head).len() < all, "the contacts nothing uses are left out");
    described(&mut h, q, "Pump protection");
    assert!(table_texts(&mut h, page, head).iter().any(|(v, _)| v == "Pump protection"));
    set(&mut h, "mirror", "off");
    assert!(table_texts(&mut h, page, head).is_empty());
    // Typing its rating keeps the table.
    set(&mut h, "rating", "2.5-4 A");
    let d = h.doc();
    let table = d.devices()[&q].device_type.as_contacts().unwrap().table().unwrap();
    assert!(table.place.is_some() && table.rows.is_some() && table.descriptions.is_some(), "{table:?}");
}
