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

fn power(dissipation: f64) -> PowerValues {
    PowerValues {
        dissipation: Some(Watts(dissipation)),
        supply_current: Some(Amps(0.5)),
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
    assert!(c.what.ends_with("dissipation"), "{}", c.what);
    assert_eq!((c.target.as_str(), c.source.as_str()), ("12 W", "15 W"));
    assert!(c.choices.contains(&Choice::Source));
}
