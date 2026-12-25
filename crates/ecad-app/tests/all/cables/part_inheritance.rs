//! A cable's part over its cable type's, field by field, on the demo (docs/user/cables.md, "Part"): a blank field
//! takes the type's; a cable with a part number of its own takes the type's supplier, order code and description only
//! when it is the type's. The cable's panel and the command answers say which fields are inherited; the stored
//! record keeps only the cable's own.

use ecad_electrical::cables::{self, CableField, Source};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

fn words(r: &Value) -> Vec<&str> {
    r["inherited"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// Who a cable is bought from, its number there and its pack sizes are typed in its panel (Wiring ▸ Cables), like the
/// rest of its part.
#[test]
fn a_cables_supplier_and_pack_are_typed_in_its_panel() {
    let (_tmp, mut h, _) = demo("cable-supplier-typed");
    let k = super::custom::at_w01(&mut h);
    for (key, text) in [("supplier", "Cable Shop"), ("supplier_part_no", "CS-4G15"), ("pack_size", "50, 100")] {
        super::custom::type_in(&mut h, &format!("ecad.project.detail.part.0.{key}"), text);
    }
    let d = doc(&mut h);
    assert_eq!(cables::supplier_of(&d, k), ("Cable Shop".into(), "CS-4G15".into()));
    let copy = ecad_app::cables::editor::copy(&d, k);
    assert_eq!(copy.values.get(&CableField::PackSize).map(|v| v.0.as_str()), Some("50, 100"));
    // The panel shows what is stored.
    assert_eq!(copy.values.get(&CableField::Supplier).map(|v| v.0.as_str()), Some("Cable Shop"));
}

#[test]
fn a_cable_inherits_its_type_s_part_field_by_field() {
    let (_tmp, mut h, _) = demo("cable-part-inherits");
    // -W01's type (H07RN-F 4G1.5) gets a whole part.
    let part = json!({"manufacturer": "Cablemaker", "manufacturer_part_no": "CM-4G15", "supplier": "Cable Shop", "supplier_part_no": "CS-4G15", "description": "Rubber flex, 4 core"});
    run(&mut h, "setstyle", json!({"catalogue": "cable", "name": "H07RN-F 4G1.5", "fields": part}));
    // With no part of its own, the cable takes every field, and says so.
    let r = run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}}));
    for f in ["manufacturer", "manufacturer_part_no", "supplier", "supplier_part_no", "description"] {
        assert!(words(&r).contains(&f), "{f} inherited: {r}");
    }
    let d = doc(&mut h);
    let k = d.cables_tagged("-W01")[0];
    assert_eq!(cables::supplier_of(&d, k), ("Cable Shop".into(), "CS-4G15".into()));
    // Its own part number: the maker still fills from the type, but the type's supplier, order code and
    // description belong to the type's part number, so they are not taken.
    let r = run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"manufacturer_part_no": "OTH-7"}}));
    assert_eq!(words(&r), ["manufacturer"], "{r}");
    assert!(r["message"].as_str().is_some_and(|m| m.contains("inherited")), "{r}");
    let d = doc(&mut h);
    assert_eq!(cables::part_value(&d, k, CableField::Manufacturer), Some(("Cablemaker".into(), Source::Type)));
    assert_eq!(cables::part_value(&d, k, CableField::ManufacturerPartNo), Some(("OTH-7".into(), Source::Here)));
    assert_eq!(cables::supplier_of(&d, k), (String::new(), String::new()));
    assert!(cables::part_value(&d, k, CableField::Description).is_none());
    // The cable's panel marks the maker inherited and the part number its own.
    let copy = ecad_app::cables::editor::copy(&d, k);
    assert_eq!(copy.values.get(&CableField::Manufacturer).map(|v| v.1), Some("inherited"));
    assert_eq!(copy.values.get(&CableField::ManufacturerPartNo).map(|v| v.1), Some(Source::Here.hint()));
    // The stored record holds the cable's own field only.
    let stored = d.cables()[&k].part.as_deref().expect("its own part");
    assert_eq!((stored.manufacturer(), stored.manufacturer_part_no(), stored.supplier()), (None, Some("OTH-7"), None));
    // The type's own part number again: its supplier comes back with it.
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"manufacturer_part_no": "CM-4G15"}}));
    assert_eq!(cables::supplier_of(&doc(&mut h), k).0, "Cable Shop");
}
