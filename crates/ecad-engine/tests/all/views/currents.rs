//! What an edit works out again of the power and the currents: the circuits it reaches, whatever the size of the project;
//! and what is kept is what the whole project worked out from scratch gives.

use std::sync::Arc;

use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::{load_tree, power_checks};
use ecad_electrical::dev::worked_out;
use ecad_electrical::views::{EngineInputs, Pending, Views};
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::default_potential_id;
use ecad_model::geometry::units::{Amps, MilliAmps, Percent, Volts, Watts};
use ecad_model::objects::devices::{
    Breaker, Control, Load, Motor, MotorKind, Operator, OperatorKind, Output, PowerSupply, Protection, Psu, Sensing, Sensor, Switching,
};
use ecad_model::objects::plc::{PlcNode, PlcSlot, PlcType};
use ecad_model::*;

const OUT: Option<PointRole> = Some(PointRole::Output);
const IN: Option<PointRole> = Some(PointRole::Supply);

/// A document with its views, each edit followed as the program does.
struct P {
    ledger: Ledger,
    views: Views,
    last: u128,
}

type Points = Vec<ConnectionPointId>;

impl P {
    /// A supply of 24 V behind a breaker on L1, and `n` breakers of its own with a load on each: `2 n + 2` devices.
    fn new(n: usize) -> P {
        // The checks of verify mode go through the whole project: not what is counted here.
        ecad_model::document::ledger::set_verify_every(1_000_000);
        let look = Arc::new(ecad_drawing_style::text::fonts::FontLook(ecad_model::look::FixedWidth));
        let views = Views::new(EngineInputs { lost_images: Arc::default(), look, registry: &ecad_drawing_style::REGISTRY });
        let mut p = P { ledger: Ledger::new(7), views, last: 0 };
        let before = p.doc().settings().clone();
        let mut after = before.clone();
        for row in &mut after.wiring.potentials {
            match row.name.as_str() {
                "24V" => row.supply = Some(Supply::Dc { nominal: Volts(24.0) }),
                "L1" => row.supply = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None }),
                _ => {}
            }
        }
        p.edit(vec![Op::SetProjectSettings { before, after }]);
        let (_, main) = p.breaker(10.0);
        let line = p.device(DeviceType::General, &[("1", None)]).1[0];
        let psu = Psu { output_current: Some(Amps(40.0)), input_current: Some(Amps(5.0)), ..Psu::default() };
        let (_, psu) = p.device(DeviceType::PowerSupply(PowerSupply::Psu(psu)), &[("L", IN), ("+", OUT), ("-", OUT)]);
        p.wire(line, main[0], Some("L1"));
        p.wire(main[1], psu[0], None);
        let (mut from, mut back) = (psu[1], psu[2]);
        for i in 0..n {
            let ((_, q), (_, x)) = (p.breaker(2.0), p.load(i));
            p.wire(from, q[0], Some("24V"));
            p.wire(q[1], x[0], None);
            p.wire(back, x[1], Some("0V"));
            (from, back) = (q[0], x[1]);
        }
        p.views.checks(p.ledger.document(), 1e-6);
        p
    }

    fn id(&mut self) -> u128 {
        self.last += 1;
        self.last
    }

    /// Make `ops`, and catch up with them: what was worked out for it.
    fn edit(&mut self, ops: Vec<Op>) -> u64 {
        let pending = self.views.begin(self.ledger.document(), &ops);
        self.ledger.commit(Author::User, "Edit", ops).unwrap();
        let made = self.ledger.log().last().map(|t| t.ops.clone()).unwrap();
        self.follow(&made, pending)
    }

    fn undo(&mut self) -> u64 {
        let ops = self.ledger.undo_ops().unwrap();
        let pending = self.views.begin(self.ledger.document(), &ops);
        self.ledger.undo(Author::User).unwrap();
        self.follow(&ops, pending)
    }

    fn follow(&mut self, ops: &[Op], pending: Pending) -> u64 {
        let before = worked_out();
        self.views.finish(self.ledger.document(), ops, pending);
        self.views.catch_up(self.ledger.document());
        worked_out() - before
    }

    fn doc(&self) -> &Document {
        self.ledger.document()
    }

    fn made(&mut self, device_type: DeviceType, points: &[(&str, Option<PointRole>)]) -> (DeviceId, Points, Vec<Op>) {
        let id = DeviceId(self.id());
        let mut ops = vec![Op::CreateDevice { id, device: Device { device_type, ..Device::default() } }];
        let mut on = Vec::new();
        for (label, role) in points {
            on.push(ConnectionPointId(self.id()));
            let point = ConnectionPoint {
                owner: id.into(),
                label: Some(label.parse().unwrap()),
                key: None,
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                role: *role,
                heading: None,
                seat: None,
            };
            ops.push(Op::AddConnectionPoint { id: *on.last().unwrap(), connection_point: point });
        }
        (id, on, ops)
    }

    fn device(&mut self, device_type: DeviceType, points: &[(&str, Option<PointRole>)]) -> (DeviceId, Points) {
        let (id, on, ops) = self.made(device_type, points);
        self.edit(ops);
        (id, on)
    }

    fn breaker(&mut self, amps: f64) -> (DeviceId, Points) {
        let mcb = Breaker { rated_current: Some(Amps(amps)), ..Breaker::default() };
        self.device(DeviceType::Protection(Protection::Mcb(mcb)), &[("1", IN), ("2", OUT)])
    }

    /// Load `i`: by turns its current is typed, or its power.
    fn load(&mut self, i: usize) -> (DeviceId, Points) {
        self.device(DeviceType::Load(drawing(i)), &[("X1", None), ("X2", None)])
    }

    fn wire(&mut self, a: ConnectionPointId, b: ConnectionPointId, on: Option<&str>) -> WireId {
        let (id, conductor) = (WireId(self.id()), ConductorId(self.id()));
        let wire = Wire { potential: on.map(default_potential_id), ..Wire::new(NetId(1), conductor, a, b) };
        self.edit(vec![Op::CreateWire { id, wire }]);
        id
    }

    fn change(&mut self, id: DeviceId, change: impl FnOnce(&mut Device)) -> Op {
        let before = self.doc().devices()[&id].clone();
        let mut after = before.clone();
        change(&mut after);
        Op::ModifyDevice { id, before, after }
    }

    /// What is kept is what the project worked out whole gives.
    fn check(&mut self, what: &str) {
        let tree = load_tree::tree(self.doc());
        let kept = self.views.kept_power().expect("caught up");
        for (k, walk) in &tree.sources {
            assert_eq!(kept.tree().sources.get(k), Some(walk), "{what}: what {} feeds", k.device.hex());
        }
        assert_eq!(kept.tree(), &tree, "{what}: the load tree");
        assert_eq!(**kept.loads(), NetLoads::of(self.doc(), &tree), "{what}: the currents");
        assert_eq!(self.views.verify(self.ledger.document()), Vec::<String>::new(), "{what}");
        let said = |rows: Vec<ecad_electrical::checks::Check>| rows.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>();
        let rows = power_checks::checks(self.doc());
        let kinds: Vec<_> = rows.iter().map(|c| c.kind).collect();
        let kept = self.views.kept_checks().unwrap().rows().filter(|c| kinds.contains(&c.kind)).cloned().collect();
        assert_eq!(said(kept), said(rows), "{what}: the rows of Power and Heat");
    }
}

fn drawing(i: usize) -> Load {
    if i.is_multiple_of(2) {
        Load { rated_current: Some(Amps(0.25 + (i % 7) as f64 / 8.0)), ..Load::default() }
    } else {
        Load { rated_power: Some(Watts(6.0 + (i % 5) as f64)), ..Load::default() }
    }
}

/// What each edit of a device works out, by name, in a project of `devices`.
fn worked_out_by_each(devices: usize) -> Vec<(&'static str, u64)> {
    let mut p = P::new(devices / 2 - 1);
    let loads: Vec<DeviceId> = p.doc().devices().iter().filter(|(_, d)| matches!(d.device_type, DeviceType::Load(_))).map(|(c, _)| *c).collect();
    let breakers: Vec<DeviceId> =
        p.doc().devices().iter().filter(|(_, d)| matches!(d.device_type, DeviceType::Protection(_))).map(|(c, _)| *c).collect();
    let mut out = Vec::new();
    let (_, _, plain) = p.made(DeviceType::General, &[("1", None), ("2", None)]);
    let (new, _, load) = p.made(DeviceType::Load(drawing(0)), &[("X1", None), ("X2", None)]);
    out.push(("a device that draws nothing placed", p.edit(plain)));
    out.push(("the same undone", p.undo()));
    out.push(("a load placed", p.edit(load)));
    let op = p.change(new, |d| d.device_type = DeviceType::Load(drawing(2)));
    out.push(("its current changed", p.edit(vec![op])));
    for (name, i) in [("the current of a wired load changed", 0), ("the power of a wired load changed", 1)] {
        let op = p.change(loads[i], |d| d.device_type = DeviceType::Load(drawing(i + 2)));
        out.push((name, p.edit(vec![op])));
    }
    let op = p.change(loads[2], |d| d.description = Some("Pump".parse().unwrap()));
    out.push(("a load described", p.edit(vec![op])));
    let op = p.change(breakers[1], |d| {
        d.device_type = DeviceType::Protection(Protection::Mcb(Breaker { rated_current: Some(Amps(6.0)), ..Breaker::default() }));
    });
    out.push(("a breaker rated", p.edit(vec![op])));
    p.check("after them all");
    out
}

#[test]
fn an_edit_of_a_device_works_out_the_circuits_it_reaches_alone() {
    let (few, many) = (worked_out_by_each(40), worked_out_by_each(400));
    println!("{few:?}\n{many:?}");
    assert_eq!(few, many, "as much in a project of 40 devices as in one of 400");
    for (name, n) in few {
        let none = ["a device that draws nothing placed", "the same undone", "a load described"].contains(&name);
        assert_eq!(n == 0, none, "{name}: {n}");
    }
}

/// Numbers that come the same every time.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// Motor `i`: its current is typed, worked out from its supply's voltage, or not known.
fn motor(i: usize) -> Motor {
    let power = Some(Watts(370.0 + 10.0 * i as f64));
    let figures = Motor { rated_power: power, power_factor: Some(0.8), efficiency: Some(Percent(80.0)), ..Motor::empty(MotorKind::SinglePhase) };
    match i % 3 {
        0 => Motor { rated_current: Some(Amps(1.0 + i as f64)), ..Motor::empty(MotorKind::SinglePhase) },
        1 => figures,
        _ => Motor { efficiency: None, ..figures },
    }
}

fn coil(i: usize) -> Switching {
    let power = (!i.is_multiple_of(3)).then_some(Watts(1.0 + i as f64));
    Switching { operator: Operator::Coil(Control { power, voltage: None }), ..OperatorKind::Coil.empty() }
}

fn slot(node: Option<DeviceId>, i: usize) -> PlcSlot {
    PlcSlot {
        node,
        plc_type: if i.is_multiple_of(4) { PlcType::Cpu(Default::default()) } else { PlcSlot::default().plc_type },
        power: (!i.is_multiple_of(3)).then_some(Watts(1.0 + i as f64)),
        backplane_current_drawn: (!i.is_multiple_of(2)).then_some(MilliAmps(50.0 * i as f64)),
        backplane_capacity: i.is_multiple_of(4).then_some(MilliAmps(1000.0)),
        ..PlcSlot::default()
    }
}

/// One of many edits: a device made, changed or taken away, a wire drawn or taken away.
fn any_edit(p: &mut P, rng: &mut Rng) -> Option<Vec<Op>> {
    let doc = p.doc();
    let devices: Vec<DeviceId> = doc.devices().keys().copied().collect();
    let points: Vec<ConnectionPointId> = doc.connection_points().keys().copied().collect();
    let wires: Vec<WireId> = doc.wires().keys().copied().collect();
    let amps = |rng: &mut Rng| (rng.below(4) > 0).then(|| Amps((1 + rng.below(80)) as f64 / 8.0));
    match rng.below(12) {
        0 => Some(p.made(DeviceType::Load(drawing(rng.below(9))), &[("X1", None), ("X2", None)]).2),
        1 => {
            let mcb = Breaker { rated_current: amps(rng), ..Breaker::default() };
            Some(p.made(DeviceType::Protection(Protection::Mcb(mcb)), &[("1", IN), ("2", OUT)]).2)
        }
        2 => {
            let psu = Psu { output_current: amps(rng), input_current: amps(rng), ..Psu::default() };
            Some(p.made(DeviceType::PowerSupply(PowerSupply::Psu(psu)), &[("L", IN), ("+", OUT), ("-", OUT)]).2)
        }
        3 => {
            let node = devices.iter().copied().find(|c| matches!(p.doc().devices()[c].device_type, DeviceType::PlcNode(_)));
            let (kind, points): (_, &[(&str, Option<PointRole>)]) = match rng.below(9) {
                0 => (DeviceType::General, &[("1", None), ("2", None)]),
                1 => (DeviceType::Motor(motor(rng.below(9))), &[("U", None), ("N", None)]),
                2 => (DeviceType::Switching(coil(rng.below(9))), &[("A1", None), ("A2", None)]),
                3 | 4 => (DeviceType::Switching(OperatorKind::Manual.empty()), &[("13", None), ("14", None)]),
                5 => (DeviceType::Sensor(Box::new(Sensor::empty(Sensing::default(), Output::Pnp))), &[("+", None), ("-", None), ("OUT", None)]),
                6 => (DeviceType::Protection(Protection::Rcbo(Default::default())), &[("1", IN), ("N1", IN), ("2", OUT), ("N2", OUT)]),
                7 => (DeviceType::PlcNode(PlcNode::default()), &[]),
                _ => (DeviceType::PlcSlot(slot(node, rng.below(9))), &[("L+", None), ("M", None)]),
            };
            Some(p.made(kind, points).2)
        }
        4 | 5 => {
            let (a, b) = (points[rng.below(points.len())], points[rng.below(points.len())]);
            let on = [None, None, Some("24V"), Some("0V"), Some("L1")][rng.below(5)].map(default_potential_id);
            let (id, conductor) = (WireId(p.id()), ConductorId(p.id()));
            (a != b).then(|| vec![Op::CreateWire { id, wire: Wire { potential: on, ..Wire::new(NetId(1), conductor, a, b) } }])
        }
        6 => {
            let id = wires[rng.below(wires.len())];
            Some(vec![Op::DeleteWire { id, wire: doc.wires()[&id].clone() }])
        }
        7 => {
            let id = devices[rng.below(devices.len())];
            let on: Vec<_> = doc.connection_points_of(id).map(|(t, x)| (t, x.clone())).collect();
            if on.iter().any(|(t, _)| !doc.ends_at(*t).is_empty()) {
                return None;
            }
            let gone = on.into_iter().map(|(id, connection_point)| Op::RemoveConnectionPoint { id, connection_point });
            let device = doc.devices()[&id].clone();
            Some(gone.chain([Op::DeleteDevice { id, device }]).collect())
        }
        _ => {
            let id = devices[rng.below(devices.len())];
            let (what, a, b, i) = (rng.below(5), amps(rng), amps(rng), rng.below(9));
            Some(vec![p.change(id, |d| match (what, &mut d.device_type) {
                (0, _) => d.description = Some(format!("Text {i}").parse().unwrap()),
                (1, _) => d.datasheet.power.current_drawn = a,
                (2, _) => (d.datasheet.power.inrush, d.datasheet.power.boost) = (a, b),
                (_, DeviceType::Load(l)) => *l = drawing(i),
                (_, DeviceType::Protection(Protection::Mcb(m))) => m.rated_current = a,
                (_, DeviceType::PowerSupply(PowerSupply::Psu(s))) => (s.output_current, s.input_current) = (a, b),
                (3, DeviceType::Sensor(s)) if s.no_load_current.is_none() => s.output = [Output::Pnp, Output::Npn, Output::Contact][i % 3],
                (_, DeviceType::Sensor(s)) if s.output.is_powered() => s.no_load_current = a.map(|a| MilliAmps(a.0)),
                (_, DeviceType::Motor(m)) => *m = motor(i),
                (_, DeviceType::Switching(s)) if s.operator != Operator::Manual => *s = coil(i),
                (_, DeviceType::PlcSlot(m)) => *m = slot(m.node, i),
                _ => d.datasheet.power.heat_loss = Some(Watts(i as f64)),
            })])
        }
    }
}

fn many_edits(seed: u64, edits: usize) {
    let (mut p, mut rng) = (P::new(6), Rng(seed));
    p.check("as built");
    let mut undone = 0;
    for i in 0..edits {
        if rng.below(4) == 0 {
            let what = format!("seed {seed}, edit {i} undoes {:?}", p.ledger.undo_ops());
            p.undo();
            undone += 1;
            p.check(&what);
        } else if let Some(ops) = any_edit(&mut p, &mut rng) {
            let what = format!("seed {seed}, edit {i}: {ops:?}");
            p.edit(ops);
            p.check(&what);
        }
    }
    assert!(undone > edits / 8);
}

#[test]
fn what_is_kept_is_what_the_whole_project_gives_after_any_edit_and_undo() {
    for seed in [3, 5, 8] {
        many_edits(seed * 0x9e37_79b9, 30);
    }
}

#[test]
#[ignore = "slow: 60 seeds of 120 edits, each held against the project worked out whole, about 2 minutes"]
fn what_is_kept_is_what_the_whole_project_gives_over_many_seeds() {
    for seed in 1..=60 {
        many_edits(seed * 0x9e37_79b9, 120);
    }
}
