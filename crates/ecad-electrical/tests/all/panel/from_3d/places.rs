//! A place compared three ways: ECAD now, 3D now, and where the two last agreed.

use ecad_electrical::panel::from_3d::Group;

use super::*;

#[test]
fn changed_on_neither_side_changes_nothing() {
    let (mut ecad, design) = linked();
    let before = ecad.doc().clone();
    let p = ecad.plan(&design.send());
    assert!(p.changes.is_empty() && p.questions.is_empty() && p.stays.is_empty(), "{p:?}");
    // The design imported the export of the first update, so its file is a new one; only the enclosure records it.
    let s = ecad.update(&design.send(), &[]);
    assert!(matches!(s.ops[..], [Op::ModifyEnclosure { .. }]), "{:?}", s.ops);
    assert_eq!(s.said.english(), "Nothing on the panel changed");
    assert_eq!(ecad.doc().representations(), before.representations());
}

#[test]
fn changed_in_3d_only_is_taken() {
    let (mut ecad, mut design) = linked();
    design.move_to(K03, 250.0, 596.5);
    let f = design.send();
    let p = ecad.plan(&f);
    assert!(p.questions.is_empty());
    assert_eq!(p.changes[0].said.english(), "-K03: moved from rail 1, x 152.5, y 600 mm to rail 1, x 250, y 596.5 mm");
    let s = ecad.update(&f, &[]);
    assert_eq!((ecad.at(K03), s.said.english().as_str()), (Some([250.0, 596.5]), "-K03 moved"));
    assert_eq!(ecad.place(K03).unwrap().rail, Some(RAIL), "off the rail's centre line, and on the rail");
}

#[test]
fn changed_in_ecad_only_stays_and_is_named() {
    let (mut ecad, mut design) = linked();
    ecad.hand_move(K03, 300.0);
    // With an export that has the hand move, which the design does not follow, and with none.
    for again in [false, true] {
        if again {
            design.import_again(ecad.doc());
        }
        let f = design.send();
        let p = ecad.plan(&f);
        assert!(p.questions.is_empty() && p.changes.is_empty(), "{p:?}");
        assert_eq!(p.stays[0].said.english(), "-K03 stays at rail 1, x 300, y 600 mm; in 3D rail 1, x 152.5, y 600 mm");
        let s = ecad.update(&f, &[]);
        assert_eq!((ecad.at(K03), s.said.english().as_str()), (Some([300.0, 600.0]), "-K03 left where ECAD has it"));
    }
}

#[test]
fn changed_on_both_sides_is_asked() {
    let (mut ecad, mut design) = linked();
    ecad.hand_move(K03, 300.0);
    design.move_to(K03, 250.0, 600.0);
    let f = design.send();
    let p = ecad.plan(&f);
    let q = &p.questions[0];
    assert_eq!((q.group, q.preset, p.questions.len()), (Group::BothSides, Answer::Ecad, 1));
    assert_eq!(q.said.english(), "-K03: in ECAD rail 1, x 300, y 600 mm; in 3D rail 1, x 250, y 600 mm");
    let mut other = Ecad::new(ecad.doc().clone());
    ecad.update(&f, &[]);
    assert_eq!(ecad.at(K03), Some([300.0, 600.0]));
    other.update(&f, &[(Thing::Device(K03), What::Place, Answer::In3d)]);
    assert_eq!(other.at(K03), Some([250.0, 600.0]));
}

#[test]
fn changed_on_both_sides_to_the_same_place_is_not_asked() {
    let (mut ecad, mut design) = linked();
    ecad.hand_move(K03, 300.0);
    design.move_to(K03, 300.4, 600.0);
    let p = ecad.plan(&design.send());
    assert!(p.questions.is_empty() && p.changes.is_empty() && p.stays.is_empty(), "{p:?}");
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.at(K03), Some([300.0, 600.0]), "within half a millimetre ECAD's own number stays");
}

/// An import does not move what is laid out in 3D. That ECAD exported its place does not mean the design took it.
#[test]
fn a_place_ecad_merely_exported_is_no_agreement() {
    let (mut ecad, mut design) = linked();
    design.move_to(K03, 250.0, 600.0);
    ecad.update(&design.send(), &[]);
    ecad.hand_move(K03, 300.0);
    design.import_again(ecad.doc());
    assert!(design.device(K03)["agreed"].is_null());
    ecad.update(&design.send(), &[]);
    assert_eq!(ecad.at(K03), Some([300.0, 600.0]), "3D's old place does not undo ECAD's move");
}

/// The `agreed` of a design that has not imported since the last update is of an older time.
#[test]
fn what_an_older_export_agreed_does_not_count() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.move_to(K03, 250.0, 600.0);
    ecad.update(&design.send(), &[]);
    ecad.hand_move(K03, 152.5);
    // The file still says that both had 152.5 once; ECAD went back there after 3D's 250.
    assert!(!design.device(K03)["agreed"].is_null());
    let p = ecad.plan(&design.send());
    assert!(p.changes.is_empty(), "{p:?}");
}

#[test]
fn two_different_places_with_no_agreement_are_asked() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    design.move_to(K03, 250.0, 600.0);
    design.device(K03)["agreed"] = Value::Null;
    let p = ecad.plan(&design.send());
    assert_eq!(said(&asked(&p)), ["-K03: in ECAD rail 1, x 152.5, y 600 mm; in 3D rail 1, x 250, y 600 mm"]);
    ecad.update(&design.send(), &[]);
    assert!(
        asked(&ecad.plan(&{
            design.import_again(ecad.doc());
            design.send()
        }))
        .is_empty(),
        "an answer is not asked for again"
    );
}

#[test]
fn a_rail_and_a_cut_out_are_compared_the_same_way() {
    let (mut ecad, mut design) = linked();
    design.0["cut_outs"] = json!([{"id": exchange::item_text(PanelItemId(0x90)), "enclosure": design.0["enclosure"]["id"], "face": "door",
        "at": [100.0, 700.0], "shape": {"round": 22.5}, "agreed": null}]);
    design.run(DUCT)["from"] = json!([40.0, 700.0]);
    let s = ecad.update(&design.send(), &[]);
    assert_eq!(s.said.english(), "a cut-out added, a trunking run moved");
    let hole = |e: &Ecad| match e.doc().panel_items()[&PanelItemId(0x90)].kind {
        PanelItemKind::CutOut { at, .. } => at.x.0,
        _ => panic!("a cut-out"),
    };
    design.0["cut_outs"][0]["at"] = json!([120.0, 700.0]);
    ecad.item(DUCT, |i| {
        if let PanelItemKind::Trunking { from, .. } = &mut i.kind {
            from.y = Mm(720.0);
        }
    });
    let s = ecad.update(&design.send(), &[]);
    assert_eq!((hole(&ecad), s.said.english().as_str()), (120.0, "a cut-out moved, a trunking run left where ECAD has it"));
}
