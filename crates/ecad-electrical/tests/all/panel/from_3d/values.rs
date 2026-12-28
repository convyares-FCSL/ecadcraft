//! Sizes, parts and what a run is made of: asked about while 3D's value differs from ECAD's and was not answered.

use ecad_model::objects::panel::{DeviceSize, Size2, Size3};

use super::*;

fn size(e: &Ecad, d: DeviceId) -> Option<DeviceSize> {
    e.doc().devices()[&d].datasheet.size
}

fn length(e: &Ecad, i: PanelItemId) -> f64 {
    ecad_electrical::panel::cut_length(&e.doc().panel_items()[&i].kind).unwrap()
}

#[test]
fn the_same_change_on_the_same_part_number_is_one_question() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    for d in [K01, K02, K03] {
        design.resize(d, [45.0, 98.0, 75.0]);
    }
    let f = design.send();
    let p = ecad.plan(&f);
    let q = asked(&p);
    assert_eq!(said(&q), ["Maker 3RT2016-1BB41, 3 devices: 45 \u{d7} 90 \u{2192} 45 \u{d7} 98"]);
    assert_eq!((q[0].of.len(), q[0].preset), (3, Answer::Ecad), "a typed size is kept unless the person says otherwise");
    let s = ecad.update(&f, &[(Thing::Device(K01), What::Size, Answer::In3d)]);
    for d in [K01, K02, K03] {
        assert_eq!(size(&ecad, d), Some(DeviceSize::new(45.0, 98.0, Some(75.0))));
        assert_eq!(ecad.place(d).unwrap().in_3d.unwrap().shape.unwrap().picture.fits, Size2::new(45.0, 98.0));
    }
    assert!(s.said.english().contains("devices changed"), "{}", s.said.english());
}

#[test]
fn a_size_that_was_answered_is_not_asked_again_until_3d_changes_it() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.resize(K01, [45.0, 98.0, 75.0]);
    ecad.update(&design.send(), &[]);
    assert_eq!(size(&ecad, K01), Some(DeviceSize::new(45.0, 90.0, Some(75.0))));
    assert_eq!(
        ecad.place(K01).unwrap().in_3d.unwrap().shape.unwrap().picture.fits,
        Size2::new(45.0, 90.0),
        "the picture belongs to the size that was kept"
    );
    design.import_again(ecad.doc());
    assert!(asked(&ecad.plan(&design.send())).is_empty());
    design.resize(K01, [45.0, 99.0, 75.0]);
    assert_eq!(said(&asked(&ecad.plan(&design.send()))), ["-K01: 45 \u{d7} 90 \u{2192} 45 \u{d7} 99"]);
}

/// ECAD still has what 3D last said, so only 3D changed it.
#[test]
fn a_size_that_only_3d_changed_is_preset_to_3ds() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.resize(K01, [45.0, 98.0, 75.0]);
    ecad.update(&design.send(), &[(Thing::Device(K01), What::Size, Answer::In3d)]);
    design.resize(K01, [45.0, 99.0, 75.0]);
    assert_eq!(asked(&ecad.plan(&design.send()))[0].preset, Answer::In3d);
}

/// The picture is of the device as it was; a size typed afterwards leaves it out of date until 3D sends another.
#[test]
fn a_size_typed_later_leaves_the_picture_with_the_size_it_was_made_for() {
    let (mut ecad, design) = linked();
    ecad.device(K01, |d| d.datasheet.size = Some(DeviceSize::new(54.0, 90.0, Some(75.0))));
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.place(K01).unwrap().in_3d.unwrap().shape.unwrap().picture.fits, Size2::new(45.0, 90.0));
}

/// A stand-in box stands where its device does and says nothing else of it: no size is asked for, and it has no picture.
#[test]
fn a_stand_in_gives_a_place_and_no_size() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.move_to(S01, 320.0, 500.0);
    let f = design.send();
    let p = ecad.plan(&f);
    assert!(p.questions.is_empty(), "{:?}", said(&asked(&p)));
    let s = ecad.update(&f, &[]);
    let place = ecad.place(S01).unwrap();
    assert_eq!((ecad.at(S01), size(&ecad, S01)), (Some([320.0, 500.0]), None));
    assert_eq!(place.in_3d.as_ref().unwrap().shape, None);
    assert!(ecad_electrical::panel::footprint_size(ecad.doc(), S01).placeholder, "drawn as any device with no size");
    let sheets = [f.enclosure.plate.view, f.enclosure.door.unwrap().view];
    let k01 = f.devices[&K01].stands.unwrap().shape.unwrap();
    assert!(s.views.keys().all(|v| sheets.contains(v) || *v == k01.view || Some(*v) == k01.from_left), "no view of the box is kept");

    // Moved in 3D again, it is compared with where 3D last had it, as any other device is.
    design.move_to(S01, 340.0, 500.0);
    let p = ecad.plan(&design.send());
    assert!(p.questions.is_empty() && p.changes.iter().any(|l| l.of == Thing::Device(S01)));
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.at(S01), Some([340.0, 500.0]));
}

/// ECAD's size stays while 3D still has the box it made without one, and what 3D had of an earlier model goes.
#[test]
fn a_stand_in_leaves_ecads_size_as_it_is() {
    let (mut ecad, mut design) = linked();
    ecad.device(S01, |d| d.datasheet.size = Some(DeviceSize::new(30.0, 30.0, Some(60.0))));
    for key in ["front", "size", "size_from", "drawn", "view"] {
        design.device(K01)[key] = Value::Null;
    }
    assert!(ecad.plan(&design.send()).questions.is_empty());
    ecad.update(&design.send(), &[]);
    assert_eq!(size(&ecad, S01), Some(DeviceSize::new(30.0, 30.0, Some(60.0))));
    assert_eq!(size(&ecad, K01), Some(DeviceSize::new(45.0, 90.0, Some(75.0))));
    assert_eq!(ecad.place(K01).unwrap().in_3d.unwrap().shape, None);
}

#[test]
fn a_device_with_no_size_gets_3ds_preset() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.resize_through(S01, [30.0, 30.0, 60.0], 12.0);
    let p = ecad.plan(&design.send());
    assert_eq!(
        said(&asked(&p)),
        ["-S01: no size \u{2192} 30 \u{d7} 30 \u{d7} 12, and 48 behind the door"],
        "its depth in two, what is before the door and what is behind"
    );
    assert!(p.questions.iter().all(|q| q.preset == Answer::In3d));
    ecad.update(&design.send(), &[]);
    assert_eq!(size(&ecad, S01), Some(DeviceSize::new(30.0, 30.0, Some(12.0))));
    assert_eq!(ecad.doc().devices()[&S01].datasheet.behind, Some(Mm(48.0)));
    design.import_again(ecad.doc());
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "the export adds the two up again");
}

#[test]
fn a_size_worked_out_in_3d_says_so() {
    let (ecad, mut design) = linked();
    design.resize(K01, [47.0, 90.0, 75.0]);
    design.device(K01)["size_from"] = json!("worked_out");
    assert_eq!(said(&asked(&ecad.plan(&design.send()))), ["-K01: 45 \u{d7} 90 \u{2192} 47 \u{d7} 90, worked out in 3D"]);
}

#[test]
fn a_strips_width_is_its_positions_and_a_difference_of_a_pitch_is_named() {
    let mut doc = project();
    doc.edit_parts(|p| {
        let d = p.devices.get_mut(&K03).unwrap();
        d.device_type = ecad_model::DeviceType::TerminalStrip(Default::default());
        d.datasheet.pitch = Some(Mm(5.2));
        d.datasheet.size = Some(DeviceSize::new(5.2, 45.0, Some(45.0)));
    });
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    design.resize(K03, [10.4, 50.0, 45.0]);
    let f = design.send();
    let p = ecad.plan(&f);
    assert_eq!(said(&asked(&p)), ["-K03: 5.2 \u{d7} 45 \u{2192} 5.2 \u{d7} 50"], "its height is a question, its width is not");
    assert_eq!(p.notes[0].said.english(), "-K03: 1 positions are 5.2 mm wide in ECAD, 10.4 mm in 3D");
    ecad.update(&f, &[(Thing::Device(K03), What::Size, Answer::In3d)]);
    assert_eq!(size(&ecad, K03), Some(DeviceSize::new(5.2, 50.0, Some(45.0))));
    assert_eq!(
        ecad.place(K03).unwrap().in_3d.unwrap().shape.unwrap().picture.fits,
        Size2::new(5.2, 45.0),
        "the size in the export the part was made from"
    );
}

/// End brackets stand beside the positions, so the strip in 3D is wider than ECAD's positions, and its typed size may be too. The picture is
/// still of this strip, which takes the room it has in 3D, until its positions are others.
#[test]
fn a_strip_with_end_brackets_keeps_its_picture_and_takes_the_room_it_has_in_3d() {
    use ecad_electrical::panel::{footprint_area, footprint_size, from_3d::picture_fits};
    let mut doc = project();
    doc.edit_parts(|p| {
        let d = p.devices.get_mut(&K03).unwrap();
        d.device_type = ecad_model::DeviceType::TerminalStrip(Default::default());
        d.datasheet.pitch = Some(Mm(5.2));
        d.datasheet.size = Some(DeviceSize::new(21.2, 45.0, Some(45.0)));
    });
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    design.resize(K03, [21.2, 45.0, 45.0]);
    ecad.update(&design.send(), &[]);
    let room = |e: &Ecad| footprint_area(e.doc(), &footprint_of(e.doc(), K03).unwrap());
    assert_eq!(picture_fits(ecad.doc(), &footprint_of(ecad.doc(), K03).unwrap()), Some(true));
    assert_eq!(footprint_size(ecad.doc(), K03).size, Size2::new(5.2, 45.0), "ECAD's own size is its positions");
    assert!((room(&ecad).width() - 21.2).abs() < 1e-9 && (room(&ecad).height() - 45.0).abs() < 1e-9, "{:?}", room(&ecad));

    ecad.hand_move(K03, 200.0);
    assert!((room(&ecad).width() - 21.2).abs() < 1e-9, "moved in ECAD it is the same strip");
    let rows = |e: &Ecad| ecad_electrical::panel::checks::checks(e.doc()).iter().map(|c| c.said.english()).collect::<Vec<_>>();
    let is_past_the_end = |e: &Ecad| rows(e).iter().any(|r| r == "Rail 1 on +CP1: 111 of 450 mm used");
    assert!(!is_past_the_end(&ecad), "{:?}", rows(&ecad));
    ecad.hand_move(K03, 480.0);
    assert!(is_past_the_end(&ecad), "its bracket is past the end of the rail at 490: {:?}", rows(&ecad));

    ecad.device(K03, |d| d.datasheet.pitch = Some(Mm(6.2)));
    assert_eq!(picture_fits(ecad.doc(), &footprint_of(ecad.doc(), K03).unwrap()), Some(false));
    assert!((room(&ecad).width() - 6.2).abs() < 1e-9, "a strip that changed is as wide as ECAD has it: {:?}", room(&ecad));
}

#[test]
fn an_accepted_length_is_the_runs() {
    let (mut ecad, mut design) = linked();
    design.run(RAIL)["length"] = json!(430.0);
    let f = design.send();
    let p = ecad.plan(&f);
    assert_eq!(said(&asked(&p)), ["rail 1: 450 mm \u{2192} 430 mm"]);
    assert_eq!(p.questions[0].preset, Answer::In3d, "a run is laid out in 3D");
    ecad.update(&f, &[]);
    assert_eq!(length(&ecad, RAIL), 430.0, "what the BOM adds up");
    // Changed in ECAD since: ECAD's is preset.
    ecad.item(RAIL, |i| {
        if let PanelItemKind::Rail { length, .. } = &mut i.kind {
            *length = Mm(440.0);
        }
    });
    assert!(asked(&ecad.plan(&design.send())).is_empty(), "3D says what it said");
    design.run(RAIL)["length"] = json!(420.0);
    assert_eq!(ecad.plan(&design.send()).questions[0].preset, Answer::Ecad);
}

#[test]
fn a_part_a_profile_a_section_and_a_type_are_asked() {
    let (mut ecad, mut design) = linked();
    ecad.device(K01, |d| d.main.as_mut().unwrap().supplier_part_no = Some("ORDER-1".parse().unwrap()));
    design.device(K01)["part"]["manufacturer_part_no"] = json!("CON-45-B");
    design.run(RAIL)["profile"] = json!("ts35x15");
    let duct = design.run(DUCT);
    (duct["width"], duct["type"]) = (json!(40.0), json!("closed"));
    duct["part"] = json!({"manufacturer": "Maker", "manufacturer_part_no": "TR-40-80"});
    let f = design.send();
    let p = ecad.plan(&f);
    assert_eq!(
        said(&asked(&p)),
        [
            "rail 1: TS35 \u{d7} 7.5 \u{2192} TS35 \u{d7} 15",
            "trunking 1: part no manufacturer part number \u{2192} TR-40-80",
            "trunking 1: 60 \u{d7} 80 \u{2192} 40 \u{d7} 80",
            "trunking 1: slotted \u{2192} closed",
            "-K01: part 3RT2016-1BB41 \u{2192} CON-45-B",
        ]
    );
    ecad.update(&f, &[(Thing::Device(K01), What::Part, Answer::In3d)]);
    let k = &ecad.doc().devices()[&K01];
    assert_eq!((k.manufacturer_part_no(), k.supplier_part_no()), (Some("CON-45-B"), None), "the old part's order number goes with it");
    let duct = &ecad.doc().panel_items()[&DUCT].kind;
    assert!(
        matches!(duct, PanelItemKind::Trunking { width: Mm(40.0), trunking_type: ecad_model::objects::panel::TrunkingType::Closed, part, .. }
            if part.manufacturer_part_no() == Some("TR-40-80")),
        "{duct:?}"
    );
    assert!(asked(&ecad.plan(&design.send())).is_empty());
}

/// A type of one's own given in ECAD stays while 3D says no other than before; another is asked about, one of one's own too.
#[test]
fn a_type_of_ones_own_outlives_an_update() {
    use ecad_model::objects::panel::TrunkingType;
    let (mut ecad, mut design) = linked();
    let own = TrunkingType::parse("custom:Halogen-free").unwrap();
    ecad.item(DUCT, |i| {
        if let PanelItemKind::Trunking { trunking_type, .. } = &mut i.kind {
            *trunking_type = own.clone();
        }
    });
    let of = |ecad: &Ecad| match &ecad.doc().panel_items()[&DUCT].kind {
        PanelItemKind::Trunking { trunking_type, .. } => trunking_type.clone(),
        other => panic!("{other:?}"),
    };
    let f = design.send();
    assert!(asked(&ecad.plan(&f)).is_empty(), "{:?}", said(&asked(&ecad.plan(&f))));
    ecad.update(&f, &[]);
    assert_eq!(of(&ecad), own);
    design.run(DUCT)["type"] = json!("tray");
    let f = design.send();
    assert_eq!(said(&asked(&ecad.plan(&f))), ["trunking 1: Halogen-free \u{2192} tray"]);
    assert_eq!(asked(&ecad.plan(&f))[0].preset, Answer::Ecad, "both changed it: ECAD's stays unless the person says otherwise");
    ecad.update(&f, &[(Thing::Item(DUCT), What::Style, Answer::In3d)]);
    assert_eq!(of(&ecad), TrunkingType::Tray);
    design.run(DUCT)["type"] = json!({"custom": "Halogen-free"});
    ecad.update(&design.send(), &[]);
    assert_eq!(of(&ecad), own);
}

#[test]
fn the_enclosures_sizes_are_asked_and_a_door_it_lacks_is_added() {
    let mut doc = project();
    doc.edit_parts(|p| p.enclosures.get_mut(&ENC).unwrap().door = None);
    let mut ecad = Ecad::new(doc);
    let mut design = Design::import(ecad.doc());
    design.0["enclosure"]["size"] = json!([600.0, 800.0, 300.0]);
    design.0["enclosure"]["plate"]["size"] = json!([540.0, 740.0]);
    design.0["enclosure"]["door"] = json!({"size": [598.0, 798.0], "view": ""});
    let f = design.send();
    let p = ecad.plan(&f);
    let words = said(&asked(&p));
    assert_eq!(
        words,
        ["the enclosure: 600 \u{d7} 800 \u{d7} 250 \u{2192} 600 \u{d7} 800 \u{d7} 300", "the plate: 530 \u{d7} 730 \u{2192} 540 \u{d7} 740"]
    );
    ecad.update(&f, &[(Thing::Enclosure, What::Size, Answer::In3d)]);
    let e = ecad.enclosure();
    assert_eq!((e.size, e.plate, e.door), (Size3::new(600.0, 800.0, 300.0), Size2::new(530.0, 730.0), Some(Size2::new(598.0, 798.0))));
}

#[test]
fn a_size_that_lacks_only_its_depth_gets_3ds_preset() {
    let mut ecad = Ecad::new(project());
    ecad.device(K01, |d| d.datasheet.size = Some(DeviceSize::new(45.0, 90.0, None)));
    let mut design = Design::import(ecad.doc());
    design.resize(K01, [45.0, 90.0, 75.0]);
    let p = ecad.plan(&design.send());
    assert_eq!((asked(&p).len(), asked(&p)[0].preset), (1, Answer::In3d));
    ecad.update(&design.send(), &[]);
    assert_eq!(size(&ecad, K01), Some(DeviceSize::new(45.0, 90.0, Some(75.0))));
}

/// The words Checks translates are the ones the debugger and a merge show in English.
#[test]
fn a_reason_reads_the_same_wherever_it_is_said() {
    use ecad_model::objects::panel::in_3d::WhyLeftOut;
    let reasons = [
        WhyLeftOut::NoDevice,
        WhyLeftOut::OffFace,
        WhyLeftOut::BehindDoor,
        WhyLeftOut::UsedTwice,
        WhyLeftOut::NotInProject,
        WhyLeftOut::OtherEnclosure,
        WhyLeftOut::TooHeavy,
        WhyLeftOut::UnknownProfile,
    ];
    for why in reasons {
        assert_eq!(ecad_electrical::panel::from_3d::reason(why).as_text(), Some(why.words().as_str()));
    }
}
