//! Drawings read into circuits: symbols placed and wired as the program does it, and what each becomes.

pub(super) mod plc;
mod polarity;
mod unfed;
pub(super) mod values;

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::connectors::commands::{ConnectorInput, plan_connector};
use ecad_electrical::continuations::ArrowSymbol;
use ecad_electrical::defaults::connectors::ConnectorSide;
use ecad_electrical::devices::placing::{Target, plan_place};
use ecad_electrical::devices::tags::TagHigh;
use ecad_electrical::plc::commands::{RestAt, plan_rest};
use ecad_electrical::plc::node::SlotKind;
use ecad_electrical::plc::terminals::read_rows;
use ecad_electrical::symbols::catalogue::{self, STARTERS, starter};
use ecad_electrical::symbols::commands;
use ecad_electrical::symbols::project::PROJECT_SYMBOLS;
use ecad_electrical::symbols::{Kind as Joins, StarterKey as K};
use ecad_electrical::terminal_strips::commands::terminal_strips::level_symbol;
use ecad_electrical::terminal_strips::terminal_blocks;
use ecad_electrical::wires::placing::plan_tagless;
use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar};
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, default_potential_id};
use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts as V, Watts};
use ecad_model::naming::tag::TagState;
use ecad_model::objects::devices::{
    self as devices, BlockFunction, Control, CurrentRange, Fuse, MotorKind, Operator, PowerSupply, Protection, Psu, Switching, TripCurve,
};
use ecad_model::objects::plc::PlcSlot;
use ecad_model::objects::styles::StyleRef;
use ecad_model::objects::styles::connector::ConnectorLayout;
use ecad_model::{
    Aid, Author, Color, ConnectionPointDef, ConnectionPointId, Definition, DeviceGroup, DeviceId, DeviceType, Document, IdAllocator, Layer, LayerId,
    Ledger, Op, Origin, Page, PageId, PartRole, Passes, Placement, PointKey, PointLabel, PotentialId, Pt, Route, RouteEnd, RouteId, Style, WireId,
};
use ecad_simulation::model::{Breaker, Device as Tried, Hand, Kind, Moves, Point, Shows, Unknown, Volts, Way};
use ecad_simulation::read::{Is, Read, read};

/// A project being drawn: symbols placed on its three pages, lines between their points, and the potentials the wires carry.
pub(super) struct Board {
    ledger: Ledger,
    ids: IdAllocator,
    high: TagHigh,
    /// Where the next symbol goes: each on a place of its own, further down.
    next: f64,
    carried: Vec<(ConnectionPointId, &'static str)>,
    edits: Vec<Box<dyn FnOnce(&mut ecad_model::DocumentParts)>>,
}

/// The kind of a line with supply `supply`.
pub(super) fn line_kind(supply: Supply) -> PotentialKind {
    match supply {
        Supply::Ac1 { .. } | Supply::Ac3 { .. } => PotentialKind::Phase,
        Supply::Dc { nominal } if nominal.0 < 0.0 => PotentialKind::DcMinus,
        Supply::Dc { .. } => PotentialKind::DcPlus,
    }
}

/// A device and the labels of its points.
pub(super) type At = (DeviceId, &'static str);

impl Board {
    pub(super) fn new() -> Board {
        Board::seeded(11)
    }

    /// A project whose ids are made from `seed`.
    fn seeded(seed: u64) -> Board {
        let mut ledger = Ledger::new(7);
        let mut setup = vec![Op::AddLayer { id: LayerId(1), layer: Layer { name: "0".parse().unwrap() } }];
        setup.extend((1..=3).map(|n| Op::AddPage { id: PageId(n), page: Page::titled(n.to_string()).unwrap(), index: n as usize - 1 }));
        ledger.commit(Author::User, "Set up", setup).unwrap();
        Board { ledger, ids: IdAllocator::seeded(seed), high: TagHigh::default(), next: 0.0, carried: Vec::new(), edits: Vec::new() }
    }

    fn style() -> Style {
        Style { layer: LayerId(1), color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 }
    }

    fn placement(&mut self) -> Placement {
        self.next -= 50.0;
        Placement { origin: Pt::new(0.0, self.next), ..Placement::default() }
    }

    fn commit(&mut self, ops: Vec<Op>) {
        let passes = Passes { first: Some(&ecad_electrical::terminal_strips::items::follow), last: None };
        self.ledger.commit_extended(Author::User, "Draw", ops, None, passes).unwrap();
    }

    pub(super) fn doc(&self) -> &Document {
        self.ledger.document()
    }

    fn try_place(&mut self, page: u128, key: K, target: Target) -> Result<(DeviceId, Vec<ConnectionPointId>), String> {
        let at = self.placement();
        let plan = plan_place(&self.ledger, &mut self.ids, &mut self.high, PageId(page), Self::style(), starter(key), at, target);
        let plan = plan.map_err(|e| e.to_string())?;
        self.commit(plan.ops);
        Ok((plan.component, plan.connection_points.into_iter().map(|(_, _, t)| t).collect()))
    }

    /// Symbol `key` on `page` as a device of its own.
    pub(super) fn place(&mut self, page: u128, key: K) -> DeviceId {
        self.try_place(page, key, Target::New(None)).unwrap().0
    }

    /// The symbol of `c` draws `count` of what repeats in it.
    pub(super) fn draws(&mut self, c: DeviceId, count: usize) {
        let copy = self.doc().representations_of(ecad_model::Subject::Device(c)).next().unwrap().0;
        let how = ecad_electrical::symbols::draws::DrawsParams { copy, count: Some(count), contacts: None, closed_in: None };
        let (_, ops) = ecad_electrical::symbols::draws::plan(self.ledger.document(), &mut self.ids, how).unwrap();
        self.commit(ops);
    }

    /// A device on `page` drawn with a symbol of the project's own called `name`, with these points: nothing says what it is.
    pub(super) fn own(&mut self, page: u128, name: &str, labels: &[&str]) -> DeviceId {
        let at = self.placement();
        let found = self.doc().definitions().iter().find(|(_, d)| d.name == name).map(|(id, d)| (*id, d.clone()));
        let (id, own) = found.unwrap_or_else(|| {
            let like = starter(K::Lamp).iso_definition().unwrap();
            let mut own = Definition { graphics: like.graphics.clone(), ..Definition::new(name.parse().unwrap()) };
            for (i, label) in labels.iter().enumerate() {
                let (key, at) = (PointKey::def(label), Pt::new(5.0 * i as f64, 5.0));
                own.connection_points.push(ConnectionPointDef { key, label: PointLabel::new(label).ok(), at, ..like.connection_points[0].clone() });
                own.connection_points[i].polarity = None;
            }
            own.part_role = PartRole::Head;
            let content_hash = ecad_file::definition_hash(&own).unwrap();
            own.origin = Some(Origin { library: PROJECT_SYMBOLS, definition: self.ids.fresh(), library_seq: 1, content_hash });
            let id = self.ids.fresh();
            self.commit(vec![Op::EmbedDefinition { id, definition: own.clone() }]);
            (id, own)
        });
        let plan = commands::plan_place(&self.ledger, &mut self.ids, &mut self.high, PageId(page), Self::style(), id, &own, at, None, None);
        let plan = plan.unwrap();
        self.commit(plan.ops);
        plan.component
    }

    /// Symbol `key` on `page` as one more of device `of`: its points.
    pub(super) fn add(&mut self, page: u128, key: K, of: DeviceId) -> Vec<ConnectionPointId> {
        self.try_place(page, key, Target::Join(of)).unwrap().1
    }

    /// Terminal `key` at position `position` of strip `strip`, a new one when none is given: the strip.
    pub(super) fn terminal(&mut self, page: u128, key: K, strip: Option<DeviceId>, position: &str) -> DeviceId {
        let (at, s, doc, mut ops) = (self.placement(), starter(key), self.doc().clone(), Vec::new());
        let definition = catalogue::embedded(self.doc(), s).unwrap_or_else(|| {
            let id = self.ids.fresh();
            ops.push(Op::EmbedDefinition { id, definition: s.iso_definition().unwrap().clone() });
            id
        });
        let strip = strip.unwrap_or_else(|| {
            let id = self.ids.fresh();
            ops.push(Op::CreateDevice { id, device: terminal_blocks::new_block_device(s, definition) });
            id
        });
        let page = PageId(page);
        level_symbol(&doc, &mut self.ids, page, Self::style(), definition, s, strip, position, at, Default::default(), &mut ops).unwrap();
        self.commit(ops);
        strip
    }

    /// A slot of a PLC of type `m`, tagged `tag`, on no page yet. `rows` are its terminals as pasted from a sheet, and none when empty.
    pub(super) fn slot(&mut self, tag: &str, m: PlcSlot, rows: &str) -> DeviceId {
        let terminals = (!rows.is_empty()).then(|| read_rows(rows, 0).unwrap());
        let device = ecad_model::Device { device_type: DeviceType::PlcSlot(PlcSlot { terminals, ..m }), ..Default::default() };
        let id = self.ids.fresh();
        self.commit(vec![Op::CreateDevice { id, device: device.with_tag(Some(tag), TagState::Fixed) }]);
        id
    }

    /// The channels of slot `c` that are not drawn yet, on `page`, with the terminals that go with them.
    pub(super) fn channels(&mut self, page: u128, c: DeviceId) {
        let at = RestAt { at: Some(self.placement().origin), pitch: None };
        let (plan, _) = plan_rest(&self.ledger, &mut self.ids, &mut self.high, PageId(page), Self::style(), c, SlotKind::Di, at).unwrap();
        self.commit(plan.ops);
    }

    /// An arrow of potential `name` with its line to `at`.
    pub(super) fn arrow_to(&mut self, page: u128, name: &str, at: At) {
        let (arrow, at) = (self.arrow(page, name), self.point(at));
        self.line(page, arrow, at);
    }

    /// 24 V DC comes in on 24V and 0V.
    pub(super) fn dc_24v(&mut self) {
        self.potential("24V", |p| (p.kind, p.supply) = (Some(PotentialKind::DcPlus), Some(Supply::Dc { nominal: V(24.0) })));
        self.potential("0V", |p| (p.kind, p.supply) = (Some(PotentialKind::Dc0V), None));
    }

    /// Both halves of a connector of `pins` pins.
    fn connector(&mut self, page: u128, pins: u64) -> DeviceId {
        let at = Some(self.placement().origin);
        let input =
            ConnectorInput { halves: Some(ConnectorSide::Both), pins: Some(pins), layout: Some(ConnectorLayout::Row), at, ..Default::default() };
        let plan = plan_connector(&self.ledger, &mut self.ids, &mut self.high, PageId(page), Self::style(), input, 0.1).unwrap();
        self.commit(plan.made.ops);
        plan.made.component
    }

    /// Device `c` with its type changed by `edit`.
    pub(super) fn set(&mut self, c: DeviceId, edit: impl FnOnce(&mut DeviceType)) {
        let before = self.doc().devices()[&c].clone();
        let mut after = before.clone();
        edit(&mut after.device_type);
        self.commit(vec![Op::ModifyDevice { id: c, before, after }]);
    }

    pub(super) fn point(&self, (c, label): At) -> ConnectionPointId {
        let found = self.doc().connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label));
        found.unwrap_or_else(|| panic!("no point {label}")).0
    }

    /// An arrow named `name` on `page`, and the point its line lands on.
    pub(super) fn arrow(&mut self, page: u128, name: &str) -> ConnectionPointId {
        let at = self.placement();
        let aid = Aid::Continuation { name: Some(name.parse().unwrap()), caption: None, direction: None, link: None };
        let symbol = ArrowSymbol::Starter(starter(K::Continuation));
        let ledger = self.ledger.document();
        let plan = plan_tagless(ledger, &mut self.ids, PageId(page), Self::style(), symbol, at, aid).unwrap();
        self.commit(plan.ops);
        plan.connection_point
    }

    /// A line drawn between two points on `page`.
    pub(super) fn line(&mut self, page: u128, a: ConnectionPointId, b: ConnectionPointId) {
        let at = |t| ecad_model::connectivity::derive::connection_point_position(self.doc(), PageId(page), t).expect("drawn on the page");
        let route = Route {
            page: PageId(page),
            points: vec![at(a), at(b)],
            ends: [RouteEnd::Point(a), RouteEnd::Point(b)],
            potential: None,
            label_at: Vec::new(),
            label_form: None,
            length_at: None,
        };
        let id: RouteId = self.ids.fresh();
        self.commit(vec![Op::AddRoute { id, route }]);
    }

    /// A line from one point to the next on `page`, each a wire.
    pub(super) fn wire(&mut self, page: u128, points: &[At]) {
        for w in points.windows(2) {
            let (a, b) = (self.point(w[0]), self.point(w[1]));
            self.line(page, a, b);
        }
    }

    /// The wires at a point carry this potential.
    pub(super) fn carries(&mut self, at: At, potential: &'static str) {
        self.carried.push((self.point(at), potential));
    }

    pub(super) fn edit(&mut self, edit: impl FnOnce(&mut ecad_model::DocumentParts) + 'static) {
        self.edits.push(Box::new(edit));
    }

    /// The potential `name` changed by `edit`, added when the table has none.
    pub(super) fn potential(&mut self, name: &'static str, edit: impl FnOnce(&mut PotentialDef) + 'static) {
        self.edit(move |p| {
            let id = default_potential_id(name);
            let table = &mut p.settings.wiring.potentials;
            if !table.iter().any(|p| p.id == id) {
                let blank = PotentialDef { id, name: name.parse().unwrap(), kind: None, supply: None, ..table[0].clone() };
                table.push(blank);
            }
            edit(table.iter_mut().find(|p| p.id == id).unwrap());
        });
    }

    /// 400/230 V three-phase comes in on L1, L2, L3 and N.
    pub(super) fn incoming(&mut self) {
        let supply = Supply::Ac3 { line_to_line: V(400.0), line_to_neutral: Some(V(230.0)), frequency: None };
        for name in ["L", "L1", "L2", "L3", "N"] {
            self.potential(name, move |p| (p.supply, p.follows_incoming) = (Some(supply), true));
        }
    }

    pub(super) fn finish(self) -> Document {
        let mut doc = self.ledger.document().clone();
        let conn = doc.connectivity();
        let mut on: Vec<(WireId, PotentialId)> = Vec::new();
        for (t, name) in &self.carried {
            let net = conn.net(conn.net_of_connection_point(*t).unwrap()).unwrap();
            on.extend(net.wires.iter().map(|w| (*w, default_potential_id(name))));
        }
        doc.edit_parts(|p| {
            for (w, potential) in on {
                p.wires.get_mut(&w).unwrap().potential = Some(potential);
            }
            self.edits.into_iter().for_each(|edit| edit(p));
        });
        doc
    }
}

/// The circuit of a drawing with the drawing, asked by the labels of its points.
struct Tested {
    doc: Document,
    read: Read,
}

impl Tested {
    fn of(b: Board) -> Tested {
        let doc = b.finish();
        let read = read(&doc);
        assert_eq!(read, ecad_simulation::read::read(&doc), "the same drawing gives the same circuit");
        assert_eq!(read.points.len(), read.circuit.points);
        super::past::is_told(&doc, &read);
        super::names::are_numbered(&doc, &read);
        let last = read.circuit.wires.iter().flat_map(|w| w.ends).chain(read.circuit.joins.iter().flatten().copied()).max();
        assert!(last.is_none_or(|p| p < read.circuit.points));
        Tested { doc, read }
    }

    fn at(&self, (c, label): At) -> Point {
        let (t, _) = self.doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label}"));
        self.read.point_of(t).unwrap()
    }

    fn potential(&self, name: &str) -> Option<Point> {
        self.read.potential(default_potential_id(name))
    }

    fn one(&self, c: DeviceId) -> &Tried {
        let [i] = self.read.devices_of(c) else { panic!("{:?} parts", self.read.devices_of(c)) };
        &self.read.circuit.devices[*i]
    }

    /// The parts of device `c`, by name.
    fn parts(&self, c: DeviceId) -> BTreeMap<String, &Tried> {
        let name = |i: &usize| self.read.part_of(*i).unwrap_or_default().to_string();
        self.read.devices_of(c).iter().map(|i| (name(i), &self.read.circuit.devices[*i])).collect()
    }

    /// The ways of `d` by the labels of their ends.
    fn ways(&self, d: &Tried) -> Vec<(String, bool, Moves, bool)> {
        let label = |p: Point| match self.read.points[p] {
            Is::Point(t) => self.doc.connection_points()[&t].label.as_ref().unwrap().to_string(),
            Is::Potential(_) => panic!("no way ends on a potential"),
        };
        d.ways.iter().map(|w| (format!("{}-{}", label(w.ends[0]), label(w.ends[1])), w.closed_at_rest, w.moves, w.power)).collect()
    }

    /// Whether wires and joins lead from `a` to `b`, with the wire `cut` cut and no way closed.
    fn joined_without(&self, a: Point, b: Point, cut: Option<usize>) -> bool {
        let c = &self.read.circuit;
        let wires = c.wires.iter().enumerate().filter(|(i, _)| Some(*i) != cut).map(|(_, w)| w.ends);
        let links: Vec<[Point; 2]> = wires.chain(c.joins.iter().copied()).collect();
        let mut on = vec![a];
        let mut i = 0;
        while let Some(p) = on.get(i).copied() {
            for [x, y] in &links {
                let to = if *x == p { *y } else { *x };
                if (*x == p || *y == p) && !on.contains(&to) {
                    on.push(to);
                }
            }
            i += 1;
        }
        on.contains(&b)
    }

    fn joined(&self, a: Point, b: Point) -> bool {
        self.joined_without(a, b, None)
    }
}

/// A way as [`Tested::ways`] says it.
fn way(ends: &str, closed_at_rest: bool, moves: Moves, power: bool) -> (String, bool, Moves, bool) {
    (ends.to_string(), closed_at_rest, moves, power)
}

pub(super) fn volts(v: f64, current: Current) -> Option<RatedVoltage> {
    Some(RatedVoltage { volts: V(v), current })
}

/// The motor circuit of [`motor`]: the project, and its devices.
pub(super) struct MotorCircuit {
    pub(super) doc: Document,
    /// The motor breaker (6 A), the contactor (230 V AC coil), the overload relay (3 to 5 A) and the motor (400 V, 4 A).
    pub(super) breaker: DeviceId,
    pub(super) contactor: DeviceId,
    pub(super) overload: DeviceId,
    pub(super) motor: DeviceId,
    /// What works it: an emergency stop and a stop button that break, a start button that makes.
    pub(super) emergency_stop: DeviceId,
    pub(super) stop: DeviceId,
    pub(super) start: DeviceId,
    /// The breaker of the control circuit (2 A, curve B), and the lamp beside the coil (230 V AC, 20 mA).
    pub(super) control: DeviceId,
    pub(super) lamp: DeviceId,
}

/// A motor started and stopped by buttons: the power circuit on page 1, the coil, the buttons and the holding contact on
/// page 2. Fed by 400/230 V on L1, L2, L3 and N, each drawn as an arrow. The control circuit is on L1.
pub(super) fn motor() -> MotorCircuit {
    let mut b = Board::new();
    b.incoming();
    let breaker = b.place(1, K::Mcb3);
    b.set(breaker, |t| {
        let rating = devices::Breaker { rated_current: Some(Amps(6.0)), curve: Some(TripCurve::C), ..Default::default() };
        *t = DeviceType::Protection(Protection::Mcb(rating));
    });
    let contactor = b.place(2, K::Coil);
    b.set(contactor, |t| {
        let control = Control { voltage: volts(230.0, Current::Ac), power: Some(Watts(11.5)) };
        *t = DeviceType::Switching(Switching { operator: Operator::Coil(control), ..Default::default() });
    });
    b.add(1, K::Power3, contactor);
    let overload = b.place(1, K::Overload3);
    b.set(overload, |t| {
        let range = Some(CurrentRange { low: Amps(3.0), high: Amps(5.0) });
        *t = DeviceType::Protection(Protection::Overload(devices::Overload { current_range: range, ..Default::default() }));
    });
    let motor = b.place(1, K::Motor3);
    b.set(motor, |t| {
        let rating = devices::Motor { rated_voltage: Some(V(400.0)), rated_current: Some(Amps(4.0)), ..devices::Motor::empty(MotorKind::ThreePhase) };
        *t = DeviceType::Motor(rating);
    });
    for (name, line, load, winding) in [("L1", "1", "2", "U1"), ("L2", "3", "4", "V1"), ("L3", "5", "6", "W1")] {
        let arrow = b.arrow(1, name);
        let at = b.point((breaker, line));
        b.line(1, arrow, at);
        b.wire(1, &[(breaker, load), (contactor, line)]);
        b.wire(1, &[(contactor, load), (overload, line)]);
        b.wire(1, &[(overload, load), (motor, winding)]);
    }

    let control = b.place(2, K::Mcb1);
    b.set(control, |t| {
        let rating = devices::Breaker { rated_current: Some(Amps(2.0)), curve: Some(TripCurve::B), ..Default::default() };
        *t = DeviceType::Protection(Protection::Mcb(rating));
    });
    let trip = b.add(2, K::Nc, overload);
    let [emergency_stop, stop, start] = [K::Pbnc, K::Pbnc, K::Pbno].map(|k| b.place(2, k));
    let hold = b.add(2, K::No, contactor);
    let lamp = b.place(2, K::Lamp);
    b.set(lamp, |t| {
        let DeviceType::Indicator(i) = t else { panic!("a lamp") };
        (i.rated_voltage, i.rated_current) = (volts(230.0, Current::Ac), Some(ecad_model::geometry::units::MilliAmps(20.0)));
    });
    let arrow = b.arrow(2, "L1");
    let at = b.point((control, "1"));
    b.line(2, arrow, at);
    let at = b.point((control, "2"));
    b.line(2, at, trip[0]);
    let at = b.point((emergency_stop, "11"));
    b.line(2, trip[1], at);
    b.wire(2, &[(emergency_stop, "12"), (stop, "11")]);
    b.wire(2, &[(stop, "12"), (start, "13")]);
    b.wire(2, &[(start, "14"), (contactor, "A1"), (lamp, "X1")]);
    let (over, under) = (b.point((start, "13")), b.point((start, "14")));
    b.line(2, over, hold[0]);
    b.line(2, under, hold[1]);
    b.wire(2, &[(contactor, "A2"), (lamp, "X2")]);
    let (arrow, at) = (b.arrow(2, "N"), b.point((contactor, "A2")));
    b.line(2, arrow, at);
    MotorCircuit { doc: b.finish(), breaker, contactor, overload, motor, emergency_stop, stop, start, control, lamp }
}

#[test]
fn the_devices_stand_as_they_are_drawn_whatever_their_ids() {
    let mut by_id = BTreeSet::new();
    for seed in 1..9 {
        let mut b = Board::seeded(seed);
        let on_the_next = b.place(2, K::Mcb1);
        let [upper, lower] = [K::Mcb1; 2].map(|k| b.place(1, k));
        let drawn = [upper, lower, on_the_next];
        let t = Tested::of(b);
        assert_eq!(t.read.circuit.devices.iter().map(|d| d.id).collect::<Vec<_>>(), drawn, "{seed}");
        assert!(drawn.iter().enumerate().all(|(i, c)| t.read.devices_of(*c) == [i]));
        by_id.insert(upper < lower);
    }
    assert_eq!(by_id.len(), 2, "the ids were both ways round");
}

#[test]
fn a_motor_circuit_is_read_whole() {
    use Moves::{Never, OnTrip, WithDevice};
    let m = motor();
    let t = Tested { read: read(&m.doc), doc: m.doc.clone() };
    let poles = |closed, moves| ["1-2", "3-4", "5-6"].map(|p| way(p, closed, moves, true)).to_vec();

    let q = t.one(m.breaker);
    assert_eq!(q.kind, Some(Kind::Breaker(Breaker { rated: Some(6.0), at_once: Some(5.0), residual: false, by_hand: true })));
    assert_eq!((t.ways(q), q.unknown.as_slice()), (poles(false, WithDevice), [].as_slice()));
    let control = t.one(m.control);
    assert_eq!(control.kind, Some(Kind::Breaker(Breaker { rated: Some(2.0), at_once: Some(3.0), residual: false, by_hand: true })));

    // The coil on page 2, its main contacts on page 1 and its auxiliary contact beside the start button.
    let k = t.one(m.contactor);
    let Some(Kind::Coil(coil)) = &k.kind else { panic!("{:?}", k.kind) };
    assert_eq!(coil.ends, [t.at((m.contactor, "A1")), t.at((m.contactor, "A2"))]);
    assert_eq!((coil.rated.volts, coil.rated.dc, coil.rated.amps), (Some(230.0), Some(false), Some(0.05)));
    let mut ways = t.ways(k);
    ways.sort_by_key(|w| w.0.clone());
    let mut want = poles(false, WithDevice);
    want.insert(1, way("13-14", false, WithDevice, false));
    assert_eq!(ways, want);
    assert!(k.unknown.is_empty(), "{:?}", k.unknown);

    // The overload relay's poles stay joined; its contact moves when it trips.
    let f = t.one(m.overload);
    assert_eq!(f.kind, Some(Kind::Breaker(Breaker { rated: Some(5.0), at_once: None, residual: false, by_hand: false })));
    let ways = t.ways(f);
    assert_eq!(ways[..3], poles(true, Never));
    assert_eq!(ways.len(), 4);
    assert_eq!((ways[3].1, ways[3].2, ways[3].3), (true, OnTrip, false));

    for (c, ends, closed) in [(m.emergency_stop, "11-12", true), (m.stop, "11-12", true), (m.start, "13-14", false)] {
        let s = t.one(c);
        assert_eq!((s.kind.clone(), t.ways(s)), (Some(Kind::Hand(Hand::SpringsBack)), vec![way(ends, closed, WithDevice, false)]));
    }

    let Some(Kind::Load(load)) = &t.one(m.motor).kind else { panic!("a motor") };
    assert_eq!((load.shows, load.ends.clone()), (Shows::Turns, ["U1", "V1", "W1"].map(|l| t.at((m.motor, l))).to_vec()));
    assert_eq!((load.rated.volts, load.rated.dc, load.rated.amps), (Some(400.0), Some(false), Some(4.0)));
    let Some(Kind::Load(load)) = &t.one(m.lamp).kind else { panic!("a lamp") };
    assert_eq!((load.shows, load.rated.amps), (Shows::Lights, Some(0.02)));

    // One link for each stored wire: 9 in the power circuit, and L1 from page 1 to page 2 through its arrows.
    assert_eq!(t.read.circuit.wires.len(), t.doc.wires().len());
    for (i, w) in t.read.circuit.wires.iter().enumerate() {
        assert_eq!(t.read.wire(w.id), Some(i));
        assert_eq!(w.ends.map(|p| t.read.points[p]), t.doc.wires()[&w.id].ends.map(Is::Point));
    }
    let across = [t.at((m.breaker, "1")), t.at((m.control, "1"))];
    let across: Vec<usize> = (0..t.read.circuit.wires.len()).filter(|i| across.iter().all(|p| t.read.circuit.wires[*i].ends.contains(p))).collect();
    let [across] = across.as_slice() else { panic!("one wire from page to page: {across:?}") };
    let l1 = t.potential("L1").unwrap();
    assert!(t.joined(l1, t.at((m.breaker, "1"))) && t.joined(l1, t.at((m.control, "1"))));
    assert!(!t.joined_without(l1, t.at((m.control, "1")), Some(*across)), "the wire cut takes away what is past it");
    assert!(t.joined_without(l1, t.at((m.breaker, "1")), Some(*across)));
    assert!(!t.joined(l1, t.at((m.breaker, "2"))) && !t.joined(l1, t.at((m.start, "13"))), "nothing is joined past what opens");
    assert!(t.joined(t.potential("N").unwrap(), t.at((m.lamp, "X2"))));
}

fn apart(a: Volts, b: Volts) -> f64 {
    (a.ac[0] - b.ac[0]).hypot(a.ac[1] - b.ac[1]).hypot(a.dc - b.dc)
}

#[test]
fn the_mains_are_the_potentials_that_follow_the_incoming_supply() {
    let read = read(&motor().doc);
    let [mains] = read.circuit.mains.as_slice() else { panic!("{:?}", read.circuit.mains) };
    let of = |name| mains.lines.iter().find(|l| l.potential == default_potential_id(name)).unwrap().volts;
    let [l1, l2, l3, n] = ["L1", "L2", "L3", "N"].map(of);
    assert_eq!((mains.lines.len(), n), (4, Volts::default()), "L is in the table and not drawn");
    for (a, b) in [(l1, l2), (l2, l3), (l3, l1)] {
        assert!((apart(a, b) - 400.0).abs() < 1e-9);
    }
    for l in [l1, l2, l3] {
        assert!((apart(l, n) - 230.94).abs() < 0.01);
    }
    assert!(l1.ac[1] == 0.0 && l2.ac[1] > 0.0 && l3.ac[1] < 0.0, "L2 comes a third of a turn after L1");
}

/// The lines of the mains of a lamp on `potentials`, each a line of supply `supply`, but the last, which is a return.
fn own_supply(supply: Supply, potentials: &[&'static str]) -> Vec<Vec<(PotentialId, Volts)>> {
    let mut b = Board::new();
    let (last, lines) = potentials.split_last().unwrap();
    for name in potentials {
        let lamp = b.place(1, K::Lamp);
        let other = b.place(1, K::Lamp);
        b.wire(1, &[(lamp, "X1"), (other, "X1")]);
        b.carries((lamp, "X1"), name);
    }
    for name in lines {
        b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(line_kind(supply)), Some(supply), false));
    }
    b.potential(last, |p| (p.kind, p.supply, p.follows_incoming) = (Some(PotentialKind::Dc0V), None, false));
    let mains = Tested::of(b).read.circuit.mains;
    mains.into_iter().map(|m| m.lines.into_iter().map(|l| (l.potential, l.volts)).collect()).collect()
}

#[test]
fn a_supply_of_its_own_has_its_return() {
    let dc = own_supply(Supply::Dc { nominal: V(-15.0) }, &["-15V", "0V"]);
    assert_eq!(dc, [vec![(default_potential_id("-15V"), Volts { ac: [0.0; 2], dc: -15.0 }), (default_potential_id("0V"), Volts::default())]]);
    let split = Supply::Ac1 { line_to_neutral: V(120.0), line_to_line: Some(V(240.0)), frequency: None };
    let split = own_supply(split, &["LA", "LB", "NA"]);
    let [lines] = split.as_slice() else { panic!("one mains: {split:?}") };
    assert!((apart(lines[0].1, lines[1].1) - 240.0).abs() < 1e-9 && (apart(lines[1].1, lines[2].1) - 120.0).abs() < 1e-9);
}

#[test]
fn a_strip_joins_disconnects_and_fuses_by_what_each_terminal_does() {
    let mut b = Board::new();
    let x = b.terminal(1, K::TerminalBlock, None, "1");
    let more = [(K::TerminalBlockDisconnect, "2"), (K::TerminalBlockFuse, "3"), (K::TerminalBlock2, "4"), (K::TerminalBlock, "5")];
    for (key, position) in more {
        b.terminal(1, key, Some(x), position);
    }
    b.set(x, |t| {
        let DeviceType::TerminalStrip(s) = t else { panic!("a strip") };
        s.block_mut("3").unwrap().function = BlockFunction::Fuse(Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() });
        let item = |l: &str| s.blocks().find(|(_, b)| b.label.as_str() == l).unwrap().0;
        let ends = [("1", 1), ("4", 2)].map(|(l, level)| BarEnd { item: item(l), level, clamp: 1 });
        let bar = JumperBar { ends: ends.to_vec(), part: None, shown: true };
        s.jumper_bars.insert(1, bar);
    });
    let t = Tested::of(b);
    let points = |label: &str| {
        let of = t.doc.connection_points_of(x).filter(|(_, p)| p.label.as_deref() == Some(label));
        let mut of: Vec<_> = of.map(|(p, _)| (terminal_blocks::level_of(&t.doc, p), t.read.point_of(p).unwrap())).collect();
        of.sort_unstable();
        of.into_iter().map(|(_, p)| p).collect::<Vec<_>>()
    };
    let parts = t.parts(x);
    assert_eq!(parts.keys().collect::<Vec<_>>(), ["", "2", "3"]);
    assert_eq!((parts[""].kind.clone(), parts[""].ways.len()), (Some(Kind::Passthrough), 0));
    assert_eq!(parts["2"].kind, Some(Kind::Disconnect));
    assert_eq!(parts["3"].kind, Some(Kind::Breaker(Breaker { rated: Some(4.0), at_once: Some(5.0), residual: false, by_hand: false })));
    for n in ["2", "3"] {
        let [Way { ends, closed_at_rest: false, moves: Moves::WithDevice, power: true }] = parts[n].ways.as_slice() else { panic!("{n}") };
        assert_eq!(ends.to_vec(), points(n));
        assert!(!t.joined(ends[0], ends[1]), "{n}");
    }
    let plain = points("1");
    assert!(plain.iter().all(|p| t.joined(plain[0], *p)), "a plain terminal's points are one");
    let two = points("4");
    let level = |n: u32| {
        two.iter()
            .copied()
            .filter(|p| {
                let Is::Point(id) = t.read.points[*p] else { return false };
                terminal_blocks::level_of(&t.doc, id).0 == n
            })
            .collect::<Vec<_>>()
    };
    assert!(t.joined(level(2)[0], level(2)[1]) && !t.joined(level(1)[0], level(2)[0]), "each level by itself");
    assert!(t.joined(plain[0], level(2)[0]) && !t.joined(plain[0], level(1)[0]) && !t.joined(plain[0], points("5")[0]), "and the bar where it lies");
}

#[test]
fn the_halves_of_a_connector_are_joined_pin_by_pin() {
    let mut b = Board::new();
    let x = b.connector(1, 4);
    let t = Tested::of(b);
    let pins: Vec<Vec<Point>> = ["1", "2", "3", "4"]
        .map(|n| t.doc.connection_points_of(x).filter(|(_, p)| p.label.as_deref() == Some(n)).map(|(p, _)| t.read.point_of(p).unwrap()).collect())
        .to_vec();
    assert!(pins.iter().all(|p| p.len() == 2 && t.joined(p[0], p[1])));
    assert!(!t.joined(pins[0][0], pins[1][0]));
}

/// A 24 V supply on page 1 that feeds a lamp, and 24V and 0V drawn again on page 2 with no wire to it. There a lamp is past a
/// fuse of its own, whose load side is named 24V too, and another is straight on 24V.
struct Again {
    board: Board,
    psu: DeviceId,
    fuse: DeviceId,
    fused: DeviceId,
    straight: DeviceId,
}

fn drawn_again() -> Again {
    let mut b = Board::new();
    b.incoming();
    let psu = b.place(1, K::Psu);
    b.set(psu, |t| {
        let rating = Psu { input: volts(230.0, Current::Ac), output: volts(24.0, Current::Dc), output_current: Some(Amps(5.0)), ..Psu::default() };
        *t = DeviceType::PowerSupply(PowerSupply::Psu(rating));
    });
    for (name, label) in [("L1", "L"), ("N", "N")] {
        let (arrow, at) = (b.arrow(1, name), b.point((psu, label)));
        b.line(1, arrow, at);
    }
    let near = b.place(1, K::Lamp);
    b.wire(1, &[(psu, "+"), (near, "X1")]);
    b.wire(1, &[(near, "X2"), (psu, "-")]);
    let [straight, fused] = [K::Lamp; 2].map(|k| b.place(2, k));
    let fuse = b.place(2, K::Fuse);
    b.wire(2, &[(straight, "X1"), (fuse, "1")]);
    b.wire(2, &[(fuse, "2"), (fused, "X1")]);
    b.wire(2, &[(straight, "X2"), (fused, "X2")]);
    for (at, name) in [((psu, "+"), "24V"), ((straight, "X1"), "24V"), ((fused, "X1"), "24V"), ((psu, "-"), "0V"), ((fused, "X2"), "0V")] {
        b.carries(at, name);
    }
    Again { board: b, psu, fuse, fused, straight }
}

#[test]
fn a_potential_drawn_again_is_fed_from_where_it_is_made_but_not_past_a_fuse() {
    let Again { board, psu, fuse, fused, straight } = drawn_again();
    let t = Tested::of(board);
    let Some(Kind::Supply(s)) = &t.one(psu).kind else { panic!("{:?}", t.one(psu)) };
    assert_eq!((s.input, s.output), (Some(["L", "N"].map(|l| t.at((psu, l)))), ["+", "-"].map(|l| t.at((psu, l)))));
    assert_eq!((s.input_volts, s.output_volts, s.output_dc, s.output_amps), (Some(230.0), 24.0, true, Some(5.0)));
    assert!(t.one(psu).unknown.is_empty());
    let plus = t.at((psu, "+"));
    assert!(t.joined(plus, t.at((straight, "X1"))) && t.joined(plus, t.at((fuse, "1"))), "24V on page 2");
    assert!(!t.joined(plus, t.at((fused, "X1"))), "only through its fuse");
    assert!(t.joined(t.at((psu, "-")), t.at((fused, "X2"))), "0V on page 2");
    assert_eq!(t.potential("24V"), None, "a device makes it");
    assert_eq!(t.read.circuit.mains.len(), 1);
}

#[test]
fn a_potential_typed_as_fed_by_a_fuse_comes_from_that_fuse() {
    let Again { mut board, psu, .. } = drawn_again();
    let feed = board.place(1, K::Fuse);
    let lamp = board.place(1, K::Lamp);
    board.wire(1, &[(psu, "+"), (feed, "1")]);
    board.wire(1, &[(feed, "2"), (lamp, "X1")]);
    // Past the fuse it is 24VA, drawn again on page 3; and 24VB, which nothing makes.
    let [again, apart, other] = [K::Lamp; 3].map(|k| board.place(3, k));
    board.wire(3, &[(again, "X1"), (apart, "X1")]);
    board.wire(3, &[(apart, "X2"), (other, "X2")]);
    for (at, name) in [((lamp, "X1"), "24VA"), ((again, "X1"), "24VA"), ((apart, "X2"), "24VB")] {
        board.carries(at, name);
    }
    board.potential("24VA", |p| p.kind = Some(PotentialKind::DcPlus));
    board.potential("24VB", |p| p.kind = Some(PotentialKind::DcPlus));
    let mut doc = board.finish();
    let named = |doc: &Document| {
        let t = Tested { read: read(doc), doc: doc.clone() };
        (
            t.joined(t.at((feed, "2")), t.at((again, "X1"))),
            t.joined(t.at((psu, "+")), t.at((again, "X1"))),
            t.joined(t.at((feed, "2")), t.at((other, "X2"))),
        )
    };
    assert_eq!(named(&doc), (true, false, false), "the one net something feeds makes it");
    doc.edit_parts(|p| {
        let row = p.settings.wiring.potentials.iter_mut().find(|p| p.id == default_potential_id("24VB")).unwrap();
        row.fed_by = Some(feed);
    });
    assert_eq!(named(&doc), (true, false, true), "or the device typed as feeding it");
}

/// L1 is on both sides of a main switch: it comes in on the side drawn first, whatever the ids are, and not past the switch.
#[test]
fn a_main_switch_with_one_potential_on_both_sides_is_not_bridged() {
    for seed in 1..=8 {
        let mut b = Board::seeded(seed);
        b.incoming();
        let x = b.terminal(1, K::TerminalBlock2, None, "1");
        let switch = b.place(1, K::Isolator3);
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(x, "1"), (switch, "1")]);
        b.wire(1, &[(switch, "2"), (lamp, "X1")]);
        b.carries((switch, "1"), "L1");
        b.carries((lamp, "X1"), "L1");
        let t = Tested::of(b);
        let l1 = t.potential("L1").unwrap();
        assert!(t.joined(l1, t.at((switch, "1"))) && !t.joined(l1, t.at((lamp, "X1"))), "seed {seed}");
        let line = t.at((switch, "1"));
        let feed = t.read.circuit.wires.iter().position(|w| w.ends.contains(&line));
        assert!(!t.joined_without(l1, line, feed), "seed {seed}: it comes in at the terminal");
    }
}

#[test]
fn what_is_not_known_is_said() {
    let mut b = Board::new();
    let relay = b.place(1, K::Coil);
    b.add(1, K::No, relay);
    b.add(1, K::Nc, relay);
    let lamp = b.place(1, K::Lamp);
    let breaker = b.place(1, K::Mcb1);
    let button = b.place(1, K::Pbno);
    // The make contact and the button are symbols of the project that say nothing of what they do.
    b.edit(|p| {
        for d in p.definitions.values_mut() {
            let o = d.origin.as_mut().unwrap();
            if [K::No, K::Pbno].iter().any(|k| starter(*k).id == o.definition) {
                o.library = PROJECT_SYMBOLS;
                *d.behaviour = Default::default();
            }
        }
        let device = ecad_model::Device { device_type: DeviceType::General, ..Default::default() };
        p.devices.insert(DeviceId(900), device);
        let mut point = p.connection_points.values().next().unwrap().clone();
        point.owner = DeviceId(900).into();
        p.connection_points.insert(ConnectionPointId(900), point);
    });
    let t = Tested::of(b);
    let k = t.one(relay);
    assert_eq!(k.unknown, [Unknown::Contact, Unknown::Volts, Unknown::Amps]);
    let [closed] = t.ways(k).try_into().unwrap();
    assert!(closed.1, "the contact that is known is there: {closed:?}");
    assert_eq!(t.one(lamp).unknown, [Unknown::Volts, Unknown::Amps]);
    assert!(matches!(&t.one(lamp).kind, Some(Kind::Load(l)) if l.rated.amps.is_none()));
    assert_eq!(t.one(breaker).unknown, [Unknown::Rating]);
    assert_eq!((t.one(button).kind.clone(), t.one(button).unknown.as_slice()), (None, [Unknown::Kind, Unknown::Contact].as_slice()));
    let general = t.one(DeviceId(900));
    assert_eq!((general.kind.clone(), general.unknown.as_slice()), (None, [Unknown::Kind].as_slice()));
}

#[test]
fn a_plain_page_draws_no_circuit() {
    let mut b = Board::new();
    let relay = b.place(1, K::Coil);
    b.add(2, K::No, relay);
    let lamp = b.place(2, K::Lamp);
    b.edit(|p| p.pages.get_mut(&PageId(2)).unwrap().page_type = Some(StyleRef::Builtin("plain".into())));
    let t = Tested::of(b);
    assert!(t.one(relay).ways.is_empty() && matches!(t.one(relay).kind, Some(Kind::Coil(_))));
    assert!(t.read.devices_of(lamp).is_empty());
}

#[test]
fn a_run_of_a_busbar_is_no_wire_to_cut() {
    let mut b = Board::new();
    let [one, two] = [K::Mcb1; 2].map(|k| b.place(1, k));
    b.wire(1, &[(one, "1"), (two, "1")]);
    b.edit(move |p| p.wires.values_mut().for_each(|w| w.busbar = Some(one)));
    let t = Tested::of(b);
    assert!(t.read.circuit.wires.is_empty() && t.joined(t.at((one, "1")), t.at((two, "1"))));
}

/// The input of a solid-state relay is a coil, and its output the pole that moves with it.
#[test]
fn a_solid_state_relay_is_a_coil_with_its_power_pole() {
    let mut b = Board::new();
    let relay = b.place(1, K::Ssrin);
    b.add(2, K::Ssrout, relay);
    b.set(relay, |t| {
        let control = Control { voltage: volts(24.0, Current::Dc), power: Some(Watts(0.24)) };
        *t = DeviceType::Switching(Switching { operator: Operator::SolidState(control), ..Default::default() });
    });
    let t = Tested::of(b);
    let k = t.one(relay);
    let Some(Kind::Coil(coil)) = &k.kind else { panic!("{:?}", k.kind) };
    assert_eq!(coil.ends, ["A1", "A2"].map(|l| t.at((relay, l))));
    assert_eq!((coil.rated.volts, coil.rated.dc, coil.rated.amps), (Some(24.0), Some(true), Some(0.01)));
    assert_eq!(t.ways(k), [way("1-2", false, Moves::WithDevice, true)]);
    assert!(k.unknown.is_empty(), "{:?}", k.unknown);
}

/// A fuse bank's outputs and a dual valve's coils are each a device of the circuit; a change-over is two ways from its common.
#[test]
fn one_device_can_be_several_and_a_change_over_is_two_ways() {
    let mut b = Board::new();
    let bank = b.place(1, K::Fusebank4);
    b.set(bank, |t| {
        let DeviceType::Protection(Protection::FuseBank(f)) = t else { panic!("a bank") };
        f.outputs.insert(2, Fuse { rated_current: Some(Amps(2.0)), ..Fuse::default() });
    });
    let valve = b.place(1, K::Valve2);
    let switch = b.place(1, K::Swco);
    let isolator = b.place(1, K::Isolator3);
    let t = Tested::of(b);
    let outputs = t.parts(bank);
    assert_eq!(outputs.keys().collect::<Vec<_>>(), ["1", "2", "3", "4"]);
    assert_eq!(t.ways(outputs["2"]), [way("L+-2", false, Moves::WithDevice, true)]);
    assert_eq!(outputs["2"].kind, Some(Kind::Breaker(Breaker { rated: Some(2.0), at_once: Some(5.0), residual: false, by_hand: false })));
    assert_eq!((outputs["1"].unknown.as_slice(), outputs["2"].unknown.as_slice()), ([Unknown::Rating].as_slice(), [].as_slice()));
    assert_eq!(t.parts(valve).keys().collect::<Vec<_>>(), ["A1/A2", "B1/B2"]);
    let s = t.one(switch);
    assert_eq!(s.kind, Some(Kind::Hand(Hand::Stays)));
    assert_eq!(t.ways(s), [way("11-12", true, Moves::WithDevice, false), way("11-14", false, Moves::WithDevice, false)]);
    let q = t.one(isolator);
    assert_eq!(q.kind, Some(Kind::Disconnect));
    assert_eq!(t.ways(q), ["1-2", "3-4", "5-6"].map(|p| way(p, false, Moves::WithDevice, true)));
}

/// What a built-in symbol is in a simulation, as a word: placed by itself, or with the main symbol it is part of.
fn word(s: &ecad_electrical::symbols::Starter) -> &'static str {
    if matches!(s.kind, Joins::Tagless | Joins::CableMark) {
        return "drawing only";
    }
    let mut b = Board::new();
    // A contact is its coil's, a channel its protector's.
    let main = match s.key {
        K::No | K::Nc | K::Co | K::Power1 | K::Power2 | K::Power3 | K::Power4 | K::Power => Some(K::Coil),
        K::NoOnDelay | K::NcOnDelay | K::CoOnDelay => Some(K::CoilOnDelay),
        K::NoOffDelay | K::NcOffDelay | K::CoOffDelay => Some(K::CoilOffDelay),
        K::Otripnc | K::Otripno => Some(K::Overload3),
        K::Ssrout => Some(K::Ssrin),
        K::Ecpchannel | K::Ecpreset => Some(K::Ecpfeed),
        _ => None,
    };
    let main = main.map(|k| b.place(1, k));
    if s.key == K::Ecpreset {
        b.add(1, K::Ecpchannel, main.unwrap());
    }
    let target = main.map_or(Target::New(None), Target::Join);
    let placed = if s.kind == Joins::TerminalBlock { Ok((b.terminal(1, s.key, None, "1"), Vec::new())) } else { b.try_place(1, s.key, target) };
    let c = match placed {
        Ok((c, _)) => c,
        Err(e) => panic!("{}: {e}", s.key),
    };
    // A protector's feed is nothing without a channel.
    if s.key == K::Ecpfeed {
        b.add(1, K::Ecpchannel, c);
    }
    let t = Tested::of(b);
    let kinds: std::collections::BTreeSet<&'static str> = t
        .read
        .devices_of(c)
        .iter()
        .map(|i| match &t.read.circuit.devices[*i].kind {
            None => "not yet",
            Some(Kind::Passthrough) => "passthrough",
            Some(Kind::Disconnect) => "disconnect",
            Some(Kind::Breaker(_)) => "breaker",
            Some(Kind::Hand(Hand::SpringsBack)) => "springs back",
            Some(Kind::Hand(Hand::Stays)) => "stays",
            Some(Kind::Hand(Hand::Turns { .. })) => "turns",
            Some(Kind::Sensor) => "sensor",
            Some(Kind::Coil(_)) => "coil",
            Some(Kind::Supply(_)) => "supply",
            Some(Kind::Load(_)) => "load",
            Some(Kind::FedSensor(_)) => "fed sensor",
            Some(Kind::Transmitter(_)) => "transmitter",
            Some(Kind::Impulse(_)) => "pulse relay",
            Some(Kind::Latching(_)) => "latching relay",
            Some(Kind::Timer(_)) => "timer",
            Some(Kind::SafetyRelay(_)) => "safety relay",
            Some(Kind::Card(_)) => "PLC card",
            Some(Kind::Release(_)) => "release",
            Some(Kind::Drive(_)) => "drive",
        })
        .collect();
    // A disconnect or fuse terminal is on a strip, which joins what its other terminals do.
    let own: Vec<&'static str> = kinds.iter().copied().filter(|k| kinds.len() == 1 || *k != "passthrough").collect();
    let [one] = own.as_slice() else { panic!("{}: {kinds:?}", s.key) };
    one
}

/// Every built-in symbol, by what it is in a simulation. A new symbol is in none of these until it is put here on purpose.

#[test]
fn every_built_in_symbol_has_its_kind() {
    let mut by_kind: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    for s in STARTERS.iter().filter(|s| s.goes_on_a_page()) {
        by_kind.entry(word(s)).or_default().push(s.key.to_string());
    }
    let counts: Vec<(&str, usize)> = by_kind.iter().map(|(k, of)| (*k, of.len())).collect();
    let want = [
        ("PLC card", 14),
        ("breaker", 27),
        ("coil", 12),
        ("disconnect", 4),
        ("drawing only", 9),
        ("drive", 2),
        ("fed sensor", 4),
        ("load", 22),
        // The parts of a PLC that are not tried or carry nothing, the sensors with no signal typed yet, the control terminals of a
        // drive without its power, the black box, which a person says the kind of, and the parts of the ISO set named below,
        // and each coil of a latching relay, which needs one that sets it and one that resets it.
        ("not yet", 28),
        ("passthrough", 78),
        ("safety relay", 2),
        ("sensor", 13),
        ("springs back", 2),
        ("stays", 13),
        ("supply", 12),
        ("timer", 9),
        ("turns", 3),
    ];
    assert_eq!(counts, want, "{by_kind:#?}");
    assert_eq!(STARTERS.iter().filter(|s| s.goes_on_a_page()).count(), 254);
    let of = |kind: &str| by_kind[kind].join(" ");
    assert_eq!(
        of("breaker"),
        "mcb1 mcb2 fuse rcbo2 rcd2 rcd4 fuse_terminal_block fusebank4 fusebank6 fusebank8 fusebank10 fusebank12 mcb3 mpcb3 overload3 \
         ecp2 ecp4 ecp8 ecpfeed ecpchannel ecpreset terminal_block_fuse \
         otripnc otripno mcb1n mccb rcd"
    );
    assert_eq!(of("coil"), "coil no nc power3 co power1 power2 power4 ssrin ssrout coil_ac power");
    assert_eq!(of("disconnect"), "isolator3 terminal_block_disconnect isolator isolatorfuse");
    assert_eq!(
        of("load"),
        "lamp motor3 motor1 motordc valve valve2 heater plccpu plcim outlet motor6 fan1 fan3 horn buzzer beacon lightemitter resistor netswitch \
         led voltmeter hourmeter"
    );
    assert_eq!(of("fed sensor"), "prox3 photo3 photo4 lightreceiver");
    assert_eq!(of("PLC card"), "di do plcdi plcdq plcai plcao plcrtd chdi chdq chai chao chrtd chtc chterm");
    assert_eq!(of("sensor"), "floatno floatnc rollerno rollernc interlocknc interlockno pressureno pressurenc flowno flownc prox2 tempno tempnc");
    assert_eq!(
        (of("springs back"), of("stays"), of("supply")),
        (
            "pbno pbnc".into(),
            "sel swco estop1 estop2 estop3 estop latchno latchnc latchnonc selnc selnonc keyno keynonc".into(),
            "psu trafo plcps psuok1 psuok3 psu3 ups battery dcdc trafoct trafo3 trafotap".into()
        )
    );
    assert_eq!(
        (of("safety relay"), of("drive"), of("turns")),
        ("safetyrelay safetyhead".into(), "drive3 drive1".into(), "sel3 sel3back sel3back2".into())
    );
    // What is not tried yet is a PLC or a sensor or one of these, never something else that was forgotten.
    let others = "drivectl blackbox coil_latching coil_set coil_reset diode varistor capacitor capacitorpol potentiometer bridge \
                  rc surge ct";
    let others: Vec<&str> = others.split(' ').collect();
    assert!(others.iter().all(|key| by_kind["not yet"].iter().any(|k| k == key)));
    for key in by_kind["not yet"].iter().filter(|key| !others.contains(&key.as_str())) {
        let group = catalogue::by_key(key).unwrap().key.device_group();
        assert!(matches!(group, DeviceGroup::PlcSlot | DeviceGroup::Sensor), "{key}");
    }
}
