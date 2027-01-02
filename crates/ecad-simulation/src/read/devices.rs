//! The devices of a drawing: what each is in a simulation, its poles and contacts, and its figures.
//!
//! # Semantics
//! - **The kind** is the stored type's ([`DeviceType`]), and how a hand switch works that of its symbol
//!   ([`super::super::kinds`]). A device of no type is [`Unknown::Kind`]. The slots of a PLC are in [`plc`], the sensors that give a value
//!   in [`sensor`].
//! - **A device drawn with a built-in switch** is worked by hand as that is, whatever type it stores: a main switch stored as a relay is a
//!   switch. So is a push button.
//! - **What a symbol says of its device** ([`Behaviour`]) comes before the stored type, and what the device and its main part say comes
//!   before that, each value by itself. A kind that lacks what it cannot do without is [`Unknown::Misfit`], a latching relay with one coil [`Unknown::OneCoil`], and never half of two kinds.
//! - **A kind that a person gives for a trial** comes before all that ([`given`]).
//! - **A device can have more than one function,** each drawn with a built-in symbol of its own ([`Function`]): a push button with a lamp. What a
//!   hand works is the device itself, before a lamp in it, and else what its type is; each other function is a part, called by its points.
//!   The contacts are of the device itself, but for those of a push button in something else. A figure typed on the device is of the function it
//!   stores. A coil drawn in a breaker is its release, and whether that trips with its voltage or without is not stored ([`Unknown::Release`]).
//! - **A sensor with a PNP or an NPN output** gives its plus or its minus at the one point of it that is neither. It is taken as open
//!   at rest: whether it is a normally closed one is not stored. One with more outputs, or with a contact drawn as well, does not say
//!   which of them moves how: that is [`Unknown::Contact`].
//! - **Which points make a pole or a contact** is what everything else goes by ([`Poles`]). The poles of a breaker or a fuse lead each
//!   from its supply side to its load side.
//! - **A contact** is open or closed at rest as its built-in symbol draws it. One of another symbol, an edited copy too, is
//!   left out and said ([`Unknown::Contact`]). It moves with its device; an overload relay's when it trips; one drawn with a delay after
//!   the time of its timer. On a device that is no timer that one stays as it is at rest, and that is said ([`Unknown::Delay`]).
//! - **A coil, a load** and what is fed are found by the points of its main symbol: two of them, or of more the one marked + and
//!   the one marked -. Of two that are marked, the one marked + comes first, and what is wired to them changes nothing in that.
//! - **The figures** are the typed ones, and the current is what Calculations has ([`budget::current_alone`]).

mod functions;
mod given;
mod plc;
mod sensor;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ecad_model::connectivity::jumper_bars;
use ecad_model::connectivity::supply::Supply as Fed;
use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::geometry::units::{Current, RatedVoltage};
#[cfg(doc)]
use ecad_model::objects::behaviour::Behaviour;
use ecad_model::objects::behaviour::{FunctionKind, PointUse, Said, WayMoves};
use ecad_model::objects::devices::{
    BlockFunction, Control, Motor, MotorKind, Operator, Output, Phases, PoleKind, PowerSupply, Protection, ProtectionKind, Switching, TripCurve,
};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Form, PartRole, PointKey, PointRole, Polarity, Pt, RepresentationId, Subject};

use super::super::gaps::points_of;
use super::super::kinds::{Says, is_by_hand};
use super::super::model::{Breaker, Coil, Device, Feed, Hand, Kind, Load, Moves, Part, Point, Rated, Shows, Supply, Unknown, Way, Wired};
use super::super::setup::kinds::GivenKind;
use super::potentials::{is_said_line, is_said_minus};
use super::{Is, Joins, Source};
use ecad_electrical::circuits::{budget, trace};
use ecad_electrical::devices::poles::{Pole, Poles, Use};
use ecad_electrical::terminal_strips::terminal_blocks;
pub(super) use given::wrong_kinds;

/// The devices, each with the part of its device it is when it is not all of it.
#[derive(Default)]
pub(super) struct Found {
    pub(super) devices: Vec<(Device, Option<String>)>,
    /// The points of the terminals that can be opened: disconnect and fuse terminals.
    pub(super) opened: BTreeSet<ConnectionPointId>,
    /// The pairs of points joined inside a slot of a PLC, from the one that is fed.
    pub(super) inside: Vec<[Point; 2]>,
    /// The devices whose kind a person gave.
    pub(super) given: BTreeSet<DeviceId>,
}

/// A fuse trips at once from this many times its rating, and a motor breaker.
const FUSE_AT_ONCE: f64 = 5.0;
const MOTOR_BREAKER_AT_ONCE: f64 = 10.0;

/// How many times its rating trips a breaker of curve `c` at once.
fn at_once(c: TripCurve) -> f64 {
    match c {
        TripCurve::Z => 2.0,
        TripCurve::B => 3.0,
        TripCurve::C => 5.0,
        TripCurve::K => 8.0,
        TripCurve::D => 10.0,
    }
}

/// Every device of the drawing, with these `kinds` given.
pub(super) fn read(source: &Source<'_>, kinds: &[GivenKind], joins: &mut Joins) -> Found {
    let mut found = Found::default();
    let kinds = given::Kinds::of(source, kinds);
    for c in source.doc.devices().keys() {
        let Some(x) = Drawn::of(source, *c) else { continue };
        if let Some(given) = kinds.for_device(&x).and_then(|kind| x.given(kind).ok()) {
            given.joins.into_iter().for_each(|[a, b]| joins.join(a, b));
            found.devices.extend(given.parts);
            found.given.insert(*c);
            continue;
        }
        match x.stored() {
            Some(Ok(stored)) => {
                stored.joins.into_iter().for_each(|[a, b]| joins.join(a, b));
                found.devices.extend(stored.parts);
                found.given.insert(*c);
                continue;
            }
            Some(Err(lacks)) => {
                found.devices.push(x.whole(None, Vec::new(), vec![lacks]));
                continue;
            }
            None => {}
        }
        for (i, x) in x.functions().iter().enumerate() {
            let before = found.devices.len();
            x.read(joins, &mut found);
            if i > 0 {
                found.devices.iter_mut().skip(before).filter(|(_, part)| part.is_none()).for_each(|(_, part)| *part = Some(x.called()));
            }
        }
    }
    found
}

impl Drawn<'_, '_> {
    /// Puts what it is into `found`.
    fn read(&self, joins: &mut Joins, found: &mut Found) {
        let x = self;
        match &x.is {
            DeviceType::TerminalStrip(_) => x.strip(joins, found),
            DeviceType::Connector(_) => x.connector(joins, found),
            DeviceType::Busbar(_) => found.devices.push(x.whole(Some(Kind::Passthrough), Vec::new(), Vec::new())),
            DeviceType::Protection(p) => x.protection(p, joins, found),
            DeviceType::Switching(s) => found.devices.push(match &s.operator {
                Operator::Coil(k) | Operator::SolidState(k) => x.coil(k),
                Operator::Manual => x.by_hand(),
            }),
            DeviceType::Sensor(s) => found.devices.push(match s.output {
                Output::Contact => x.moving(Some(Kind::Sensor), Vec::new(), Moves::WithDevice),
                Output::Pnp => x.fed_sensor(Polarity::Plus, s.supply),
                Output::Npn => x.fed_sensor(Polarity::Minus, s.supply),
                Output::Thermocouple | Output::Signal => x.transmitter(s),
            }),
            DeviceType::PowerSupply(p) => found.devices.push(x.supply(p, joins)),
            DeviceType::Motor(m) => {
                let phases = if m.kind == MotorKind::ThreePhase { 3 } else { 2 };
                x.load(Shows::Turns, phases, motor_volts(m), found);
            }
            DeviceType::Load(l) => {
                let phases = if l.phases == Some(Phases::Three) { 3 } else { 2 };
                x.load(Shows::Works, phases, Volts::rated(l.rated_voltage), found);
            }
            DeviceType::Indicator(i) => x.load(Shows::Lights, 2, Volts::rated(i.rated_voltage), found),
            DeviceType::PlcSlot(m) => x.slot(m, joins, found),
            // An earth stud or an earth bar: nothing of it but earth.
            DeviceType::General if x.own_points().is_empty() && !x.symbols.iter().any(|s| s.points.is_empty()) => {
                found.devices.push(x.whole(Some(Kind::Passthrough), Vec::new(), Vec::new()));
            }
            // A wire ends on it, as on a functional earth: with one point there is nothing for it to join or part.
            DeviceType::General if x.is_one_end() => found.devices.push(x.whole(Some(Kind::Passthrough), Vec::new(), Vec::new())),
            DeviceType::General if x.is_release => found.devices.push(x.whole(None, Vec::new(), vec![Unknown::Release])),
            DeviceType::PlcNode(_) | DeviceType::General => {
                found.devices.push(x.moving(None, Vec::new(), Moves::WithDevice));
            }
        }
    }
}

/// A switch that a hand works.
fn by_hand() -> DeviceType {
    DeviceType::Switching(Switching { operator: Operator::Manual, ..Switching::default() })
}

/// A voltage something is made for.
#[derive(Clone, Copy)]
struct Volts {
    size: Option<f64>,
    dc: Option<bool>,
}

impl Volts {
    fn rated(v: Option<RatedVoltage>) -> Volts {
        Volts { size: v.map(|v| v.volts.0), dc: v.map(|v| v.current == Current::Dc) }
    }
}

fn motor_volts(m: &Motor) -> Volts {
    Volts { size: m.rated_voltage.map(|v| v.0), dc: Some(m.kind == MotorKind::Dc) }
}

/// What a device that stores `stored` is, drawn with `symbols`: a switch worked by hand when all it is drawn with is that
/// ([`Says::by_hand`]), but for the contacts of other devices.
fn type_of(stored: &DeviceType, symbols: &[Symbol<'_>]) -> DeviceType {
    let is_worked = |s: &Symbol<'_>| s.says.is_some_and(|x| x.by_hand().is_some());
    let is_contact = |s: &Symbol<'_>| s.says.is_some_and(Says::is_contact);
    if symbols.iter().any(is_worked) && symbols.iter().all(|s| is_worked(s) || is_contact(s)) {
        return by_hand();
    }
    stored.clone()
}

/// One symbol of a device, with its points in the order the symbol has them.
struct Symbol<'d> {
    /// Where it is drawn; `None` for a device on no page.
    rep: Option<RepresentationId>,
    /// What it says of its device; `None` for one that is not there.
    says: Option<Says<'d>>,
    part: PartRole,
    points: Vec<ConnectionPointId>,
    /// The points by their keys in the symbol.
    keys: BTreeMap<PointKey, ConnectionPointId>,
}

impl Symbol<'_> {
    /// Whether it draws `pole`.
    fn draws(&self, pole: &Pole) -> bool {
        self.rep.is_some() && pole.drawn_by == self.rep
    }

    /// The points of the device that two keys are.
    fn pair(&self, keys: &[PointKey]) -> Option<[ConnectionPointId; 2]> {
        let [a, b] = keys else { return None };
        Some([*self.keys.get(a)?, *self.keys.get(b)?])
    }
}

/// A device and the symbols that draw it.
struct Drawn<'s, 'd> {
    source: &'s Source<'d>,
    id: DeviceId,
    /// What it stores that it is, or else what its symbol is.
    is: DeviceType,
    symbols: Vec<Symbol<'s>>,
    /// The poles and contacts of the whole device, of whichever of its symbols.
    poles: Rc<Poles>,
    /// What the device and its main part say over its symbols.
    said: Said,
    /// The figures typed on the device are its own, and not those of another function.
    has_figures: bool,
    /// It is a coil drawn in a breaker.
    is_release: bool,
}

impl<'s, 'd> Drawn<'s, 'd> {
    /// None for a device with no connection points and for one drawn only on pages without checks and references.
    fn of(source: &'s Source<'d>, id: DeviceId) -> Option<Drawn<'s, 'd>> {
        let doc = &source.doc;
        doc.connection_points_of(id).next()?;
        let mut symbols = Vec::new();
        let mut drawn = false;
        for (rep, r) in doc.representations_of(Subject::Device(id)).filter(|(_, r)| !matches!(r.form, Form::Footprint(_))) {
            drawn = true;
            if !ecad_model::document::sheet::page_checks(doc, r.page) {
                continue;
            }
            let shown = ecad_electrical::devices::merge::shown_connection_points(doc, id, r);
            let of_symbol = ecad_electrical::devices::tags::rep_definition(doc, r).map(|(d, _)| d.connection_points.as_slice()).unwrap_or_default();
            let key = |at: Pt| of_symbol.iter().find(|p| p.at.near(at, 1e-9)).map(|p| p.key.clone());
            symbols.push(Symbol {
                rep: Some(rep),
                says: Says::of(doc, r),
                part: ecad_electrical::symbols::reps::rep_type(doc, r),
                keys: shown.iter().filter_map(|(t, at)| Some((key(*at)?, *t))).collect(),
                points: shown.into_iter().map(|(t, _)| t).collect(),
            });
        }
        if symbols.is_empty() {
            if drawn {
                return None;
            }
            // On no page: its points are all there is to go by.
            let points = doc.connection_points_of(id).map(|(t, _)| t).collect();
            symbols.push(Symbol { rep: None, says: None, part: PartRole::Head, points, keys: BTreeMap::new() });
        }
        let device = doc.devices().get(&id)?;
        let is = type_of(&device.device_type, &symbols);
        let of_part = device.main.as_ref().and_then(|line| line.behaviour.as_deref());
        let said = match (device.behaviour.as_deref(), of_part) {
            (Some(own), Some(part)) => own.over(part),
            (Some(said), None) | (None, Some(said)) => said.clone(),
            (None, None) => Said::default(),
        };
        let poles = Rc::new(Poles::of(doc, id));
        Some(Drawn { source, id, is, symbols, poles, said, has_figures: true, is_release: false })
    }

    /// Whether `s` draws contacts and not the device itself. A pole of a protective device can be drawn as a contact: its
    /// points have a side then.
    fn is_contact(&self, s: &Symbol<'_>) -> bool {
        let by_side = self.protects() && s.points.iter().all(|t| self.source.doc.point_role(*t).is_some());
        let contact = match s.says {
            Some(x) if x.is_built_in || !x.behaviour.main.ways.is_empty() => x.is_contact(),
            Some(_) | None => matches!(s.part, PartRole::Contact | PartRole::Pole),
        };
        contact && !by_side
    }

    fn protects(&self) -> bool {
        matches!(self.is, DeviceType::Protection(_))
    }

    /// The contacts that only their numbers tell, among the other points of its symbols: whether one is open or closed at rest is not known.
    fn numbered(&self) -> impl Iterator<Item = &Pole> {
        let is_shown = |t: ConnectionPointId| self.symbols.iter().any(|s| s.points.contains(&t));
        self.poles.iter().filter(move |p| p.used == Use::Contact && p.drawn_by.is_none() && is_shown(p.a))
    }

    /// Whether it is drawn and has one point in all, its earth counted.
    fn is_one_end(&self) -> bool {
        self.symbols.iter().all(|s| s.rep.is_some()) && self.source.doc.connection_points_of(self.id).count() == 1
    }

    /// The points of its symbols that are no contacts, without its earth, each once.
    fn own_points(&self) -> Vec<ConnectionPointId> {
        let mut out: Vec<ConnectionPointId> = self.numbered().flat_map(Pole::points).collect();
        let contacts = out.len();
        for t in self.symbols.iter().filter(|s| !self.is_contact(s)).flat_map(|s| &s.points) {
            if !out.contains(t) && self.source.doc.connection_points().get(t).is_some_and(|x| !x.protective_earth) {
                out.push(*t);
            }
        }
        out.split_off(contacts)
    }

    /// What connection point `t` is marked: +, - or neither.
    fn polarity(&self, t: ConnectionPointId) -> Option<Polarity> {
        self.source.doc.connection_points().get(&t)?.polarity
    }

    /// The two of `points` something is connected between: they are two, or one of them is marked + and one -.
    fn two_of(&self, points: &[ConnectionPointId]) -> Option<[ConnectionPointId; 2]> {
        if let [a, b] = points { Some(self.plus_first([*a, *b])) } else { self.marked(points) }
    }

    /// How high the potential at point `t` lies beside others of its supply: the negative side of a DC one, a return, anything else.
    fn height(&self, t: ConnectionPointId) -> u8 {
        match self.potential(t) {
            Some(p) if is_said_minus(p) => 0,
            Some(p) if p.goes_back() => 1,
            _ => 2,
        }
    }

    /// The two points with the one that is marked + first, or the other one marked -.
    fn plus_first(&self, [a, b]: [ConnectionPointId; 2]) -> [ConnectionPointId; 2] {
        if is_marked([self.polarity(b), self.polarity(a)]) { [b, a] } else { [a, b] }
    }

    /// The one of `points` that is marked +, and the one marked -.
    fn marked(&self, points: &[ConnectionPointId]) -> Option<[ConnectionPointId; 2]> {
        let one = |p: Polarity| {
            let mut of = points.iter().filter(|t| self.polarity(**t) == Some(p));
            of.next().filter(|_| of.next().is_none()).copied()
        };
        Some([one(Polarity::Plus)?, one(Polarity::Minus)?])
    }

    /// Its contacts, moving as `moves` says; [`Unknown::Contact`] is added to `unknown` for one that is not known.
    fn contacts(&self, moves: Moves, unknown: &mut Vec<Unknown>) -> Vec<Way> {
        unknown.extend(self.numbered().next().map(|_| Unknown::Contact));
        let mut out: Vec<Way> = Vec::new();
        let mut add = |to: Option<&ConnectionPointId>, closed_at_rest: bool, pole: &Pole| {
            if let Some(ends) = to.and_then(|b| self.source.both([pole.a, *b]))
                && !out.iter().any(|w| w.ends == ends)
            {
                // It says itself when it moves otherwise than the contacts of its kind do.
                let moves = match pole.moves {
                    WayMoves::WithDevice => moves,
                    WayMoves::Never => Moves::Never,
                    WayMoves::OnTrip => Moves::OnTrip,
                    WayMoves::AfterItsTime => Moves::AfterItsTime,
                };
                out.push(Way { ends, closed_at_rest, moves, power: pole.used == Use::Main });
            }
        };
        for s in self.symbols.iter().filter(|s| self.is_contact(s)) {
            if s.says.is_none_or(|x| !x.is_built_in && x.behaviour.main.ways.is_empty()) {
                unknown.push(Unknown::Contact);
                continue;
            }
            for pole in self.poles.iter().filter(|p| s.draws(p)) {
                match pole.kind {
                    Some(PoleKind::No) => add(pole.others.first(), false, pole),
                    Some(PoleKind::Nc) => add(pole.others.first(), true, pole),
                    Some(PoleKind::Co) => {
                        add(pole.others.first(), true, pole);
                        add(pole.others.get(1), false, pole);
                    }
                    None => unknown.push(Unknown::Contact),
                }
            }
        }
        out
    }

    /// The two sides of each pole its main symbols say they draw.
    fn pairs(&self) -> Vec<[ConnectionPointId; 2]> {
        let known = self.symbols.iter().filter(|s| s.says.is_some_and(|x| !x.is_contact()));
        known.flat_map(|s| self.poles.iter().filter(|p| s.draws(p)).filter_map(two_ends)).collect()
    }

    /// The coils that a main symbol says are loads each by itself, as those of a valve that is driven both ways.
    fn coils(&self) -> Vec<[ConnectionPointId; 2]> {
        let of = |s: &Symbol<'s>| {
            let further = s.says.into_iter().flat_map(|x| x.behaviour.further.values()).filter(|f| f.kind == Some(FunctionKind::Load));
            further.filter_map(|f| s.pair(f.points.get(&PointUse::Points)?)).collect::<Vec<_>>()
        };
        self.symbols.iter().flat_map(of).collect()
    }

    fn poles(&self, pairs: impl IntoIterator<Item = [ConnectionPointId; 2]>, closed_at_rest: bool, moves: Moves) -> Vec<Way> {
        let ends = pairs.into_iter().filter_map(|p| self.source.both(p));
        ends.map(|ends| Way { ends, closed_at_rest, moves, power: true }).collect()
    }

    /// The device as one of the circuit's.
    fn whole(&self, kind: Option<Kind>, ways: Vec<Way>, mut unknown: Vec<Unknown>) -> (Device, Option<String>) {
        // One of these says more of why it has none.
        if kind.is_none()
            && !unknown
                .iter()
                .any(|u| matches!(u, Unknown::Signal | Unknown::Points | Unknown::Release | Unknown::Misfit | Unknown::OneCoil | Unknown::NotTried))
        {
            unknown.push(Unknown::Kind);
        }
        if kind.as_ref().is_some_and(|k| !matches!(k, Kind::Timer(_) | Kind::SafetyRelay(_))) {
            unknown.extend(ways.iter().any(|w| w.moves == Moves::AfterItsTime).then_some(Unknown::Delay));
        }
        unknown.sort_unstable();
        unknown.dedup();
        (Device { id: self.id, kind, ways, unknown }, None)
    }

    /// The device with its contacts.
    fn moving(&self, kind: Option<Kind>, mut unknown: Vec<Unknown>, moves: Moves) -> (Device, Option<String>) {
        let ways = self.contacts(moves, &mut unknown);
        self.whole(kind, ways, unknown)
    }

    fn part(&self, name: String, kind: Kind, ways: Vec<Way>, unknown: Vec<Unknown>) -> (Device, Option<String>) {
        (self.whole(Some(kind), ways, unknown).0, Some(name))
    }

    /// Its figures at `volts`; what is not known is added to `unknown`.
    fn rated(&self, volts: Volts, unknown: &mut Vec<Unknown>) -> Rated {
        self.rated_by(volts, self.has_figures, unknown)
    }

    /// `has_figures`: what is typed on the device is its own.
    fn rated_by(&self, volts: Volts, has_figures: bool, unknown: &mut Vec<Unknown>) -> Rated {
        let said = &self.said.main.figures;
        let volts = if volts.size.is_some() || !has_figures {
            volts
        } else {
            self.typed_volts().or_else(|| said.voltage.map(|v| Volts::rated(Some(v)))).unwrap_or(volts)
        };
        let (amps, from) = budget::current_alone(&self.source.doc, self.id, None);
        let by_power = || Some(said.watts?.0 / volts.size?);
        let said = || said.amps.map(|a| a.0).or_else(by_power).filter(|_| has_figures);
        let amps = (!from.is_missing() && has_figures).then_some(amps).or_else(said);
        unknown.extend(volts.size.is_none().then_some(Unknown::Volts));
        unknown.extend(amps.is_none().then_some(Unknown::Amps));
        Rated { volts: volts.size, dc: volts.dc, amps }
    }

    /// The voltage typed on the device for what it draws, whatever its symbol says it is.
    fn typed_volts(&self) -> Option<Volts> {
        let rated = match &self.source.doc.devices().get(&self.id)?.device_type {
            DeviceType::Switching(s) => match &s.operator {
                Operator::Coil(k) | Operator::SolidState(k) => k.voltage,
                Operator::Manual => None,
            },
            DeviceType::Load(l) => l.rated_voltage,
            DeviceType::Indicator(i) => i.rated_voltage,
            DeviceType::Sensor(s) => s.supply,
            DeviceType::Motor(m) => return Some(motor_volts(m)).filter(|v| v.size.is_some()),
            DeviceType::PowerSupply(_)
            | DeviceType::Protection(_)
            | DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        };
        rated.map(|v| Volts::rated(Some(v)))
    }

    // ---- What passes a current on.

    fn strip(&self, joins: &mut Joins, found: &mut Found) {
        let doc = &self.source.doc;
        let Some(d) = doc.devices().get(&self.id) else { return };
        let DeviceType::TerminalStrip(strip) = &d.device_type else { return };
        for bar in jumper_bars::joined(doc, self.id, d) {
            joins.chain(self.source.all(&bar));
        }
        found.devices.push(self.whole(Some(Kind::Passthrough), Vec::new(), Vec::new()));
        for p in terminal_blocks::positions(doc, self.id) {
            let Some(block) = strip.block(&p.label) else { continue };
            let (kind, unknown) = match &block.function {
                BlockFunction::FeedThrough | BlockFunction::ProtectiveEarth => {
                    p.levels.values().for_each(|level| joins.chain(self.source.all(level)));
                    continue;
                }
                BlockFunction::Disconnect => (Kind::Disconnect, Vec::new()),
                BlockFunction::Fuse(f) => breaker(f.rated_current.map(|a| a.0), Some(FUSE_AT_ONCE), false, false),
            };
            found.opened.extend(p.connection_points());
            let mut ways = Vec::new();
            for level in p.levels.values() {
                // Clamp 1 on one side, the others on the other.
                let (near, far): (Vec<_>, Vec<_>) = level.iter().copied().partition(|t| terminal_blocks::level_of(doc, *t).1 < 2);
                joins.chain(self.source.all(&near));
                joins.chain(self.source.all(&far));
                ways.extend(self.poles(near.first().zip(far.first()).map(|(a, b)| [*a, *b]), false, Moves::WithDevice));
            }
            found.devices.push(self.part(p.label.clone(), kind, ways, unknown));
        }
    }

    /// A connector, plugged in: each pin with the same one of the other half.
    fn connector(&self, joins: &mut Joins, found: &mut Found) {
        let doc = &self.source.doc;
        if ecad_electrical::connectors::connector_of(doc, self.id).is_some_and(|x| x.mating) {
            let pins = ecad_electrical::connectors::drawn(doc, self.id);
            for (name, socket) in &pins.socket {
                joins.chain(self.source.all(socket.iter().chain(pins.plug.get(name).into_iter().flatten())));
            }
        }
        found.devices.push(self.whole(Some(Kind::Passthrough), Vec::new(), Vec::new()));
    }

    // ---- What opens.

    fn protection(&self, p: &Protection, joins: &mut Joins, found: &mut Found) {
        let said = &self.said.main.figures;
        let rated = said.dial_amps.or_else(|| p.rated_current(None)).or(said.rated_amps).map(|a| a.0);
        let ((kind, mut unknown), poles, moves) = match p {
            Protection::FuseBank(_) => return self.by_output(p, Some(FUSE_AT_ONCE), joins, found),
            Protection::ElectronicProtector(_) => return self.by_output(p, None, joins, found),
            Protection::Fuse(_) | Protection::FuseTerminalBlock(_) => {
                (breaker(rated, Some(FUSE_AT_ONCE), false, false), self.main_poles(), Moves::WithDevice)
            }
            Protection::Mcb(b) => (breaker(rated, b.curve.map(at_once), false, true), self.main_poles(), Moves::WithDevice),
            Protection::Rcbo(r) => (breaker(rated, r.curve.map(at_once), true, true), self.main_poles(), Moves::WithDevice),
            Protection::MotorBreaker(_) => (breaker(rated, Some(MOTOR_BREAKER_AT_ONCE), false, true), self.main_poles(), Moves::WithDevice),
            // It has a rated current, but does not trip on it.
            Protection::Rcd(_) => {
                let kind = Kind::Breaker(Breaker { rated: None, at_once: None, residual: true, by_hand: true });
                ((kind, Vec::new()), self.main_poles(), Moves::WithDevice)
            }
            Protection::Overload(_) => (breaker(rated, None, false, false), self.main_poles(), Moves::Never),
        };
        if poles.is_empty() {
            unknown.push(Unknown::Contact);
        }
        let contacts = if p.kind() == ProtectionKind::Overload { Moves::OnTrip } else { Moves::WithDevice };
        let mut ways = self.poles(poles, moves == Moves::Never, moves);
        ways.extend(self.contacts(contacts, &mut unknown));
        found.devices.push(self.whole(Some(kind), ways, unknown));
    }

    /// The main poles of a protective device, those of a breaker or a fuse each from its supply side to its load side.
    fn main_poles(&self) -> Vec<[ConnectionPointId; 2]> {
        let own = self.own_points();
        self.poles.iter().filter(|p| p.used == Use::Main && own.contains(&p.a)).flat_map(|p| p.others.iter().map(|out| [p.a, *out])).collect()
    }

    /// A fuse bank or an electronic protector: one feed, and each output a device of its own.
    fn by_output(&self, p: &Protection, at_once: Option<f64>, joins: &mut Joins, found: &mut Found) {
        let doc = &self.source.doc;
        let with = |side: PointRole| doc.connection_points_of(self.id).filter(move |(t, _)| doc.point_role(*t) == Some(side));
        let feeds: Vec<ConnectionPointId> = with(PointRole::Supply).map(|(t, _)| t).collect();
        joins.chain(self.source.all(&feeds));
        let mut outputs: Vec<(u8, ConnectionPointId)> =
            with(PointRole::Output).filter_map(|(t, x)| Some((x.label.as_ref()?.as_str().parse().ok()?, t))).collect();
        outputs.sort_unstable();
        // Which of its outputs a signal contact goes by is not stored.
        let signals = self.symbols.iter().any(|s| self.is_contact(s));
        for (n, out) in &outputs {
            let (kind, mut unknown) = breaker(p.rated_current(Some(*n)).map(|a| a.0), at_once, false, false);
            let ways = self.poles(feeds.first().map(|feed| [*feed, *out]), false, Moves::WithDevice);
            if ways.is_empty() || signals {
                unknown.push(Unknown::Contact);
            }
            found.devices.push(self.part(n.to_string(), kind, ways, unknown));
        }
        if outputs.is_empty() {
            found.devices.push(self.whole(None, Vec::new(), Vec::new()));
        }
    }

    // ---- What moves contacts.

    fn coil(&self, k: &Control) -> (Device, Option<String>) {
        let own = self.own_points();
        let Some(ends) = self.two_of(&own).and_then(|t| self.source.both(t)) else {
            return self.moving(None, Vec::new(), Moves::WithDevice);
        };
        // Contacts drawn in one symbol with the coil.
        let mut unknown = if own.len() > 2 { vec![Unknown::Contact] } else { Vec::new() };
        let rated = self.rated(Volts::rated(k.voltage), &mut unknown);
        self.moving(Some(Kind::Coil(Coil { ends, rated })), unknown, Moves::WithDevice)
    }

    fn by_hand(&self) -> (Device, Option<String>) {
        let doc = &self.source.doc;
        // The device or its part says how it is worked, else the block it leads with, else the first that does.
        let lead = ecad_electrical::symbols::reps::lead(doc, self.id).and_then(|r| doc.representations().get(&r));
        let lead = lead.and_then(|r| Says::of(doc, r)?.by_hand());
        let said = self.said.main.kind.filter(|is| is_by_hand(*is));
        let worked = said.or(lead).or_else(|| self.symbols.iter().find_map(|s| s.says?.by_hand()));
        let kind = worked.map(|is| match is {
            FunctionKind::Button => Kind::Hand(Hand::SpringsBack),
            FunctionKind::Switch => Kind::Hand(Hand::Stays),
            _ => Kind::Disconnect,
        });
        let mut unknown = Vec::new();
        let mut ways = self.poles(self.pairs(), false, Moves::WithDevice);
        ways.extend(self.contacts(Moves::WithDevice, &mut unknown));
        self.whole(kind, ways, unknown)
    }

    /// A sensor fed with `supply` that switches its pole `gives` to its output.
    fn fed_sensor(&self, gives: Polarity, supply: Option<RatedVoltage>) -> (Device, Option<String>) {
        let own = self.own_points();
        let Some([plus, minus]) = self.marked(&own) else { return self.moving(None, Vec::new(), Moves::WithDevice) };
        let Some(ends) = self.source.both([plus, minus]) else { return self.moving(None, Vec::new(), Moves::WithDevice) };
        let mut unknown = Vec::new();
        let rated = self.rated(Volts::rated(supply), &mut unknown);
        let outputs: Vec<ConnectionPointId> = own.into_iter().filter(|t| self.polarity(*t).is_none()).collect();
        let from = if gives == Polarity::Plus { plus } else { minus };
        let mut ways = Vec::new();
        match outputs.as_slice() {
            [out] if !self.symbols.iter().any(|s| self.is_contact(s)) => {
                let ends = self.source.both([from, *out]);
                ways.extend(ends.map(|ends| Way { ends, closed_at_rest: false, moves: Moves::WithDevice, power: false }));
            }
            _ => unknown.push(Unknown::Contact),
        }
        self.whole(Some(Kind::FedSensor(Feed { ends, rated })), ways, unknown)
    }

    // ---- What gives and what draws.

    /// The potential connection point `t` is on.
    fn potential(&self, t: ConnectionPointId) -> Option<&PotentialDef> {
        let conn = self.source.doc.connectivity();
        self.source.table.on(conn.net(conn.net_of_connection_point(t)?)?)
    }

    fn supply(&self, p: &PowerSupply, joins: &mut Joins) -> (Device, Option<String>) {
        let doc = &self.source.doc;
        let own = self.own_points();
        let on = |side: PointRole| own.iter().copied().filter(|t| doc.point_role(*t) == Some(side)).collect::<Vec<_>>();
        let (inputs, mut outputs) = (on(PointRole::Supply), on(PointRole::Output));
        let (input_volts, output, amps) = match p {
            PowerSupply::Psu(x) => (x.input, x.output, trace::amps_of(doc, self.id, None)),
            PowerSupply::Transformer(x) => (x.input, x.output, trace::amps_of(doc, self.id, None)),
        };
        if let PowerSupply::Psu(_) = p {
            // It gives one voltage: its points marked + are one, and those marked -.
            let marked = |p: Polarity| outputs.iter().copied().filter(|t| self.polarity(*t) == Some(p)).collect::<Vec<_>>();
            let (plus, minus) = (marked(Polarity::Plus), marked(Polarity::Minus));
            joins.chain(self.source.all(&plus));
            joins.chain(self.source.all(&minus));
            if let (Some(a), Some(b)) = (plus.first(), minus.first()) {
                outputs = vec![*a, *b];
            }
        } else if inputs.len() > 2 {
            // Three phases in and out are no one voltage between two points.
            return self.moving(None, Vec::new(), Moves::WithDevice);
        }
        let (mut device, part) = self.makes(Some(&inputs), outputs, Volts::rated(input_volts).size, Volts::rated(output), amps);
        // Its healthy contact.
        device.ways.extend(self.poles(self.pairs(), false, Moves::WithDevice).into_iter().map(|way| Way { power: false, ..way }));
        (device, part)
    }

    /// What makes one voltage at its two `outputs` out of what it has at its `inputs`, or by itself when it has none: made for `input_volts`, giving `output`
    /// up to `amps`.
    fn makes(
        &self, inputs: Option<&[ConnectionPointId]>, mut outputs: Vec<ConnectionPointId>, input_volts: Option<f64>, output: Volts, amps: Option<f64>,
    ) -> (Device, Option<String>) {
        let mut unknown = Vec::new();
        if let [a, b] = outputs.as_slice()
            && !is_marked([self.polarity(*a), self.polarity(*b)])
            && self.height(*a) < self.height(*b)
        {
            outputs.reverse();
        }
        let input = inputs.map(|t| t.first().zip(t.get(1)).and_then(|(a, b)| self.source.both(self.plus_first([*a, *b]))));
        let (None | Some(Some(_)), [a, b]) = (input, outputs.as_slice()) else {
            return self.moving(None, unknown, Moves::WithDevice);
        };
        let input = input.flatten();
        let Some(output_ends) = self.source.both([*a, *b]) else { return self.moving(None, unknown, Moves::WithDevice) };
        // What it gives, else what the potential it feeds is typed as.
        let fed = || {
            let to_return = [a, b].iter().any(|t| self.potential(**t).is_some_and(PotentialDef::goes_back));
            Some(match [a, b].iter().find_map(|t| self.potential(**t)?.supply)? {
                Fed::Dc { nominal } => (nominal.0.abs(), true),
                Fed::Ac1 { line_to_neutral, line_to_line, .. } if !to_return => (line_to_line.unwrap_or(line_to_neutral).0, false),
                Fed::Ac1 { line_to_neutral, .. } => (line_to_neutral.0, false),
                Fed::Ac3 { line_to_neutral: Some(v), .. } if to_return => (v.0, false),
                Fed::Ac3 { line_to_line, .. } => (line_to_line.0, false),
            })
        };
        let gives = output.size.zip(output.dc).or_else(fed);
        unknown.extend((input.is_some() && input_volts.is_none()).then_some(Unknown::Volts));
        unknown.extend(gives.is_none().then_some(Unknown::Output));
        unknown.extend(amps.is_none().then_some(Unknown::Rating));
        // Fed by three phases it is counted on two of them.
        unknown.extend(inputs.is_some_and(|t| t.len() > 2).then_some(Unknown::Amps));
        let (output_volts, output_dc) = gives.unwrap_or_default();
        let is_swapped = is_marked([self.polarity(*a), self.polarity(*b)])
            && ecad_electrical::devices::polarity::has_polarity(&self.source.doc, self.id)
            && ecad_electrical::checks::is_swapped(&self.source.doc, [*a, *b]);
        let kind = Supply { input, input_volts, output: output_ends, output_volts, output_dc, output_amps: amps, is_swapped };
        self.moving(Some(Kind::Supply(kind)), unknown, Moves::WithDevice)
    }

    /// A load on `phases` points: two, or three for three phases.
    fn load(&self, shows: Shows, phases: usize, volts: Volts, found: &mut Found) {
        let own = self.own_points();
        let mut unknown = Vec::new();
        // Contacts of a load move with nothing the simulation has.
        unknown.extend(self.symbols.iter().any(|s| self.is_contact(s)).then_some(Unknown::Contact));
        let coils = self.coils();
        if coils.len() > 1 {
            let label = |t: ConnectionPointId| ecad_electrical::devices::merge::label_of(&self.source.doc, t);
            for pair in coils.into_iter().map(|pair| self.plus_first(pair)) {
                let mut unknown = unknown.clone();
                let rated = self.rated(volts, &mut unknown);
                let kind = Kind::Load(Load { shows, ends: self.source.all(&pair).collect(), rated });
                found.devices.push(self.part(pair.map(label).join("/"), kind, Vec::new(), unknown));
            }
            return;
        }
        let ends: Option<Vec<Point>> = match phases {
            3 => (own.len() == 3).then(|| self.source.all(&own).collect()),
            _ => self.two_of(&own).and_then(|t| self.source.both(t)).map(Vec::from),
        };
        found.devices.push(match ends {
            Some(ends) => {
                let rated = self.rated(volts, &mut unknown);
                self.whole(Some(Kind::Load(Load { shows, ends, rated })), Vec::new(), unknown)
            }
            None => self.whole(None, Vec::new(), unknown),
        });
    }
}

/// The two points of `pole`; none for a change-over.
fn two_ends(pole: &Pole) -> Option<[ConnectionPointId; 2]> {
    if let [b] = pole.others.as_slice() { Some([pole.a, *b]) } else { None }
}

/// Whether two points say which of them is + and which is -, the first being the +. One of them is enough.
fn is_marked([a, b]: [Option<Polarity>; 2]) -> bool {
    a != b && (a == Some(Polarity::Plus) || b == Some(Polarity::Minus)) && a != Some(Polarity::Minus) && b != Some(Polarity::Plus)
}

/// The points that device `d` takes its supply between, if it works with DC one way round only: the pairs of them that are marked.
/// Whether it does is what Checks goes by for a device connected the wrong way round
/// ([`has_polarity`](ecad_electrical::devices::polarity::has_polarity)), so a plain coil or lamp works either way.
pub(super) fn polarised(source: &Source<'_>, d: &Device, points: &[Is]) -> Vec<[Point; 2]> {
    if !ecad_electrical::devices::polarity::has_polarity(&source.doc, d.id) {
        return Vec::new();
    }
    let mark = |p: Point| match points.get(p)? {
        Is::Point(t) => source.doc.connection_points().get(t)?.polarity,
        Is::Potential(_) => None,
    };
    let mut pairs = match &d.kind {
        Some(Kind::Coil(coil) | Kind::Impulse(coil)) => vec![coil.ends],
        Some(Kind::Latching(latching)) => vec![latching.set.ends, latching.reset.ends],
        Some(Kind::Timer(timer)) => vec![timer.coil.ends],
        Some(Kind::Release(release)) => vec![release.coil.ends],
        Some(Kind::FedSensor(feed)) => vec![feed.ends],
        Some(Kind::Transmitter(made)) => match &made.wired {
            Wired::Loop(feed) | Wired::Fed { feed, .. } => vec![feed.ends],
            Wired::Thermometer(_) => Vec::new(),
        },
        Some(Kind::SafetyRelay(relay)) => vec![relay.feed.ends],
        Some(Kind::Card(card)) => card.feed.iter().map(|feed| feed.ends).collect(),
        Some(Kind::Supply(supply)) => supply.input.into_iter().collect(),
        Some(Kind::Load(load)) => <[Point; 2]>::try_from(load.ends.as_slice()).into_iter().collect(),
        Some(Kind::Passthrough | Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor | Kind::Drive(_)) | None => Vec::new(),
    };
    pairs.retain(|pair| is_marked(pair.map(mark)));
    pairs
}

/// Of the device that `parts` are, each with its place in the circuit, the points that nothing is known of, and the part they are told of:
/// all but its earth when it has no kind; those of a contact or a signal that is not known; of a card those of the channels it is not told
/// of; and what a kind that is `given` says nothing of.
pub(super) fn not_known(source: &Source<'_>, parts: &[(Part, &Device)], given: bool) -> Vec<(Point, Part)> {
    let doc = &source.doc;
    let Some((first, device)) = parts.first() else { return Vec::new() };
    let id = device.id;
    let points = || doc.connection_points_of(id).filter(|(_, x)| !x.protective_earth);
    if let Some((part, _)) = parts.iter().find(|(_, d)| d.kind.is_none()) {
        // What another part of it is known to do there is known.
        let known: BTreeSet<Point> = parts.iter().filter(|(_, d)| d.kind.is_some()).flat_map(|(_, d)| points_of(d)).collect();
        return points().filter_map(|(t, _)| Some((source.at(t)?, *part))).filter(|(p, _)| !known.contains(p)).collect();
    }
    if let Some(Kind::Card(card)) = &device.kind {
        let outputs = device.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some(n) } else { None });
        let inputs = card.inputs.iter().map(|x| x.channel).chain(card.value_inputs.iter().map(|x| x.channel));
        let known: BTreeSet<u32> = outputs.chain(inputs).chain(card.value_outputs.iter().map(|x| x.channel)).collect();
        let number = ecad_electrical::plc::channels::first_number(doc, id);
        let is_other = |t: &ConnectionPointId| {
            let channel = ecad_electrical::plc::channels::point_of(doc, *t).map(|(i, _)| i.saturating_add(number));
            channel.is_some_and(|channel| !known.contains(&channel))
        };
        return points().map(|(t, _)| t).filter(is_other).filter_map(|t| Some((source.at(t)?, *first))).collect();
    }
    let lacks = |d: &Device| d.unknown.iter().any(|u| matches!(u, Unknown::Contact | Unknown::Points));
    let told_of = parts.iter().find(|(_, d)| lacks(d)).or_else(|| parts.first().filter(|(_, d)| given && d.kind != Some(Kind::Passthrough)));
    let Some((part, _)) = told_of else { return Vec::new() };
    let known: BTreeSet<Point> = parts.iter().flat_map(|(_, d)| points_of(d)).collect();
    points().filter_map(|(t, _)| source.at(t)).filter(|p| !known.contains(p)).map(|p| (p, *part)).collect()
}

/// A breaker rated `rated`, and what is not known of it. `by_hand`: [`Breaker::by_hand`].
fn breaker(rated: Option<f64>, at_once: Option<f64>, residual: bool, by_hand: bool) -> (Kind, Vec<Unknown>) {
    let unknown = rated.is_none().then_some(Unknown::Rating).into_iter().collect();
    (Kind::Breaker(Breaker { rated, at_once, residual, by_hand }), unknown)
}
