//! A device's power values: a merge keeps each one, and a value changed on both sides is one
//! conflict in words.

use std::collections::BTreeMap;

use ecad_model::geometry::units::{Amps, Watts};
use ecad_model::merge::apply;
use ecad_model::merge::state::{Choice, Inputs, Plan, Scope};
use ecad_model::naming::tag::{HighWater, TagState};
use ecad_model::objects::power::{Derating, PowerValues};
use ecad_model::{Author, Device, DeviceId, Document, IdAllocator, Ledger, Op};

fn run_merge(a: &Document, t: &Document, s: &Document, scope: &Scope) -> Plan {
    let high = HighWater::default();
    let inp = Inputs {
        ancestor: a,
        target: t,
        source: s,
        scope,
        target_name: "main",
        source_name: "branch",
        keep_project_key: &|_| true,
        high: &high,
        edit_rule: &|_, _, v| Ok(v.to_string()),
        join: &|_, _, _| Err("no".into()),
    };
    apply::plan(&inp, &BTreeMap::new())
}

/// The device on both sides after `t_edit` and `s_edit`, merged.
fn merge(t_edit: impl Fn(&Device) -> Device, s_edit: impl Fn(&Device) -> Device) -> (Plan, DeviceId, Ledger) {
    let mut ids = IdAllocator::seeded(3);
    let id: DeviceId = ids.fresh();
    let mut base = Ledger::new(7);
    let d0 = Device::default().with_tag(Some("-G01"), TagState::Fixed);
    base.commit(Author::User, "base", vec![Op::CreateDevice { id, device: d0.clone() }]).unwrap();
    let a = base.document().clone();
    let (mut t, mut s) = (base.clone(), base.clone());
    let t_ops = vec![Op::ModifyDevice { id, before: d0.clone(), after: t_edit(&d0) }];
    let s_ops = vec![Op::ModifyDevice { id, before: d0.clone(), after: s_edit(&d0) }];
    t.commit(Author::User, "t", t_ops.clone()).unwrap();
    s.commit(Author::User, "s", s_ops.clone()).unwrap();
    let mut scope = Scope::default();
    scope.add_ops(&t_ops);
    scope.add_ops(&s_ops);
    (run_merge(&a, t.document(), s.document(), &scope), id, t)
}

fn power(watts: f64) -> PowerValues {
    PowerValues {
        heat_loss: Some(Watts(watts)),
        current_drawn: Some(Amps(0.5)),
        derating: Derating::read("40C 2.5%/K"),
        diversity_group: Some("Valves".parse().unwrap()),
        ..PowerValues::default()
    }
}

#[test]
fn a_merge_keeps_power_values_typed_on_one_side_when_the_other_renamed_the_device() {
    let (plan, id, mut t) = merge(
        |d| d.with_tag(Some("-G02"), TagState::Fixed),
        |d| {
            let mut d = d.clone();
            d.datasheet.power = power(12.0);
            d
        },
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    t.commit(Author::User, "merge", plan.ops.clone()).unwrap();
    let d = &t.document().devices()[&id];
    assert_eq!(d.tag.shown().as_deref(), Some("-G02"));
    assert_eq!(d.datasheet.power, power(12.0), "the power values are kept");
}

#[test]
fn a_power_value_changed_on_both_sides_is_one_conflict_in_words() {
    let edit = |w: f64| {
        move |d: &Device| {
            let mut d = d.clone();
            d.datasheet.power = power(w);
            d
        }
    };
    let (plan, _, _) = merge(edit(12.0), edit(15.0));
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    let c = &plan.conflicts[0];
    assert!(c.what.ends_with("heat loss"), "{}", c.what);
    assert!(c.id.ends_with("/datasheet.heat_loss"), "the id keeps its key: {}", c.id);
    assert_eq!((c.target.as_str(), c.source.as_str()), ("12 W", "15 W"));
    assert!(c.choices.contains(&Choice::Source));
}

/// The plan of merging `t_ops` and `s_ops` (each made from the document after `base`), and the target.
pub(crate) fn three_way(base: Vec<Op>, t_ops: impl Fn(&Document) -> Vec<Op>, s_ops: impl Fn(&Document) -> Vec<Op>) -> (Plan, Ledger) {
    let mut l = Ledger::new(9);
    if !base.is_empty() {
        l.commit(Author::User, "base", base).unwrap();
    }
    let a = l.document().clone();
    let (mut t, mut s) = (l.clone(), l.clone());
    let (to, so) = (t_ops(&a), s_ops(&a));
    t.commit(Author::User, "t", to.clone()).unwrap();
    s.commit(Author::User, "s", so.clone()).unwrap();
    let mut scope = Scope::default();
    scope.add_ops(&to);
    scope.add_ops(&so);
    (run_merge(&a, t.document(), s.document(), &scope), t)
}

fn settings_op(doc: &Document, edit: impl FnOnce(&mut ecad_model::ProjectSettings)) -> Vec<Op> {
    let before = doc.settings().clone();
    let mut after = before.clone();
    edit(&mut after);
    vec![Op::SetProjectSettings { before, after }]
}

fn potential<'a>(s: &'a mut ecad_model::ProjectSettings, name: &str) -> &'a mut ecad_model::connectivity::wiring::PotentialDef {
    s.wiring.potentials.iter_mut().find(|p| p.name.as_str() == name).unwrap()
}

#[test]
fn project_settings_merge_a_group_and_a_potentials_row_apart() {
    use ecad_model::objects::power::{DiversityGroup, OnAtOnce};
    let mut ids = IdAllocator::seeded(4);
    let g: DeviceId = ids.fresh();
    let base = vec![Op::CreateDevice { id: g, device: Device::default().with_tag(Some("-G01"), TagState::Fixed) }];
    // A group on one side, the 24V row's Fed by on the other: both kept.
    let (plan, mut t) = three_way(
        base.clone(),
        |d| settings_op(d, |s| s.power.groups.push(DiversityGroup { name: "Valves".parse().unwrap(), on: OnAtOnce::Count(4) })),
        |d| settings_op(d, |s| potential(s, "24V").fed_by = Some(g)),
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    t.commit(Author::User, "merge", plan.ops.clone()).unwrap();
    let s = t.document().settings();
    assert!(s.power.group("valves").is_some(), "the group is kept");
    assert_eq!(s.wiring.potential("24V").and_then(|p| p.fed_by), Some(g), "Fed by is kept");
    // The same row's kind on both sides: one conflict naming the row and the field, in words.
    use ecad_model::connectivity::wiring::PotentialKind;
    let (plan, _) = three_way(
        base,
        |d| settings_op(d, |s| potential(s, "24V").kind = Some(PotentialKind::Earth)),
        |d| settings_op(d, |s| potential(s, "24V").kind = Some(PotentialKind::Dc0V)),
    );
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    let c = &plan.conflicts[0];
    assert!(c.what.ends_with("potential 24V · kind"), "{}", c.what);
    assert_eq!((c.target.as_str(), c.source.as_str()), ("earth", "dc_0v"));
}

#[test]
fn a_connection_points_role_conflict_shows_the_roles() {
    use ecad_model::{ConnectionPoint, ConnectionPointId, PointRole};
    let mut ids = IdAllocator::seeded(5);
    let (d, p): (DeviceId, ConnectionPointId) = (ids.fresh(), ids.fresh());
    let cp = ConnectionPoint {
        owner: d.into(),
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
    let base = vec![Op::CreateDevice { id: d, device: Device::default() }, Op::AddConnectionPoint { id: p, connection_point: cp.clone() }];
    let role = |r: PointRole| {
        let cp = cp.clone();
        move |_: &Document| vec![Op::ModifyConnectionPoint { id: p, before: cp.clone(), after: ConnectionPoint { role: Some(r), ..cp.clone() } }]
    };
    let (plan, _) = three_way(base, role(PointRole::Supply), role(PointRole::Output));
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    assert_eq!((plan.conflicts[0].target.as_str(), plan.conflicts[0].source.as_str()), ("+ (supply)", "+ (output)"));
}

#[test]
fn an_enclosures_heat_merges_apart_from_its_size() {
    use ecad_model::geometry::units::Celsius;
    use ecad_model::objects::panel::{Enclosure, Size2, Size3};
    use ecad_model::objects::power::EnclosureHeat;
    use ecad_model::{EnclosureId, ListTag, Location, LocationId};
    let mut ids = IdAllocator::seeded(6);
    let (loc, e): (LocationId, EnclosureId) = (ids.fresh(), ids.fresh());
    let enc = Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0));
    let mut l = Ledger::new(1);
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(loc, ListTag::new("+CP1").unwrap()));
    l.commit(Author::User, "p", Op::of_project(&before, &after)).unwrap();
    let base = [Op::of_project(&before, &after), vec![Op::CreateEnclosure { id: e, enclosure: enc.clone() }]].concat();
    let modify = |f: fn(&mut Enclosure)| {
        let enc = enc.clone();
        move |_: &Document| {
            let mut x = enc.clone();
            f(&mut x);
            vec![Op::ModifyEnclosure { id: e, before: enc.clone(), after: x }]
        }
    };
    // A size on one side, an ambient on the other: both kept.
    let (plan, mut t) = three_way(
        base.clone(),
        modify(|x| x.size = Size3::new(800.0, 1200.0, 300.0)),
        modify(|x| x.heat = Some(EnclosureHeat { ambient: Some(Celsius(30.0)), ..EnclosureHeat::default() })),
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    t.commit(Author::User, "merge", plan.ops.clone()).unwrap();
    let x = &t.document().enclosures()[&e];
    assert_eq!((x.size.width.0, x.heat.as_ref().and_then(|h| h.ambient)), (800.0, Some(Celsius(30.0))));
    // An ambient on both sides: one conflict in words, not a dump of the record.
    let (plan, _) = three_way(
        base,
        modify(|x| x.heat = Some(EnclosureHeat { ambient: Some(Celsius(30.0)), ..EnclosureHeat::default() })),
        modify(|x| x.heat = Some(EnclosureHeat { ambient: Some(Celsius(35.0)), ..EnclosureHeat::default() })),
    );
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    let c = &plan.conflicts[0];
    assert!(c.what.ends_with("ambient"), "{}", c.what);
    assert!(c.id.ends_with("/heat.ambient"), "the id keeps its key: {}", c.id);
    assert_eq!((c.target.as_str(), c.source.as_str()), ("30 °C", "35 °C"));
}

/// Each limit, both sides: the value at the limit passes, one past it is a problem and is left out
/// of what a calculation uses.
#[test]
fn power_values_and_enclosure_heat_have_bounds_on_both_sides() {
    use ecad_model::geometry::units::{Celsius, Percent};
    use ecad_model::objects::power::{Climate, EnclosureHeat, HeatTransfer, HeaterNeed, MAX_OTHER_LOADS, OtherLoad};
    let d = |f: f64, s: f64| Some(Derating { from: Celsius(f), slope: Percent(s) });
    let cases: Vec<(&str, PowerValues, Option<&str>)> = vec![
        ("heat loss 0", PowerValues { heat_loss: Some(Watts(0.0)), ..PowerValues::default() }, None),
        ("heat loss 10 000", PowerValues { heat_loss: Some(Watts(10_000.0)), ..PowerValues::default() }, None),
        ("heat loss -50", PowerValues { heat_loss: Some(Watts(-50.0)), ..PowerValues::default() }, Some("heat loss")),
        ("heat loss 10 001", PowerValues { heat_loss: Some(Watts(10_001.0)), ..PowerValues::default() }, Some("heat loss")),
        ("current drawn 0.001", PowerValues { current_drawn: Some(Amps(0.001)), ..PowerValues::default() }, None),
        ("current drawn 0.0009", PowerValues { current_drawn: Some(Amps(0.0009)), ..PowerValues::default() }, Some("current drawn")),
        ("inrush 6 300", PowerValues { inrush: Some(Amps(6_300.0)), ..PowerValues::default() }, None),
        ("inrush 1e9", PowerValues { inrush: Some(Amps(1e9)), ..PowerValues::default() }, Some("inrush")),
        ("boost NaN", PowerValues { boost: Some(Amps(f64::NAN)), ..PowerValues::default() }, Some("boost")),
        ("derating -40 °C 20 %/K", PowerValues { derating: d(-40.0, 20.0), ..PowerValues::default() }, None),
        ("derating 90 °C 0 %/K", PowerValues { derating: d(90.0, 0.0), ..PowerValues::default() }, None),
        ("derating 91 °C", PowerValues { derating: d(91.0, 1.0), ..PowerValues::default() }, Some("derating")),
        ("derating 21 %/K", PowerValues { derating: d(40.0, 21.0), ..PowerValues::default() }, Some("derating")),
        ("fan 0.1", PowerValues { climate: Some(Climate::Fan { airflow: Some(0.1) }), ..PowerValues::default() }, None),
        ("fan 0.05", PowerValues { climate: Some(Climate::Fan { airflow: Some(0.05) }), ..PowerValues::default() }, Some("cooling or heating")),
        (
            "heater 10 001",
            PowerValues { climate: Some(Climate::Heater { power: Some(Watts(10_001.0)) }), ..PowerValues::default() },
            Some("cooling or heating"),
        ),
    ];
    for (what, v, bad) in cases {
        assert_eq!(v.problem().is_some(), bad.is_some(), "{what}: {:?}", v.problem());
        assert_eq!(v.ignored(), bad.into_iter().collect::<Vec<_>>(), "{what}");
        assert!(v.usable().problem().is_none(), "{what}: what is used is in range");
    }
    let t = |c: f64| Some(Celsius(c));
    let loads = |n: usize, w: f64| vec![OtherLoad { what: None, heat_loss: Watts(w) }; n];
    let heat: Vec<(&str, EnclosureHeat, Option<&str>)> = vec![
        ("ambient -60", EnclosureHeat { ambient: t(-60.0), ..EnclosureHeat::default() }, None),
        ("ambient 121", EnclosureHeat { ambient: t(121.0), ..EnclosureHeat::default() }, Some("ambient")),
        ("inside limit 120", EnclosureHeat { inside_limit: t(120.0), ..EnclosureHeat::default() }, None),
        ("inside limit -61", EnclosureHeat { inside_limit: t(-61.0), ..EnclosureHeat::default() }, Some("inside limit")),
        ("transfer 10 000 W/K", EnclosureHeat { transfer: Some(HeatTransfer::Typed(10_000.0)), ..EnclosureHeat::default() }, None),
        ("transfer 0 W/K", EnclosureHeat { transfer: Some(HeatTransfer::Typed(0.0)), ..EnclosureHeat::default() }, Some("heat transfer")),
        (
            "heater -61 °C",
            EnclosureHeat { heater: Some(HeaterNeed { min_ambient: Celsius(-61.0), min_inside: Celsius(5.0) }), ..EnclosureHeat::default() },
            Some("heater"),
        ),
        ("other loads at their limits", EnclosureHeat { other_loads: loads(MAX_OTHER_LOADS, 10_000.0), ..EnclosureHeat::default() }, None),
        ("one other load too many", EnclosureHeat { other_loads: loads(MAX_OTHER_LOADS + 1, 1.0), ..EnclosureHeat::default() }, Some("other loads")),
        ("an other load of -1 W", EnclosureHeat { other_loads: loads(1, -1.0), ..EnclosureHeat::default() }, Some("other loads")),
    ];
    for (what, v, bad) in heat {
        assert_eq!(v.problem().is_some(), bad.is_some(), "{what}: {:?}", v.problem());
        assert_eq!(v.ignored(), bad.into_iter().collect::<Vec<_>>(), "{what}");
        assert!(v.usable().problem().is_none(), "{what}");
    }
}

#[test]
fn diversity_groups_have_bounds_and_unique_names() {
    use ecad_model::geometry::units::Percent;
    use ecad_model::objects::power::{DiversityGroup, MAX_GROUPS, OnAtOnce, PowerSettings};
    let g = |name: &str, on: OnAtOnce| DiversityGroup { name: name.parse().unwrap(), on };
    let ok = |groups: Vec<DiversityGroup>| PowerSettings { groups }.problem().is_none();
    assert!(ok(vec![g("Valves", OnAtOnce::Count(1)), g("Lamps", OnAtOnce::Count(10_000))]));
    assert!(!ok(vec![g("Valves", OnAtOnce::Count(0))]));
    assert!(!ok(vec![g("Valves", OnAtOnce::Count(10_001))]));
    assert!(ok(vec![g("Valves", OnAtOnce::Factor(Percent(100.0)))]));
    assert!(!ok(vec![g("Valves", OnAtOnce::Factor(Percent(0.0)))]));
    assert!(!ok(vec![g("Valves", OnAtOnce::Factor(Percent(100.1)))]));
    assert!(!ok(vec![g("Valves", OnAtOnce::Count(2)), g("valves", OnAtOnce::Count(3))]), "a name twice, in any case");
    assert!(ok((0..MAX_GROUPS).map(|i| g(&format!("G{i}"), OnAtOnce::Count(1))).collect()));
    assert!(!ok((0..=MAX_GROUPS).map(|i| g(&format!("G{i}"), OnAtOnce::Count(1))).collect()));
}

#[test]
fn a_derating_reads_as_people_type_it() {
    for (typed, want) in [
        ("40C 2.5%/K", Some((40.0, 2.5))),
        ("40 °C 2.5 %/K", Some((40.0, 2.5))),
        ("40 °C 2.5%/K", Some((40.0, 2.5))),
        ("-10c 1%/k", Some((-10.0, 1.0))),
    ] {
        assert_eq!(Derating::read(typed).map(|d| (d.from.0, d.slope.0)), want, "{typed}");
    }
    for typed in ["", "40C", "2.5%/K", "forty C 2%/K", "40C x%/K"] {
        assert_eq!(Derating::read(typed), None, "{typed}");
    }
}

/// Each kind has its own figures, each kept apart, left out of the file while blank, and held to its range; a kind chosen
/// again keeps those the new one has too.
#[test]
fn a_cooler_or_heater_has_the_figures_of_its_kind() {
    use ecad_model::Word;
    use ecad_model::objects::power::{Climate, ClimateFigure, ClimateKind};
    for kind in ClimateKind::ALL.iter().copied() {
        assert_eq!((ClimateKind::named(kind.word()), ClimateKind::named(&kind.label().to_uppercase())), (Some(kind), Some(kind)));
        let blank = Climate::new(kind);
        assert_eq!(serde_json::to_string(&blank).unwrap(), format!("{{\"{}\":{{}}}}", kind.word()), "nothing typed, nothing written");
        for f in ClimateFigure::ALL.iter().copied() {
            let typed = blank.clone().with(f, Some(30.0));
            let has = blank.figures().contains(&f);
            assert_eq!(typed.figure(f), has.then_some(30.0), "{kind:?} {f:?}");
            let back: Climate = serde_json::from_str(&serde_json::to_string(&typed).unwrap()).unwrap();
            assert_eq!(back, typed);
            let (lo, hi) = f.range();
            for (v, ok) in [(lo, true), (hi, true), (lo - 1.0, false), (hi + 1.0, false), (f64::NAN, false)] {
                assert_eq!(blank.clone().with(f, Some(v)).problem().is_none(), ok || !has, "{kind:?} {f:?} {v}");
            }
        }
    }
    let fan = Climate::Fan { airflow: Some(100.0) };
    assert_eq!(fan.turned_into(ClimateKind::FilterFan), Climate::FilterFan { airflow: Some(100.0) });
    assert_eq!(fan.turned_into(ClimateKind::Heater), Climate::Heater { power: None }, "an airflow is no power");
}
