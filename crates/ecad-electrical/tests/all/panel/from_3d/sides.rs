//! The walls and the fitted plates: each of the twelve faces is taken from 3D as any other, a device that goes through its face has its
//! depth in two, and a fitted plate is compared, asked about and moved as a rail is, with what stands on it.

use ecad_model::Word;
use ecad_model::objects::panel::{DeviceSize, Face, Size2};

use super::*;

fn stand_on(ecad: &mut Ecad, d: DeviceId, face: Face) {
    let f = footprint_of(ecad.doc(), d).unwrap();
    let before = ecad.doc().representations()[&f.rep].clone();
    let place = PanelPlacement { face, rail: None, ..f.place };
    ecad.commit(vec![Op::ModifyRepresentation { id: f.rep, after: Representation { form: Form::Footprint(place), ..before.clone() }, before }]);
}

#[test]
fn a_device_moved_to_any_face_in_3d_is_on_it_in_ecad() {
    let (mut ecad, mut design) = linked();
    for face in Face::ALL.iter().rev() {
        design.device(S01)["placement"] = json!({"face": face.word(), "at": [100.0, 120.0], "turn": 0, "rail": null});
        let p = ecad.plan(&design.send());
        assert!(asked(&p).is_empty() && p.left_out.is_empty(), "{face:?}: {p:?}");
        ecad.update(&design.send(), &[]);
        assert_eq!((ecad.place(S01).unwrap().face, ecad.at(S01)), (*face, Some([100.0, 120.0])));
        design.import_again(ecad.doc());
        let p = ecad.plan(&design.send());
        assert!(asked(&p).is_empty() && p.changes.is_empty() && p.pictures.is_empty(), "{face:?}: {p:?}");
    }
}

/// Moved in ECAD to a wall after the export, it stays there while 3D has it where it was, and is asked about when 3D moved it too.
#[test]
fn what_ecad_put_on_a_wall_is_compared_as_on_any_face() {
    let (mut ecad, mut design) = linked();
    stand_on(&mut ecad, S01, Face::RightOutside);
    ecad.item(DUCT, |i| i.face = Face::LeftInside);
    assert!(asked(&ecad.plan(&design.send())).is_empty());
    ecad.update(&design.send(), &[]);
    assert_eq!((ecad.place(S01).unwrap().face, ecad.doc().panel_items()[&DUCT].face), (Face::RightOutside, Face::LeftInside));
    design.move_to(S01, 200.0, 300.0);
    design.run(DUCT)["from"] = json!([40.0, 650.0]);
    let p = ecad.plan(&design.send());
    assert_eq!(asked(&p).len(), 2, "{:?}", said(&asked(&p)));
}

/// An update ticks no view of a page by itself: Checks names what stands on a face no page shows.
#[test]
fn a_face_no_page_shows_is_named_by_the_checks_and_no_view_is_changed() {
    let (mut ecad, mut design) = linked();
    let pages = ecad.doc().pages().clone();
    design.device(S01)["placement"] = json!({"face": "left-outside", "at": [100.0, 120.0], "turn": 0, "rail": null});
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.doc().pages(), &pages);
    let checks = ecad_electrical::panel::checks::checks(ecad.doc());
    let named = checks.iter().find(|c| c.kind == ecad_electrical::checks::Kind::FaceNotShown).expect("the check");
    assert!(named.said.english().contains("the left side (outside)"), "{}", named.said.english());
}

/// A device in the door is as deep as the two parts of it, in the export and in 3D.
#[test]
fn a_through_devices_depth_is_compared_in_two() {
    let mut ecad = Ecad::new(project());
    ecad.device(S01, |d| (d.datasheet.size, d.datasheet.behind) = (Some(DeviceSize::new(30.0, 30.0, Some(12.0))), Some(Mm(48.0))));
    let mut design = Design::import(ecad.doc());
    assert_eq!(design.device(S01)["size"], json!([30.0, 30.0, 60.0]));
    ecad.update(&design.send(), &[]);
    let sheet = |e: &Ecad| {
        let d = &e.doc().devices()[&S01].datasheet;
        (d.size.and_then(|s| s.depth), d.behind)
    };
    assert_eq!(sheet(&ecad), (Some(Mm(12.0)), Some(Mm(48.0))));
    // Deeper behind only.
    design.resize_through(S01, [30.0, 30.0, 64.0], 12.0);
    let p = ecad.plan(&design.send());
    assert_eq!(said(&asked(&p)), ["-S01: 30 \u{d7} 30 \u{d7} 12, and 48 behind the door \u{2192} 30 \u{d7} 30 \u{d7} 12, and 52 behind the door"]);
    assert_eq!(p.questions[0].preset, Answer::In3d, "only 3D changed it");
    ecad.update(&design.send(), &[(Thing::Device(S01), What::Size, Answer::Ecad)]);
    assert_eq!(sheet(&ecad), (Some(Mm(12.0)), Some(Mm(48.0))));
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "answered once");
    // On the plate nothing of it is behind, and its depth there is the whole one.
    design.device(S01)["placement"] = json!({"face": "plate", "at": [300.0, 300.0], "turn": 0, "rail": null});
    design.device(S01)["front"] = json!(64.0);
    assert_eq!(said(&asked(&ecad.plan(&design.send()))), ["-S01: 30 \u{d7} 30 \u{d7} 12 \u{2192} 30 \u{d7} 30 \u{d7} 64"]);
}

/// A device with ECAD's size (own) and depth behind in the door, whose model there is 30 × 30 × 60 with 12 before the door.
fn through(own: Option<[f64; 3]>, behind: Option<f64>) -> (Ecad, Design) {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    ecad.device(S01, |d| {
        d.datasheet.size = own.map(|[w, h, deep]| DeviceSize::new(w, h, Some(deep)));
        d.datasheet.behind = behind.map(Mm);
    });
    design.resize_through(S01, [30.0, 30.0, 60.0], 12.0);
    (ecad, design)
}

/// A datasheet gives the whole depth, so ECAD's size may be that of the whole device with nothing said to be behind the door. What is preset
/// then splits it, and never counts what is behind twice.
#[test]
fn a_through_devices_presets_add_up_to_its_whole_depth() {
    let (mut ecad, design) = through(Some([30.0, 30.0, 60.0]), None);
    let p = ecad.plan(&design.send());
    assert_eq!(said(&asked(&p)), ["-S01: 30 \u{d7} 30 \u{d7} 60 \u{2192} 30 \u{d7} 30 \u{d7} 12, and 48 behind the door"]);
    assert_eq!(p.questions[0].preset, Answer::In3d);
    ecad.update(&design.send(), &[]);
    let sheet = &ecad.doc().devices()[&S01].datasheet;
    assert_eq!((sheet.size, sheet.behind), (Some(DeviceSize::new(30.0, 30.0, Some(12.0))), Some(Mm(48.0))));
}

/// Its size and its depth behind are kept or taken together, whatever is answered.
#[test]
fn a_through_devices_size_and_depth_behind_have_one_answer() {
    let cases = [
        // Another device by its depth, whole or in two: ECAD's stays, and a blank stays blank.
        (Some([30.0, 30.0, 80.0]), None, Answer::Ecad),
        (Some([30.0, 30.0, 20.0]), Some(48.0), Answer::Ecad),
        (Some([30.0, 30.0, 12.0]), Some(40.0), Answer::Ecad),
        // Nothing typed is other than in 3D: only the blank is filled.
        (Some([30.0, 30.0, 12.0]), None, Answer::In3d),
        (None, None, Answer::In3d),
    ];
    for (own, behind, preset) in cases {
        let (ecad, design) = through(own, behind);
        let p = ecad.plan(&design.send());
        assert_eq!(asked(&p).len(), 1, "{own:?} {behind:?}");
        assert_eq!(p.questions[0].preset, preset, "{own:?} {behind:?}");
        for answer in [Answer::Ecad, Answer::In3d] {
            let (mut ecad, design) = through(own, behind);
            let before = ecad.doc().devices()[&S01].datasheet.clone();
            ecad.update(&design.send(), &[(Thing::Device(S01), What::Size, answer)]);
            let sheet = &ecad.doc().devices()[&S01].datasheet;
            match answer {
                Answer::Ecad => assert_eq!(*sheet, before, "{own:?} {behind:?}"),
                Answer::In3d => assert_eq!((sheet.size.and_then(|s| s.depth), sheet.behind), (Some(Mm(12.0)), Some(Mm(48.0))), "{own:?} {behind:?}"),
            }
            assert!(asked(&ecad.plan(&design.send())).is_empty(), "answered once");
        }
    }
}

/// Moved in both programs, in the door in one and on the plate in the other: its size as in 3D is the whole device wherever it ends up.
#[test]
fn a_device_kept_on_another_face_than_in_3d_takes_its_whole_depth() {
    let on_plate = json!({"face": "plate", "at": [300.0, 300.0], "turn": 0, "rail": null});
    let in_door = json!({"face": "door-outside", "at": [300.0, 300.0], "turn": 0, "rail": null});
    let sheet = |e: &Ecad| {
        let d = &e.doc().devices()[&S01].datasheet;
        (d.size.and_then(|s| s.depth), d.behind)
    };
    // In ECAD in the door and in two. The same depth stays in two; another is not split, as 3D does not say where.
    for (deep, then) in [(60.0, (Some(Mm(12.0)), Some(Mm(48.0)))), (70.0, (Some(Mm(70.0)), None))] {
        let mut ecad = Ecad::new(project());
        ecad.device(S01, |d| (d.datasheet.size, d.datasheet.behind) = (Some(DeviceSize::new(30.0, 30.0, Some(12.0))), Some(Mm(48.0))));
        let mut design = Design::import(ecad.doc());
        ecad.update(&design.send(), &[]);
        let x = ecad.at(S01).unwrap()[0];
        ecad.hand_move(S01, x + 20.0);
        design.resize_through(S01, [30.0, 30.0, deep], deep);
        design.device(S01)["placement"] = on_plate.clone();
        let answers = [(Thing::Device(S01), What::Place, Answer::Ecad), (Thing::Device(S01), What::Size, Answer::In3d)];
        ecad.update(&design.send(), &answers);
        assert_eq!((ecad.place(S01).unwrap().face, sheet(&ecad)), (Face::DoorOutside, then), "{deep}");
        assert!(asked(&ecad.plan(&design.send())).iter().all(|q| q.id.what != What::Size), "answered once");
    }
    // In ECAD on the plate: all of it is in front.
    let mut ecad = Ecad::new(project());
    ecad.device(K01, |d| d.datasheet.mounting = None);
    let mut design = Design::import(ecad.doc());
    ecad.update(&design.send(), &[]);
    let x = ecad.at(K01).unwrap()[0];
    ecad.hand_move(K01, x + 20.0);
    design.resize_through(K01, [45.0, 90.0, 80.0], 30.0);
    design.device(K01)["placement"] = in_door;
    ecad.update(&design.send(), &[(Thing::Device(K01), What::Place, Answer::Ecad), (Thing::Device(K01), What::Size, Answer::In3d)]);
    let d = &ecad.doc().devices()[&K01].datasheet;
    assert_eq!((ecad.place(K01).unwrap().face, d.size.and_then(|s| s.depth), d.behind), (Face::Plate, Some(Mm(80.0)), None));
}

/// On the plate all of a device is in front, so what was behind the door does not stay to be counted again when it goes back there.
#[test]
fn a_device_moved_from_the_door_to_the_plate_has_no_depth_behind() {
    let mut ecad = Ecad::new(project());
    ecad.device(S01, |d| (d.datasheet.size, d.datasheet.behind) = (Some(DeviceSize::new(30.0, 30.0, Some(12.0))), Some(Mm(48.0))));
    let mut design = Design::import(ecad.doc());
    ecad.update(&design.send(), &[]);
    design.resize_through(S01, [30.0, 30.0, 60.0], 60.0);
    design.device(S01)["placement"] = json!({"face": "plate", "at": [300.0, 300.0], "turn": 0, "rail": null});
    ecad.update(&design.send(), &[]);
    let d = &ecad.doc().devices()[&S01].datasheet;
    assert_eq!((ecad.place(S01).unwrap().face, d.size.and_then(|s| s.depth), d.behind), (Face::Plate, Some(Mm(60.0)), None));
    assert!(ecad.plan(&design.send()).questions.is_empty());
}

#[test]
fn a_device_through_a_wall_says_the_wall() {
    let (ecad, mut design) = through(None, None);
    design.device(S01)["placement"] = json!({"face": "left-outside", "at": [100.0, 120.0], "turn": 0, "rail": null});
    assert_eq!(said(&asked(&ecad.plan(&design.send()))), ["-S01: no size \u{2192} 30 \u{d7} 30 \u{d7} 12, and 48 behind the wall"]);
}

#[test]
fn the_room_measured_in_3d_is_asked_about_and_kept() {
    let (mut ecad, mut design) = linked();
    design.0["enclosure"]["room"] = json!(180.0);
    let p = ecad.plan(&design.send());
    assert_eq!((said(&asked(&p)), p.questions[0].preset), (vec!["plate to door: not typed \u{2192} 180 mm".to_string()], Answer::In3d));
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.enclosure().room, Some(Mm(180.0)));
    assert_eq!(ecad.enclosure().in_3d.as_ref().unwrap().room, Some(Mm(180.0)));
    design.0["enclosure"]["room"] = json!(170.0);
    ecad.update(&design.send(), &[(Thing::Enclosure, What::Room, Answer::Ecad)]);
    assert_eq!(ecad.enclosure().room, Some(Mm(180.0)));
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "answered once");
    design.0["enclosure"]["room"] = Value::Null;
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "not measured says nothing");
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
    design.0["cut_outs"] = json!([{"id": exchange::item_text(HOLE), "enclosure": e, "face": "door-outside", "at": [250.0, 500.0], "shape": {"round": 22.5},
        "agreed": {"face": "door-outside", "at": [250.0, 500.0]}}]);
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

/// What 3D has of a fitted plate is compared, and the plate takes along what 3D does not have on it.
#[test]
fn a_fitted_plate_is_compared_and_takes_along_what_stands_on_it() {
    let (mut ecad, mut design) = on_plates();
    let s = ecad.update(&design.send(), &[]);
    assert!(s.said.english().is_empty() || !s.said.english().contains("moved"), "{}", s.said.english());
    design.import_again(ecad.doc());
    // Its hole is not in 3D, and -S01 stays where it is in 3D: over the plate still.
    design.0["cut_outs"] = json!([]);
    ecad.item(HOLE, |i| i.in_3d = None);
    design.plate(GLAND)["at"] = json!([320.0, 520.0]);
    let p = ecad.plan(&design.send());
    assert!(asked(&p).is_empty(), "{:?}", said(&asked(&p)));
    assert_eq!(
        p.changes.iter().map(|l| l.said.english()).collect::<Vec<_>>(),
        ["gland plate 2: moved from the door (outside), x 300, y 500 mm to the door (outside), x 320, y 520 mm"]
    );
    let s = ecad.update(&design.send(), &[]);
    assert_eq!(s.said.english(), "a fitted plate moved");
    let hole = |e: &Ecad| match e.doc().panel_items()[&HOLE] {
        PanelItem { face, kind: PanelItemKind::CutOut { at, .. }, .. } => (face, [at.x.0, at.y.0]),
        _ => panic!("a hole"),
    };
    assert_eq!((hole(&ecad), ecad.at(S01)), ((Face::DoorOutside, [270.0, 520.0]), Some([300.0, 500.0])));
    assert_eq!(&plates(&ecad)[..2], [Some(GLAND); 2]);
    // To another face: what 3D has stays behind and is let go, the hole goes along.
    design.import_again(ecad.doc());
    design.plate(GLAND)["face"] = json!("right-outside");
    design.plate(GLAND)["at"] = json!([125.0, 520.0]);
    ecad.update(&design.send(), &[]);
    assert_eq!((hole(&ecad), &plates(&ecad)[..2]), ((Face::RightOutside, [75.0, 520.0]), &[None, Some(GLAND)][..]));
}

#[test]
fn a_fitted_plates_size_and_part_are_asked_and_one_gone_from_3d_lets_go_of_what_is_on_it() {
    let (mut ecad, mut design) = on_plates();
    ecad.update(&design.send(), &[]);
    let plate = design.plate(GLAND);
    (plate["size"], plate["part"]["manufacturer_part_no"]) = (json!([210.0, 200.0]), json!("GP-210"));
    let p = ecad.plan(&design.send());
    assert_eq!(
        said(&asked(&p)),
        ["gland plate 2: 200 \u{d7} 200 \u{2192} 210 \u{d7} 200", "gland plate 2: part no manufacturer part number \u{2192} GP-210"]
    );
    ecad.update(&design.send(), &[(Thing::Item(GLAND), What::Size, Answer::In3d), (Thing::Item(GLAND), What::Part, Answer::In3d)]);
    let PanelItemKind::FittedPlate { size, part, .. } = &ecad.doc().panel_items()[&GLAND].kind else { panic!("a plate") };
    assert_eq!((*size, part.manufacturer_part_no()), (Size2::new(210.0, 200.0), Some("GP-210")));
    design.0["fitted_plates"].as_array_mut().unwrap().retain(|p| p["id"] != json!(exchange::item_text(GLAND)));
    let p = ecad.plan(&design.send());
    assert_eq!(said(&asked(&p)), ["gland plate 2: on the panel, and on none of its faces in 3D"]);
    ecad.update(&design.send(), &[(Thing::Item(GLAND), What::Removal, Answer::In3d)]);
    assert!(!ecad.doc().panel_items().contains_key(&GLAND));
    assert_eq!(&plates(&ecad)[..2], [None; 2]);
}

/// Taken off in ECAD and still in 3D, it comes back as what it was.
#[test]
fn a_fitted_plate_only_3d_has_is_added() {
    let (mut ecad, mut design) = on_plates();
    design.plate(GLAND)["use"] = json!("mounting");
    design.plate(GLAND)["id"] = json!(exchange::item_text(PanelItemId(0x72)));
    let s = ecad.update(&design.send(), &[]);
    assert!(s.said.english().contains("a fitted plate added"), "{}", s.said.english());
    let PanelItemKind::FittedPlate { usage, .. } = &ecad.doc().panel_items()[&PanelItemId(0x72)].kind else { panic!("a plate") };
    assert_eq!(usage.word(), "mounting");
}

/// A rail 3D puts on a wall takes its devices there with it, whether 3D has them or not.
#[test]
fn a_rail_moved_to_a_wall_takes_its_devices() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.remove(K03);
    design.run(RAIL)["face"] = json!("left-inside");
    for d in [K01, K02] {
        design.device(d)["placement"]["face"] = json!("left-inside");
    }
    ecad.update(&design.send(), &[]);
    for d in [K01, K02, K03] {
        let p = ecad.place(d).unwrap();
        assert_eq!((p.face, p.rail), (Face::LeftInside, Some(RAIL)), "{d:?}");
    }
}
