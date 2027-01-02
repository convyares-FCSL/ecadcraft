//! docs/user/library.md, "Cables and wires": a type of cable or wire of a library given to a cable or a wire, and what stays.

use ecad_electrical::cables::{self, CableField, Source, cores_shown};
use ecad_engine::dev::test_library::MadeUp;
use ecad_model::{CableId, StyleCatalogue, WireId};
use serde_json::{Value, json};

use super::shelf::{Computer, open};
use crate::common::{H, id, pts};

const CABLES: &str = "\
key,name,manufacturer,manufacturer_part_no,description,cores,core_colours,shield,outer_diameter (mm),rated_voltage
flex_4g15,Flex 4G1.5,Example Works,EX-F4,Motor cable 4G1.5,4G1.5,\"BN,BK,GY,GN/YE\",overall,9.8,0.6/1 kV
flex_2x075,Flex 2x0.75,Example Works,EX-F2,Control cable 2x0.75,2X0.75,\"BN,BU\",,6.1,300/500 V
plain,H05VV-F 3G1.5,,,PVC flexible cable,3G1.5,\"BN,BU,GN/YE\",,8.6,300/500 V
";
const WIRES: &str = "\
key,name,description,insulation,conductor_class,rated_voltage,max_temperature (°C)
h07v_k,H07V-K,Flexible PVC wire,pvc,5,450/750 V,70
";

/// A project with wires from y 0 to 50 at each x of 0, 10, 20, and a cable drawn across them, on a computer with the library.
fn project(seed: u64, c: &Computer) -> (H, Vec<WireId>, CableId) {
    let files = vec![("cables.csv", CABLES.to_string()), ("wire_types.csv", WIRES.to_string())];
    let shelf = c.started();
    open(&shelf, &c.file("example.ecadlib", &MadeUp { files, ..MadeUp::default() }));
    assert_eq!(shelf.listed()[1].left_out(), [], "the library is sound");
    let mut h = H::new(seed);
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    let ends: Vec<(f64, f64)> = [0.0, 10.0, 20.0].iter().flat_map(|x| [(*x, 0.0), (*x, 50.0)]).collect();
    h.points_at(&ends);
    let wire = |h: &mut H, x: f64| id(&h.run("wire", json!({"points": pts(&[(x, 0.0), (x, 50.0)])})).unwrap(), "wire");
    let wires = [0.0, 10.0, 20.0].map(|x| wire(&mut h, x)).to_vec();
    let cable = id(&h.run("cableslash", json!({"from": [-5, 25], "to": [500, 25]})).unwrap(), "cable");
    (h, wires, cable)
}

fn pick(h: &mut H, part: &str) -> Value {
    h.run("partpick", json!({"cables": ["-W01"], "part": part})).unwrap()
}

fn bought(h: &mut H, k: CableId, field: CableField) -> Option<(String, Source)> {
    cables::part_value(&h.doc(), k, field)
}

fn kept(h: &mut H, catalogue: StyleCatalogue) -> usize {
    h.doc().styles().get(&catalogue).map_or(0, |all| all.len())
}

/// The rows of the BOM that have `number`.
fn on_bom(h: &mut H, number: &str) -> Vec<Value> {
    let all = h.run("bom", json!({"group": "part", "limit": 500})).unwrap();
    all["rows"].as_array().unwrap().iter().filter(|r| r.to_string().contains(number)).cloned().collect()
}

#[test]
fn a_number_brings_the_cable_in_one_step() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_01, &c);
    let (before, head) = (h.doc(), h.head());
    let told = pick(&mut h, "ex-f4");
    assert_eq!(h.head(), head + 1, "one step");
    assert_eq!((&told["part"], &told["type_name"], &told["changed"]), (&json!("EX-F4"), &json!("Flex 4G1.5"), &json!(true)), "{told}");
    assert!(told.get("not_taken").is_none(), "{told}");
    let doc = h.doc();
    assert_eq!(cores_shown(&doc, k).map(|c| c.1), Some(Source::Type));
    assert_eq!(doc.cables()[&k].cores.len(), 4, "three are used, the fourth is spare");
    assert_eq!(cables::shield(&doc, k).map(|s| s.1), Some(Source::Type));
    assert_eq!(bought(&mut h, k, CableField::Manufacturer), Some(("Example Works".into(), Source::Type)));
    assert_eq!(bought(&mut h, k, CableField::ManufacturerPartNo), Some(("EX-F4".into(), Source::Type)));
    assert_eq!(bought(&mut h, k, CableField::Description), Some(("Motor cable 4G1.5".into(), Source::Type)));
    assert_eq!(ecad_electrical::styles::cable::core_colours(&h.doc(), k), ["BN", "BK", "GY", "GN/YE"]);
    let list = h.run("cablecores", json!({"cable": k.hex()})).unwrap();
    assert!(list["cores"].as_array().unwrap().iter().all(|c| c["size"] == "1.5"), "{list}");
    assert_eq!(pick(&mut h, "EX-F4")["changed"], json!(false), "it has it");
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn what_was_typed_on_the_cable_stays() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_02, &c);
    h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": "5G2.5", "length": 12, "description": "To the pump", "supplier": "Shop"}})).unwrap();
    pick(&mut h, "EX-F4");
    assert_eq!(cores_shown(&h.doc(), k), Some(("5G2.5".into(), Source::Here)));
    assert_eq!(cables::read(&h.doc(), k, CableField::Length).as_deref(), Some("12"));
    assert_eq!(h.doc().cables()[&k].description(), Some("To the pump"));
    assert_eq!(bought(&mut h, k, CableField::Supplier), Some(("Shop".into(), Source::Here)));
    assert_eq!(bought(&mut h, k, CableField::ManufacturerPartNo).map(|v| v.0).as_deref(), Some("EX-F4"));
}

#[test]
fn another_number_takes_the_place_of_one_that_was_typed() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_09, &c);
    let typed = json!({"manufacturer": "Other Works", "manufacturer_part_no": "OW-4", "supplier": "Shop", "supplier_part_no": "S-4", "link": "https://example.com/ow4"});
    h.run("cableedit", json!({"cable": k.hex(), "set": typed})).unwrap();
    pick(&mut h, "EX-F4");
    assert_eq!(bought(&mut h, k, CableField::Manufacturer), Some(("Example Works".into(), Source::Type)));
    assert_eq!(bought(&mut h, k, CableField::ManufacturerPartNo), Some(("EX-F4".into(), Source::Type)));
    assert_eq!(bought(&mut h, k, CableField::Supplier), Some(("Shop".into(), Source::Here)));
    assert_eq!((bought(&mut h, k, CableField::SupplierPartNo), bought(&mut h, k, CableField::Link)), (None, None), "they were of the other number");
}

#[test]
fn a_cable_with_too_few_cores_is_refused_and_says_which_are_used() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_03, &c);
    let (before, head) = (h.doc(), h.head());
    let why = h.run("partpick", json!({"cables": [k.hex()], "part": "EX-F2"})).unwrap_err();
    assert!(why.contains("-W01 has wires on cores 1, 2 and 3") && why.contains("has 2 cores"), "{why}");
    assert_eq!((h.doc(), h.head()), (before, head), "nothing is taken, and no core is dropped");
}

#[test]
fn the_bom_and_the_cable_list_have_each_cable_once() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_04, &c);
    h.run("setdefault", json!({"key": "bom.cables", "value": "all"})).unwrap();
    let other: CableId = id(&h.run("cablenew", json!({"length": 8})).unwrap(), "cable");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"length": 12}})).unwrap();
    h.run("partpick", json!({"cables": [k.hex(), other.hex(), "-W01"], "part": "EX-F4"})).unwrap();
    assert_eq!(kept(&mut h, StyleCatalogue::Cable), 1, "one copy for both");
    let rows = on_bom(&mut h, "EX-F4");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("20"), "both lengths: {rows:?}");
    let list = h.p(|p| {
        let doc = p.ledger.document();
        doc.cables().keys().filter(|k| cables::part_value(doc, **k, CableField::ManufacturerPartNo).is_some_and(|v| v.0 == "EX-F4")).count()
    });
    assert_eq!(list, 2);
}

#[test]
fn a_type_with_no_manufacturer_is_taken_by_its_name_for_a_cable_and_a_wire() {
    let c = Computer::new();
    let (mut h, wires, k) = project(0x53_05, &c);
    let told = pick(&mut h, "H05VV-F 3G1.5");
    assert_eq!(told["type_name"], "H05VV-F 3G1.5");
    assert_eq!(h.doc().cables()[&k].cores.len(), 3);
    assert_eq!(bought(&mut h, k, CableField::ManufacturerPartNo), None);
    let of = id::<WireId>(&h.run("wire", json!({"points": pts(&[(0.0, 50.0), (10.0, 50.0)])})).unwrap(), "wire");
    let told = h.run("partpick", json!({"wires": [of.hex()], "part": "H07V-K"})).unwrap();
    assert_eq!((&told["type_name"], &told["wires"]), (&json!("H07V-K"), &json!(1)), "{told}");
    let doc = h.doc();
    let on = doc.wires()[&of].wire_type.clone().unwrap();
    assert_eq!(doc.styles()[&StyleCatalogue::Wire][&on].name_str(), "H07V-K");
    assert!(wires.iter().all(|w| doc.wires()[w].wire_type.as_ref() != Some(&on)), "the others keep theirs");
}

#[test]
fn a_type_that_the_project_has_by_that_name_is_left_alone() {
    let c = Computer::new();
    let (mut h, _, k) = project(0x53_06, &c);
    let own = h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Flex 4G1.5", "fields": {"cores": "4G"}})).unwrap();
    let told = pick(&mut h, "EX-F4");
    assert_ne!(told["type_name"], "Flex 4G1.5", "two types are not called the same");
    assert_eq!(kept(&mut h, StyleCatalogue::Cable), 2);
    let of = h.doc().cables()[&k].cable_type.clone().unwrap().text();
    assert_ne!(json!(of), own["id"]);
}

#[test]
fn what_the_project_keeps_is_listed_and_can_be_taken_without_the_library() {
    let c = Computer::new();
    let (mut h, _, _) = project(0x53_07, &c);
    pick(&mut h, "EX-F4");
    let things = h.run("libraries", json!({})).unwrap()["things"].clone();
    let row = things.as_array().unwrap().iter().find(|t| t["kind"] == "cable_type").cloned().unwrap_or_else(|| panic!("{things}"));
    assert_eq!((&row["name"], &row["key"], &row["edited"]), (&json!("Flex 4G1.5"), &json!("flex_4g15"), &json!(false)));
    let bare = Computer::new();
    h.project.configure(&mut h.s, |p| p.display.libraries = bare.started()).unwrap();
    h.run("cablenew", json!({"tag": "W9"})).unwrap();
    h.run("partpick", json!({"cables": ["-W9"], "part": "EX-F4"})).unwrap();
    assert_eq!(kept(&mut h, StyleCatalogue::Cable), 1);
    let why = h.run("partpick", json!({"cables": ["-W9"], "part": "EX-F9"})).unwrap_err();
    assert!(why.contains("No library that is open on this computer has the cable type EX-F9"), "{why}");
}

#[test]
fn cables_and_wires_are_found_by_their_kind_and_shown_whole() {
    let c = Computer::new();
    let (mut h, wires, k) = project(0x53_08, &c);
    let found = h.run("partfind", json!({"kind": "cable", "query": "flex"})).unwrap();
    let numbers: Vec<&str> = found["parts"].as_array().unwrap().iter().filter_map(|p| p["part"].as_str()).collect();
    assert!(numbers.starts_with(&["EX-F2", "EX-F4"]), "{found}");
    assert!(h.run("partfind", json!({"kind": "wire", "query": "H07V-K"})).unwrap()["found"].as_u64() >= Some(1));
    let shown = h.run("partshow", json!({"part": "EX-F4"})).unwrap().to_string();
    assert!(["9.8", "BN", "600/1000 V"].iter().all(|x| shown.contains(x)), "{shown}");
    let both = h.run("partpick", json!({"cables": [k.hex()], "wires": [wires[0].hex()], "part": "EX-F4"})).unwrap_err();
    assert!(both.contains("one of `devices`, `cables` and `wires`"), "{both}");
    h.run("partpick", json!({"part": "EX-F4"})).unwrap_err();
}
