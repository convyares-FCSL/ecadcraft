//! `ECAD_VERIFY_INVARIANTS=1` turns on the full check in a
//! release build, and the private indexes stay consistent after rollback.
//!
//! The switch is read once per process, so the outer test re-runs this test binary with and
//! without it and inspects the child's verdict. The observable: a checkpoint document that is
//! already invalid somewhere a new transaction does not touch. The scoped check does not look
//! there; the full check does.

use std::process::Command;

use ecad_model::*;

/// A document whose only fault is an item on a page that does not exist.
fn invalid_checkpoint() -> Document {
    let mut doc = Document::default();
    let layer = LayerId(1);
    doc.edit_parts(|parts| parts.layers.insert(layer, Layer { name: "0".parse().unwrap() }));
    doc.edit_parts(|parts| {
        parts.items.insert(
            ItemId(2),
            Item::new(
                PageId(0xfeed),
                Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 },
                ItemKind::Primitive(Primitive::Point { at: Pt::new(0.0, 0.0) }),
            ),
        )
    });
    doc
}

/// Child: prints whether an unrelated commit on the invalid checkpoint was refused.
#[test]
#[ignore = "run by full_check_runs_with_the_switch_in_release"]
fn child_probe() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    // The program passes the switch in; here the test harness is the program.
    document::ledger::set_verify_invariants(document::ledger::verify_switch_on(std::env::var_os("ECAD_VERIFY_INVARIANTS").as_deref()));
    let doc = invalid_checkpoint();
    assert!(doc.check().is_err(), "the checkpoint is invalid");
    let mut ledger = Ledger::from_checkpoint(doc, 0, Vec::new(), 1).unwrap();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ledger.commit(Author::User, "unrelated", vec![Op::AddPage { id: PageId(9), page: Page::titled("1").unwrap(), index: 0 }])
    }));
    let verdict = match r {
        Ok(Ok(_)) => "VERDICT=accepted".to_string(),
        Ok(Err(e)) => format!("VERDICT=refused: {e}"),
        Err(_) => "VERDICT=panicked".to_string(),
    };
    println!("{verdict}");
}

fn run_child(switch: Option<&str>) -> String {
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new(exe);
    cmd.args(["--ignored", "--exact", "document::verify_mode::child_probe", "--nocapture", "--test-threads=1"]);
    cmd.env("ECAD_TEST_CHILD", "1");
    cmd.env_remove("ECAD_VERIFY_INVARIANTS");
    if let Some(v) = switch {
        cmd.env("ECAD_VERIFY_INVARIANTS", v);
    }
    let out = cmd.output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    // The harness prints "test child_probe ... " without a newline before the test's own output.
    stdout.lines().find_map(|l| l.find("VERDICT=").map(|i| l[i..].to_string())).unwrap_or_else(|| format!("VERDICT=missing: {stdout}"))
}

#[test]
fn full_check_runs_with_the_switch_in_release() {
    let on = run_child(Some("1"));
    let off = run_child(None);
    let zero = run_child(Some("0"));
    eprintln!("switch on: {on}\nswitch off: {off}\nswitch 0: {zero}");
    if cfg!(feature = "verify-invariants") {
        // Test builds always verify (the feature, through dev-dependencies): the disagreement is
        // caught, by the debug assertion or a refusal. The switch itself is unit-tested in ledger.rs.
        for v in [&on, &off, &zero] {
            assert!(v.starts_with("VERDICT=refused") || v == "VERDICT=panicked", "debug: {v}");
        }
    } else {
        assert!(on.starts_with("VERDICT=refused"), "release with ECAD_VERIFY_INVARIANTS=1 runs the full check: {on}");
        assert!(on.contains("page"), "the full check's message names the fault: {on}");
        assert_eq!(off, "VERDICT=accepted", "release without the switch runs only the scoped check");
        assert_eq!(zero, "VERDICT=accepted", "only the value 1 turns it on");
    }
}

#[test]
fn replay_verified_runs_the_full_check_in_any_build() {
    // Verify replay of a log is the debugger's switch; it must agree with plain replay on a
    // valid log and refuse the same invalid one.
    let mut l = Ledger::new(5);
    l.commit(Author::User, "p", vec![Op::AddPage { id: PageId(1), page: Page::titled("1").unwrap(), index: 0 }]).unwrap();
    l.commit(Author::User, "l", vec![Op::AddLayer { id: LayerId(2), layer: Layer { name: "0".parse().unwrap() } }]).unwrap();
    l.undo(Author::User).unwrap();
    l.redo(Author::User).unwrap();
    let a = Ledger::replay(l.log().to_vec(), 5).unwrap();
    let b = Ledger::replay_verified(l.log().to_vec(), 5).unwrap();
    assert_eq!(a.document(), b.document());
    a.document().check_index().unwrap();
    b.document().check_index().unwrap();
}

#[test]
fn indexes_match_a_rebuild_after_every_rolled_back_transaction() {
    let mut l = Ledger::new(7);
    let (page, layer, c, t1, t2, w, cable) = (PageId(1), LayerId(2), DeviceId(3), ConnectionPointId(4), ConnectionPointId(5), WireId(6), CableId(7));
    // The wire runs from t1 to a third point, t3.
    let t3 = ConnectionPointId(8);
    let w_v = Wire::new(NetId(10), ConductorId(11), t1, t3);
    let cabled = Cable { cores: vec![Core::on_wire(w, None)], ..Cable::default() };
    l.commit(
        Author::User,
        "setup",
        vec![
            Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
            Op::CreateDevice { id: c, device: Device::default() },
            Op::AddConnectionPoint {
                id: t1,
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
                id: t2,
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
                id: t3,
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
            Op::CreateWire { id: w, wire: w_v.clone() },
            Op::CreateCable { id: cable, cable: cabled.clone() },
        ],
    )
    .unwrap();
    let before = serde_json::to_string(l.document()).unwrap();
    let fails: Vec<Vec<Op>> = vec![
        vec![
            Op::CreateWire { id: WireId(12), wire: Wire::new(NetId(13), ConductorId(14), t1, t2) },
            Op::ModifyCable { id: cable, before: cabled.clone(), after: Cable::default() },
            Op::DeleteCable { id: cable, cable: Cable::default() },
            Op::RemoveConnectionPoint {
                id: ConnectionPointId(99),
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
        ],
        // The wire deleted and made again to a point that does not exist.
        vec![Op::DeleteWire { id: w, wire: w_v.clone() }, Op::CreateWire { id: w, wire: Wire { ends: [t1, ConnectionPointId(99)], ..w_v.clone() } }],
        // Valid ops, invalid end state: a wire made to a point that does not exist.
        vec![
            Op::ModifyCable { id: cable, before: cabled.clone(), after: Cable::default() },
            Op::CreateWire { id: WireId(12), wire: Wire::new(NetId(13), ConductorId(14), t2, ConnectionPointId(99)) },
        ],
    ];
    for (k, ops) in fails.into_iter().enumerate() {
        assert!(l.commit(Author::User, "bad", ops).is_err(), "case {k}");
        assert_eq!(serde_json::to_string(l.document()).unwrap(), before, "case {k}");
        l.document().check_index().unwrap_or_else(|e| panic!("case {k}: {e}"));
        assert_eq!(l.document().ends_at(t1), vec![(w, End::A)], "case {k}");
        assert!(l.document().ends_at(t2).is_empty(), "case {k}");
        assert_eq!(l.document().cables_of(w), vec![cable], "case {k}");
    }
}

/// [`Check::Commit`] runs exactly the commit-time check whatever the build's verify
/// mode (every `cargo test` is in verify mode), so the file's Verify costs and decides the same in
/// tests and in release; [`Check::Full`] runs the full check after every transaction.
#[test]
fn replay_checked_runs_exactly_the_check_asked_for_in_any_build() {
    assert!(ecad_model::document::ledger::verify_mode(), "this test build is in verify mode");
    let mut l = Ledger::new(9);
    l.commit(Author::User, "p", vec![Op::AddPage { id: PageId(1), page: Page::titled("1").unwrap(), index: 0 }]).unwrap();
    // On a valid start both agree.
    for check in [Check::Commit, Check::Full] {
        let r = Ledger::replay_checked_from(Document::default(), l.log().to_vec(), 9, check).unwrap();
        assert_eq!(r.document(), l.document(), "{check:?}");
    }
    // On a start already invalid where the transaction does not touch, the commit check does not
    // look there, although this build is in verify mode (where the full check would see it, and
    // its disagreement with the scoped check is a debug assertion).
    assert!(Ledger::replay_checked_from(invalid_checkpoint(), l.log().to_vec(), 9, Check::Commit).is_ok());
    // The visitor sees each transaction once, in order, with the state after it.
    let mut seen = Vec::new();
    Ledger::replay_checked_visit(Document::default(), l.log().to_vec(), 9, Check::Commit, |tx, doc| seen.push((tx.seq, doc.pages().len()))).unwrap();
    assert_eq!(seen, vec![(1, 1)]);
}
