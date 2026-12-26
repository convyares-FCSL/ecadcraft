//! `import` into the design that holds the panel already: what ECAD changed comes in, and nothing that is laid out moves.

use ecad_solidcraft_plugin::execute;
use serde_json::{Value, json};

use crate::common::{ENCLOSURE, door_device, example_value, plate_device, sealed};
use crate::entries::Stand;
use crate::send::Cabinet;

const SIZE: Option<[f64; 3]> = Some([40.0, 80.0, 60.0]);

/// The example's panel with these devices, and with no runs and no cut-outs.
fn panel(devices: Vec<Value>) -> Value {
    let mut v = example_value();
    (v["devices"], v["runs"], v["cut_outs"]) = (json!(devices), json!([]), json!([]));
    v
}

fn waiting(n: u32, size: Option<[f64; 3]>) -> Value {
    let mut d = plate_device(n, [0.0, 0.0], size, 0, false);
    d["placement"] = Value::Null;
    d
}

fn trunking(n: u32, from: [f64; 2], length: f64) -> Value {
    json!({
        "kind": "trunking", "id": format!("pni-{n:032x}"), "enclosure": ENCLOSURE, "face": "plate", "from": from, "length": length,
        "axis": "horizontal", "part": {"supplier_part_no": null, "manufacturer": null, "manufacturer_part_no": null},
        "width": 40.0, "depth": 60.0, "style": "slotted"
    })
}

fn rail(n: u32, face: &str, from: [f64; 2]) -> Value {
    json!({
        "kind": "rail", "id": format!("pni-{n:032x}"), "enclosure": ENCLOSURE, "face": face, "from": from, "length": 300.0,
        "axis": "horizontal", "part": {"supplier_part_no": null, "manufacturer": null, "manufacturer_part_no": null}, "profile": "ts35x7.5"
    })
}

fn hole(n: u32, at: [f64; 2]) -> Value {
    json!({"id": format!("pni-{n:032x}"), "enclosure": ENCLOSURE, "face": "plate", "at": at, "shape": {"round": 22.5}, "note": null})
}

fn kept<'a>(h: &'a Stand, list: &str, n: u32) -> &'a Value {
    let all = h.stored.as_ref().unwrap()["panel"][list].as_array().unwrap();
    all.iter().find(|d| d["id"].as_str().unwrap().ends_with(&format!("{n:032x}"))).unwrap()
}

fn property<'a>(h: &'a Stand, name: &str, key: &str) -> &'a Value {
    &h.components[h.at(name)].properties[key]
}

#[test]
fn a_panel_pulled_again_with_nothing_new_changes_nothing() {
    let mut h = Stand::default();
    let v = sealed(panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), waiting(2, None)]));
    h.import(&v);
    let (bodies, stored, calls) = (h.bodies.clone(), h.stored.clone(), h.calls.len());
    let r = h.import(&v);
    assert!(r["message"].as_str().unwrap().contains("nothing in 3D had to change"), "{}", r["message"]);
    assert_eq!((&h.bodies, &h.stored), (&bodies, &stored));
    let writes = ["component.create", "component.metadata.set", "solid.box", "timeline.edit", "storage.set"];
    assert!(h.calls[calls..].iter().all(|(c, _)| !writes.contains(&c.as_str())));
}

/// SolidCraft may write a whole number without its point; that is no other size and no other place.
#[test]
fn a_number_kept_without_its_point_is_the_same_number() {
    fn whole(v: &mut Value) {
        match v {
            Value::Number(n) if n.as_f64().is_some_and(|f| f.fract() == 0.0) => *v = json!(n.as_f64().unwrap() as i64),
            Value::Array(a) => a.iter_mut().for_each(whole),
            Value::Object(o) => o.values_mut().for_each(whole),
            _ => {}
        }
    }
    let mut h = Stand::default();
    let v = sealed(example_value());
    h.import(&v);
    whole(h.stored.as_mut().unwrap());
    assert!(h.stored.as_ref().unwrap()["panel"]["plate"][0].is_i64());
    let r = h.import(&v);
    assert!(r["message"].as_str().unwrap().contains("nothing in 3D had to change"), "{}", r["message"]);
}

#[test]
fn what_stands_in_3d_stays_and_a_new_device_goes_to_its_place() {
    let mut h = Stand::default();
    h.import(&sealed(panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)])));
    h.shift("-K1", [0.0, 0.0, 70.0]);
    let before = ["-K1", "-K2"].map(|n| h.corners(n));
    // ECAD has moved -K2 since, and has two more devices.
    let v = panel(vec![
        plate_device(1, [100.0, 300.0], SIZE, 0, false),
        plate_device(2, [260.0, 300.0], SIZE, 0, false),
        plate_device(3, [300.0, 500.0], SIZE, 90, false),
        waiting(4, SIZE),
    ]);
    let r = h.import(&sealed(v));
    assert_eq!(["-K1", "-K2"].map(|n| h.corners(n)), before);
    assert_eq!(h.corners("-K3"), ([260.0, -60.0, 480.0], [340.0, 0.0, 520.0]));
    assert_eq!((&r["new"], &r["not_in_panel"], &r["elsewhere_in_ecad"]), (&json!(["-K3", "-K4"]), &json!(["-K4"]), &json!(["-K2"])));
    // Beside everything there is, not through it.
    let right = before.iter().map(|c| c.1[0]).fold(0.0, f64::max);
    assert!(h.corners("-K4").0[0] > right);
    // What the two last agreed on holds while ECAD has taken nothing since.
    assert_eq!(kept(&h, "devices", 1)["agreed"]["at"], json!([100.0, 300.0]));
    assert_eq!(kept(&h, "devices", 2)["agreed"]["at"], json!([200.0, 300.0]));
    assert_eq!(kept(&h, "devices", 3)["agreed"]["at"], json!([300.0, 500.0]));
}

/// An update in ECAD between two pulls is itself the last agreement, and ECAD holds it: an older one must not be told.
#[test]
fn an_older_agreement_is_dropped_once_ecad_has_taken_a_drawing() {
    let mut h = Stand::default();
    let mut v = panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)]);
    h.import(&sealed(v.clone()));
    h.shift("-K1", [0.0, 0.0, 70.0]);
    h.shift("-K2", [0.0, 0.0, 70.0]);
    v["drawing_taken"] = json!("ab".repeat(32));
    v["devices"][0]["placement"]["at"] = json!([100.0, 370.0]);
    h.import(&sealed(v));
    assert_eq!(kept(&h, "devices", 1)["agreed"], json!({"face": "plate", "at": [100.0, 370.0], "turn": 0}), "3D stands where ECAD has it");
    assert_eq!(kept(&h, "devices", 2)["agreed"], Value::Null, "3D kept its own");
}

#[test]
fn a_retagged_device_is_the_same_part_under_its_new_tag() {
    let mut c = Cabinet::of(sealed(panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)])));
    // -K1 has a model beside the import's box.
    let block = c.stand.corners("-K1");
    c.stand.insert_model("-K1", "Contactor", (block.0, [block.1[0], block.1[1], block.1[2] + 10.0]));
    let mut v = panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)]);
    (v["devices"][0]["tag"], v["devices"][1]["tag"]) = (json!("-K2"), json!("-K1"));
    let r: Value = serde_json::from_str(&execute(&mut c, "import", &json!({"exchange": sealed(v)}).to_string()).unwrap()).unwrap();
    assert_eq!(r["retagged"], json!(["-K1 is -K2", "-K2 is -K1"]));
    assert!(r["new"].as_array().unwrap().is_empty() && r["gone_from_ecad"].as_array().unwrap().is_empty());
    let first = &c.stand.components[c.stand.at("-K2")];
    assert!(first.properties["ecad.device"].as_str().unwrap().ends_with('1'));
    // The box is still told from the model: the size sent is the model's.
    c.send();
    let sent = c.file();
    let one = sent["devices"].as_array().unwrap().iter().find(|d| d["tag"] == "-K2").unwrap();
    assert_eq!(one["size"], json!([40.0, 90.0, 60.0]));
}

/// A name the person gave a part is theirs.
#[test]
fn a_component_renamed_in_3d_keeps_its_name() {
    let mut h = Stand::default();
    let mut v = panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false)]);
    h.import(&sealed(v.clone()));
    let at = h.at("-K1");
    h.components[at].name = "Main contactor".into();
    v["devices"][0]["tag"] = json!("-K7");
    assert_eq!(h.import(&sealed(v))["retagged"], json!(["-K1 is -K7"]));
    assert_eq!(h.components[at].name, "Main contactor");
}

#[test]
fn a_box_takes_ecads_new_size_about_its_middle_and_a_model_keeps_its_own() {
    let mut h = Stand::default();
    let devices = |size| {
        panel(vec![
            plate_device(1, [100.0, 300.0], size, 0, false),
            plate_device(2, [200.0, 300.0], size, 0, false),
            door_device(3, [300.0, 500.0], size),
            plate_device(4, [300.0, 300.0], None, 0, false),
        ])
    };
    h.import(&sealed(devices(SIZE)));
    h.shift("-K1", [10.0, 0.0, 20.0]);
    let block = h.corners("-K2");
    h.delete_bodies("-K2");
    h.insert_model("-K2", "Model", block);
    let door = h.corners("-K3");
    let mut v = devices(Some([60.0, 100.0, 80.0]));
    v["devices"][3]["size"] = json!([20.0, 40.0, 30.0]);
    let r = h.import(&sealed(v));
    assert_eq!(h.corners("-K1"), ([80.0, -80.0, 270.0], [140.0, 0.0, 370.0]));
    assert_eq!(h.corners("Model"), block);
    let now = h.corners("-K3");
    assert_eq!((now.0[1], now.1[1]), (door.0[1], door.0[1] + 80.0), "a door device keeps its face on the door");
    assert_eq!((&r["resized"], &r["size_kept"]), (&json!(["-K1", "-K3", "-K4"]), &json!(["-K2"])));
    assert_eq!(h.corners("-K4"), ([290.0, -30.0, 280.0], [310.0, 0.0, 320.0]));
    assert_eq!(property(&h, "-K4", "ecad.placeholder"), &Value::Null);
}

#[test]
fn a_box_still_waiting_goes_to_the_place_ecad_gave_it_and_one_the_person_moved_does_not() {
    let mut h = Stand::default();
    h.import(&sealed(panel(vec![waiting(1, SIZE), waiting(2, SIZE)])));
    h.shift("-K2", [-400.0, 0.0, 100.0]);
    let two = h.corners("-K2");
    let r = h.import(&sealed(panel(vec![plate_device(1, [100.0, 300.0], SIZE, 90, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)])));
    assert_eq!(h.corners("-K1"), ([60.0, -60.0, 280.0], [140.0, 0.0, 320.0]));
    assert_eq!((property(&h, "-K1", "ecad.turn"), property(&h, "-K1", "ecad.face")), (&json!("90"), &json!("plate")));
    assert_eq!(h.corners("-K2"), two);
    assert_eq!((&r["placed_now"], &r["elsewhere_in_ecad"]), (&json!(["-K1"]), &json!(["-K2"])));
}

#[test]
fn what_was_deleted_on_either_side_is_named_and_left() {
    let mut h = Stand::default();
    let all = vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)];
    h.import(&sealed(panel(all.clone())));
    h.delete_component("-K1");
    let r = h.import(&sealed(panel(all[..1].to_vec())));
    assert_eq!((&r["missing_in_3d"], &r["gone_from_ecad"], &r["new"]), (&json!(["-K1"]), &json!(["-K2"]), &json!([])));
    assert!(h.components.iter().any(|c| c.name == "-K2") && h.components.iter().all(|c| c.name != "-K1"));
}

#[test]
fn a_part_number_follows_ecad_unless_it_was_given_another_in_3d() {
    let mut h = Stand::default();
    let numbered = |number: &str| {
        let mut v = panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false), plate_device(2, [200.0, 300.0], SIZE, 0, false)]);
        v["devices"].as_array_mut().unwrap().iter_mut().for_each(|d| d["part"]["manufacturer_part_no"] = json!(number));
        sealed(v)
    };
    h.import(&numbered("CON-A"));
    let two = h.at("-K2");
    h.components[two].manufacturer_part_no = json!("CON-C");
    assert_eq!(h.import(&numbered("CON-B"))["renumbered"], json!(["-K1"]));
    assert_eq!((&h.components[h.at("-K1")].manufacturer_part_no, &h.components[two].manufacturer_part_no), (&json!("CON-B"), &json!("CON-C")));
}

#[test]
fn runs_and_cut_outs_come_in_once_and_a_run_grows_from_its_beginning() {
    let mut h = Stand::default();
    let mut v = panel(vec![]);
    (v["runs"], v["cut_outs"]) = (json!([trunking(0x70, [40.0, 700.0], 300.0)]), json!([hole(0x80, [50.0, 50.0])]));
    h.import(&sealed(v.clone()));
    let was = h.corners("Trunking 1");
    v["runs"] = json!([trunking(0x70, [40.0, 700.0], 400.0), trunking(0x71, [40.0, 500.0], 300.0)]);
    v["cut_outs"] = json!([hole(0x80, [60.0, 50.0]), hole(0x81, [90.0, 50.0])]);
    let cuts = |h: &Stand| h.calls.iter().filter(|(c, a)| c == "solid.cylinder" && a["operation"] == "cut").count();
    let before = cuts(&h);
    let r = h.import(&sealed(v.clone()));
    let now = h.corners("Trunking 1");
    assert_eq!((now.0, now.1[0] - now.0[0], now.1[2]), (was.0, 400.0, was.1[2]));
    assert_eq!(r["new"], json!(["Trunking 2", "a cut-out in the plate"]));
    assert_eq!(cuts(&h), before + 1);
    assert!(r["message"].as_str().unwrap().contains("1 cut-out changed in ECADCraft"), "{}", r["message"]);
    // The moved cut-out is still looked for where its hole is.
    assert_eq!(kept(&h, "cut_outs", 0x80)["made"]["at"], json!([50.0, 50.0]));
    let made = h.components.len();
    let again = h.import(&sealed(v));
    assert_eq!((h.components.len(), &again["new"], cuts(&h)), (made, &json!([]), before + 1));
}

/// A part linked by hand is turned as ECAD had its device then, whatever ECAD has turned it to since.
#[test]
fn a_part_linked_by_hand_keeps_its_turn_when_ecad_turns_the_device() {
    let mut c = Cabinet::of(sealed(panel(vec![plate_device(1, [100.0, 300.0], SIZE, 0, false)])));
    let block = c.stand.corners("-K1");
    c.stand.delete_component("-K1");
    c.stand.active = 0;
    c.stand.insert_at_top("Contactor", block);
    let id = c.stand.components[c.stand.at("Contactor")].id;
    execute(&mut c, "assign", &json!({"device": "-K1", "component": id}).to_string()).unwrap();
    let v = panel(vec![plate_device(1, [100.0, 300.0], SIZE, 90, false)]);
    execute(&mut c, "import", &json!({"exchange": sealed(v)}).to_string()).unwrap();
    c.send();
    assert_eq!(c.file()["devices"][0]["placement"]["turn"], json!(0));
}

/// ECAD numbers its rails and its trunking apart, over the plate and then the door, from the top: 3D calls them the same.
#[test]
fn rails_and_trunking_have_ecads_numbers_and_take_its_new_ones() {
    let mut h = Stand::default();
    let mut v = panel(vec![]);
    v["runs"] = json!([trunking(0x70, [40.0, 700.0], 300.0), rail(0x71, "plate", [40.0, 600.0]), trunking(0x72, [40.0, 500.0], 300.0)]);
    v["runs"].as_array_mut().unwrap().extend([rail(0x73, "plate", [40.0, 400.0]), rail(0x74, "door", [40.0, 300.0])]);
    h.import(&sealed(v.clone()));
    let named = |h: &Stand| {
        let mut all: Vec<String> =
            h.components.iter().map(|c| c.name.clone()).filter(|n| n.starts_with("Rail ") || n.starts_with("Trunking ")).collect();
        all.sort();
        all
    };
    assert_eq!(named(&h), ["Rail 1", "Rail 2", "Rail 3", "Trunking 1", "Trunking 2"]);
    let (first, second) = (h.at("Rail 1"), h.at("Rail 2"));
    h.components[second].name = "Fan rail".into();

    // A new one on top, and the door's: ECAD's first is its second now. One with a name of a person's own keeps it.
    v["runs"].as_array_mut().unwrap().insert(0, rail(0x75, "plate", [40.0, 720.0]));
    let r = h.import(&sealed(v.clone()));
    assert_eq!(named(&h), ["Rail 1", "Rail 2", "Rail 4", "Trunking 1", "Trunking 2"]);
    assert_eq!((h.components[first].name.as_str(), h.components[second].name.as_str()), ("Rail 2", "Fan rail"));
    assert_eq!(r["new"], json!(["Rail 1"]));
    assert_eq!(r["runs_numbered"], json!(["Rail 1 is Rail 2", "Rail 3 is Rail 4"]));
    assert!(r["message"].as_str().unwrap().contains("is laid out: Rail 1 is Rail 2 now; Rail 3 is Rail 4 now; Rail 1 is new"), "{}", r["message"]);
    // Its box has the new name too, by which it is told from a model.
    assert!(h.components[first].bodies[0].starts_with("Rail 2"), "{:?}", h.components[first].bodies);
    // The name SolidCraft gives a copy is not a person's either.
    h.components[second].name = "Rail 2 (2)".into();
    assert_eq!(h.import(&sealed(v.clone()))["runs_numbered"], json!(["Rail 2 (2) is Rail 3"]));
    let again = h.import(&sealed(v));
    assert_eq!((&again["runs_numbered"], &again["new"]), (&json!([]), &json!([])));
}
