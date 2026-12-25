//! The trees of locations and functions: what a valid tree is, the ops of one entry, and two branches that change
//! different entries.

use ecad_model::document::project::MAX_LEVELS;
use ecad_model::{Author, DesignationEntry, Document, Function, Ledger, ListCode, Location, LocationId, ModelError, Op, Project};

use crate::objects::power::three_way;

fn at(id: u128, parent: Option<u128>, code: &str) -> Location {
    Location { parent: parent.map(LocationId), ..Location::new(LocationId(id), ListCode::new(code).unwrap()) }
}

fn add(e: &Location) -> Op {
    Op::AddDesignation(DesignationEntry::Location(e.clone()))
}

fn modify(before: &Location, after: &Location) -> Op {
    Op::ModifyDesignation { before: DesignationEntry::Location(before.clone()), after: DesignationEntry::Location(after.clone()) }
}

#[test]
fn a_tree_that_cannot_be_is_refused_and_records_nothing() {
    let chain = |n: usize| (0..n).map(|i| at(i as u128 + 1, (i > 0).then_some(i as u128), "+L")).collect::<Vec<_>>();
    let cases: Vec<(&str, Vec<Location>, bool)> = vec![
        ("the same code under two parents", vec![at(1, None, "+R1"), at(2, None, "+R2"), at(3, Some(1), "+CP1"), at(4, Some(2), "+CP1")], true),
        ("as many levels as there may be", chain(MAX_LEVELS), true),
        ("a level too many", chain(MAX_LEVELS + 1), false),
        ("a code twice under one parent, whatever the case", vec![at(1, None, "+R1"), at(2, Some(1), "+CP1"), at(3, Some(1), "+cp1")], false),
        ("an id twice", vec![at(1, None, "+R1"), at(1, None, "+R2")], false),
        ("no sign", vec![at(1, None, "R1")], false),
        ("the other aspect's sign", vec![at(1, None, "=R1")], false),
        ("two levels in one code", vec![at(1, None, "+R1+CP1")], false),
        ("a sign alone", vec![at(1, None, "+")], false),
        ("a parent that is not there", vec![at(1, Some(9), "+R1")], false),
        ("inside itself", vec![at(1, Some(2), "+R1"), at(2, Some(1), "+CP1")], false),
    ];
    for (what, entries, good) in cases {
        let mut l = Ledger::new(1);
        let r = l.commit(Author::User, what, entries.iter().map(add).collect());
        assert_eq!(r.is_ok(), good, "{what}: {r:?}");
        if !good {
            assert_eq!(l.document(), &Document::default(), "{what}: nothing recorded");
        }
    }
}

#[test]
fn an_entry_s_ops_apply_undo_and_refuse_what_is_not_there() {
    let mut l = Ledger::new(2);
    let (r1, r2, cp1) = (at(1, None, "+R1"), at(2, None, "+R2"), at(3, Some(1), "+CP1"));
    l.commit(Author::User, "add", vec![add(&r1), add(&r2), add(&cp1)]).unwrap();
    assert_eq!(l.document().project().location_designation(cp1.id).as_deref(), Some("+R1+CP1"));
    let moved = Location { parent: Some(r2.id), ..cp1.clone() };
    l.commit(Author::User, "move", vec![modify(&cp1, &moved)]).unwrap();
    assert_eq!(l.document().project().location_designation(cp1.id).as_deref(), Some("+R2+CP1"));
    let now = l.document().clone();
    let refused = [
        ("not as recorded", modify(&cp1, &at(3, None, "+CP1"))),
        ("another entry's id", modify(&moved, &at(4, None, "+CP1"))),
        ("already there", add(&r1)),
        ("not there", Op::RemoveDesignation(DesignationEntry::Location(at(9, None, "+X")))),
        ("has an entry under it", Op::RemoveDesignation(DesignationEntry::Location(r2.clone()))),
        (
            "the other aspect",
            Op::RemoveDesignation(DesignationEntry::Function(Function::new(ecad_model::FunctionId(1), ListCode::new("+R1").unwrap()))),
        ),
    ];
    for (what, op) in refused {
        let e = l.commit(Author::User, what, vec![op]).unwrap_err();
        assert!(matches!(e, ModelError::Precondition(_) | ModelError::Invariant(_)), "{what}: {e:?}");
        assert_eq!(l.document(), &now, "{what}");
    }
    l.undo(Author::User).unwrap();
    assert_eq!(l.document().project().location_designation(cp1.id).as_deref(), Some("+R1+CP1"));
    l.undo(Author::User).unwrap();
    assert_eq!(*l.document().project(), Project::default());
    assert!(l.replay_matches().unwrap());
}

/// Two branches that rename different entries, one that also moves the entry the other renames: both are kept. The
/// same entry renamed on both is one conflict, by its code.
#[test]
fn branches_that_change_different_things_of_the_trees_merge() {
    let (r1, r2, cp1) = (at(1, None, "+R1"), at(2, None, "+R2"), at(3, Some(1), "+CP1"));
    let base = vec![add(&r1), add(&r2), add(&cp1)];
    let named = |e: &Location, code: &str| Location { code: ListCode::new(code).unwrap(), ..e.clone() };
    let moved = Location { parent: Some(r2.id), ..cp1.clone() };
    let (plan, mut t) = three_way(
        base.clone(),
        |_| vec![modify(&r1, &named(&r1, "+R9")), modify(&cp1, &named(&cp1, "+CP7"))],
        |_| vec![modify(&r2, &named(&r2, "+R8")), modify(&cp1, &moved)],
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    t.commit(Author::User, "merge", plan.ops.clone()).unwrap();
    assert_eq!(t.document().project().location_designation(cp1.id).as_deref(), Some("+R8+CP7"));
    assert_eq!(t.document().project().location_designation(r1.id).as_deref(), Some("+R9"));
    let (plan, _) = three_way(base, |_| vec![modify(&r1, &named(&r1, "+R5"))], |_| vec![modify(&r1, &named(&r1, "+R6"))]);
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    assert_eq!((plan.conflicts[0].target.as_str(), plan.conflicts[0].source.as_str()), ("\"+R5\"", "\"+R6\""));
}
