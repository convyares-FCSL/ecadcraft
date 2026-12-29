//! Power's sums on a load tree given by hand (made-up values): a load reached on two nets loads
//! both, a diversity group typed in two cases is one group, a branch's draw is "its loads", a
//! branch with no data counts as no data, a capacity of 0 is over, a loop of branches is a row, and a
//! potential fed by a device that is not a source says so.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::checks::Kind;
use ecad_electrical::circuits::budget::{self, CurrentFrom, Options};
use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree::{LoadTree, SourceKey, SourceType, To, Walk};
use ecad_electrical::circuits::{power_checks, power_command};
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Load, PowerSupply, Psu};
use ecad_model::objects::power::{DiversityGroup, OnAtOnce};
use ecad_model::{ConnectionPointId, Device, DeviceId, DeviceType, Document, NetKey};

fn load(amps: f64, group: Option<&str>) -> Device {
    let mut d = Device { device_type: DeviceType::Load(Load { rated_current: Some(Amps(amps)), ..Load::default() }), ..Device::default() };
    d.datasheet.power.diversity_group = group.map(|g| g.parse().unwrap());
    d
}

fn psu(output: Option<f64>) -> Device {
    Device { device_type: DeviceType::PowerSupply(PowerSupply::Psu(Psu { output_current: output.map(Amps), ..Psu::default() })), ..Device::default() }
}

fn key(d: u128) -> SourceKey {
    SourceKey { device: DeviceId(d), output: None }
}

fn doc(devices: Vec<(u128, Device)>) -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|parts| {
        for (id, d) in devices {
            parts.devices.insert(DeviceId(id), d);
        }
    });
    doc
}

fn nets(ns: &[u64]) -> BTreeSet<NetKey> {
    ns.iter().map(|n| NetKey(*n)).collect()
}

fn tree(sources: Vec<(u128, SourceType, Walk)>) -> LoadTree {
    LoadTree { sources: sources.into_iter().map(|(d, ty, w)| (key(d), (ty, w))).collect(), ..LoadTree::default() }
}

#[test]
fn a_load_reached_on_two_nets_loads_both_and_a_shared_net_once() {
    // -G01 (1) feeds a 2 A load (10) on its nets 1 and 2 (L and N, no kinds set), and a 3 A load
    // (11) on nets 3 and 4, both crossed from net 5.
    let d = doc(vec![(1, psu(Some(10.0))), (10, load(2.0, None)), (11, load(3.0, None))]);
    let to = |t: u128, net: u64, x: u128| (ConnectionPointId(t), To::Net(NetKey(net), ConnectionPointId(x)));
    let w = Walk {
        nets: nets(&[1, 2, 3, 4, 5]),
        loads: BTreeMap::from([(DeviceId(10), nets(&[1, 2])), (DeviceId(11), nets(&[3, 4]))]),
        parent: BTreeMap::from([(NetKey(3), NetKey(5)), (NetKey(4), NetKey(5))]),
        at: BTreeMap::from([(NetKey(5), vec![to(51, 3, 30), to(52, 4, 40)]), (NetKey(3), vec![to(30, 5, 51)]), (NetKey(4), vec![to(40, 5, 52)])]),
        ..Walk::default()
    };
    let t = tree(vec![(1, SourceType::PowerSupply, w)]);
    let l = NetLoads::of(&d, &t);
    assert_eq!((l.net(NetKey(1)), l.net(NetKey(2))), (Some(2.0), Some(2.0)), "the neutral carries it too");
    assert_eq!((l.net(NetKey(3)), l.net(NetKey(4))), (Some(3.0), Some(3.0)));
    assert_eq!(l.net(NetKey(5)), Some(3.0), "counted once on the net both lead back to");
}

#[test]
fn a_diversity_group_typed_in_another_case_is_the_same_group() {
    let mut devices = vec![(1, psu(Some(10.0)))];
    for i in 0..3 {
        devices.push((10 + i, load(1.0, Some("Valves"))));
        devices.push((20 + i, load(1.0, Some("valves"))));
    }
    let mut d = doc(devices.clone());
    d.edit_parts(|parts| {
        parts.settings.power.groups.push(DiversityGroup { name: "Valves".parse().unwrap(), on: OnAtOnce::Count(4) });
    });
    let w = Walk { loads: devices.iter().skip(1).map(|(id, _)| (DeviceId(*id), nets(&[1]))).collect(), nets: nets(&[1]), ..Walk::default() };
    let t = tree(vec![(1, SourceType::PowerSupply, w)]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    let s = &b.sources[&key(1)];
    assert!((s.current_drawn - 4.0).abs() < 1e-9, "four of the six count, not three of each: {}", s.current_drawn);
    assert_eq!(s.groups.len(), 1, "{:?}", s.groups);
    assert_eq!(s.groups[0].name, "Valves");
}

#[test]
fn a_branchs_draw_is_its_loads_and_a_branch_with_no_data_is_no_data() {
    // An MCB (1) feeds an MCB (2) with a 2 A load, and a power supply (3) with no input data and a
    // 1 A load.
    let mcb = Device::default();
    let d = doc(vec![(1, mcb.clone()), (2, mcb), (3, psu(Some(5.0))), (10, load(2.0, None)), (11, load(1.0, None))]);
    let top = Walk {
        nets: nets(&[1]),
        branches: BTreeSet::from([key(2), key(3)]),
        branch_nets: BTreeMap::from([(key(2), nets(&[1])), (key(3), nets(&[1]))]),
        ..Walk::default()
    };
    let w2 = Walk { nets: nets(&[2]), loads: BTreeMap::from([(DeviceId(10), nets(&[2]))]), ..Walk::default() };
    let w3 = Walk { nets: nets(&[3]), loads: BTreeMap::from([(DeviceId(11), nets(&[3]))]), ..Walk::default() };
    let t = tree(vec![(1, SourceType::Mcb, top), (2, SourceType::Mcb, w2), (3, SourceType::PowerSupply, w3)]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    let s = &b.sources[&key(1)];
    let draw = |k: &SourceKey| s.branches.iter().find(|x| x.key == *k).unwrap();
    assert_eq!(draw(&key(2)).from, CurrentFrom::Branch);
    assert_eq!(draw(&key(2)).from.words(), "its loads");
    assert!(draw(&key(3)).from.is_missing(), "{:?}", draw(&key(3)).from);
    assert_eq!(s.no_data, 1, "the power supply with no input data");
}

#[test]
fn a_load_of_two_breakers_counts_once_in_the_supply_above_both() {
    // -G01 (1) feeds the MCBs 2 and 3, side by side to a 2 A load (10); 3 feeds a 1 A load (11) too.
    let mcb = Device::default();
    let d = doc(vec![(1, psu(Some(10.0))), (2, mcb.clone()), (3, mcb), (10, load(2.0, None)), (11, load(1.0, None))]);
    let top = Walk {
        nets: nets(&[1]),
        branches: BTreeSet::from([key(2), key(3)]),
        branch_nets: BTreeMap::from([(key(2), nets(&[1])), (key(3), nets(&[1]))]),
        ..Walk::default()
    };
    let w2 = Walk { nets: nets(&[2]), loads: BTreeMap::from([(DeviceId(10), nets(&[2]))]), ..Walk::default() };
    let w3 = Walk { nets: nets(&[2]), loads: BTreeMap::from([(DeviceId(10), nets(&[2])), (DeviceId(11), nets(&[2]))]), ..Walk::default() };
    let t = tree(vec![(1, SourceType::PowerSupply, top), (2, SourceType::Mcb, w2), (3, SourceType::Mcb, w3)]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    let runs = |k: u128| b.sources[&key(k)].current_drawn;
    assert_eq!((runs(1), runs(2), runs(3)), (3.0, 2.0, 3.0));
    assert_eq!(NetLoads::of(&d, &t).net(NetKey(1)), Some(3.0));
}

#[test]
fn a_capacity_of_0_with_a_load_is_over() {
    let d = doc(vec![(1, psu(Some(0.0))), (10, load(1.0, None))]);
    let w = Walk { nets: nets(&[1]), loads: BTreeMap::from([(DeviceId(10), nets(&[1]))]), ..Walk::default() };
    let t = tree(vec![(1, SourceType::PowerSupply, w)]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    assert_eq!(power_command::check_word(&b.sources[&key(1)], 0.8, false), "over");
    let rows = power_checks::checks_with(&d, &t);
    assert!(rows.iter().any(|c| c.kind == Kind::PowerOver && c.which().ends_with("loads draw 1 A; its capacity is 0 A")), "{rows:?}");
}

#[test]
fn a_loop_of_branches_is_a_row_and_leaves_the_same_draw_out_every_time() {
    // -G01 (1) and -G02 (2) feed each other, each with a 1 A load.
    let d = doc(vec![(1, psu(Some(10.0))), (2, psu(Some(10.0))), (10, load(1.0, None)), (11, load(1.0, None))]);
    let w = |own: u64, other: u128, l: u128| Walk {
        nets: nets(&[own]),
        loads: BTreeMap::from([(DeviceId(l), nets(&[own]))]),
        branches: BTreeSet::from([key(other)]),
        branch_nets: BTreeMap::from([(key(other), nets(&[own]))]),
        ..Walk::default()
    };
    let t = tree(vec![(1, SourceType::PowerSupply, w(1, 2, 10)), (2, SourceType::PowerSupply, w(2, 1, 11))]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    assert_eq!(b.loops, BTreeSet::from([(key(2), key(1))]), "-G02's draw on -G01 is the one left out");
    assert_eq!(budget::budget(&d, &t, Options::default(), &|_| None), b, "the same every time");
    assert!(b.sources.values().all(|s| s.partial), "each draws at least what is given");
    let rows = power_checks::checks_with(&d, &t);
    assert_eq!(rows.iter().filter(|c| c.kind == Kind::PowerLoop).count(), 1, "{rows:?}");
}

#[test]
fn a_value_out_of_range_from_a_file_made_elsewhere_is_not_used_and_is_a_row() {
    let mut l = load(1.0, None);
    l.datasheet.power.inrush = Some(Amps(1e9));
    let d = doc(vec![(1, psu(Some(10.0))), (10, l)]);
    let w = Walk { nets: nets(&[1]), loads: BTreeMap::from([(DeviceId(10), nets(&[1]))]), ..Walk::default() };
    let t = tree(vec![(1, SourceType::PowerSupply, w)]);
    let b = budget::budget(&d, &t, Options::default(), &|_| None);
    assert!((b.sources[&key(1)].inrush - 1.0).abs() < 1e-9, "the inrush of 1e9 A is not used: {}", b.sources[&key(1)].inrush);
    let rows = power_checks::checks_with(&d, &t);
    let r: Vec<_> = rows.iter().filter(|c| c.kind == Kind::PowerValueIgnored).collect();
    assert_eq!(r.len(), 1, "{rows:?}");
    assert!(r[0].which().ends_with("inrush is out of range and is not used"), "{}", r[0].which());
}

#[test]
fn a_potential_fed_by_a_device_that_is_not_a_source_names_it() {
    use ecad_model::connectivity::wiring::PotentialDef;
    let mut lamp = load(1.0, None);
    lamp.tag = ecad_model::naming::tag::TagSlot::of_text(Some("-P01"), ecad_model::naming::tag::TagState::Fixed);
    // -G01 (1) feeds a net of its own; the lamp's TEST1 net reaches no supply.
    let mut d = doc(vec![(1, psu(Some(5.0))), (10, lamp)]);
    d.edit_parts(|parts| {
        parts.settings.wiring.potentials.push(PotentialDef {
            id: ecad_model::connectivity::wiring::default_potential_id("TEST1"),
            name: "TEST1".parse().unwrap(),
            prefix: None,
            numbered: true,
            follows_incoming: false,
            checked: true,
            name_at_ends: false,
            supply: None,
            kind: None,
            fed_by: Some(DeviceId(10)),
            protected_at: None,
            wire_type: None,
            colours: None,
            smallest_size: None,
            look: Default::default(),
            test_pulse: None,
            description: None,
        });
    });
    let mut t = tree(vec![(1, SourceType::PowerSupply, Walk { nets: nets(&[1]), ..Walk::default() })]);
    t.unfed.insert("TEST1".to_string(), 1);
    let rows = power_checks::checks_with(&d, &t);
    let r: Vec<_> = rows.iter().filter(|c| c.kind == Kind::PowerPotentialUnfed).collect();
    assert_eq!(r.len(), 1, "{rows:?}");
    assert!(r[0].which().ends_with("Fed by -P01, which is not a source"), "{}", r[0].which());
}
