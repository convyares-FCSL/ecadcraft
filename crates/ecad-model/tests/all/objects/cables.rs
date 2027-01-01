//! `ModifyCable` records a cable whole, before and after.
//! It changes the cable's fields and cores in one op, is its own inverse, and the indexes (its
//! wires, routes and tag) follow it. A core's purpose is kept apart from its position. A key that
//! became a cable field (its shield, a core's Not used) and the offer key `cores` are never
//! written into the cable's properties.

use ecad_model::objects::styles::cable::Shield;
use ecad_model::{
    Author, Cable, CableId, ConductorId, ConnectionPoint, ConnectionPointId, Core, CoreLabel, CorePosition, IdAllocator, Ledger, NetId, ObjectRef,
    Op, Purpose, Wire, WireId,
};

/// A ledger with two wires and a cable holding the first.
fn cable_on_a_wire() -> (Ledger, CableId, WireId, WireId) {
    let mut l = Ledger::new(0x72dc);
    let mut ids = IdAllocator::seeded(0x72dc);
    let d: ecad_model::DeviceId = ids.fresh();
    let t: Vec<ConnectionPointId> = (0..4).map(|_| ids.fresh()).collect();
    let (w1, w2, k): (WireId, WireId, CableId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let mut ops = vec![Op::CreateDevice { id: d, device: ecad_model::Device::default() }];
    for id in &t {
        ops.push(Op::AddConnectionPoint {
            id: *id,
            connection_point: ConnectionPoint {
                owner: d.into(),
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
        });
    }
    ops.push(Op::CreateWire { id: w1, wire: Wire::new(NetId(901), ConductorId(902), t[0], t[1]) });
    ops.push(Op::CreateWire { id: w2, wire: Wire::new(NetId(903), ConductorId(904), t[2], t[3]) });
    let mut cable = Cable { cores: vec![Core::on_wire(w1, CoreLabel::new("1").ok())], ..Cable::default() };
    cable.tag = ecad_model::naming::tag::TagSlot::of_text(Some("-W1"), Default::default());
    ops.push(Op::CreateCable { id: k, cable });
    l.commit(Author::User, "setup", ops).unwrap();
    (l, k, w1, w2)
}

#[test]
fn modify_cable_changes_fields_and_cores_and_undoes() {
    let (mut l, k, w1, w2) = cable_on_a_wire();
    let before = l.document().cables().get(&k).cloned().unwrap();
    let mut after = before.clone();
    after.shield = Some(Shield::Overall);
    after.tag = ecad_model::naming::tag::TagSlot::of_text(Some("-W7"), Default::default());
    after.cores = vec![Core::on_wire(w2, CoreLabel::new("1").ok()), Core::unplaced(CoreLabel::new("2").ok())];
    let op = Op::modify_cable(k, &before, after.clone()).unwrap();
    assert!(Op::modify_cable(k, &before, before.clone()).is_none(), "no change, no op");
    assert_eq!(op.name(), "ModifyCable");
    l.commit(Author::User, "edit", vec![op]).unwrap();
    let doc = l.document();
    assert_eq!(doc.cables().get(&k), Some(&after));
    assert!(doc.cables_of(w1).is_empty() && doc.cables_of(w2) == vec![k], "the wire index follows");
    assert_eq!(doc.cables_tagged("-W7"), vec![k], "the tag index follows");
    assert!(doc.cables_tagged("-W1").is_empty());
    doc.check_index().unwrap();
    // A stale `before` is refused; nothing changes.
    let stale = Op::ModifyCable { id: k, before: before.clone(), after: Cable::default() };
    assert!(l.commit(Author::User, "stale", vec![stale]).is_err());
    assert!(l.commit(Author::User, "missing", vec![Op::ModifyCable { id: CableId(1), before: after.clone(), after: before.clone() }]).is_err());
    l.undo(Author::User).unwrap();
    let doc = l.document();
    assert_eq!(doc.cables().get(&k), Some(&before));
    assert_eq!(doc.cables_of(w1), vec![k]);
    assert_eq!(doc.cables_tagged("-W1"), vec![k]);
    doc.check_index().unwrap();
}

#[test]
fn a_cores_purpose_stays_when_its_position_changes() {
    let (mut l, k, _, w2) = cable_on_a_wire();
    let before = l.document().cables().get(&k).cloned().unwrap();
    let mut spare = before.clone();
    spare.cores.push(Core { purpose: Purpose::Spare, ..Core::unplaced(CoreLabel::new("2").ok()) });
    l.commit(Author::User, "unused", Op::modify_cable(k, &before, spare.clone()).into_iter().collect()).unwrap();
    let mut placed = spare.clone();
    if let Some(m) = placed.cores.get_mut(1) {
        m.position = CorePosition::Wire(w2);
    }
    l.commit(Author::User, "place", Op::modify_cable(k, &spare, placed).into_iter().collect()).unwrap();
    let core = l.document().cables().get(&k).and_then(|c| c.cores.get(1).cloned()).unwrap();
    assert_eq!((core.purpose, core.position), (Purpose::Spare, CorePosition::Wire(w2)), "purpose is not worked out from the position");
}

#[test]
fn a_cables_fields_are_never_in_its_properties() {
    let (mut l, k, _, _) = cable_on_a_wire();
    let object = ObjectRef::Cable(k);
    for (key, value) in [("shield", "overall"), ("unused.2", "yes"), ("cores", "4G")] {
        let op = Op::SetProperty { object, key: key.into(), before: None, after: Some(value.into()) };
        assert!(l.commit(Author::User, key, vec![op]).is_err(), "SetProperty {key} on a cable is refused");
    }
    // The invariant holds for a whole cable too: a bag holding `shield` is refused.
    let before = l.document().cables().get(&k).cloned().unwrap();
    let mut after = before.clone();
    after.properties.insert("shield".into(), "overall".into());
    assert!(l.commit(Author::User, "bag", vec![Op::ModifyCable { id: k, before, after }]).is_err());
}

/// A cable's tag (with its state) and its description are fields, as a device's are: a bag
/// holding one is refused, and the typed field reads back through the same `get`/`value` route.
#[test]
fn a_cables_tag_and_description_are_fields_not_properties() {
    let (mut l, k, _, _) = cable_on_a_wire();
    for key in ["tag", "description"] {
        let before = l.document().cables().get(&k).cloned().unwrap();
        let mut after = before.clone();
        after.properties.insert(key.into(), "x".into());
        let err = l.commit(Author::User, key, vec![Op::ModifyCable { id: k, before, after }]).unwrap_err().to_string();
        assert!(err.contains(key) && err.contains("it is a field"), "{key}: {err}");
    }
    let mut c = Cable::default();
    c.set_value("tag", Some(" -W9 ")).unwrap();
    c.tag = ecad_model::naming::tag::TagSlot::of_text(c.tag(), ecad_model::naming::tag::TagState::Fixed);
    c.set_value("description", Some("Pump supply")).unwrap();
    c.set_value("length", Some("12 m")).unwrap();
    assert_eq!((c.tag(), c.is_fixed(), c.description()), (Some("-W9"), true, Some("Pump supply")));
    assert_eq!(
        (c.get("tag"), c.tag.state(), c.get("description")),
        (Some("-W9"), Some(ecad_model::naming::tag::TagState::Fixed), Some("Pump supply"))
    );
    assert_eq!(c.properties.keys().map(String::as_str).collect::<Vec<_>>(), ["length"], "only the free key is in the bag");
    c.set_value("description", Some("  ")).unwrap();
    assert_eq!(c.description(), None, "blank clears");
    assert!(c.set_value("tag", Some("a\u{202e}b")).is_err(), "a hidden character is refused");
}

#[test]
fn a_cable_reads_strictly() {
    let good = serde_json::json!({"tag": {"state": "none"}, "description": null, "properties": {}, "cores": [], "shield": "overall+pairs"});
    let c: Cable = serde_json::from_value(good).unwrap();
    assert_eq!(c.shield, Some(Shield::OverallAndPairs));
    assert!(serde_json::to_value(Cable::default()).unwrap().get("shield").is_none(), "no shield is left out");
    for hostile in [serde_json::json!("tartan"), serde_json::json!(3), serde_json::json!(""), serde_json::json!("overall\u{202e}")] {
        let v = serde_json::json!({"tag": {"state": "none"}, "description": null, "properties": {}, "cores": [], "shield": hostile});
        assert!(serde_json::from_value::<Cable>(v).is_err(), "{hostile} must not read");
    }
}

/// Two branches each change what one slash shows: what each added and took off combine, and a core one of them removed
/// from the cable leaves the slash.
#[test]
fn a_slashs_cores_merge_with_what_each_branch_changed() {
    use super::styles::run_merge;
    use ecad_model::merge::state::Scope;
    use ecad_model::{
        Form, Item, ItemId, ItemKind, PageId, Primitive, Pt, Representation, RepresentationId, Role, Route, RouteEnd, RouteId, Subject,
    };
    let mut ids = IdAllocator::seeded(0x514);
    let mut base = Ledger::new(0x514);
    let page: PageId = ids.fresh();
    let k: CableId = ids.fresh();
    let mut cable = Cable::default();
    let mut ops = vec![Op::AddPage { id: page, page: ecad_model::Page::titled("1").unwrap(), index: 0 }];
    let mut cores = Vec::new();
    for n in 0..4 {
        let r: RouteId = ids.fresh();
        let y = f64::from(n) * 5.0;
        ops.push(Op::AddRoute { id: r, route: Route::new(page, vec![Pt::new(0.0, y), Pt::new(60.0, y)], [RouteEnd::Free, RouteEnd::Free]) });
        cores.push(cable.add_core(Core::at(CorePosition::Route { route: r, landed: None }, CoreLabel::new(&n.to_string()).ok())));
    }
    ops.push(Op::CreateCable { id: k, cable: cable.clone() });
    let (item, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let layer: ecad_model::LayerId = ids.fresh();
    ops.push(Op::AddLayer { id: layer, layer: ecad_model::Layer { name: "0".parse().unwrap() } });
    let style = ecad_model::Style { layer, color: ecad_model::Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let line = Primitive::Line { a: Pt::new(30.0, -3.0), b: Pt::new(30.0, 18.0) };
    ops.push(Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(line)) });
    let slash = |shows: &[usize]| Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Cable(k),
        page,
        form: Form::Slash { cores: shows.iter().map(|i| cores[*i]).collect() },
        role: Role::Slash,
        items: vec![item],
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    };
    ops.push(Op::LinkRepresentation { id: rep, rep: slash(&[0, 1, 2]) });
    base.commit(Author::User, "base", ops).unwrap();
    // One adds core 3 to the slash; the other takes core 1 out of the cable.
    let t_ops = vec![Op::ModifyRepresentation { id: rep, before: slash(&[0, 1, 2]), after: slash(&[0, 1, 2, 3]) }];
    let mut fewer = cable.clone();
    fewer.cores.remove(1);
    let s_ops =
        vec![Op::modify_cable(k, &cable, fewer).unwrap(), Op::ModifyRepresentation { id: rep, before: slash(&[0, 1, 2]), after: slash(&[0, 2]) }];
    let (mut t, mut s) = (base.clone(), base.clone());
    t.commit(Author::User, "t", t_ops.clone()).unwrap();
    s.commit(Author::User, "s", s_ops.clone()).unwrap();
    let mut scope = Scope::default();
    scope.add_ops(&t_ops);
    scope.add_ops(&s_ops);
    let plan = run_merge(base.document(), t.document(), s.document(), &scope, &Default::default());
    assert!(plan.conflicts.is_empty() && plan.problem.is_none(), "{plan:?}");
    t.commit(Author::User, "merge", plan.ops).unwrap();
    let doc = t.document();
    assert_eq!(doc.representations()[&rep].form, slash(&[0, 2, 3]).form);
    assert_eq!(doc.cables()[&k].cores.len(), 3);
}

/// A slash naming a core its cable does not have is refused, and so are two cores of one cable with one id.
#[test]
fn a_cores_id_is_its_own_in_the_cable() {
    let (mut l, k, _, _) = cable_on_a_wire();
    let before = l.document().cables().get(&k).cloned().unwrap();
    let mut after = before.clone();
    let twin = Core { label: CoreLabel::new("2").ok(), position: CorePosition::Unplaced, ..before.cores[0].clone() };
    after.cores.push(twin.clone());
    assert!(l.commit(Author::User, "twins", vec![Op::ModifyCable { id: k, before: before.clone(), after }]).is_err());
    let mut added = before.clone();
    added.add_core(twin);
    l.commit(Author::User, "added", vec![Op::ModifyCable { id: k, before, after: added }]).unwrap();
}
