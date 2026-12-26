//! The currents of many breakers, terminals and loads on one supply are worked out in work that grows with their number:
//! twice as many take about twice the steps, not four times.

use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree;
use ecad_electrical::symbols::{StarterKey, catalogue::starter};
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, default_potential_id};
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Breaker, Load, PowerSupply, Protection, Psu, TerminalStrip};
use ecad_model::*;

type Point = (&'static str, Option<PointRole>, Option<Polarity>);

/// Terminal `n` (1 on) of the strip: its two sides.
type Terminal = (ConnectionPointId, ConnectionPointId);

#[derive(Default)]
struct Builder {
    doc: Document,
    devices: u128,
    points: u128,
    wires: u128,
}

impl Builder {
    fn new() -> Builder {
        let mut b = Builder::default();
        b.doc.edit_parts(|p| {
            let id = default_potential_id("0V");
            p.settings.wiring.potentials.retain(|p| p.id != id);
            p.settings.wiring.potentials.push(PotentialDef {
                id,
                name: "0V".parse().unwrap(),
                prefix: None,
                numbered: true,
                follows_incoming: false,
                checked: true,
                name_at_ends: false,
                supply: None,
                kind: Some(PotentialKind::Return),
                fed_by: None,
                protected_at: None,
                minimum_size: None,
                description: None,
            });
        });
        b
    }

    fn device(&mut self, device_type: DeviceType, points: &[Point]) -> Vec<ConnectionPointId> {
        self.devices += 1;
        let owner = DeviceId(self.devices);
        let ids: Vec<ConnectionPointId> = (1..=points.len() as u128).map(|i| ConnectionPointId(self.points + i)).collect();
        self.points += points.len() as u128;
        self.doc.edit_parts(|p| {
            p.devices.insert(owner, Device { device_type, ..Device::default() });
            for (id, (label, role, polarity)) in ids.iter().zip(points) {
                let point = ConnectionPoint {
                    owner: owner.into(),
                    label: Some(label.parse().unwrap()),
                    key: None,
                    accepts: Default::default(),
                    polarity: *polarity,
                    protective_earth: false,
                    not_used: false,
                    role: *role,
                    heading: None,
                };
                p.connection_points.insert(*id, point);
            }
        });
        ids
    }

    /// The + and the - of a power supply.
    fn supply(&mut self) -> Terminal {
        let psu = Psu { output_current: Some(Amps(40.0)), ..Psu::default() };
        let out = Some(PointRole::Output);
        let p = self.device(DeviceType::PowerSupply(PowerSupply::Psu(psu)), &[("+", out, Some(Polarity::Plus)), ("-", out, Some(Polarity::Minus))]);
        (p[0], p[1])
    }

    fn breaker(&mut self) -> Terminal {
        let p = self.device(
            DeviceType::Protection(Protection::Mcb(Breaker { rated_current: Some(Amps(2.0)), ..Breaker::default() })),
            &[("1", Some(PointRole::Supply), None), ("2", Some(PointRole::Output), None)],
        );
        (p[0], p[1])
    }

    fn load(&mut self) -> Terminal {
        let p = self.device(DeviceType::Load(Load { rated_current: Some(Amps(0.5)), ..Load::default() }), &[("X1", None, None), ("X2", None, None)]);
        (p[0], p[1])
    }

    /// A strip of `n` terminals.
    fn strip(&mut self, n: usize) -> Vec<Terminal> {
        let points = self.device(DeviceType::TerminalStrip(TerminalStrip::default()), &vec![("1", None, None); 2 * n]);
        let owner = DeviceId(self.devices);
        let terminals: Vec<Terminal> = points.chunks(2).map(|c| (c[0], c[1])).collect();
        self.doc.edit_parts(|p| {
            let definition = DefinitionId(1);
            p.definitions.insert(definition, starter(StarterKey::TerminalBlockDisconnect).definition().unwrap().clone());
            let style = Style { layer: LayerId(1), color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
            for (i, (a, b)) in terminals.iter().enumerate() {
                let n = i as u128 + 1;
                for (t, key) in [(a, ".1.1"), (b, ".1.2")] {
                    let point = p.connection_points.get_mut(t).unwrap();
                    (point.label, point.key) = (Some(n.to_string().parse().unwrap()), Some(key.parse().unwrap()));
                }
                let symbol = ItemKind::Symbol(SymbolInstance { definition, placement: Default::default() });
                p.items.insert(ItemId(n), Item::new(PageId(1), style.clone(), symbol));
                let rep = Representation {
                    subject: Subject::Device(owner),
                    page: PageId(1),
                    form: Form::Symbol,
                    role: Role::Part(PartRole::Head),
                    items: vec![ItemId(n)],
                    connection_points: [(*a, Default::default()), (*b, Default::default())].into(),
                    texts: Default::default(),
                    description: None,
                    locked: false,
                };
                p.representations.insert(RepresentationId(n), rep);
            }
        });
        terminals
    }

    fn wire(&mut self, a: ConnectionPointId, b: ConnectionPointId, potential: Option<&str>) {
        self.wires += 1;
        let mut wire = Wire::new(NetId(1), ConductorId(self.wires), a, b);
        wire.potential = potential.map(default_potential_id);
        self.doc.edit_parts(|p| p.wires.insert(WireId(self.wires), wire));
    }
}

/// `n` breakers, each fed from the one before, a load on each.
fn breakers(n: usize) -> Document {
    let mut b = Builder::new();
    let (mut from, mut back) = b.supply();
    for _ in 0..n {
        let ((line, out), (x1, x2)) = (b.breaker(), b.load());
        b.wire(from, line, None);
        b.wire(out, x1, None);
        b.wire(back, x2, Some("0V"));
        (from, back) = (line, x2);
    }
    b.doc
}

/// One breaker, and `n` loads fed over the terminals of one strip, joined one to the next.
fn terminals(n: usize) -> Document {
    let mut b = Builder::new();
    let (plus, mut back) = b.supply();
    let (line, mut from) = b.breaker();
    b.wire(plus, line, None);
    for (inside, outside) in b.strip(n) {
        let (x1, x2) = b.load();
        b.wire(from, inside, None);
        b.wire(outside, x1, None);
        b.wire(back, x2, Some("0V"));
        (from, back) = (inside, x2);
    }
    b.doc
}

/// `n` loads on one breaker, wired one from the next.
fn loads(n: usize) -> Document {
    let mut b = Builder::new();
    let (plus, mut back) = b.supply();
    let (line, mut from) = b.breaker();
    b.wire(plus, line, None);
    for _ in 0..n {
        let (x1, x2) = b.load();
        b.wire(from, x1, None);
        b.wire(back, x2, Some("0V"));
        (from, back) = (x1, x2);
    }
    b.doc
}

#[test]
fn twice_as_many_breakers_terminals_or_loads_take_twice_the_steps() {
    for (what, make) in [("breakers", breakers as fn(usize) -> Document), ("terminals", terminals), ("loads", loads)] {
        let steps = |n: usize| {
            let doc = make(n);
            let (tree, walked) = load_tree::counted(&doc);
            let (loads, summed) = NetLoads::counted(&doc, &tree);
            // The first wire out of the supply carries them all.
            let first = loads.wire(&doc, WireId(1)).unwrap().amps;
            assert!((first - n as f64 * 0.5).abs() < 1e-9, "{what}: {first} A for {n}");
            [("walked", walked), ("summed", summed)]
        };
        for ((part, few), (_, many)) in steps(100).into_iter().zip(steps(200)) {
            assert!(few >= 100, "{what}, {part}: {few} steps are not counted");
            assert!(many <= few * 21 / 10, "{what}, {part}: {few} steps for 100, {many} for 200");
        }
    }
}
