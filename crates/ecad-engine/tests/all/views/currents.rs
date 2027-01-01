//! What an edit works out again of the power and the currents: the circuits it reaches, whatever the size of the project;
//! and what is kept is what the whole project worked out from scratch gives.

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_electrical::circuits::kept::Kept;
use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::{RatedSubject, load_tree, power_checks};
use ecad_electrical::dev::{Counted, counted, worked_out};
use ecad_electrical::views::{EngineInputs, Pending, Views};
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, default_potential_id};
use ecad_model::document::book::Place;
use ecad_model::document::project::DesignationEntry;
use ecad_model::geometry::units::{Amps, Celsius, MilliAmps, Percent, Volts, Watts};
use ecad_model::naming::tag::TagState;
use ecad_model::objects::devices::{
    Breaker, Control, Load, Motor, MotorKind, Operator, OperatorKind, Output, PowerSupply, Protection, Psu, Sensing, Sensor, Switching,
};
use ecad_model::objects::loose_part::Qty;
use ecad_model::objects::panel::{Size2, Size3};
use ecad_model::objects::plc::{PlcNode, PlcSlot, PlcType};
use ecad_model::objects::power::{Derating, EnclosureHeat, HeatTransfer};
use ecad_model::*;
use serde_json::json;

use crate::common::H;

const OUT: Option<PointRole> = Some(PointRole::Output);
const IN: Option<PointRole> = Some(PointRole::Supply);

/// A document with its views, each edit followed as the program does.
struct P {
    ledger: Ledger,
    views: Views,
    last: u128,
    /// The length each wire is drawn with: one that has it is rated, with its volt drop.
    length: Option<Qty>,
}

type Points = Vec<ConnectionPointId>;

impl P {
    /// A supply of 24 V behind a breaker on L1, and `n` breakers of its own with a load on each: `2 n + 3` devices.
    fn new(n: usize) -> P {
        let mut p = P::empty();
        p.supply(n);
        p.views.checks(p.ledger.document(), 1e-6);
        p
    }

    /// `n` supplies, each as [`P::new`] draws one with four breakers and in an enclosure of its own. Their nets are apart, on
    /// the same potentials.
    fn areas(n: usize) -> P {
        let mut p = P::empty();
        for _ in 0..n {
            let before: BTreeSet<DeviceId> = p.doc().devices().keys().copied().collect();
            p.supply(4);
            let new = p.doc().devices().keys().filter(|c| !before.contains(c)).copied().collect();
            p.enclose(new);
        }
        p.views.checks(p.ledger.document(), 1e-6);
        p
    }

    /// With the supplies of the potentials, and no device.
    fn empty() -> P {
        // The checks of verify mode go through the whole project: not what is counted here.
        ecad_model::document::ledger::set_verify_every(1_000_000);
        let look = Arc::new(ecad_drawing_style::text::fonts::FontLook(ecad_model::look::FixedWidth));
        let views = Views::new(EngineInputs { lost_images: Arc::default(), look, registry: &ecad_drawing_style::REGISTRY });
        let mut p = P { ledger: Ledger::new(7), views, last: 0, length: None };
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
        p
    }

    fn supply(&mut self, n: usize) {
        let p = self;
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
        let (on, points) = self.points(id, points);
        (id, on, [vec![Op::CreateDevice { id, device: Device { device_type, ..Device::default() } }], points].concat())
    }

    /// The coil's points put on relay `id`.
    fn with_coil(&mut self, id: DeviceId) -> Points {
        let (on, ops) = self.points(id, &[("A1", None), ("A2", None)]);
        self.edit(ops);
        on
    }

    fn points(&mut self, id: DeviceId, points: &[(&str, Option<PointRole>)]) -> (Points, Vec<Op>) {
        let (mut on, mut ops) = (Vec::new(), Vec::new());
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
                test_pulse: None,
            };
            ops.push(Op::AddConnectionPoint { id: *on.last().unwrap(), connection_point: point });
        }
        (on, ops)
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
        let (id, op) = self.drawn(a, b, on);
        self.edit(vec![op]);
        id
    }

    fn drawn(&mut self, a: ConnectionPointId, b: ConnectionPointId, on: Option<&str>) -> (WireId, Op) {
        let (id, conductor) = (WireId(self.id()), ConductorId(self.id()));
        (
            id,
            Op::CreateWire {
                id,
                wire: Wire { potential: on.map(default_potential_id), length: self.length, ..Wire::new(NetId(1), conductor, a, b) },
            },
        )
    }

    fn deleted(&self, id: WireId) -> Op {
        Op::DeleteWire { id, wire: self.doc().wires()[&id].clone() }
    }

    fn wires_at(&self, t: ConnectionPointId) -> Vec<WireId> {
        self.doc().wires().iter().filter(|(_, w)| w.ends.contains(&t)).map(|(id, _)| *id).collect()
    }

    fn point(&self, id: DeviceId, label: &str) -> ConnectionPointId {
        self.doc().connection_points_of(id).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap().0
    }

    /// Device `id` taken away with the wires on it.
    fn cut_out(&self, id: DeviceId) -> Vec<Op> {
        let on: Vec<_> = self.doc().connection_points_of(id).map(|(t, x)| (t, x.clone())).collect();
        let wires: BTreeSet<WireId> = on.iter().flat_map(|(t, _)| self.wires_at(*t)).collect();
        let wires = wires.into_iter().map(|w| self.deleted(w));
        let points = on.into_iter().map(|(id, connection_point)| Op::RemoveConnectionPoint { id, connection_point });
        wires.chain(points).chain([Op::DeleteDevice { id, device: self.doc().devices()[&id].clone() }]).collect()
    }

    /// A contact placed on wire `id`, which becomes two.
    fn split(&mut self, id: WireId) -> Vec<Op> {
        let Wire { ends: [a, b], potential, .. } = self.doc().wires()[&id].clone();
        let (_, on, mut ops) = self.made(DeviceType::Switching(OperatorKind::Manual.empty()), &[("13", None), ("14", None)]);
        ops.push(self.deleted(id));
        for (a, b, on) in [(a, on[0], potential), (on[1], b, None)] {
            let (_, mut op) = self.drawn(a, b, None);
            if let Op::CreateWire { wire, .. } = &mut op {
                wire.potential = on;
            }
            ops.push(op);
        }
        ops
    }

    fn with_role(&self, id: ConnectionPointId, role: Option<PointRole>) -> Op {
        let before = self.doc().connection_points()[&id].clone();
        Op::ModifyConnectionPoint { id, after: ConnectionPoint { role, ..before.clone() }, before }
    }

    /// An enclosure that loses 2 W for each kelvin, with `devices` in it.
    fn enclose(&mut self, devices: Vec<DeviceId>) {
        let at = LocationId(self.id());
        let location = Location::new(at, ListTag::new(&format!("+CAB{}", self.doc().enclosures().len() + 1)).unwrap());
        let heat = EnclosureHeat { ambient: Some(Celsius(30.0)), transfer: Some(HeatTransfer::Typed(2.0)), ..EnclosureHeat::default() };
        let mut enclosure = Enclosure::new(at, Size3::new(800.0, 1200.0, 300.0), Size2::new(730.0, 1130.0));
        enclosure.heat = Some(heat);
        let id = EnclosureId(self.id());
        let mut ops = vec![Op::AddDesignation(DesignationEntry::Location(location)), Op::CreateEnclosure { id, enclosure }];
        for c in devices {
            ops.push(self.change(c, |d| {
                d.location = Place::manual(Some(at));
                d.datasheet.power.heat_loss = Some(Watts(3.0));
            }));
        }
        self.edit(ops);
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
        let fresh = Kept::build(self.ledger.document()).results;
        let kept = &self.views.rating(self.ledger.document()).results;
        assert_eq!(kept.len(), fresh.len(), "{what}: the wires rated");
        for (s, r) in &fresh {
            assert_eq!(kept.get(s), Some(r), "{what}: the rating of {s:?}");
        }
    }
}

fn drawing(i: usize) -> Load {
    if i.is_multiple_of(2) {
        Load { rated_current: Some(Amps(0.25 + (i % 7) as f64 / 8.0)), ..Load::default() }
    } else {
        Load { rated_power: Some(Watts(6.0 + (i % 5) as f64)), ..Load::default() }
    }
}

/// What each edit of a device or a wire works out, by name, in a project of `devices`.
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
    p.check("after the edits of devices");

    // The last of the chain, drawn as a device is: placed, then wired to what is there.
    let (rail, back) = (p.point(breakers[breakers.len() - 1], "1"), p.point(loads[loads.len() - 1], "X2"));
    let ((q, on_q), (x, on_x)) = (p.breaker(2.0), p.load(1));
    for (name, a, b, on) in [
        ("a breaker wired to its load", on_q[1], on_x[0], None),
        ("the load wired to 0V", back, on_x[1], Some("0V")),
        ("the breaker wired to 24V", rail, on_q[0], Some("24V")),
    ] {
        let (_, op) = p.drawn(a, b, on);
        out.push((name, p.edit(vec![op])));
    }
    let feed = p.wires_at(on_q[0])[0];
    let op = p.deleted(feed);
    out.push(("its feed deleted", p.edit(vec![op])));
    out.push(("the same undone, the feed back", p.undo()));
    let lead = p.wires_at(on_x[0])[0];
    let moved = vec![p.deleted(lead), p.drawn(on_q[1], p.point(new, "X1"), None).1];
    out.push(("a wire moved to another load", p.edit(moved)));
    out.push(("the same undone, the wire back", p.undo()));
    let ops = p.split(lead);
    out.push(("a contact placed on a wire", p.edit(ops)));
    let op = p.change(x, |d| d.device_type = DeviceType::Motor(motor(1)));
    out.push(("a wired load made a motor", p.edit(vec![op])));
    let op = p.with_role(on_q[1], None);
    out.push(("a point's role taken away", p.edit(vec![op])));
    out.push(("the same undone, the role back", p.undo()));
    let ops = p.cut_out(q);
    out.push(("a wired breaker deleted", p.edit(ops)));
    out.push(("the same undone, the breaker back", p.undo()));
    let ops = p.cut_out(loads[3]);
    out.push(("a load in the middle deleted, its 0V with it", p.edit(ops)));
    p.check("after the edits of wires");
    out
}

#[test]
fn an_edit_of_a_device_or_a_wire_works_out_the_circuits_it_reaches_alone() {
    let (few, many) = (worked_out_by_each(40), worked_out_by_each(400));
    println!("{few:?}\n{many:?}");
    assert_eq!(few, many, "as much in a project of 40 devices as in one of 400");
    for (name, n) in few {
        let none = ["a device that draws nothing placed", "the same undone", "a load described"].contains(&name);
        assert_eq!(n == 0, none, "{name}: {n}");
    }
}

/// The wire of a potential changed reads and rates its own wires again and those it feeds past a breaker, however many
/// others there are; no net is looked through for what feeds it.
#[test]
fn the_wire_of_a_potential_changed_reaches_its_own_wires_alone() {
    let of = |n: usize| {
        let mut p = P::empty();
        p.length = Some(Qty(3000));
        p.supply(n);
        p.views.checks(p.ledger.document(), 1e-6);
        let before = p.doc().settings().clone();
        let mut after = before.clone();
        for row in after.wiring.potentials.iter_mut().filter(|row| row.name.as_str() == "L1") {
            row.smallest_size = ecad_model::objects::wire::WireSize::parse("4");
            row.look.line_weight = Some(ecad_model::geometry::units::Mm(0.5));
        }
        let was = p.views.work();
        p.edit(vec![Op::SetProjectSettings { before, after }]);
        let work = p.views.work() - was;
        p.check("L1 has another wire");
        work
    };
    let (few, many) = (of(4), of(40));
    assert_eq!(few, many, "as much among 11 devices as among 83");
    assert_eq!((few.rated, few.fed), (2, 0), "the wire on L1 and the one past its breaker: {few:?}");
}

/// What is read for the power and the currents, and by what name it is said.
const READ: [(Counted, &str); 8] = [
    (Counted::Source, "sources"),
    (Counted::Net, "nets"),
    (Counted::Device, "devices"),
    (Counted::Wire, "wires"),
    (Counted::Point, "points"),
    (Counted::Return, "nets on the way back"),
    (Counted::Enclosed, "devices of an enclosure"),
    (Counted::PowerRows, "devices and enclosures for their rows"),
];

/// What each edit of a device or a wire reads, by name, in a project of `devices`.
fn read_by_each(devices: usize) -> Vec<(&'static str, [u64; READ.len()])> {
    let mut p = P::areas(devices / 11);
    for (what, name) in READ {
        assert!(counted(what) > 0, "the whole project worked out reads {name}");
    }
    let of = |p: &P, is: fn(&DeviceType) -> bool| -> Vec<DeviceId> {
        p.doc().devices().iter().filter(|(_, d)| is(&d.device_type)).map(|(c, _)| *c).collect()
    };
    let loads = of(&p, |t| matches!(t, DeviceType::Load(_)));
    let breakers = of(&p, |t| matches!(t, DeviceType::Protection(_)));
    let mut out = Vec::new();
    let mut edit = |p: &mut P, name: &'static str, ops: Option<Vec<Op>>| {
        let before = READ.map(|(what, _)| counted(what));
        match ops {
            Some(ops) => p.edit(ops),
            None => p.undo(),
        };
        let after = READ.map(|(what, _)| counted(what));
        out.push((name, std::array::from_fn(|i| after[i] - before[i])));
        p.check(name);
    };
    let (_, _, ops) = p.made(DeviceType::General, &[("1", None), ("2", None)]);
    edit(&mut p, "a device that draws nothing placed", Some(ops));
    let (x, on_x, ops) = p.made(DeviceType::Load(drawing(0)), &[("X1", None), ("X2", None)]);
    edit(&mut p, "a load placed", Some(ops));
    let op = p.change(x, |d| d.device_type = DeviceType::Load(drawing(1)));
    edit(&mut p, "its power typed", Some(vec![op]));
    let op = p.change(loads[1], |d| d.device_type = DeviceType::Load(drawing(3)));
    edit(&mut p, "the power of a wired load changed", Some(vec![op]));
    let op = p.change(breakers[1], |d| {
        d.device_type = DeviceType::Protection(Protection::Mcb(Breaker { rated_current: Some(Amps(6.0)), ..Breaker::default() }));
    });
    edit(&mut p, "a breaker rated", Some(vec![op]));
    let place = p.doc().devices()[&loads[0]].location;
    let op = p.change(x, |d| d.location = place);
    edit(&mut p, "a load put in an enclosure", Some(vec![op]));
    let mcb = Breaker { rated_current: Some(Amps(2.0)), ..Breaker::default() };
    let (q, on_q, ops) = p.made(DeviceType::Protection(Protection::Mcb(mcb)), &[("1", IN), ("2", OUT)]);
    edit(&mut p, "a breaker placed", Some(ops));
    let (rail, back) = (p.point(breakers[1], "1"), p.point(loads[0], "X2"));
    for (name, a, b, on) in [
        ("the breaker wired to its load", on_q[1], on_x[0], None),
        ("the load wired to 0V", back, on_x[1], Some("0V")),
        ("the breaker wired to 24V", rail, on_q[0], Some("24V")),
    ] {
        let (_, op) = p.drawn(a, b, on);
        edit(&mut p, name, Some(vec![op]));
    }
    let feed = p.wires_at(on_q[0])[0];
    let op = p.deleted(feed);
    edit(&mut p, "its feed deleted", Some(vec![op]));
    edit(&mut p, "the same undone, the feed back", None);
    let lead = p.wires_at(on_x[0])[0];
    let moved = vec![p.deleted(lead), p.drawn(on_q[1], p.point(loads[2], "X1"), None).1];
    edit(&mut p, "a wire moved to another load", Some(moved));
    edit(&mut p, "the same undone, the wire back", None);
    let ops = p.split(lead);
    edit(&mut p, "a contact placed on a wire", Some(ops));
    let op = p.with_role(on_q[1], None);
    edit(&mut p, "a point's role taken away", Some(vec![op]));
    edit(&mut p, "the same undone, the role back", None);
    let ops = p.cut_out(q);
    edit(&mut p, "a wired breaker deleted", Some(ops));
    edit(&mut p, "the same undone, the breaker back", None);
    let ops = p.cut_out(loads[1]);
    edit(&mut p, "a load in the middle deleted, its 0V with it", Some(ops));
    out
}

#[test]
fn an_edit_of_a_device_or_a_wire_reads_the_circuits_it_reaches_alone() {
    let (few, many) = (read_by_each(44), read_by_each(440));
    let mut more = Vec::new();
    for ((name, few), (_, many)) in few.iter().zip(&many) {
        println!("{name}: {few:?} {many:?}");
        for (i, (_, what)) in READ.iter().enumerate() {
            if many[i] > few[i] + 3 {
                more.push(format!("{name}: {} {what} read among 44 devices, {} among 440", few[i], many[i]));
            }
        }
    }
    assert!(more.is_empty(), "{more:#?}");
    let all: Vec<u64> = (0..READ.len()).map(|i| few.iter().map(|(_, n)| n[i]).sum()).collect();
    println!("in all: {all:?}");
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
    match rng.below(17) {
        12 | 13 => {
            let id = wires[rng.below(wires.len())];
            Some(p.split(id))
        }
        14 => Some(p.cut_out(devices[rng.below(devices.len())])),
        15 => {
            let role = [None, IN, OUT][rng.below(3)];
            let id = points[rng.below(points.len())];
            (doc.connection_points()[&id].role != role).then(|| vec![p.with_role(id, role)])
        }
        16 => {
            let id = devices[rng.below(devices.len())];
            let i = rng.below(9);
            let to = match rng.below(5) {
                0 => DeviceType::General,
                1 => DeviceType::Motor(motor(i)),
                2 => DeviceType::Switching(coil(i)),
                3 => DeviceType::Switching(OperatorKind::Manual.empty()),
                _ => DeviceType::Load(drawing(i)),
            };
            // A node's slots are taken off it first.
            let node = matches!(doc.devices()[&id].device_type, DeviceType::PlcNode(_));
            (!node).then(|| vec![p.change(id, |d| d.device_type = to)])
        }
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
            let on = [None, None, Some("24V"), Some("0V"), Some("L1")][rng.below(5)];
            (a != b).then(|| vec![p.drawn(a, b, on).1])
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
            let (what, a, b, i) = (rng.below(8), amps(rng), amps(rng), rng.below(9));
            let places: Vec<LocationId> = doc.enclosures().values().map(|e| e.location).collect();
            Some(vec![p.change(id, |d| match (what, &mut d.device_type) {
                (0, _) => d.description = Some(format!("Text {i}").parse().unwrap()),
                (1, _) => d.datasheet.power.current_drawn = a,
                (2, _) => (d.datasheet.power.inrush, d.datasheet.power.boost) = (a, b),
                (5, _) => d.datasheet.power.derating = a.map(|_| Derating { from: Celsius(20.0 + i as f64), slope: Percent(2.5) }),
                (6, _) => d.location = Place::manual(places.get(i).copied()),
                (7, _) => *d = d.with_tag(Some(&format!("-T{i}")), TagState::Fixed),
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
    if seed.is_multiple_of(2) {
        p = P::areas(3);
    } else {
        p.enclose(p.doc().devices().keys().copied().collect());
    }
    if seed.is_multiple_of(3) {
        let (object, key) = (ObjectRef::Project, "power.starts".to_string());
        p.edit(vec![Op::SetProperty { object, key, before: None, after: Some("all".to_string()) }]);
    }
    p.length = Some(Qty(3_000));
    let long = p.doc().wires().iter().map(|(id, w)| Op::ModifyWire { id: *id, before: w.clone(), after: Wire { length: p.length, ..w.clone() } });
    let long = long.collect();
    p.edit(long);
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
    for seed in [3, 5, 8, 10] {
        many_edits(seed * 0x9e37_79b9, 30);
    }
}

/// A lamp behind a breaker of its own on `on`, with the wire to the lamp and the breaker's points.
fn behind_a_breaker(p: &mut P, on: &str) -> (DeviceId, Points, Points, WireId) {
    let from = p.device(DeviceType::General, &[("1", None)]).1[0];
    let ((breaker, q), (_, x)) = (p.breaker(2.0), p.load(0));
    p.wire(from, q[0], Some(on));
    let past = p.wire(q[1], x[0], None);
    (breaker, q, x, past)
}

/// A wire past a breaker reads its supply through it, where its own trace does not go: a second potential joined to the
/// first there, and the breaker's sides told otherwise, reach it.
#[test]
fn a_wire_past_a_breaker_follows_what_its_supply_is_read_through() {
    let mut p = P::new(1);
    p.length = Some(Qty(3_000));
    let (breaker, q, _, _) = behind_a_breaker(&mut p, "24V");
    p.check("as drawn");
    let other = p.device(DeviceType::General, &[("1", None)]).1[0];
    p.wire(other, q[0], Some("L1"));
    p.check("24V joined to L1 before the breaker");
    p.undo();
    p.check("undone");
    let (line, load) = (p.point(breaker, "1"), p.point(breaker, "2"));
    let ops = vec![p.with_role(line, None)];
    p.edit(ops);
    p.check("the line side told no more");
    let ops = vec![p.with_role(load, None)];
    p.edit(ops);
    p.check("nor the load side");
    p.undo();
    p.undo();
    p.check("both undone");
}

/// A wire fed by two potentials takes its wire from neither, whichever they are; its supply still changes with them.
#[test]
fn a_wire_fed_by_two_potentials_follows_either() {
    let mut p = P::new(1);
    p.length = Some(Qty(3_000));
    let (_, near, x, past) = behind_a_breaker(&mut p, "24V");
    let (_, _, y, _) = behind_a_breaker(&mut p, "L1");
    p.wire(x[0], y[0], None);
    p.check("fed by both");
    let drop = |p: &mut P| p.views.rating(p.ledger.document()).results[&RatedSubject::Wire(past)].voltdrop.clone();
    let was = drop(&mut p);
    let wire = p.wires_at(near[0])[0];
    let before = p.doc().wires()[&wire].clone();
    let after = Wire { potential: Some(default_potential_id("0V")), ..before.clone() };
    p.edit(vec![Op::ModifyWire { id: wire, before, after }]);
    p.check("one of them another potential");
    assert_ne!(drop(&mut p), was, "its supply is another");
    p.undo();
    p.check("undone");
}

#[test]
#[ignore = "slow: 60 seeds of 120 edits, each held against the project worked out whole, about 2 minutes"]
fn what_is_kept_is_what_the_whole_project_gives_over_many_seeds() {
    for seed in 1..=60 {
        many_edits(seed * 0x9e37_79b9, 120);
    }
}

/// The Power rows, as they read.
fn power_rows(p: &P, kind: ecad_electrical::checks::Kind) -> Vec<String> {
    p.views.kept_checks().unwrap().rows().filter(|c| c.kind == kind).map(|c| c.what()).collect()
}

#[test]
fn a_source_follows_what_warms_the_place_it_is_in() {
    use ecad_electrical::checks::Kind::PowerOver;
    let mut p = P::areas(2);
    let is_supply = |d: &Device| matches!(d.device_type, DeviceType::PowerSupply(_));
    let supply = p.doc().devices().iter().find(|(_, d)| is_supply(d)).map(|(c, _)| *c).unwrap();
    let derating = Some(Derating { from: Celsius(40.0), slope: Percent(5.0) });
    let op = p.change(supply, |d| d.datasheet.power.derating = derating);
    p.edit(vec![op]);
    p.check("a supply that is derated above 40 °C");
    assert_eq!(power_rows(&p, PowerOver), Vec::<String>::new());
    let at = p.doc().devices()[&supply].location;
    let (heater, _, mut ops) = p.made(DeviceType::General, &[]);
    if let Some(Op::CreateDevice { device, .. }) = ops.first_mut() {
        device.location = at;
        device.datasheet.power.heat_loss = Some(Watts(100.0));
    }
    p.edit(ops);
    p.check("a device of 100 W put in with it");
    assert_eq!(power_rows(&p, PowerOver).len(), 1, "it gives nothing in {:?}", at);
    let op = p.change(heater, |d| d.location = Place::manual(None));
    p.edit(vec![op]);
    p.check("the device taken out of the enclosure");
    assert_eq!(power_rows(&p, PowerOver), Vec::<String>::new());
    let aid = Aid::Box(LocationBox { location: at.id(), panel_temperature: Some(Celsius(70.0)), ..LocationBox::default() });
    let id = AidId(p.id());
    p.edit(vec![Op::CreateAid { id, aid }]);
    p.check("a location box of 70 °C");
    assert_eq!(power_rows(&p, PowerOver).len(), 1);
    p.undo();
    p.check("the box undone");
    assert_eq!(power_rows(&p, PowerOver), Vec::<String>::new());
}

#[test]
fn a_load_names_the_sources_that_feed_it_as_they_are_called_now() {
    use ecad_electrical::checks::Kind::PowerTwoSources;
    let mut p = P::new(2);
    let of = |p: &P, is: fn(&DeviceType) -> bool| -> Vec<DeviceId> {
        p.doc().devices().iter().filter(|(_, d)| is(&d.device_type)).map(|(c, _)| *c).collect()
    };
    let breakers = of(&p, |t| matches!(t, DeviceType::Protection(_)));
    let load = of(&p, |t| matches!(t, DeviceType::Load(_)))[0];
    let (from, to) = (p.point(breakers[2], "2"), p.point(load, "X1"));
    p.wire(from, to, None);
    for name in ["-Q7", "-Q8"] {
        let op = p.change(breakers[2], |d| *d = d.with_tag(Some(name), TagState::Fixed));
        p.edit(vec![op]);
        p.check(name);
        let rows = power_rows(&p, PowerTwoSources);
        assert!(!rows.is_empty() && rows.iter().all(|r| r.contains(name)), "{name}: {rows:?}");
    }
}

#[test]
fn a_list_is_told_the_devices_that_draw_another_current_since_it_was_read() {
    let mut p = P::new(4);
    let load = p.doc().devices().iter().find(|(_, d)| matches!(d.device_type, DeviceType::Load(_))).map(|(c, _)| *c).unwrap();
    let first = p.views.kept_power().unwrap().drawn_now();
    assert_eq!(p.views.kept_power().unwrap().redrawn_since(first), Some(BTreeSet::new()));
    let op = p.change(load, |d| d.description = Some("Pump".parse().unwrap()));
    p.edit(vec![op]);
    assert_eq!(p.views.kept_power().unwrap().drawn_now(), first, "a text draws nothing");
    for i in 0..40 {
        let op = p.change(load, |d| d.device_type = DeviceType::Load(Load { rated_current: Some(Amps(1.0 + i as f64)), ..Load::default() }));
        p.edit(vec![op]);
        if i == 1 {
            let told = p.views.kept_power().unwrap().redrawn_since(first).expect("two edits ago");
            assert!(told.contains(&load) && told.len() < p.doc().devices().len(), "{told:?}");
        }
    }
    assert_eq!(p.views.kept_power().unwrap().redrawn_since(first), None, "too many edits ago: the list is read whole");
}

#[test]
fn two_wires_that_run_together_do_so_no_more_in_a_cable() {
    let mut p = P::new(2);
    let before = p.doc().settings().clone();
    let mut after = before.clone();
    for row in after.wiring.potentials.iter_mut().filter(|row| ["L1", "L2"].contains(&row.name.as_str())) {
        row.supply = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: Some(Volts(400.0)), frequency: None });
    }
    p.edit(vec![Op::SetProjectSettings { before, after }]);
    let (_, feed) = p.device(DeviceType::General, &[("1", None), ("2", None), ("3", None)]);
    let mcb = DeviceType::Protection(Protection::Mcb(Breaker::default()));
    let (_, q) = p.device(mcb, &[("1", IN), ("3", IN), ("2", OUT), ("4", OUT)]);
    let (_, s) = p.device(DeviceType::Switching(OperatorKind::Manual.empty()), &[("1", None), ("2", None), ("3", None), ("4", None)]);
    p.wire(feed[0], q[0], Some("L1"));
    p.wire(feed[1], q[1], Some("L2"));
    let run = [p.wire(q[2], s[0], None), p.wire(q[3], s[2], None)];
    for (i, from) in [(0, s[1]), (2, s[3])] {
        let (_, x) = p.load(i);
        p.wire(from, x[0], None);
        p.wire(feed[2], x[1], Some("N"));
    }
    p.check("as drawn");
    let mut cable = Cable::default();
    for w in run {
        cable.add_core(Core::on_wire(w, None));
    }
    let id = CableId(p.id());
    p.edit(vec![Op::CreateCable { id, cable }]);
    p.check("in a cable");
    p.undo();
    p.check("out of it again");
}

/// What each command of drawing one more circuit works out, by name, on a page of `circuits`: each a breaker with a lamp on it.
fn worked_out_by_commands(circuits: usize) -> Vec<(&'static str, u64)> {
    ecad_model::document::ledger::set_verify_every(1_000_000);
    let mut h = H::new(0x0255_0909);
    let circuit = |h: &mut H, x: f64| {
        h.run("place", json!({"symbol": "mcb1", "at": [x, 100.0]})).unwrap();
        h.run("place", json!({"symbol": "lamp", "at": [x, 40.0]})).unwrap()["device"].clone()
    };
    for i in 0..circuits {
        let x = 20.0 + 20.0 * i as f64;
        let lamp = circuit(&mut h, x);
        h.run("setprop", json!({"device": lamp, "key": "rating.current", "value": "2 A"})).unwrap();
        h.wire_pp(&[(x, 95.0), (x, 45.0)]).unwrap();
    }
    h.run("checks", json!({})).unwrap();
    let mut out = Vec::new();
    let x = 20.0 + 20.0 * circuits as f64;
    let mut count = |h: &mut H, name: &'static str, run: &mut dyn FnMut(&mut H)| {
        let before = worked_out();
        run(h);
        h.cfg(|p| p.catch_up());
        out.push((name, worked_out() - before));
        h.checks_as_built(name);
    };
    count(&mut h, "a breaker and a lamp placed", &mut |h| drop(circuit(h, x)));
    count(&mut h, "the wire between them", &mut |h| drop(h.wire_pp(&[(x, 95.0), (x, 45.0)]).unwrap()));
    count(&mut h, "a push button placed on the wire", &mut |h| {
        let wires = h.doc().wires().len();
        h.run("place", json!({"symbol": "pbno", "at": [x, 70.0]})).unwrap();
        assert_eq!(h.doc().wires().len(), wires + 1, "the wire is two");
    });
    count(&mut h, "the same undone", &mut |h| drop(h.run("undo", json!({})).unwrap()));
    count(&mut h, "the wire undone", &mut |h| drop(h.run("undo", json!({})).unwrap()));
    out
}

#[test]
fn drawing_and_wiring_a_device_by_command_works_out_its_own_circuit_alone() {
    let (few, many) = (worked_out_by_commands(3), worked_out_by_commands(12));
    println!("{few:?}\n{many:?}");
    assert_eq!(few, many, "as much beside 12 circuits as beside 3");
    assert!(few.iter().all(|(_, n)| *n > 0), "{few:?}");
}

/// A size or colour set on one wire, and given back, works out no device's current again, and the checks are as built new.
#[test]
fn a_wires_value_set_by_hand_and_given_back_works_out_no_current_again() {
    // The debug build's own check of the kept views works everything out: not while counting.
    ecad_model::document::ledger::set_verify_every(1_000_000);
    let mut h = H::new(0x0255_0910);
    for x in [20.0, 40.0, 60.0] {
        h.run("place", json!({"symbol": "mcb1", "at": [x, 100.0]})).unwrap();
        let lamp = h.run("place", json!({"symbol": "lamp", "at": [x, 40.0]})).unwrap()["device"].clone();
        h.run("setprop", json!({"device": lamp, "key": "rating.current", "value": "2 A"})).unwrap();
        h.wire_pp(&[(x, 95.0), (x, 45.0)]).unwrap();
    }
    h.run("checks", json!({})).unwrap();
    let wire = h.doc().wires().keys().next().unwrap().hex();
    for (key, value) in [("size", "6"), ("colours", "BK")] {
        for value in [json!(value), json!(null)] {
            let before = worked_out();
            h.run("setprop", json!({"wire": wire, "key": key, "value": value})).unwrap();
            h.cfg(|p| p.catch_up());
            assert_eq!(worked_out() - before, 0, "{key} {value}");
            h.checks_as_built(&format!("{key} {value}"));
        }
    }
}

/// A supply of 24 V, and past the device -K10 the potential 24V-S, with volts and no Fed by, on the breaker -Q05 and a load.
struct Behind {
    p: P,
    /// 24V-S.
    potential: PotentialId,
    supply: DeviceId,
    /// Where 24V comes to -K10.
    lead_to: ConnectionPointId,
    /// The wire on 24V-S, and the one past -Q05.
    on: WireId,
    past: WireId,
}

fn behind(relay: DeviceType, kind: PotentialKind) -> Behind {
    let mut h = H::new(1);
    h.rate_panel_wire("0.5", 6.0);
    h.run("wiresize", json!({"wire_type": "Panel wire", "size": "0.5", "resistance": 20})).unwrap();
    let (wire, panel) = (StyleCatalogue::Wire, StyleRef::Builtin("panel".into()));
    let figures = ecad_model::registry::styles::record(&h.doc(), StyleLayer::Project, wire, &panel).unwrap().clone();
    let mut p = P::empty();
    p.length = Some(Qty(500_000));
    p.edit(vec![Op::SetStyle { layer: StyleLayer::Project, catalogue: wire, id: panel, before: None, after: Some(figures) }]);
    p.supply(2);
    let behind = PotentialId(p.id());
    let before = p.doc().settings().clone();
    let mut after = before.clone();
    let mut row = after.wiring.potential("24V").unwrap().clone();
    (row.id, row.name, row.kind) = (behind, "24V-S".parse().unwrap(), Some(kind));
    after.wiring.potentials.push(row);
    p.edit(vec![Op::SetProjectSettings { before, after }]);
    let supply = *p.doc().devices().iter().find(|(_, d)| matches!(d.device_type, DeviceType::PowerSupply(_))).unwrap().0;
    let (k, on_relay) = p.device(relay, &[("13", None), ("14", None)]);
    let ((breaker, q), (_, x)) = (p.breaker(2.0), p.load(0));
    for (c, tag) in [(k, "-K10"), (breaker, "-Q05")] {
        let op = p.change(c, |d| *d = d.with_tag(Some(tag), TagState::Fixed));
        p.edit(vec![op]);
    }
    let (fed, Op::CreateWire { wire, .. }) = p.drawn(on_relay[1], q[0], None) else { unreachable!() };
    p.edit(vec![Op::CreateWire { id: fed, wire: Wire { potential: Some(behind), ..wire } }]);
    let past = p.wire(q[1], x[0], None);
    let back = p.point(supply, "-");
    p.wire(back, x[1], Some("0V"));
    p.views.checks(p.ledger.document(), 1e-6);
    Behind { p, potential: behind, supply, lead_to: on_relay[0], on: fed, past }
}

impl Behind {
    /// Potential `name`, as `like` is.
    fn potential_like(&mut self, like: &str, name: &str) -> PotentialId {
        let id = PotentialId(self.p.id());
        let before = self.p.doc().settings().clone();
        let mut after = before.clone();
        let row = after.wiring.potential(like).unwrap().clone();
        after.wiring.potentials.push(PotentialDef { id, name: name.parse().unwrap(), ..row });
        self.p.edit(vec![Op::SetProjectSettings { before, after }]);
        id
    }

    /// The contact 13/14 of -K10 is drawn on a page, and its coil is on 24V.
    fn contact_drawn(&mut self) {
        let k = self.p.doc().connection_points()[&self.lead_to].device().unwrap();
        let (page, rep) = (PageId(self.p.id()), RepresentationId(self.p.id()));
        let at = ["13", "14"].map(|l| self.p.point(k, l)).into_iter().zip([Pt::new(0.0, 10.0), Pt::new(0.0, 0.0)]).collect();
        let contact = Representation {
            subject: Subject::Device(k),
            page,
            form: Form::Drawn,
            role: Role::Part(PartRole::Contact),
            items: Vec::new(),
            connection_points: at,
            texts: Default::default(),
            description: None,
            locked: false,
            draws: Default::default(),
        };
        let coil = self.p.with_coil(k);
        self.p.edit(vec![
            Op::AddPage { id: page, page: Page::titled("Contacts").unwrap(), index: 0 },
            Op::LinkRepresentation { id: rep, rep: contact },
        ]);
        let (rail, back) = (self.p.point(self.supply, "+"), self.p.point(self.supply, "-"));
        self.p.wire(rail, coil[0], Some("24V"));
        self.p.wire(back, coil[1], Some("0V"));
    }

    /// What Checks and the load list say, whether the way to the supply is not known, and the kept rows of the volt drop. The
    /// wires take what 24V-S says, however it is fed.
    fn says(&mut self, what: &str) -> (Vec<String>, Vec<String>, bool) {
        use ecad_electrical::checks::{Check, Kind};
        use ecad_electrical::styles::wire::{WireDraws, WireFrom};
        let Behind { p, potential, on, past, .. } = self;
        let draws = WireDraws::new(p.doc());
        let from = [*on, *past].map(|w| draws.given(p.doc(), w));
        assert_eq!(from, [Some(WireFrom::Potential(*potential)), Some(WireFrom::FedBy(*potential))], "{what}");
        p.check(what);
        let tree = load_tree::tree(p.doc());
        let list = ecad_electrical::circuits::power_command::unreached_rows(p.doc(), &tree);
        let list: Vec<String> = list.into_iter().map(|r| format!("{} {}", r.device, r.why.unwrap_or_default())).collect();
        let drop = p.views.from_supply(p.ledger.document(), ecad_electrical::circuits::RatedSubject::Wire(*past)).unwrap();
        let look = Arc::new(ecad_drawing_style::text::fonts::FontLook(ecad_model::look::FixedWidth));
        let mut fresh = Views::new(EngineInputs { lost_images: Arc::default(), look, registry: &ecad_drawing_style::REGISTRY });
        fresh.checks(p.ledger.document(), 1e-6);
        let drops = |v: &Views| -> Vec<String> {
            let of = |c: &&Check| c.kind == Kind::VoltdropLoad;
            v.kept_checks().unwrap().rows().filter(of).map(|c| c.said.english()).collect()
        };
        assert_eq!(drops(&p.views), drops(&fresh), "{what}: the rows of the volt drop");
        assert!(drops(&fresh).len() == 3, "{what}: {:?}", drops(&fresh));
        (power_rows(p, Kind::PowerPotentialUnfed), list, drop.missing.way)
    }
}

/// With nothing drawn to the safety relay a supply comes in there; once 24V is, 24V-S is no source: the load list and Checks
/// both say that the breaker behind it is on no supply, and the volt drop there is at least what is known. With its Fed by set
/// it is on that supply.
#[test]
fn a_potential_something_drawn_leads_to_is_no_source() {
    let mut b = behind(DeviceType::General, PotentialKind::Safety);
    assert_eq!(b.says("nothing drawn to it"), (vec![], vec![], false), "the supply comes in there");
    let rail = b.p.point(b.supply, "+");
    let lead = b.p.wire(rail, b.lead_to, Some("24V"));
    let not_fed =
        (vec!["24V-S: 1 net reaches no supply; set Fed by".to_string()], vec!["-Q05 on 24V-S, which no one supply gives".to_string()], true);
    assert_eq!(b.says("24V drawn to it"), not_fed);
    let before = b.p.doc().settings().clone();
    let mut after = before.clone();
    after.wiring.potentials.iter_mut().filter(|r| r.id == b.potential).for_each(|r| r.fed_by = Some(b.supply));
    b.p.edit(vec![Op::SetProjectSettings { before, after }]);
    assert_eq!(b.says("its Fed by set"), (vec![], vec![], true), "on that supply, by a way that is not drawn");
    b.p.undo();
    assert_eq!(b.says("undone"), not_fed);
    let op = b.p.deleted(lead);
    b.p.edit(vec![op]);
    assert_eq!(b.says("24V drawn to it no more"), (vec![], vec![], false));
}

/// A contact is followed, a switch's and a relay's, so 24V-S behind it is on the supply of 24V: no row, the whole way known,
/// its load is one of the supply's, and the relay is no load there. Its wires still take what 24V-S says. Behind a contact that
/// a safety relay leads to it is on no supply, as what the safety relay gives is not known.
#[test]
fn a_control_potential_behind_a_contact_is_on_the_supply_that_leads_there() {
    let below = |b: &Behind| {
        let tree = load_tree::tree(b.p.doc());
        let of = tree.sources.iter().filter(|(k, _)| k.device == b.supply).map(|(_, (_, walk))| walk.branches.len());
        of.sum::<usize>()
    };
    let known = (vec![], vec![], false);
    for operator in [OperatorKind::Manual, OperatorKind::Coil] {
        let mut b = behind(DeviceType::Switching(operator.empty()), PotentialKind::Control);
        if operator == OperatorKind::Coil {
            b.contact_drawn();
        }
        assert_eq!((b.says("nothing drawn to it"), below(&b)), (known.clone(), 2), "{operator:?}: the supply comes in there");
        let rail = b.p.point(b.supply, "+");
        let lead = b.p.wire(rail, b.lead_to, Some("24V"));
        assert_eq!((b.says("24V drawn to it"), below(&b)), (known.clone(), 3), "{operator:?}: -Q05 is a branch of the supply");
        let op = b.p.deleted(lead);
        b.p.edit(vec![op]);
        assert_eq!((b.says("24V drawn to it no more"), below(&b)), (known.clone(), 2), "{operator:?}");

        let (_, safety) = b.p.device(DeviceType::General, &[("S1", None), ("S2", None)]);
        let from_safety = b.potential_like("24V-S", "24V-R");
        let (id, Op::CreateWire { wire, .. }) = b.p.drawn(safety[1], b.lead_to, None) else { unreachable!() };
        b.p.edit(vec![Op::CreateWire { id, wire: Wire { potential: Some(from_safety), ..wire } }]);
        assert_eq!(b.says("a safety relay before it"), known, "{operator:?}: the supply comes in there");
        b.p.wire(rail, safety[0], Some("24V"));
        let not_fed =
            (vec!["24V-R: 1 net reaches no supply; set Fed by".to_string()], vec!["-Q05 on 24V-R, which no one supply gives".to_string()], true);
        assert_eq!((b.says("24V drawn to the safety relay"), below(&b)), (not_fed, 2), "{operator:?}");
    }
}
