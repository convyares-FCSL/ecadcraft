//! The faces the files have no word for: the inside of the door and the walls. ECAD's `door-outside` is `door` in the files, what stands
//! on another face has no place there, and an update from 3D leaves it alone.

use ecad_electrical::panel::exchange::EnclosureFace;
use ecad_model::Word;
use ecad_model::objects::panel::Face;

use super::*;

fn stand_on(ecad: &mut Ecad, d: DeviceId, face: Face) {
    let f = footprint_of(ecad.doc(), d).unwrap();
    let before = ecad.doc().representations()[&f.rep].clone();
    let place = PanelPlacement { face, rail: None, ..f.place };
    ecad.commit(vec![Op::ModifyRepresentation { id: f.rep, after: Representation { form: Form::Footprint(place), ..before.clone() }, before }]);
}

fn exported(ecad: &Ecad) -> Value {
    serde_json::to_value(exchange::export(ecad.doc(), PROJECT, ENC).unwrap()).unwrap()
}

fn placement(file: &Value, d: DeviceId) -> Value {
    let id = exchange::device_text(d);
    file["devices"].as_array().unwrap().iter().find(|x| x["id"] == json!(id)).unwrap()["placement"].clone()
}

#[test]
fn the_outside_of_the_door_is_door_in_the_files_and_no_other_new_face_has_a_word() {
    for f in Face::ALL {
        let word = EnclosureFace::of(*f).map(|e| serde_json::to_value(e).unwrap());
        let want = match f {
            Face::Plate => Some(json!("plate")),
            Face::DoorOutside => Some(json!("door")),
            _ => None,
        };
        assert_eq!(word, want, "{f:?}");
    }
    let (ecad, _) = linked();
    assert_eq!(placement(&exported(&ecad), S01)["face"], json!("door"));
}

#[test]
fn a_device_on_a_wall_is_exported_with_no_place_and_counted() {
    let (mut ecad, _) = linked();
    assert_eq!(exchange::on_other_faces(ecad.doc(), ENC), (0, 0));
    stand_on(&mut ecad, S01, Face::RightOutside);
    ecad.item(DUCT, |i| i.face = Face::DoorInside);
    let file = exported(&ecad);
    assert_eq!(placement(&file, S01), Value::Null);
    assert!(file["runs"].as_array().unwrap().iter().all(|r| r["id"] != json!(exchange::item_text(DUCT))), "{file}");
    assert_eq!(exchange::on_other_faces(ecad.doc(), ENC), (1, 1));
}

/// 3D still has -S01 in the door, or no longer has it at all: ECAD's place on the wall stays, and nothing is asked.
#[test]
fn an_update_leaves_what_stands_on_a_wall_alone() {
    for removed in [false, true] {
        let (mut ecad, mut design) = linked();
        stand_on(&mut ecad, S01, Face::RightOutside);
        ecad.item(DUCT, |i| i.face = Face::LeftInside);
        if removed {
            design.remove(S01);
            design.remove_run(DUCT);
        } else {
            design.move_to(S01, 200.0, 300.0);
        }
        let before = (ecad.place(S01), ecad.doc().panel_items()[&DUCT].clone());
        let p = ecad.plan(&design.send());
        let named = |of: &Thing| matches!(of, Thing::Device(S01) | Thing::Item(DUCT));
        assert!(!p.changes.iter().any(|l| named(&l.of)) && !p.questions.iter().any(|q| named(&q.id.of)), "removed {removed}: {p:?}");
        ecad.update(&design.send(), &[]);
        assert_eq!((ecad.place(S01), ecad.doc().panel_items()[&DUCT].clone()), before, "removed {removed}");
    }
}

const GLAND: PanelItemId = PanelItemId(0x70);
const HOLE: PanelItemId = PanelItemId(0x90);

/// A fitted plate in the door, 200 × 200 round 300, 500, with -S01 and a cut-out on it, and one on the mounting plate under the trunking.
fn on_plates() -> (Ecad, Design) {
    let mut doc = project();
    doc.edit_parts(|p| {
        let duct = p.panel_items[&DUCT].clone();
        let plate = |face, x, y, w, h| {
            let (at, size) = (FacePt::new(x, y), ecad_model::objects::panel::Size2::new(w, h));
            PanelItem { face, kind: PanelItemKind::FittedPlate { usage: Default::default(), at, size, part: Default::default() }, ..duct.clone() }
        };
        p.panel_items.insert(GLAND, plate(Face::DoorOutside, 300.0, 500.0, 200.0, 200.0));
        p.panel_items.insert(PanelItemId(0x71), plate(Face::Plate, 265.0, 660.0, 500.0, 100.0));
        p.panel_items.get_mut(&DUCT).unwrap().plate = Some(PanelItemId(0x71));
        let shape = ecad_model::objects::panel::CutOutShape::Round { diameter: Mm(22.5) };
        let kind = PanelItemKind::CutOut { at: FacePt::new(250.0, 500.0), shape };
        p.panel_items.insert(HOLE, PanelItem { face: Face::DoorOutside, kind, plate: Some(GLAND), ..duct });
        let on = p.representations.values_mut().find(|r| r.subject == ecad_model::Subject::Device(S01)).unwrap();
        let Form::Footprint(place) = &mut on.form else { panic!("a footprint") };
        place.plate = Some(GLAND);
    });
    let ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    let e = design.0["enclosure"]["id"].clone();
    design.0["cut_outs"] = json!([{"id": exchange::item_text(HOLE), "enclosure": e, "face": "door", "at": [250.0, 500.0], "shape": {"round": 22.5},
        "agreed": {"face": "door", "at": [250.0, 500.0]}}]);
    (ecad, design)
}

fn plates(e: &Ecad) -> [Option<PanelItemId>; 3] {
    let item = |id| e.doc().panel_items()[&id].plate;
    [e.place(S01).unwrap().plate, item(HOLE), item(DUCT)]
}

/// What 3D moves stays on its fitted plate while its middle is over it, as when it is moved by hand.
#[test]
fn what_3d_moves_off_its_fitted_plate_is_on_it_no_more() {
    let all = [Some(GLAND), Some(GLAND), Some(PanelItemId(0x71))];
    for (by, want) in [(0.0, all), (40.0, all), (150.0, [None; 3])] {
        let (mut ecad, mut design) = on_plates();
        design.move_to(S01, 300.0, 500.0 - by);
        design.0["cut_outs"][0]["at"] = json!([250.0, 500.0 - by]);
        design.run(DUCT)["from"] = json!([40.0, 660.0 - by]);
        let s = ecad.update(&design.send(), &[]);
        assert_eq!(plates(&ecad), want, "by {by}: {}", s.said.english());
    }
    // To another face, and onto a rail.
    let (mut ecad, mut design) = on_plates();
    design.device(S01)["placement"] = json!({"face": "plate", "at": [300.0, 600.0], "turn": 0, "rail": exchange::item_text(RAIL)});
    design.0["cut_outs"][0]["face"] = json!("plate");
    ecad.update(&design.send(), &[]);
    assert_eq!((plates(&ecad)[..2].to_vec(), ecad.place(S01).unwrap().rail), (vec![None; 2], Some(RAIL)));
}
