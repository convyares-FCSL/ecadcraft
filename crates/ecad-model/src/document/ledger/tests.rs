#![allow(clippy::unwrap_used)]

use crate::Document;
use crate::document::op::Op;
use crate::error::ModelError;

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::journal::hooks;
use super::*;
use crate::naming::id::{CableId, ConductorId, ConnectionPointId, DeviceId, LayerId, NetId, PageId, WireId};
use crate::{Cable, ConnectionPoint, Core, Device, End, Layer, Page, Wire};

fn json(doc: &Document) -> String {
    serde_json::to_string(doc).unwrap()
}

/// A ledger with a component, three terminals, a wire from the first to the third and a cable
/// holding it.
fn ledger() -> Ledger {
    let mut l = Ledger::new(3);
    let (c, w) = (DeviceId(3), WireId(6));
    l.commit(
        Author::User,
        "setup",
        vec![
            Op::AddPage { id: PageId(1), page: Page::titled("1").unwrap(), index: 0 },
            Op::AddLayer { id: LayerId(2), layer: Layer { name: "0".parse().unwrap() } },
            Op::CreateDevice { id: c, device: Device::default() },
            Op::AddConnectionPoint {
                id: ConnectionPointId(4),
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            },
            Op::AddConnectionPoint {
                id: ConnectionPointId(5),
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            },
            Op::AddConnectionPoint {
                id: ConnectionPointId(10),
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            },
            Op::CreateWire { id: w, wire: Wire::new(NetId(14), ConductorId(15), ConnectionPointId(4), ConnectionPointId(10)) },
            Op::CreateCable { id: CableId(7), cable: Cable { cores: vec![Core::on_wire(w, None)], ..Cable::default() } },
        ],
    )
    .unwrap();
    l
}

#[test]
fn a_shared_document_is_not_copied_until_an_edit_and_stays_as_it_was() {
    let mut l = ledger();
    let (held, was) = (l.shared(), json(l.document()));
    assert!(std::ptr::eq(&raw const *held, l.document()), "handed over, not copied");
    l.commit(Author::User, "edit", three_ops()).unwrap();
    assert_eq!(json(&held), was, "what was handed over does not follow the edit");
    assert_ne!(json(l.document()), was);
    drop(held);
    let before: *const Document = l.document();
    l.undo(Author::User).unwrap();
    assert!(std::ptr::eq(before, l.document()), "nobody holds it: an edit copies nothing");
}

/// A valid three-op transaction touching indexes.
fn three_ops() -> Vec<Op> {
    vec![
        Op::CreateWire { id: WireId(11), wire: Wire::new(NetId(12), ConductorId(13), ConnectionPointId(4), ConnectionPointId(5)) },
        Op::ModifyCable {
            id: CableId(7),
            before: Cable { cores: vec![Core::on_wire(WireId(6), None)], ..Cable::default() },
            after: Cable::default(),
        },
        Op::AddPage { id: PageId(8), page: Page::titled("2").unwrap(), index: 1 },
    ]
}

fn assert_unchanged(l: &Ledger, doc: &str, head: u64) {
    assert_eq!(json(l.document()), doc);
    l.document().check_index().unwrap();
    assert_eq!(l.head(), head);
    assert_eq!(l.state_at(head).unwrap(), *l.document());
    assert_eq!(l.document().ends_at(ConnectionPointId(4)), vec![(WireId(6), End::A)]);
    assert!(l.document().ends_at(ConnectionPointId(5)).is_empty());
    assert_eq!(l.document().cables_of(WireId(6)), vec![CableId(7)]);
}

#[test]
fn a_panic_in_the_middle_of_a_transaction_leaves_document_indexes_and_log_as_they_were() {
    // Panic before op 1, between ops, and after the last op (in the end check's place).
    for at in 0..=3 {
        let mut l = ledger();
        let (doc, head) = (json(l.document()), l.head());
        hooks::PANIC_AT.with(|c| c.set(Some(at)));
        let r = catch_unwind(AssertUnwindSafe(|| l.commit(Author::User, "boom", three_ops())));
        hooks::PANIC_AT.with(|c| c.set(None));
        assert!(r.is_err(), "panicked at {at}");
        assert_unchanged(&l, &doc, head);
        assert!(l.diagnostics().is_empty());
        // The ledger carries on: the same transaction now commits, replays and undoes.
        l.commit(Author::User, "again", three_ops()).unwrap();
        assert_eq!(Ledger::replay(l.log().to_vec(), 0).unwrap().document(), l.document());
        l.undo(Author::User).unwrap();
        assert_unchanged(&l, &doc, head + 2);
    }
}

#[test]
fn a_panic_during_undo_also_rolls_back() {
    let mut l = ledger();
    l.commit(Author::User, "edit", three_ops()).unwrap();
    let (doc, head) = (json(l.document()), l.head());
    hooks::PANIC_AT.with(|c| c.set(Some(2)));
    let r = catch_unwind(AssertUnwindSafe(|| l.undo(Author::User)));
    hooks::PANIC_AT.with(|c| c.set(None));
    assert!(r.is_err());
    assert_eq!(json(l.document()), doc);
    assert_eq!(l.head(), head);
    l.document().check_index().unwrap();
    assert_eq!(l.undo_label(), Some("edit"));
}

#[test]
fn a_failed_revert_rebuilds_the_document_from_the_log() {
    let mut l = ledger();
    let (doc, head) = (json(l.document()), l.head());
    // Ops that apply, then an end state that fails: a wire end on a missing terminal.
    let ops = vec![
        Op::AddPage { id: PageId(8), page: Page::titled("2").unwrap(), index: 1 },
        Op::CreateWire { id: WireId(11), wire: Wire::new(NetId(12), ConductorId(13), ConnectionPointId(4), ConnectionPointId(99)) },
    ];
    hooks::FAIL_REVERT.with(|c| c.set(true));
    // The debug assertion fires only after the document has been rebuilt.
    let r = catch_unwind(AssertUnwindSafe(|| l.commit(Author::User, "bad", ops)));
    hooks::FAIL_REVERT.with(|c| c.set(false));
    match r {
        Ok(r) => assert!(matches!(r, Err(ModelError::Invariant(_))), "{r:?}"),
        Err(_) => assert!(std::hint::black_box(cfg!(debug_assertions)), "only the debug assertion may panic"),
    }
    assert_unchanged(&l, &doc, head);
    assert_eq!(l.diagnostics().len(), 1, "{:?}", l.diagnostics());
    assert!(l.diagnostics().iter().all(|d| d.contains("rebuilt from the log")), "{:?}", l.diagnostics());
    l.commit(Author::User, "fine", three_ops()).unwrap();
}

#[test]
fn a_failed_revert_on_a_damaged_file_opens_at_the_last_good_transaction() {
    let mut l = ledger();
    l.commit(Author::User, "edit", three_ops()).unwrap();
    let good = l.document().clone();
    let mut log = l.log().to_vec();
    let mut bad = log.get(1).cloned().unwrap();
    bad.seq = 3;
    bad.ops = vec![
        Op::AddLayer { id: LayerId(50), layer: Layer { name: "x".parse().unwrap() } },
        Op::RemoveConnectionPoint {
            id: ConnectionPointId(5),
            connection_point: ConnectionPoint {
                owner: DeviceId(3).into(),
                label: None,
                key: None,
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        },
    ];
    log.push(bad);
    hooks::FAIL_REVERT.with(|c| c.set(true));
    let r = catch_unwind(AssertUnwindSafe(|| Ledger::replay_prefix(log.clone(), 0)));
    hooks::FAIL_REVERT.with(|c| c.set(false));
    match r {
        Ok((opened, failure)) => {
            assert_eq!(opened.document(), &good);
            opened.document().check_index().unwrap();
            assert!(matches!(failure, Some((2, ModelError::Invariant(_)))), "{failure:?}");
            assert_eq!(opened.diagnostics().len(), 1);
        }
        Err(_) => assert!(std::hint::black_box(cfg!(debug_assertions)), "only the debug assertion may panic"),
    }
}

#[test]
fn only_the_value_1_turns_the_switch_on() {
    use std::ffi::OsStr;
    assert!(crate::dev::switch_on(Some(OsStr::new("1"))));
    for v in ["0", "", "true", "yes", " 1"] {
        assert!(!crate::dev::switch_on(Some(OsStr::new(v))), "{v:?}");
    }
    assert!(!crate::dev::switch_on(None));
}

#[test]
fn the_test_build_verifies() {
    assert!(crate::dev::verifying(false), "every cargo test runs in verify mode");
}

#[test]
fn with_applied_shows_the_changed_document_and_reverts_it() {
    let mut l = ledger();
    let (doc, head) = (json(l.document()), l.head());
    let seen = l.with_applied(&three_ops(), |d| (d.ends_at(ConnectionPointId(5)), d.cables_of(WireId(6)), d.pages.len(), d.check().is_ok())).unwrap();
    assert_eq!(seen, (vec![(WireId(11), End::B)], vec![], 2, true));
    assert_unchanged(&l, &doc, head);
    // The plain document form does the same.
    let mut d = l.document().clone();
    assert_eq!(d.with_applied(&three_ops(), |d| d.pages.len()).unwrap(), 2);
    assert_eq!(json(&d), doc);
    d.check_index().unwrap();
}

/// What is kept by net outlives an edit looked at and taken back, and one refused: the nets have the keys they had.
#[test]
fn an_edit_taken_back_leaves_every_net_its_key() {
    use crate::connectivity::Node;
    let mut l = ledger();
    let nodes = || [4, 5, 10].map(|t| Node::ConnectionPoint(ConnectionPointId(t))).into_iter().chain([Node::Wire(WireId(6))]);
    let keys = |l: &Ledger| nodes().map(|n| l.document().connectivity().net_of(&n)).collect::<Vec<_>>();
    let was = keys(&l);
    // The wire goes, and one from its end to the point apart comes: its net is cut and another joined.
    let wire = l.document().wires()[&WireId(6)].clone();
    let other = Wire::new(NetId(20), ConductorId(21), ConnectionPointId(4), ConnectionPointId(5));
    let ops = vec![Op::DeleteWire { id: WireId(6), wire }, Op::CreateWire { id: WireId(22), wire: other }];
    l.with_applied(&ops[1..], |d| d.wires().len()).unwrap();
    assert_eq!(keys(&l), was, "joined and taken back");
    let mut cores = l.document().cables()[&CableId(7)].clone();
    cores.cores.clear();
    let before = l.document().cables()[&CableId(7)].clone();
    let free = Op::ModifyCable { id: CableId(7), before, after: cores };
    let mut cut = vec![free];
    cut.extend(ops);
    l.with_applied(&cut, |d| d.wires().len()).unwrap();
    assert_eq!(keys(&l), was, "cut, joined and taken back");
    // Refused at its last op.
    cut.push(Op::DeleteWire { id: WireId(99), wire: Wire::new(NetId(1), ConductorId(1), ConnectionPointId(4), ConnectionPointId(5)) });
    l.commit(Author::User, "Refused", cut).unwrap_err();
    assert_eq!(keys(&l), was, "refused");
    l.document().check_index().unwrap();
}

#[test]
fn with_applied_refuses_as_commit_does_without_running_the_closure() {
    let mut l = ledger();
    let (doc, head) = (json(l.document()), l.head());
    let bad_end = vec![
        Op::AddPage { id: PageId(8), page: Page::titled("2").unwrap(), index: 1 },
        Op::CreateWire { id: WireId(11), wire: Wire::new(NetId(12), ConductorId(13), ConnectionPointId(4), ConnectionPointId(99)) },
    ];
    // A recorded wire that differs from the one in the document.
    let bad_before = vec![Op::DeleteWire { id: WireId(6), wire: Wire::new(NetId(14), ConductorId(15), ConnectionPointId(5), ConnectionPointId(10)) }];
    for ops in [bad_end, bad_before] {
        let mut ran = false;
        let previewed = l.with_applied(&ops, |_| ran = true).map_err(|e| e.to_string());
        assert!(!ran, "the closure runs only on a valid end state");
        let committed = l.clone().commit(Author::User, "x", ops).map(|_| ()).map_err(|e| e.to_string());
        assert!(previewed.is_err());
        assert_eq!(previewed, committed, "the same error as a commit");
        assert_unchanged(&l, &doc, head);
    }
}

#[test]
fn a_panic_inside_the_with_applied_closure_leaves_document_indexes_and_log_as_they_were() {
    let mut l = ledger();
    let (doc, head) = (json(l.document()), l.head());
    let r = catch_unwind(AssertUnwindSafe(|| {
        l.with_applied(&three_ops(), |d| {
            assert_eq!(d.pages.len(), 2, "the closure sees the change");
            std::panic::resume_unwind(Box::new("panic in the closure"));
        })
    }));
    assert!(r.is_err());
    assert_unchanged(&l, &doc, head);
    assert!(l.diagnostics().is_empty());
    // A panic while the ops are being applied is reverted too.
    for at in 0..=3 {
        hooks::PANIC_AT.with(|c| c.set(Some(at)));
        let r = catch_unwind(AssertUnwindSafe(|| l.with_applied(&three_ops(), |_| ())));
        hooks::PANIC_AT.with(|c| c.set(None));
        assert!(r.is_err(), "panicked at {at}");
        assert_unchanged(&l, &doc, head);
    }
    // And the plain document form.
    let mut d = l.document().clone();
    let r = catch_unwind(AssertUnwindSafe(|| d.with_applied(&three_ops(), |_| std::panic::resume_unwind(Box::new("boom")))));
    assert!(r.is_err());
    assert_eq!(json(&d), doc);
    d.check_index().unwrap();
    // The ledger carries on.
    l.commit(Author::User, "edit", three_ops()).unwrap();
}

#[test]
fn with_applied_reports_a_rollback_it_could_not_repair_at_once() {
    // A log that no longer replays, so a failed revert cannot be repaired from it.
    let mut l = ledger();
    let mut unreplayable = l.log.first().cloned().unwrap();
    unreplayable.seq = 2;
    unreplayable.ops = vec![Op::RemoveLayer { id: LayerId(99), layer: Layer { name: "gone".parse().unwrap() } }];
    l.log.push(unreplayable);
    hooks::FAIL_REVERT.with(|c| c.set(true));
    let r = catch_unwind(AssertUnwindSafe(|| l.with_applied(&three_ops(), |_| ())));
    hooks::FAIL_REVERT.with(|c| c.set(false));
    match r {
        Ok(r) => assert!(matches!(r, Err(ModelError::CorruptLog(_))), "{r:?}"),
        Err(_) => assert!(std::hint::black_box(cfg!(debug_assertions)), "only the debug assertion may panic"),
    }
    assert!(l.health.broken);
    assert!(matches!(l.with_applied(&three_ops(), |_| ()), Err(ModelError::CorruptLog(_))));
}

#[test]
fn with_applied_runs_the_full_check_in_verify_mode() {
    // A terminal written straight into the map: the full check passes, the index check does
    // not, and the scoped check of `three_ops` never looks at it. Only verify mode notices.
    let mut l = ledger();
    Arc::make_mut(&mut l.doc).connection_points.insert(
        ConnectionPointId(50),
        ConnectionPoint {
            owner: DeviceId(3).into(),
            label: None,
            key: None,
            accepts: Default::default(),
            polarity: None,
            protective_earth: false,
            not_used: false,
            heading: None,
            seat: None,
            test_pulse: None,
            role: None,
        },
    );
    let doc = json(l.document());
    let r = catch_unwind(AssertUnwindSafe(|| l.with_applied(&three_ops(), |_| ())));
    match r {
        Ok(r) => assert!(matches!(r, Err(ModelError::Invariant(_))), "{r:?}"),
        // The disagreement between the scoped and the full check is asserted in debug builds,
        // once the document is settled.
        Err(_) => assert!(std::hint::black_box(cfg!(debug_assertions)), "only the debug assertion may panic"),
    }
    assert_eq!(json(l.document()), doc);
}

/// With `set_verify_every(2)`, verify mode checks every other commit in full on this thread, and
/// every commit again once set back to 1.
#[test]
fn verify_mode_can_check_every_nth_commit() {
    let mut l = ledger();
    crate::dev::set_verify_every(2);
    let checked: Vec<bool> = (0..4u128)
        .map(|i| {
            l.commit(Author::User, "layer", vec![Op::AddLayer { id: LayerId(100 + i), layer: Layer { name: format!("L{i}").parse().unwrap() } }])
                .unwrap();
            crate::dev::verifying(false)
        })
        .collect();
    assert_eq!(checked.iter().filter(|c| **c).count(), 2, "{checked:?}");
    assert_ne!(checked[0], checked[1], "{checked:?}");
    crate::dev::set_verify_every(1);
    l.commit(Author::User, "layer", vec![Op::AddLayer { id: LayerId(200), layer: Layer { name: "L".parse().unwrap() } }]).unwrap();
    assert!(crate::dev::verifying(false), "every commit again");
    assert!(crate::dev::verifying(true), "a ledger in verify mode of its own always checks");
}

#[test]
fn nets_found_wrong_are_built_again_and_said() {
    let mut l = ledger();
    l.renew_nets("a check of right nets");
    assert_eq!((l.nets_renewed(), l.diagnostics().len()), (0, 0));
    // The nets of the same objects with the wire on another point: as many nodes and nets, other members.
    let mut other = l.document().clone();
    let wire = other.wires()[&WireId(6)].clone();
    let moved = Wire::new(NetId(14), ConductorId(15), ConnectionPointId(4), ConnectionPointId(5));
    Op::DeleteWire { id: WireId(6), wire }.apply(&mut other).unwrap();
    Op::CreateWire { id: WireId(6), wire: moved }.apply(&mut other).unwrap();
    for (wrong, times) in [(other.conn, 1), (Default::default(), 2)] {
        Arc::make_mut(&mut l.doc).conn = wrong;
        assert!(l.document().check_index().is_err());
        l.renew_nets("a merge");
        l.document().check_index().unwrap();
        assert_eq!(l.nets_renewed(), times);
    }
    assert!(l.diagnostics().iter().all(|d| d.contains("after a merge")), "{:?}", l.diagnostics());
}

/// The comparison with a fresh build passes over the whole project: a step that joins and cuts nothing never pays it.
#[test]
fn only_a_step_that_can_change_a_net_has_the_nets_compared() {
    let mut l = ledger();
    let device = l.document().devices()[&DeviceId(3)].clone();
    let described = Device { description: Some("text".parse().unwrap()), ..device.clone() };
    l.commit(Author::User, "describe", vec![Op::ModifyDevice { id: DeviceId(3), before: device, after: described }]).unwrap();
    l.renew_nets("a merge");
    l.commit(Author::User, "layer", vec![Op::AddLayer { id: LayerId(77), layer: Layer { name: "L".parse().unwrap() } }]).unwrap();
    l.renew_nets("a merge");
    assert_eq!(l.nets_compared(), 0);
    let wire = l.document().wires()[&WireId(6)].clone();
    l.commit(
        Author::User,
        "cut",
        vec![Op::DeleteCable { id: CableId(7), cable: l.document().cables()[&CableId(7)].clone() }, Op::DeleteWire { id: WireId(6), wire }],
    )
    .unwrap();
    l.renew_nets("a merge");
    assert_eq!(l.nets_compared(), 1, "and one that cuts does, once");

    // Read back on opening, the first step and those after it: one comparison for them all, or none.
    let steps = l.log().to_vec();
    let mut opened = Ledger::new(3);
    assert!(opened.extend_prefix(steps[..1].to_vec()).is_none());
    assert_eq!(opened.nets_compared(), 1);
    assert!(opened.extend_prefix(steps[1..3].to_vec()).is_none());
    assert_eq!((opened.head(), opened.nets_compared()), (3, 1));
}

/// A Restore, and the undo and redo of one, have the nets compared; an edit has not, whatever its label says.
#[test]
fn a_restore_is_known_by_its_kind_and_not_by_its_label() {
    let mut l = ledger();
    let cut = |l: &Ledger| {
        let d = l.document();
        let (cable, wire) = (d.cables()[&CableId(7)].clone(), d.wires()[&WireId(6)].clone());
        vec![Op::DeleteCable { id: CableId(7), cable }, Op::DeleteWire { id: WireId(6), wire }]
    };
    let ops = cut(&l);
    l.commit(Author::User, "Restore \"Before\"", ops).unwrap();
    l.undo(Author::User).unwrap();
    l.redo(Author::User).unwrap();
    l.undo(Author::User).unwrap();
    assert_eq!(l.nets_compared(), 0, "an edit");
    let of = |l: &Ledger| l.first_kind(l.log().last().unwrap()).unwrap();
    assert_eq!(of(&l), TxKind::Edit);

    let ops = cut(&l);
    l.commit_restore(Author::User, "Back", ops, None, Passes::default()).unwrap();
    assert_eq!((l.log().last().unwrap().kind, l.nets_compared()), (TxKind::Restore, 1));
    for compared in 2..6 {
        if compared % 2 == 0 { l.undo(Author::User) } else { l.redo(Author::User) }.unwrap();
        assert_eq!((of(&l), l.nets_compared()), (TxKind::Restore, compared));
    }
}
