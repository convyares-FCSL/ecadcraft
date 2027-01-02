//! A part of a library given to a device by its number: what comes with it, what stays, and what is told.

use ecad_engine::dev::test_library::MadeUp;
use ecad_engine::libraries::parts::PartQuery;
use ecad_model::{Device, DeviceId, StyleCatalogue};
use serde_json::{Value, json};

use super::shelf::{Computer, open};
use crate::common::H;

const PARTS: &str = "\
manufacturer,manufacturer_part_no,description,device_type,symbol,control,ac3_current (A),rated_current (A),contacts,width (mm),height (mm),depth (mm),mounting,heat_loss (W),part_type,comes_with,accessories,datasheet
Example Works,EX-K09,\"Contactor, 9 A\",switching.coil,standard:coil,24 V DC,9,,3P+1NO+1NC,45,75,80,rail,2.5,,EX-D1,\"EX-A2,EX-M2\",https://example.com/k09
Example Works,EX-K12,\"Contactor, 12 A\",switching.coil,standard:coil,24 V DC,12,,3P+2NO,45,80,80,rail,3,,,EX-A2,
Example Works,EX-B6,Breaker,protection.mcb,standard:mcb1,,,6,,17.5,85,70,rail,,,,,
Example Works,EX-D1,Suppressor for EX-K09,,,,,,,,,,,,suppressor,,,
Example Works,EX-A2,Contact block,,,,,,53/54 NO,,,,,,contact_block,,,
Example Works,EX-M2,Interlock,,,,,,,,,,,,custom:Interlock,,,
Other Works,EX-B6,Another breaker,protection.mcb,standard:mcb1,,,10,,17.5,85,70,rail,,,,,
";
const TERMINALS: &str = "\
manufacturer,manufacturer_part_no,terminal,point,front
Example Works,EX-K09,A1+,A1,top 1 1
Example Works,EX-K09,A2-,A2,bottom 1 1
Example Works,EX-K09,13,,top 1 5
Example Works,EX-K09,X9,,
";

fn library() -> MadeUp {
    let files = vec![("parts/made_up.csv", PARTS.to_string()), ("part_terminals/made_up.csv", TERMINALS.to_string())];
    MadeUp { files, ..MadeUp::default() }
}

/// A project with coil -K01 on a computer with the library.
fn project(seed: u64, c: &Computer) -> (H, DeviceId) {
    let shelf = c.started();
    open(&shelf, &c.file("example.ecadlib", &library()));
    assert_eq!(shelf.listed()[1].left_out(), [], "the library is sound");
    let mut h = H::new(seed);
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    let placed = h.run("place", json!({"symbol": "coil", "at": [100, 150], "tag": "K01"})).unwrap();
    (h, serde_json::from_value(placed["device"].clone()).unwrap())
}

fn pick(h: &mut H, part: &str) -> Value {
    h.run("partpick", json!({"devices": ["K01"], "part": part})).unwrap()
}

fn device(h: &mut H, c: DeviceId) -> Device {
    h.doc().devices()[&c].clone()
}

fn rating(d: &Device, word: &str) -> Option<String> {
    (d.device_type.group().rating_field(word).unwrap().get)(&d.device_type)
}

fn labels(h: &mut H, c: DeviceId) -> Vec<String> {
    let doc = h.doc();
    let mut all: Vec<String> = doc.connection_points_of(c).filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect();
    all.sort();
    all
}

fn kept(h: &mut H) -> usize {
    h.doc().styles().get(&StyleCatalogue::Part).map_or(0, |all| all.len())
}

#[test]
fn a_number_brings_the_rest_of_the_part_in_one_step() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_01, &c);
    let (before, head) = (h.doc(), h.p(|p| p.ledger.head()));
    let told = pick(&mut h, "ex-k09");
    assert_eq!(h.p(|p| p.ledger.head()), head + 1, "one step");
    assert_eq!((&told["part"], &told["library"], &told["changed"]), (&json!("EX-K09"), &json!("Example Works"), &json!(true)));
    let d = device(&mut h, k01);
    assert_eq!((rating(&d, "control").as_deref(), rating(&d, "ac3_current").as_deref()), (Some("coil 24 V DC"), Some("AC-3 9 A")));
    assert_eq!(d.datasheet.size.unwrap().typed(), "45x75x80");
    let main = d.main.as_deref().unwrap();
    assert_eq!((main.manufacturer(), main.manufacturer_part_no()), (Some("Example Works"), Some("EX-K09")));
    assert_eq!(main.contacts.to_string(), "3P+1NO+1NC");
    let with: Vec<&str> = d.accessories.iter().filter_map(|a| a.line.manufacturer_part_no()).collect();
    assert_eq!(with, ["EX-D1"], "what is bought with it each time");
    assert_eq!(labels(&mut h, k01), ["A1+", "A2-"], "the maker's own terminals");
    assert!(h.doc().connection_points_of(k01).all(|(_, p)| p.seat.is_some()), "and where they are on the front");
    let row = &told["devices"][0];
    assert_eq!((&row["not_taken"], &row["not_linked"]), (&json!([]), &json!(["13", "X9"])));
    assert!(!row["to_draw"].as_array().unwrap().is_empty(), "its contacts are still to draw");
    assert_eq!(told["accessories"].as_array().unwrap().len(), 2);
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn a_typed_value_wins_and_a_cleared_one_is_the_parts_again() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_02, &c);
    h.run("setprop", json!({"device": k01, "key": "rating.ac3_current", "value": "7 A"})).unwrap();
    pick(&mut h, "EX-K09");
    assert_eq!(rating(&device(&mut h, k01), "ac3_current").as_deref(), Some("AC-3 7 A"));
    let rows = h.run("checks", json!({"kinds": ["part-differs"]})).unwrap();
    assert!(rows.to_string().contains("-K01: AC-3 current is AC-3 7 A, and its part EX-K09 says AC-3 9 A"), "{rows}");
    h.run("setprop", json!({"device": k01, "key": "rating.ac3_current", "value": null})).unwrap();
    assert_eq!(rating(&device(&mut h, k01), "ac3_current").as_deref(), Some("AC-3 9 A"));
    let rows = h.run("checks", json!({"kinds": ["part-differs"]})).unwrap();
    assert!(!rows.to_string().contains("EX-K09"), "{rows}");
    h.run("setprop", json!({"device": k01, "key": "size", "value": "50x75x80"})).unwrap();
    h.run("setprop", json!({"device": k01, "key": "size", "value": ""})).unwrap();
    assert_eq!(device(&mut h, k01).datasheet.size.unwrap().typed(), "45x75x80");
}

#[test]
fn another_part_takes_the_place_of_all_that_the_first_one_gave() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_03, &c);
    pick(&mut h, "EX-K09");
    h.run("setprop", json!({"device": k01, "key": "heat_loss", "value": "4"})).unwrap();
    pick(&mut h, "EX-K12");
    let d = device(&mut h, k01);
    assert_eq!((rating(&d, "ac3_current").as_deref(), d.datasheet.size.unwrap().typed().as_str()), (Some("AC-3 12 A"), "45x80x80"));
    assert_eq!(d.datasheet.power.heat_loss.unwrap().0, 4.0, "a typed value stays");
    assert_eq!(d.main.as_deref().unwrap().datasheet, None, "the address was of the other part");
    assert!(d.accessories.is_empty(), "what came with the first goes with it");
    assert_eq!(labels(&mut h, k01), ["A1", "A2"], "the symbol's own, as this part names none");
    assert_eq!(kept(&mut h), 1, "the project keeps what its devices have");
}

#[test]
fn a_number_typed_over_the_part_takes_back_what_it_gave() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_04, &c);
    let first = device(&mut h, k01);
    pick(&mut h, "EX-K09");
    h.run("setprop", json!({"device": k01, "key": "manufacturer_part_no", "value": "NOBODY-1"})).unwrap();
    let d = device(&mut h, k01);
    assert_eq!((&d.device_type, d.datasheet.size), (&first.device_type, None));
    assert_eq!(d.main.as_deref().unwrap().manufacturer_part_no(), Some("NOBODY-1"));
    assert_eq!((kept(&mut h), labels(&mut h, k01)), (0, vec!["A1".to_string(), "A2".into()]));
}

#[test]
fn a_number_no_library_has_is_typed_as_before() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_05, &c);
    let said = h.run("partpick", json!({"devices": ["K01"], "part": "NOBODY-1"})).unwrap_err();
    assert!(said.contains("No library") && said.contains("partset"), "{said}");
    h.run("partset", json!({"device": "K01", "manufacturer_part_no": "NOBODY-1"})).unwrap();
    assert_eq!(device(&mut h, k01).manufacturer_part_no(), Some("NOBODY-1"));
}

#[test]
fn what_does_not_fit_is_told_and_two_makers_of_one_number_are_asked_about() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_06, &c);
    let before = device(&mut h, k01).device_type;
    let said = h.run("partpick", json!({"devices": ["K01"], "part": "EX-B6"})).unwrap_err();
    assert!(said.contains("Example Works") && said.contains("Other Works"), "{said}");
    let told = h.run("partpick", json!({"devices": ["K01"], "part": "EX-B6", "manufacturer": "Other Works"})).unwrap();
    assert!(told["devices"][0]["not_taken"][0].as_str().unwrap().contains("its ratings are not taken"), "{told}");
    assert_eq!(device(&mut h, k01).device_type, before);
}

#[test]
fn a_chosen_accessory_comes_with_its_contacts() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_07, &c);
    h.run("partpick", json!({"devices": ["K01"], "part": "EX-K09", "accessories": ["EX-A2"]})).unwrap();
    let d = device(&mut h, k01);
    assert_eq!(d.accessories.len(), 2);
    assert!(d.part_contacts().unwrap().to_string().contains("53/54"), "{}", d.part_contacts().unwrap());
    let said = h.run("partpick", json!({"devices": ["K01"], "part": "EX-K09", "accessories": ["EX-B6"]})).unwrap_err();
    assert!(said.contains("EX-A2, EX-M2"), "{said}");
}

#[test]
fn a_part_places_its_symbol_and_is_taken_in_the_same_step() {
    let c = Computer::new();
    let (mut h, _) = project(0x52_08, &c);
    let (before, head) = (h.doc(), h.p(|p| p.ledger.head()));
    let placed = h.run("place", json!({"part": "EX-K09", "at": [150, 150]})).unwrap();
    assert_eq!(h.p(|p| p.ledger.head()), head + 1);
    let new: DeviceId = serde_json::from_value(placed["device"].clone()).unwrap();
    assert_eq!((device(&mut h, new).manufacturer_part_no(), labels(&mut h, new)), (Some("EX-K09"), vec!["A1+".to_string(), "A2-".into()]));
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn several_devices_take_one_part_and_keep_one_copy() {
    let c = Computer::new();
    let (mut h, k01) = project(0x52_09, &c);
    h.run("place", json!({"symbol": "coil", "at": [150, 150], "tag": "K02"})).unwrap();
    h.run("partpick", json!({"devices": ["K01", "K02"], "part": "EX-K09"})).unwrap();
    assert_eq!(kept(&mut h), 1);
    h.run("partset", json!({"device": "K02", "remove": true})).unwrap();
    assert_eq!(kept(&mut h), 1, "-K01 has it still");
    h.run("partset", json!({"device": k01, "remove": true})).unwrap();
    assert_eq!(kept(&mut h), 0);
}

#[test]
fn a_search_finds_the_number_first_and_a_part_shows_what_it_says() {
    let c = Computer::new();
    let (mut h, _) = project(0x52_0a, &c);
    let found = h.run("partfind", json!({"query": "ex-k09"})).unwrap();
    assert_eq!((&found["found"], &found["parts"][0]["part"]), (&json!(2), &json!("EX-K09")), "{found}");
    assert_eq!(h.run("partfind", json!({"kind": "protection", "manufacturer": "other works"})).unwrap()["found"], 1);
    let for_k01 = h.run("partfind", json!({"device": "K01"})).unwrap();
    assert_eq!(for_k01["found"], 2, "the contactors: {for_k01}");
    h.run("setprop", json!({"device": "K01", "key": "rating.ac3_current", "value": "12 A"})).unwrap();
    assert_eq!(h.run("partfind", json!({"device": "K01"})).unwrap()["parts"][0]["part"], "EX-K12");
    pick(&mut h, "EX-K12");
    h.run("setprop", json!({"device": "K01", "key": "rating.ac3_current", "value": null})).unwrap();
    assert_eq!(h.run("partfind", json!({"device": "K01"})).unwrap()["found"], 2, "what its part says keeps no other part away");
    let shown = h.run("partshow", json!({"part": "EX-K09"})).unwrap();
    assert_eq!((&shown["symbol"], &shown["comes_with"][0]["description"]), (&json!("coil"), &json!("Suppressor for EX-K09")));
    let shelf = h.p(|p| p.display.libraries.clone());
    shelf.offer(shelf.listed()[1].file.as_deref(), ecad_engine::libraries::Group::Parts, false, true).unwrap();
    assert!(shelf.find_parts(&PartQuery::default()).iter().all(|p| p.conductor.is_some()), "no part of a device is offered");
}

#[test]
fn the_parts_that_the_project_keeps_are_listed() {
    let c = Computer::new();
    let (mut h, _) = project(0x52_0b, &c);
    pick(&mut h, "EX-K09");
    let things = h.run("libraries", json!({})).unwrap()["things"].clone();
    let parts: Vec<&Value> = things.as_array().unwrap().iter().filter(|t| t["kind"] == "part").collect();
    assert_eq!(parts.len(), 1, "{things}");
    assert_eq!((&parts[0]["name"], &parts[0]["key"], &parts[0]["edited"]), (&json!("EX-K09"), &json!("EX-K09"), &json!(false)));
}
