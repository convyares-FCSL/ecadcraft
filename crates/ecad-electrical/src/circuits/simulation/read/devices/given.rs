//! A device made of the kind a person gives for it.
//!
//! # Semantics
//! - A kind given for the device comes before one given for a symbol it is drawn with, and either before what the drawing says.
//! - Contacts and poles that are not given are those drawn with built-in symbols. They move as the kind has it: those of a timer after its
//!   time, those of an overload relay when it trips.
//! - A figure that is not given is the one typed on the device.
//! - One that does not fit its device ([`wrong_kinds`]) changes nothing: the device is read as drawn.

use std::collections::BTreeMap;

use ecad_model::objects::devices::Breaker as Rating;

use super::super::super::kinds::symbol_name;
use super::super::super::model::{Hand, Latching, Positions, Probe, SafetyRelay, SafetyReset, Timer, Transmitter as Made, Wired as By};
use super::super::super::names::{device_called, device_names};
use super::super::super::script::Wrong;
use super::super::super::setup::kinds::{GivenWay, KindName, Of, Resets, Role, WayMoves, no_ways};
use super::super::super::signals::{Carries, Span, carries};
use super::*;

/// The kinds that are given, by what each is for.
#[derive(Default)]
pub(super) struct Kinds<'k> {
    devices: BTreeMap<DeviceId, &'k GivenKind>,
    symbols: Vec<&'k GivenKind>,
}

impl<'k> Kinds<'k> {
    pub(super) fn of(source: &Source<'_>, kinds: &'k [GivenKind]) -> Kinds<'k> {
        let mut out = Kinds::default();
        for kind in kinds {
            match &kind.of {
                Of::Symbol(_) => out.symbols.push(kind),
                Of::Device(name) => {
                    if let Some(c) = device_called(&source.doc, name) {
                        out.devices.entry(c).or_insert(kind);
                    }
                }
            }
        }
        out
    }

    pub(super) fn for_device(&self, x: &Drawn<'_, '_>) -> Option<&'k GivenKind> {
        self.devices.get(&x.id).copied().or_else(|| self.symbols.iter().copied().find(|kind| x.is_drawn_with(&kind.of)))
    }
}

/// All that is wrong with `kinds` on this drawing, each with the place of its kind among them.
pub(in super::super) fn wrong_kinds(source: &Source<'_>, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
    let mut out: Vec<(usize, Wrong)> = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        let mut say = |why: Wrong| out.push((i, why));
        if kinds.iter().take(i).any(|before| before.of.is(&kind.of)) {
            say(Wrong::TwiceGiven(kind.of.name().to_string()));
            continue;
        }
        let own = kind.wrong();
        if !own.is_empty() {
            own.into_iter().for_each(say);
            continue;
        }
        let devices: Vec<Drawn<'_, '_>> = match &kind.of {
            Of::Device(name) => device_called(&source.doc, name).and_then(|c| Drawn::of(source, c)).into_iter().collect(),
            Of::Symbol(_) => source.doc.devices().keys().filter_map(|c| Drawn::of(source, *c)).filter(|x| x.is_drawn_with(&kind.of)).collect(),
        };
        if devices.is_empty() {
            say(match &kind.of {
                Of::Device(name) => Wrong::Name(name.clone()),
                Of::Symbol(name) => Wrong::NoSymbol(name.clone()),
            });
        }
        for x in devices {
            let Err(wrong) = x.given(kind) else { continue };
            for why in wrong {
                // Those of a point and of a slot have the name of the device in them.
                let is_named = matches!(why, Wrong::NoPoint { .. } | Wrong::IsSlot(_));
                say(if is_named { why } else { Wrong::OfDevice { device: x.name(), why: Box::new(why) } });
            }
        }
    }
    out
}

/// A device that was made, with the pairs of points it joins inside.
type Joined = (Device, Vec<[Point; 2]>);

/// The points of a device by the labels a form has them by.
type At = BTreeMap<String, ConnectionPointId>;

impl Drawn<'_, '_> {
    fn name(&self) -> String {
        device_names(&self.source.doc, self.id).into_iter().next().unwrap_or_default()
    }

    fn is_drawn_with(&self, of: &Of) -> bool {
        let shown = self.source.doc.representations_of(Subject::Device(self.id));
        shown.filter_map(|(_, r)| symbol_name(&self.source.doc, r)).any(|name| of.is(&Of::Symbol(name)))
    }

    /// The device as `kind` has it.
    pub(super) fn given(&self, kind: &GivenKind) -> Result<Joined, Vec<Wrong>> {
        if matches!(self.is, DeviceType::PlcSlot(_) | DeviceType::PlcNode(_)) {
            return Err(vec![Wrong::IsSlot(self.name())]);
        }
        let wrong = kind.wrong();
        if !wrong.is_empty() {
            return Err(wrong);
        }
        let at = self.points_called(kind)?;
        let mut unknown = Vec::new();
        let ways = if kind.ways.is_empty() { self.drawn_ways(kind.is, &mut unknown) } else { self.given_ways(kind, &at) };
        if ways.is_empty() && kind.is.needs_ways() {
            return Err(vec![no_ways()]);
        }
        let mut joins = Vec::new();
        for group in &kind.joins {
            let points: Vec<Point> = group.iter().filter_map(|label| self.source.at(*at.get(label.trim())?)).collect();
            joins.extend(points.windows(2).filter_map(|w| <[Point; 2]>::try_from(w).ok()));
        }
        // Everything it needs is there and named: only a form that was not looked over comes to nothing.
        let made =
            self.kind_given(kind, &at, &ways, &mut unknown).ok_or_else(|| vec![Wrong::DoesNotFit(ecad_model::Word::word(kind.is).to_string())])?;
        Ok((self.whole(Some(made), ways, unknown).0, joins))
    }

    /// Every point that `kind` names, or those of them that are not there.
    fn points_called(&self, kind: &GivenKind) -> Result<At, Vec<Wrong>> {
        let groups = kind.points.values().chain(&kind.channels).chain(&kind.joins).chain(kind.ways.iter().map(|w| &w.points));
        let (mut at, mut wrong) = (At::new(), Vec::new());
        let labels: BTreeSet<&str> = groups.flatten().map(|label| label.trim()).collect();
        for label in labels {
            let mut of = self.source.doc.connection_points_of(self.id).filter(|(_, x)| x.label.as_deref().map(str::trim) == Some(label));
            match (of.next(), of.next()) {
                (Some((t, _)), None) => _ = at.insert(label.to_string(), t),
                _ => wrong.push(Wrong::NoPoint { device: self.name(), point: label.to_string() }),
            }
        }
        if wrong.is_empty() { Ok(at) } else { Err(wrong) }
    }

    fn drawn_ways(&self, is: KindName, unknown: &mut Vec<Unknown>) -> Vec<Way> {
        let stored = self.stored_poles();
        let poles = if stored.is_empty() { self.pairs() } else { stored };
        let (poles_move, contacts_move) = match is {
            KindName::OverloadRelay => (Moves::Never, Moves::OnTrip),
            KindName::Timer => (Moves::WithDevice, Moves::AfterItsTime),
            KindName::Passthrough
            | KindName::Disconnect
            | KindName::Breaker
            | KindName::Fuse
            | KindName::ResidualCurrentDevice
            | KindName::Button
            | KindName::Switch
            | KindName::Selector
            | KindName::Sensor
            | KindName::SwitchedSensor
            | KindName::Transmitter
            | KindName::Relay
            | KindName::LatchingRelay
            | KindName::PulseRelay
            | KindName::SafetyRelay
            | KindName::PowerSupply
            | KindName::Lamp
            | KindName::Motor
            | KindName::Load => (Moves::WithDevice, Moves::WithDevice),
        };
        let mut ways = self.poles(poles, poles_move == Moves::Never, poles_move);
        ways.extend(self.contacts(contacts_move, unknown));
        ways
    }

    fn given_ways(&self, kind: &GivenKind, at: &At) -> Vec<Way> {
        let mut out = Vec::new();
        for GivenWay { pole, points, power, moves, closed_in } in &kind.ways {
            let end = |i: usize| self.source.at(*at.get(points.get(i)?.trim())?);
            let turns = kind.is == KindName::Selector;
            let closed_in = Positions::of(closed_in);
            let apart: Vec<u32> = (0..kind.positions.unwrap_or_default()).filter(|p| !closed_in.has(*p)).collect();
            let mut add = |ends: [Option<Point>; 2], closed_at_rest: bool, positions: Positions| {
                let [Some(a), Some(b)] = ends else { return };
                let moves = match moves {
                    _ if turns => Moves::InPositions(positions),
                    WayMoves::WithDevice => Moves::WithDevice,
                    WayMoves::OnTrip => Moves::OnTrip,
                    WayMoves::Never => Moves::Never,
                    WayMoves::AfterItsTime => Moves::AfterItsTime,
                };
                let closed_at_rest = if turns { positions.has(0) } else { closed_at_rest || moves == Moves::Never };
                out.push(Way { ends: [a, b], closed_at_rest, moves, power: *power });
            };
            match pole {
                PoleKind::No => add([end(0), end(1)], false, closed_in),
                PoleKind::Nc => add([end(0), end(1)], true, closed_in),
                PoleKind::Co => {
                    add([end(0), end(1)], true, Positions::of(&apart));
                    add([end(0), end(2)], false, closed_in);
                }
            }
        }
        out
    }

    /// What it is made for and what it draws, on `phases` points.
    fn given_rating(&self, kind: &GivenKind, phases: usize, unknown: &mut Vec<Unknown>) -> Rated {
        let mut rated = self.rated(Volts::rated(kind.voltage), unknown);
        let by_power = || Some(kind.watts? / (rated.volts? * if phases == 2 { 1.0 } else { 3f64.sqrt() }));
        if let Some(amps) = kind.amps.or_else(by_power) {
            rated.amps = Some(amps);
            unknown.retain(|u| *u != Unknown::Amps);
        }
        rated
    }

    /// What a breaker is made for, typed on the device.
    fn typed_rating(&self) -> (Option<f64>, Option<TripCurve>) {
        let DeviceType::Protection(p) = &self.is else { return (None, None) };
        let curve = match p {
            Protection::Mcb(Rating { curve, .. }) => *curve,
            Protection::Rcbo(r) => r.curve,
            Protection::Fuse(_)
            | Protection::FuseTerminalBlock(_)
            | Protection::FuseBank(_)
            | Protection::ElectronicProtector(_)
            | Protection::MotorBreaker(_)
            | Protection::Rcd(_)
            | Protection::Overload(_) => None,
        };
        (p.rated_current(None).map(|a| a.0), curve)
    }

    fn kind_given(&self, kind: &GivenKind, at: &At, ways: &[Way], unknown: &mut Vec<Unknown>) -> Option<Kind> {
        let ids = |labels: &[String]| labels.iter().map(|label| at.get(label.trim()).copied()).collect::<Option<Vec<_>>>();
        let two = |labels: &[String]| {
            let [a, b] = ids(labels)?[..] else { return None };
            self.source.both([a, b])
        };
        // Points that are marked + and - on the drawing are that, in whichever order they are given.
        let fed = |labels: &[String]| {
            let [a, b] = ids(labels)?[..] else { return None };
            self.source.both(self.plus_first([a, b]))
        };
        let coil = |role: Role, unknown: &mut Vec<Unknown>| Some(Coil { ends: fed(kind.role(role))?, rated: self.given_rating(kind, 2, unknown) });
        let feed = |unknown: &mut Vec<Unknown>| Some(Feed { ends: fed(kind.role(Role::Supply))?, rated: self.given_rating(kind, 2, unknown) });
        let is_delayed = ways.iter().any(|w| w.moves == Moves::AfterItsTime);
        let trips = |at_once: Option<f64>, unknown: &mut Vec<Unknown>| {
            let rated = kind.rated_amps.or(self.typed_rating().0);
            unknown.extend(rated.is_none().then_some(Unknown::Rating));
            Some(Kind::Breaker(Breaker { rated, at_once, residual: false }))
        };
        let load = |shows: Shows, unknown: &mut Vec<Unknown>| {
            let labels = kind.role(Role::Points);
            let ends = if labels.len() == 2 { fed(labels)?.to_vec() } else { self.source.all(&ids(labels)?).collect() };
            Some(Kind::Load(Load { shows, rated: self.given_rating(kind, ends.len(), unknown), ends }))
        };
        match kind.is {
            KindName::Passthrough => Some(Kind::Passthrough),
            KindName::Disconnect => Some(Kind::Disconnect),
            KindName::Breaker => trips(kind.curve.or(self.typed_rating().1).map(at_once), unknown),
            KindName::Fuse => trips(Some(FUSE_AT_ONCE), unknown),
            KindName::OverloadRelay => trips(None, unknown),
            KindName::ResidualCurrentDevice => Some(Kind::Breaker(Breaker { rated: None, at_once: None, residual: true })),
            KindName::Button => Some(Kind::Hand(Hand::SpringsBack)),
            KindName::Switch => Some(Kind::Hand(Hand::Stays)),
            KindName::Selector => Some(Kind::Hand(Hand::Turns { positions: kind.positions? })),
            KindName::Sensor => Some(Kind::Sensor),
            KindName::SwitchedSensor => Some(Kind::FedSensor(feed(unknown)?)),
            KindName::Transmitter => {
                let signal = kind.signal.clone()?;
                let takes = Span::of_sensor(&signal, kind.range.as_ref())?;
                let wired = match carries(&signal)? {
                    Carries::Temperature => {
                        let points = ids(kind.role(Role::Points))?;
                        let marked = if let [a, b] = points[..] { is_marked([self.polarity(a), self.polarity(b)]) } else { false };
                        By::Thermometer(Probe { points: self.source.all(&points).collect(), marked })
                    }
                    Carries::Current if kind.role(Role::Output).is_empty() => {
                        let mut in_loop = feed(unknown)?;
                        // It draws what its signal is.
                        in_loop.rated.amps = None;
                        unknown.retain(|u| *u != Unknown::Amps);
                        By::Loop(in_loop)
                    }
                    Carries::Current | Carries::Voltage => By::Fed { feed: feed(unknown)?, ends: two(kind.role(Role::Output))? },
                };
                Some(Kind::Transmitter(Made { signal, takes, wired }))
            }
            KindName::Relay => Some(Kind::Coil(coil(Role::Coil, unknown)?)),
            KindName::PulseRelay => Some(Kind::Impulse(coil(Role::Coil, unknown)?)),
            KindName::LatchingRelay => Some(Kind::Latching(Latching { set: coil(Role::Set, unknown)?, reset: coil(Role::Reset, unknown)? })),
            KindName::Timer => {
                unknown.extend(kind.time_ms.is_none().then_some(Unknown::Time));
                Some(Kind::Timer(Timer { coil: coil(Role::Coil, unknown)?, function: kind.timing?, time_ms: kind.time_ms }))
            }
            KindName::SafetyRelay => {
                unknown.extend((is_delayed && kind.time_ms.is_none()).then_some(Unknown::Time));
                let pair = |labels: &[String]| if labels.is_empty() { Some(None) } else { two(labels).map(Some) };
                let reset = match kind.resets() {
                    Resets::ByItself => SafetyReset::ByItself,
                    Resets::ByHand => SafetyReset::ByHand(two(kind.role(Role::Reset))?),
                    Resets::ByHandLetGo => SafetyReset::ByHandLetGo(two(kind.role(Role::Reset))?),
                };
                Some(Kind::SafetyRelay(SafetyRelay {
                    feed: feed(unknown)?,
                    channel: two(kind.channels.first()?)?,
                    second: pair(kind.channels.get(1).map(Vec::as_slice).unwrap_or_default())?,
                    feedback: pair(kind.role(Role::Feedback))?,
                    reset,
                    delay_ms: kind.time_ms,
                }))
            }
            KindName::PowerSupply => {
                let (input, output) = (ids(kind.role(Role::Input))?, ids(kind.role(Role::Output))?);
                let (made, _) = self.makes(&input, output, Volts::rated(kind.voltage).size, Volts::rated(kind.gives), kind.rated_amps);
                unknown.extend(made.unknown);
                made.kind
            }
            KindName::Lamp => load(Shows::Lights, unknown),
            KindName::Motor => load(Shows::Turns, unknown),
            KindName::Load => load(Shows::Works, unknown),
        }
    }
}
