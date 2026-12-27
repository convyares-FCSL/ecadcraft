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
