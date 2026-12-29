//! A connection point's role and polarity and a `ModifyConnectionPoint` come back the same from the snapshot and
//! from the log, and a hostile record is a read error.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::{Project, Store};
use ecad_model::*;

#[test]
fn a_points_role_and_its_modify_op_come_back_from_the_snapshot_and_the_log() {
    let dir = TempDir::new("point-role");
    let mut f = fixture();
    let (c, t): (DeviceId, ConnectionPointId) = (f.ids.fresh(), f.ids.fresh());
    let made = ConnectionPoint {
        owner: c.into(),
        label: Some("L1".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: Some(PointRole::Supply),
    };
    f.ledger
        .commit(
            Author::User,
            "new",
            vec![Op::CreateDevice { id: c, device: Device::default() }, Op::AddConnectionPoint { id: t, connection_point: made.clone() }],
        )
        .unwrap();
    let after = ConnectionPoint {
        role: Some(PointRole::Output),
        polarity: Some(Polarity::Minus),
        not_used: true,
        seat: Seat::new(DeviceEdge::Left, 2, 14),
        ..made.clone()
    };
    f.ledger.commit(Author::User, "edit", vec![Op::ModifyConnectionPoint { id: t, before: made.clone(), after: after.clone() }]).unwrap();
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecadproj", lo), ("log.ecadproj", hi)] {
        let p = dir.path(name);
        Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
        let mut opened = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
        assert_eq!(opened.ledger.document().connection_points().get(&t), Some(&after), "{name}");
        // The log holds the op whole: undoing it gives the point as made.
        opened.ledger.undo(Author::User).unwrap();
        assert_eq!(opened.ledger.document().connection_points().get(&t), Some(&made), "{name} undo");
    }
}

#[test]
fn a_hostile_modify_connection_point_record_is_a_read_error() {
    let point = ConnectionPoint {
        owner: DeviceId(0x257).into(),
        label: Some("+".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    let op = Op::ModifyConnectionPoint {
        id: ConnectionPointId(0x258),
        before: point.clone(),
        after: ConnectionPoint { role: Some(PointRole::Output), polarity: Some(Polarity::Plus), ..point.clone() },
    };
    let v = op_record(&op);
    let changes = serde_json::json!([{"field": ["polarity"], "to": "plus"}, {"field": ["role"], "to": "output"}]);
    assert_eq!(v["ModifyConnectionPoint"]["changes"], changes, "only what changed, and what was not known is left out: {v}");
    let mut doc = Document::default();
    Op::CreateDevice { id: DeviceId(0x257), device: Device::default() }.apply(&mut doc).unwrap();
    Op::AddConnectionPoint { id: ConnectionPointId(0x258), connection_point: point }.apply(&mut doc).unwrap();
    assert_eq!(read_op(&v, &doc).unwrap(), op);
    let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut x = v.clone();
        f(&mut x);
        x
    };
    let hostile = [
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][1]["to"] = serde_json::json!("neutral")),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][1]["to"] = serde_json::json!(1)),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0]["to"] = serde_json::json!("+")),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0] = serde_json::json!({"field": ["not_used"], "to": "yes"})),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0] = serde_json::json!({"field": ["side"], "to": "supply"})),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0] = serde_json::json!({"field": ["seat"], "to": {"edge": "top", "row": 0, "place": 1}})),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0] = serde_json::json!({"field": ["seat"], "to": {"edge": "front", "row": 1, "place": 1}})),
        mutate(&|x| x["ModifyConnectionPoint"]["changes"][0] = serde_json::json!({"field": ["seat"], "to": {"edge": "top", "row": 1, "place": 201}})),
        mutate(&|x| x["ModifyConnectionPoint"]["device"] = serde_json::json!(0)),
        mutate(&|x| {
            x["ModifyConnectionPoint"].as_object_mut().map(|o| o.remove("changes"));
        }),
    ];
    for h in hostile {
        assert!(read_op(&h, &doc).is_err(), "must not read: {h}");
    }
}

#[test]
fn a_modify_connection_point_that_changes_more_than_its_role_and_polarity_is_refused() {
    let mut f = fixture();
    let (c, t): (DeviceId, ConnectionPointId) = (f.ids.fresh(), f.ids.fresh());
    let made = ConnectionPoint {
        owner: c.into(),
        label: Some("1".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    f.ledger
        .commit(
            Author::User,
            "new",
            vec![Op::CreateDevice { id: c, device: Device::default() }, Op::AddConnectionPoint { id: t, connection_point: made.clone() }],
        )
        .unwrap();
    let relabelled = ConnectionPoint { label: Some("2".parse().unwrap()), ..made.clone() };
    let r = f.ledger.commit(Author::User, "edit", vec![Op::ModifyConnectionPoint { id: t, before: made, after: relabelled }]);
    assert!(r.is_err(), "{r:?}");
}
