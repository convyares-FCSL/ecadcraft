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
        role: Some(PointRole::Supply),
    };
    f.ledger
        .commit(
            Author::User,
            "new",
            vec![Op::CreateDevice { id: c, device: Device::default() }, Op::AddConnectionPoint { id: t, connection_point: made.clone() }],
        )
        .unwrap();
    let after = ConnectionPoint { role: Some(PointRole::Output), polarity: Some(Polarity::Minus), not_used: true, ..made.clone() };
    f.ledger.commit(Author::User, "edit", vec![Op::ModifyConnectionPoint { id: t, before: made.clone(), after: after.clone() }]).unwrap();
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecad", lo), ("log.ecad", hi)] {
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
    use ecad_file::records::Op as Rec;
    let point = ConnectionPoint {
        owner: DeviceId(0x257).into(),
        label: Some("+".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        role: None,
    };
    let op = Op::ModifyConnectionPoint {
        id: ConnectionPointId(0x258),
        before: point.clone(),
        after: ConnectionPoint { role: Some(PointRole::Output), polarity: Some(Polarity::Plus), ..point },
    };
    let v = serde_json::to_value(Rec::from(&op)).unwrap();
    assert_eq!(v["ModifyConnectionPoint"]["after"]["role"], "output", "{v}");
    assert_eq!(v["ModifyConnectionPoint"]["after"]["polarity"], "plus", "{v}");
    let before = &v["ModifyConnectionPoint"]["before"];
    assert!(
        before.get("role").is_none() && before.get("polarity").is_none() && before.get("not_used").is_none(),
        "what is not known is left out: {v}"
    );
    let back: Op = Rec::try_into(serde_json::from_value::<Rec>(v.clone()).unwrap()).unwrap();
    assert_eq!(back, op);
    let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut x = v.clone();
        f(&mut x);
        x
    };
    let hostile = [
        mutate(&|x| x["ModifyConnectionPoint"]["after"]["role"] = serde_json::json!("neutral")),
        mutate(&|x| x["ModifyConnectionPoint"]["after"]["role"] = serde_json::json!(1)),
        mutate(&|x| x["ModifyConnectionPoint"]["after"]["polarity"] = serde_json::json!("+")),
        mutate(&|x| x["ModifyConnectionPoint"]["after"]["not_used"] = serde_json::json!("yes")),
        mutate(&|x| x["ModifyConnectionPoint"]["after"]["side"] = serde_json::json!("supply")),
        mutate(&|x| x["ModifyConnectionPoint"]["device"] = serde_json::json!(0)),
        mutate(&|x| {
            x["ModifyConnectionPoint"].as_object_mut().map(|o| o.remove("before"));
        }),
    ];
    for h in hostile {
        assert!(serde_json::from_value::<Rec>(h.clone()).is_err(), "must not read: {h}");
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
