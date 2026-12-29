//! **Custom** (docs/user/cables.md, docs/user/wires.md): values typed for one cable, one gland or one wire instead of a
//! type from the list, and **Save as type**.

use crate::common::{H, id, pts};
use ecad_electrical::cables::{self, CableField, Side, Source};
use ecad_electrical::styles::custom::On;
use ecad_model::registry::styles::{exists, name, rows};
use ecad_model::{CableId, StyleRef, WireId};
use serde_json::{Value, json};

fn cable(h: &mut H, set: Value) -> CableId {
    id(&h.run("cablenew", set).unwrap(), "cable")
}

fn wire(h: &mut H, y: f64) -> WireId {
    h.points_at(&[(0.0, y), (50.0, y)]);
    id(&h.run("wire", json!({"points": pts(&[(0.0, y), (50.0, y)])})).unwrap(), "wire")
}

/// The type `on` uses, which must be its own values.
fn own(h: &mut H, on: On) -> StyleRef {
    on.values(&h.doc()).unwrap_or_else(|| panic!("{on:?} has no values of its own"))
}

/// The names on the list `on` picks from.
fn list(h: &mut H, on: On) -> Vec<String> {
    rows(&h.doc(), on.catalogue()).into_iter().map(|r| r.name).collect()
}

fn checks(h: &mut H) -> Vec<Value> {
    h.run("checks", json!({"limit": 2000})).unwrap()["checks"].as_array().cloned().unwrap()
}

#[test]
fn custom_on_a_cable_takes_values_for_that_cable_alone_and_save_as_type_keeps_them() {
    let mut h = H::new(6501);
    let k = cable(&mut h, json!({"cable_type": "custom"}));
    let on = On::Cable(k);
    let first = own(&mut h, on);
    assert!(!list(&mut h, on).iter().any(|n| n == "Custom"), "it is on no list");
    h.run("customtype", json!({"cable": k.hex(), "fields": {"size": "1.5", "outer_diameter": 9.5, "cores": "4G"}})).unwrap();
    assert_eq!(cables::cores_shown(&h.doc(), k).map(|(v, s)| (v, s == Source::Type)), Some(("4G".into(), true)));
    // Picking Custom again leaves the values.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cable_type": "Custom"}})).unwrap();
    assert_eq!(own(&mut h, on), first);
    h.run("cableedit", json!({"cable": k.hex(), "set": {"manufacturer": "Cable Works", "manufacturer_part_no": "CW-415", "description": "Pump"}}))
        .unwrap();

    let shown = |h: &mut H| {
        [CableField::Cores, CableField::Manufacturer, CableField::ManufacturerPartNo].map(|f| match f {
            CableField::Cores => cables::cores_shown(&h.doc(), k).map(|(v, _)| v),
            f => cables::part_value(&h.doc(), k, f).map(|(v, _)| v),
        })
    };
    let before = shown(&mut h);
    let r = h.run("customtype", json!({"cable": k.hex(), "save_as": "CW 4G1.5"})).unwrap();
    assert_eq!(r["type"]["name"], "CW 4G1.5", "{r}");
    assert_eq!(shown(&mut h), before, "the cable reads as it did");
    let d = h.doc();
    assert!(on.values(&d).is_none() && on.type_of(&d) == Some(first.clone()));
    assert_eq!(cables::read(&d, k, CableField::Manufacturer), None, "its part is the type's now");
    assert_eq!(cables::read(&d, k, CableField::Description).as_deref(), Some("Pump"), "what is said of this cable stays with it");
    // The next cable takes it by name.
    let next = cable(&mut h, json!({"cable_type": "CW 4G1.5"}));
    assert_eq!(cables::part_value(&h.doc(), next, CableField::ManufacturerPartNo).map(|(v, _)| v).as_deref(), Some("CW-415"));
    h.run("undo", json!({})).unwrap();
    h.run("undo", json!({})).unwrap();
    assert_eq!(own(&mut h, on), first, "one undo takes the saving back");
}

#[test]
fn custom_on_a_gland_and_on_a_wire() {
    let mut h = H::new(6502);
    let k = cable(&mut h, json!({"to": {"gland": "custom"}}));
    h.run(
        "customtype",
        json!({"cable": k.hex(), "end": "to", "fields": {"size": "M20", "manufacturer": "Gland Works", "manufacturer_part_no": "GW-1"}}),
    )
    .unwrap();
    assert_eq!(cables::gland(&h.doc(), k, Side::To), Some(("Custom".into(), Source::Here)));
    let listed = h.cfg(|p| p.reports().cable_row(k).map(|r| r.glands.clone())).unwrap();
    assert_eq!(listed[1].as_deref(), Some("M20"), "the list shows its size");
    h.run("customtype", json!({"cable": k.hex(), "end": "to", "save_as": "GW M20"})).unwrap();
    assert!(list(&mut h, On::Gland(k, Side::To)).contains(&"GW M20".to_string()));

    let w = wire(&mut h, 0.0);
    h.run("wiretype", json!({"wire": w.hex(), "value": "custom"})).unwrap();
    h.run("customtype", json!({"wire": w.hex(), "fields": {"size": "2.5", "colours": "BU"}})).unwrap();
    let id = own(&mut h, On::Wire(w));
    assert_eq!(name(&h.doc(), On::Wire(w).catalogue(), &id), "Custom");
    let e = h.run("customtype", json!({"wire": w.hex(), "fields": {"potential": "L1"}})).unwrap_err();
    assert!(e.contains("No field \"potential\""), "{e}");
    h.run("customtype", json!({"wire": w.hex(), "save_as": "Control 2.5"})).unwrap();
    assert!(list(&mut h, On::Wire(w)).contains(&"Control 2.5".to_string()));
}

/// Two objects that name one record (a copy) part at the first edit, and the values go when nothing uses them.
#[test]
fn the_values_are_one_objects_own() {
    let mut h = H::new(6503);
    let (a, b) = (cable(&mut h, json!({"cable_type": "custom"})), cable(&mut h, json!({})));
    let shared = own(&mut h, On::Cable(a));
    h.run("customtype", json!({"cable": a.hex(), "fields": {"size": "1.5"}})).unwrap();
    h.run("cableedit", json!({"cable": b.hex(), "set": {"cable_type": shared.text()}})).unwrap();
    h.run("customtype", json!({"cable": b.hex(), "fields": {"size": "4"}})).unwrap();
    let size = |h: &mut H, k| {
        let id = own(h, On::Cable(k));
        ecad_model::registry::styles::field_of(&h.doc(), On::Cable(k).catalogue(), &id, "size", None).unwrap().text()
    };
    assert_eq!((size(&mut h, a), size(&mut h, b)), ("1.5".to_string(), "4".to_string()));
    h.run("cableedit", json!({"cable": a.hex(), "set": {"cable_type": null}})).unwrap();
    assert!(!exists(&h.doc(), On::Cable(a).catalogue(), &shared), "nothing uses it");
    h.run("undo", json!({})).unwrap();
    assert_eq!(size(&mut h, a), "1.5");
}

#[test]
fn what_is_left_blank_is_never_a_check() {
    let mut h = H::new(6504);
    let k = cable(&mut h, json!({"cores": "4G", "tag": "-W01"}));
    let w = wire(&mut h, 0.0);
    let said = checks(&mut h);
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cable_type": "custom", "from": {"gland": "custom"}, "to": {"gland": "custom"}}})).unwrap();
    h.run("wiretype", json!({"wire": w.hex(), "value": "custom"})).unwrap();
    let more: Vec<Value> = checks(&mut h).into_iter().filter(|c| !said.contains(c)).collect();
    assert!(more.is_empty(), "choosing Custom and typing nothing says nothing: {more:?}");
    // One drawn with no core count: the row that asks for its cores goes.
    let asks = |h: &mut H| checks(h).iter().filter(|c| c.to_string().contains("cable.cores")).count();
    h.points_at(&[(10.0, 0.0), (10.0, 50.0)]);
    h.run("wire", json!({"points": pts(&[(10.0, 0.0), (10.0, 50.0)])})).unwrap();
    let drawn: CableId = id(&h.run("cableslash", json!({"from": [5, 25], "to": [15, 25]})).unwrap(), "cable");
    assert_eq!(asks(&mut h), 1);
    h.run("cableedit", json!({"cable": drawn.hex(), "set": {"cable_type": "custom"}})).unwrap();
    assert_eq!(asks(&mut h), 0);
}

#[test]
fn the_word_custom_names_no_type_and_a_taken_name_is_refused() {
    let mut h = H::new(6505);
    let k = cable(&mut h, json!({"cable_type": "custom"}));
    for (c, p) in [
        ("setstyle", json!({"catalogue": "cable", "new": true, "name": "custom"})),
        ("customtype", json!({"cable": k.hex(), "save_as": "Custom"})),
        ("customtype", json!({"cable": k.hex(), "save_as": " "})),
        ("customtype", json!({"cable": k.hex(), "end": "from", "save_as": "M20"})),
        ("customtype", json!({"end": "from"})),
        ("customtype", json!({"cable": k.hex(), "fields": {"size": "wide"}})),
    ] {
        let doc = h.doc();
        assert!(h.run(c, p.clone()).is_err(), "{c} {p}");
        assert_eq!(h.doc(), doc, "a refusal writes nothing");
    }
}
