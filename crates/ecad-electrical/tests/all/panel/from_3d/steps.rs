//! The one step: undone and done again, the same file twice, what an update records, and updates on two branches.

use ecad_model::merge::apply;
use ecad_model::merge::state::{Inputs, Scope};
use ecad_model::naming::tag::HighWater;

use super::*;

#[test]
fn undo_takes_back_the_whole_step_and_updating_again_does_the_same() {
    let (mut ecad, mut design) = linked();
    design.move_to(K03, 250.0, 596.5);
    design.resize(K01, [45.0, 98.0, 75.0]);
    design.run(RAIL)["length"] = json!(430.0);
    let f = design.send();
    let answers = [(Thing::Device(K01), What::Size, Answer::In3d)];
    let before = ecad.doc().clone();
    let plan = ecad.plan(&f);
    let first = ecad.update(&f, &answers);
    let after = ecad.doc().clone();
    ecad.0.undo(Author::User).unwrap();
    assert_eq!(ecad.doc().enclosures(), before.enclosures(), "with the drawing it took");
    assert_eq!((ecad.doc().representations(), ecad.doc().panel_items()), (before.representations(), before.panel_items()));
    assert_eq!(ecad.plan(&f), plan);
    let second = ecad.update(&f, &answers);
    assert_eq!(first, second);
    assert_eq!((ecad.doc().representations(), ecad.doc().devices()), (after.representations(), after.devices()));
}

#[test]
fn the_same_file_twice_changes_nothing() {
    let (mut ecad, mut design) = linked();
    design.move_to(K03, 250.0, 600.0);
    let f = design.send();
    ecad.update(&f, &[]);
    let p = ecad.plan(&f);
    assert!(p.again && p.is_nothing_new());
    let s = ecad.update(&f, &[]);
    assert!(s.ops.is_empty());
    assert_eq!(s.said.english(), "Nothing new from 3D");
    assert!(!s.views.is_empty(), "a picture the file lost is put back");
}

#[test]
fn the_same_file_twice_offers_the_places_ecad_kept() {
    let (mut ecad, mut design) = linked();
    ecad.hand_move(K03, 300.0);
    design.move_to(K03, 250.0, 600.0);
    let f = design.send();
    ecad.update(&f, &[]);
    let p = ecad.plan(&f);
    assert!(p.again && !p.is_nothing_new());
    assert_eq!((said(&asked(&p)).len(), p.questions[0].preset), (1, Answer::Ecad));
    assert!(ecad.update(&f, &[]).ops.is_empty());
    ecad.update(&f, &[(Thing::Device(K03), What::Place, Answer::In3d)]);
    assert_eq!(ecad.at(K03), Some([250.0, 600.0]));
    assert!(ecad.plan(&f).is_nothing_new());
}

#[test]
fn each_of_a_dozen_updates_records_one_device_and_the_enclosure() {
    let (mut ecad, mut design) = linked();
    let k03 = footprint_of(ecad.doc(), K03).unwrap().rep;
    for n in 1..=12 {
        design.move_to(K03, 200.0 + 10.0 * f64::from(n), 600.0);
        let s = ecad.update(&design.send(), &[]);
        assert!(
            matches!(s.ops[..], [Op::ModifyEnclosure { id: ENC, .. }, Op::ModifyRepresentation { id, .. }] if id == k03),
            "update {n}: {:?}",
            s.ops
        );
        if n % 3 == 0 {
            design.import_again(ecad.doc());
        }
    }
    assert_eq!(ecad.at(K03), Some([320.0, 600.0]));
}

/// Two branches of `base`, each with its own steps, merged: the document, and how many questions it asked.
fn merge(base: &Ecad, target: &mut Ecad, source: &Ecad, scope: &Scope) -> usize {
    let high = HighWater::default();
    let plan = apply::plan(
        &Inputs {
            ancestor: base.doc(),
            target: target.0.document(),
            source: source.doc(),
            scope,
            target_name: "main",
            source_name: "branch",
            keep_project_key: &|_| true,
            high: &high,
            edit_rule: &|_, _, v| Ok(v.to_string()),
            join: &|_, _, _| Err("no".into()),
        },
        &BTreeMap::new(),
    );
    if !plan.ops.is_empty() {
        target.commit(plan.ops);
    }
    plan.conflicts.len()
}

#[test]
fn the_same_drawing_taken_on_two_branches_merges_without_a_question() {
    // With no layout page, so each branch makes the page and the footprint for itself.
    let (mut base, mut design) = linked();
    base.take_off(K03);
    design.move_to(K03, 250.0, 600.0);
    let base = Ecad::new(base.doc().clone());
    let (mut a, mut b) = (Ecad::new(base.doc().clone()), Ecad::new(base.doc().clone()));
    let mut scope = Scope::default();
    for (e, seed) in [(&mut a, 1), (&mut b, 2)] {
        let s = step(e.doc(), &mut IdAllocator::seeded(seed), PROJECT, ENC, &design.send(), &Answers::new(), None).unwrap();
        scope.add_ops(&s.ops);
        e.commit(s.ops);
    }
    assert_eq!(merge(&base, &mut a, &b, &scope), 0);
    assert_eq!(a.at(K03), Some([250.0, 600.0]));
    assert!(a.plan(&design.send()).is_nothing_new());
}

#[test]
fn two_updated_branches_merge_and_the_next_comparison_still_works() {
    let (base, mut design) = linked();
    let base = Ecad::new(base.doc().clone());
    let (mut a, mut b) = (Ecad::new(base.doc().clone()), Ecad::new(base.doc().clone()));
    let mut scope = Scope::default();
    // One branch moves -K01 by hand; the other takes a drawing in which -K03 moved.
    a.hand_move(K01, 400.0);
    scope.add_ops(&a.0.undo_ops().unwrap());
    design.move_to(K03, 250.0, 600.0);
    scope.add_ops(&b.update(&design.send(), &[]).ops);
    assert_eq!(merge(&base, &mut a, &b, &scope), 0);
    assert_eq!((a.at(K01), a.at(K03)), (Some([400.0, 600.0]), Some([250.0, 600.0])));
    let p = a.plan(&design.send());
    assert!(p.again, "the merged panel took that drawing");
    design.move_to(K02, 330.0, 600.0);
    let p = a.plan(&design.send());
    assert!(asked(&p).is_empty(), "{:?}", said(&asked(&p)));
    assert_eq!((p.changes.len(), p.stays.len()), (1, 1), "-K02 moved in 3D, -K01 in ECAD");
}

#[test]
fn two_drawings_on_two_branches_are_asked_about() {
    let (base, mut design) = linked();
    let base = Ecad::new(base.doc().clone());
    let (mut a, mut b) = (Ecad::new(base.doc().clone()), Ecad::new(base.doc().clone()));
    let mut scope = Scope::default();
    for (e, x) in [(&mut a, 250.0), (&mut b, 280.0)] {
        design.move_to(K03, x, 600.0);
        scope.add_ops(&e.update(&design.send(), &[]).ops);
    }
    assert_eq!(merge(&base, &mut a, &b, &scope), 2, "the last update from 3D, and -K03");
}
