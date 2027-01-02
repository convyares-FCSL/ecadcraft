//! A device made of the kind a person gives for it.
//!
//! # Semantics
//! - A kind given for the device comes before one given for a symbol it is drawn with, and either before what the drawing says.
//! - Contacts and poles that are not given are those drawn with built-in symbols. They move as the kind has it: those of a timer after its
//!   time, unless it is drawn with a timer's symbols, which say it themselves; those of an overload relay when it trips.
//! - A figure that is not given is the one typed on the device.
//! - A further function is a part of its own, called by its points. A contact that is drawn is of the first one, unless a further one has its
//!   points; a figure that is typed is of a further one only when it is typed for just that: the voltage of a lamp, on a device stored as one.
//! - One that does not fit its device ([`wrong_kinds`]) changes nothing: the device is read as drawn.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Amps;
use ecad_model::objects::behaviour::{Figures, Springs, TimerFunction};
use ecad_model::objects::devices::Breaker as Rating;

use super::super::super::held::Held;
use super::super::super::kinds::symbol_name;
use super::super::super::model::{
    Drive, DriveSpeed, Hand, Latching, Positions, Probe, Release, Releases, ResetAt, SafetyRelay, SafetyReset, Timer, Transmitter as Made,
    Wired as By,
};
use super::super::super::names::{device_names, device_of};
use super::super::super::script::Wrong;
use super::super::super::setup::kinds::stored::{said_over, usual_moves};
use super::super::super::setup::kinds::{Asks, FunctionKind, GivenWay, Of, PointUse, Resets, WayMoves, no_ways};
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
                Of::Device(held) => {
                    if let Ok(c) = device_of(&source.doc, held) {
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
    let device = |of: &Of| if let Of::Device(held) = of { device_of(&source.doc, held).ok() } else { None };
    for (i, kind) in kinds.iter().enumerate() {
        let mut say = |why: Wrong| out.push((i, why));
        let own = device(&kind.of);
        // One can be written by its id and the other by its name.
        let is_same = |of: &Of| if own.is_some() { device(of) == own } else { of.is(&kind.of) };
        if kinds.iter().take(i).any(|before| is_same(&before.of)) {
            say(Wrong::TwiceGiven(kind.of.name().to_string()));
            continue;
        }
        let by_itself = kind.wrong();
        if !by_itself.is_empty() {
            by_itself.into_iter().for_each(say);
            continue;
        }
        let devices: Vec<Drawn<'_, '_>> = match &kind.of {
            Of::Device(_) => own.and_then(|c| Drawn::of(source, c)).into_iter().collect(),
            Of::Symbol(_) => source.doc.devices().keys().filter_map(|c| Drawn::of(source, *c)).filter(|x| x.is_drawn_with(&kind.of)).collect(),
        };
        if devices.is_empty() {
            say(match &kind.of {
                Of::Device(held) => device_of(&source.doc, held).err().unwrap_or_else(|| Wrong::Name(held.name.clone())),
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

/// A device that was made, in its parts, with the pairs of points it joins inside.
pub(super) struct Joined {
    pub(super) parts: Vec<(Device, Option<String>)>,
    pub(super) joins: Vec<[Point; 2]>,
}

/// The points of a device by the labels a form has them by.
type At = BTreeMap<String, ConnectionPointId>;

impl<'s> Drawn<'s, '_> {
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
        let mut kind = kind.clone();
        if kind.is == FunctionKind::Selector && kind.springs.is_none() {
            kind.springs = self.springs();
        }
        let wrong = kind.wrong();
        if !wrong.is_empty() {
            return Err(wrong);
        }
        self.made_of(&kind, &self.points_called(&kind)?, false)
    }

    /// The kind that its symbol says, with what the device and its main part say over it. `None`: none of them says one that the
    /// drawing does not say already. What it lacks, when it cannot be made.
    pub(super) fn stored(&self) -> Option<Result<Joined, Unknown>> {
        let says = |s: &Symbol<'s>| s.says.map(|x| x.behaviour);
        let kind = |s: &&Symbol<'s>| says(s).is_some_and(|b| b.main.kind.is_some());
        // How a built-in switch is worked goes with the contacts of all its blocks. Any other kind that a built-in one says is what it is.
        let is_plain = |s: &Symbol<'s>| s.says.is_none_or(|x| x.behaviour.main.kind.is_none_or(|is| x.is_built_in && is_by_hand(is)));
        let is_worked = self.symbols.iter().any(|s| s.says.is_some_and(|x| x.by_hand().is_some()));
        let said_plain = self.said.main.kind.is_none_or(|is| is_by_hand(is) && is_worked) && self.said.further.values().all(|f| f.kind.is_none());
        if said_plain && self.symbols.iter().all(is_plain) {
            return None;
        }
        let own = self.symbols.iter().find(kind).or_else(|| self.symbols.iter().find(|s| !self.is_contact(s))).or(self.symbols.first())?;
        let mut drawn = says(own).cloned().unwrap_or_default();
        let mut own_keys = own.keys.clone();
        // One drawn in two, as a drive with its power here and its control terminals on another page, is both.
        for more in self.symbols.iter().filter(|s| !std::ptr::eq(*s, own)) {
            let Some(b) = says(more).filter(|b| b.main.kind.is_some() && b.main.kind == drawn.main.kind) else { continue };
            for (role, points) in &b.main.points {
                drawn.main.points.entry(*role).or_insert_with(|| points.clone());
            }
            let new = b.main.ways.iter().filter(|w| !drawn.main.ways.contains(w)).cloned().collect::<Vec<_>>();
            drawn.main.ways.extend(new);
            drawn.main.figures = drawn.main.figures.over(&b.main.figures);
            for (key, t) in &more.keys {
                own_keys.entry(key.clone()).or_insert(*t);
            }
        }
        let mut stored = said_over(&drawn, &self.said);
        self.with_typed(&mut stored.main.figures, own);
        let of = Of::Device(Held::from(""));
        let form = GivenKind::of_stored(&of, &stored, &|key| key.to_string())?;
        if matches!(self.is, DeviceType::PlcSlot(_) | DeviceType::PlcNode(_)) {
            return None;
        }
        let mut wrong = form.wrong();
        let at: At = own_keys.iter().map(|(key, t)| (key.to_string(), *t)).collect();
        for label in form.functions().flat_map(GivenKind::groups).flatten().filter(|label| !at.contains_key(*label)) {
            wrong.push(Wrong::NoPoint { device: self.name(), point: label.clone() });
        }
        if form.is == FunctionKind::LatchingRelay && form.role(PointUse::Set).is_empty() != form.role(PointUse::Reset).is_empty() {
            return Some(Err(Unknown::OneCoil));
        }
        Some(if wrong.is_empty() { self.made_of(&form, &at, true).map_err(|_| Unknown::Misfit) } else { Err(Unknown::Misfit) })
    }

    /// What the device, its part or its symbol says of how it goes back.
    fn springs(&self) -> Option<Springs> {
        let of_symbol = || self.symbols.iter().find_map(|s| s.says?.behaviour.main.figures.springs.clone());
        self.said.main.figures.springs.clone().or_else(of_symbol)
    }

    /// Puts what is typed as the rating of the device over `figures`, and that of its symbol under them.
    fn with_typed(&self, figures: &mut Figures, own: &Symbol<'_>) {
        let Some(device) = self.source.doc.devices().get(&self.id) else { return };
        let of_symbol = own.says.map(|x| Figures::typed_as(x.device_type)).unwrap_or_default();
        *figures = Figures::typed_as(&device.device_type).over(figures).over(&of_symbol);
        // What Calculations counts for it is what it draws.
        if !budget::current_alone(&self.source.doc, self.id, None).1.is_missing() {
            (figures.amps, figures.watts) = (None, None);
        }
        if let DeviceType::PowerSupply(_) = device.device_type
            && let Some(amps) = trace::amps_of(&self.source.doc, self.id, None)
        {
            figures.rated_amps = Some(Amps(amps));
        }
    }

    /// The device as `kind` has it, whose points are called as `at` has them. `stored`: contacts that another symbol draws are its too.
    fn made_of(&self, kind: &GivenKind, at: &At, stored: bool) -> Result<Joined, Vec<Wrong>> {
        let number = |label: &String| self.source.at(*at.get(label.trim())?);
        let windings = if stored { windings(kind) } else { None };
        let kind = windings.as_ref().unwrap_or(kind);
        let of_others: BTreeSet<Point> = kind.also.iter().flat_map(GivenKind::groups).flatten().filter_map(number).collect();
        let called = |label: &String| {
            let point = at.get(label.trim()).map(|t| ecad_electrical::devices::merge::label_of(&self.source.doc, *t));
            point.unwrap_or_else(|| label.clone())
        };
        let mut out = Joined { parts: Vec::new(), joins: Vec::new() };
        for (i, function) in kind.functions().enumerate() {
            let mut unknown = Vec::new();
            let mut ways = if function.ways.is_empty() { Vec::new() } else { self.given_ways(function, at) };
            if function.ways.is_empty() && i == 0 {
                ways = self.drawn_ways(function.is, &mut unknown);
                ways.retain(|w| !w.ends.iter().all(|p| of_others.contains(p)));
            }
            let follows = matches!(function.timing, Some(TimerFunction::Pulse | TimerFunction::Flashing)) && function.is == FunctionKind::Timer;
            if stored && i == 0 {
                let more = self.contacts(self.contacts_move(function.is), &mut unknown);
                let is_new = |w: &Way| !w.ends.iter().all(|p| of_others.contains(p)) && !ways.iter().any(|own| own.ends == w.ends);
                let more: Vec<Way> = more.into_iter().filter(is_new).collect();
                ways.extend(more);
            }
            // A pulse or a flash is all such a timer gives, so every contact of it moves with that and none with the coil alone.
            for way in ways.iter_mut().filter(|w| follows && w.moves == Moves::WithDevice) {
                way.moves = Moves::AfterItsTime;
            }
            if ways.is_empty() && function.is.needs_ways() {
                return Err(vec![no_ways()]);
            }
            for group in &function.joins {
                let points: Vec<Point> = group.iter().filter_map(number).collect();
                out.joins.extend(points.windows(2).filter_map(|w| <[Point; 2]>::try_from(w).ok()));
            }
            let has_figures = i == 0 || self.is_typed_for(function.is);
            // Everything it needs is there and named: only a form that was not looked over comes to nothing.
            let made = self.kind_given(function, at, &ways, has_figures, &mut unknown);
            let made = made.ok_or_else(|| vec![Wrong::NotMade(ecad_model::Word::word(function.is))])?;
            let name = (i > 0).then(|| {
                // By its first points that no part before it is called by: a timer block has the coil of its contactor.
                let names = || function.groups().map(|group| group.iter().map(called).collect::<Vec<_>>().join("/"));
                let is_new = |name: &String| !out.parts.iter().any(|(_, met)| met.as_ref() == Some(name));
                names().find(is_new).or_else(|| names().next()).unwrap_or_default()
            });
            out.parts.push((self.whole(Some(made), ways, unknown).0, name));
        }
        Ok(out)
    }

    /// Whether the figures typed on the device are those of a function that is `is`.
    fn is_typed_for(&self, is: FunctionKind) -> bool {
        let Some(stored) = self.source.doc.devices().get(&self.id).map(|d| &d.device_type) else { return false };
        match is {
            FunctionKind::Lamp => matches!(stored, DeviceType::Indicator(_)),
            FunctionKind::Load => matches!(stored, DeviceType::Load(_)),
            FunctionKind::Motor => matches!(stored, DeviceType::Motor(_)),
            FunctionKind::Relay | FunctionKind::PulseRelay | FunctionKind::LatchingRelay | FunctionKind::Timer => {
                matches!(stored, DeviceType::Switching(Switching { operator: Operator::Coil(_) | Operator::SolidState(_), .. }))
            }
            FunctionKind::SwitchedSensor | FunctionKind::Transmitter => matches!(stored, DeviceType::Sensor(_)),
            FunctionKind::Passthrough
            | FunctionKind::Disconnect
            | FunctionKind::Breaker
            | FunctionKind::Fuse
            | FunctionKind::OverloadRelay
            | FunctionKind::ResidualCurrentDevice
            | FunctionKind::Button
            | FunctionKind::Switch
            | FunctionKind::Selector
            | FunctionKind::Sensor
            | FunctionKind::SafetyRelay
            | FunctionKind::PowerSupply
            | FunctionKind::Drive
            | FunctionKind::ShuntRelease
            | FunctionKind::UndervoltageRelease => false,
        }
    }

    /// Every point that `kind` and its further functions name, or those of them that are not there.
    fn points_called(&self, kind: &GivenKind) -> Result<At, Vec<Wrong>> {
        let (mut at, mut wrong) = (At::new(), Vec::new());
        let labels: BTreeSet<&str> = kind.functions().flat_map(GivenKind::groups).flatten().map(|label| label.trim()).collect();
        for label in labels {
            let mut of = self.source.doc.connection_points_of(self.id).filter(|(_, x)| x.label.as_deref().map(str::trim) == Some(label));
            match (of.next(), of.next()) {
                (Some((t, _)), None) => _ = at.insert(label.to_string(), t),
                _ => wrong.push(Wrong::NoPoint { device: self.name(), point: label.to_string() }),
            }
        }
        if wrong.is_empty() { Ok(at) } else { Err(wrong) }
    }

    /// When its contacts move that say nothing of it, before [`Self::made_of`] has those of a pulse or a flash follow that. A timer that is drawn as one has symbols for its delayed contacts, so the others
    /// move with its coil; one that is drawn as a relay has no others, so all move after its time.
    fn contacts_move(&self, is: FunctionKind) -> Moves {
        let is_drawn_timer = || {
            let says = |s: &Symbol<'_>| s.says.is_some_and(|x| x.behaviour.main.kind == Some(FunctionKind::Timer));
            self.symbols.iter().any(says) || self.poles.iter().any(|p| p.moves == WayMoves::AfterItsTime)
        };
        if is == FunctionKind::Timer && is_drawn_timer() { Moves::WithDevice } else { moves_of(is).1 }
    }

    fn drawn_ways(&self, is: FunctionKind, unknown: &mut Vec<Unknown>) -> Vec<Way> {
        let stored = self.main_poles();
        let poles = if stored.is_empty() { self.pairs() } else { stored };
        let poles_move = moves_of(is).0;
        let mut ways = self.poles(poles, poles_move == Moves::Never, poles_move);
        ways.extend(self.contacts(self.contacts_move(is), unknown));
        ways
    }

    fn given_ways(&self, kind: &GivenKind, at: &At) -> Vec<Way> {
        let mut out = Vec::new();
        let rests_in = kind.rests_in();
        for GivenWay { pole, points, power, moves: said, closed_in } in &kind.ways {
            let end = |i: usize| self.source.at(*at.get(points.get(i)?.trim())?);
            let turns = kind.is == FunctionKind::Selector;
            let closed_in = Positions::of(closed_in);
            let apart: Vec<u32> = (0..kind.positions.unwrap_or_default()).filter(|p| !closed_in.has(*p)).collect();
            let mut add = |ends: [Option<Point>; 2], closed_at_rest: bool, positions: Positions| {
                let [Some(a), Some(b)] = ends else { return };
                let moves = if turns { Moves::InPositions(positions) } else { moves(*said) };
                let closed_at_rest = if turns { positions.has(rests_in) } else { closed_at_rest || moves == Moves::Never };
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

    /// What it is made for and what it draws, on `phases` points. `has_figures`: those typed on the device are its own.
    fn given_rating(&self, kind: &GivenKind, phases: usize, has_figures: bool, unknown: &mut Vec<Unknown>) -> Rated {
        let mut rated = self.rated_by(Volts::rated(kind.voltage), has_figures, unknown);
        let by_power = || Some(kind.watts? / (rated.volts? * if phases == 2 { 1.0 } else { 3f64.sqrt() }));
        if let Some(amps) = kind.amps.or_else(by_power) {
            rated.amps = Some(amps);
            unknown.retain(|u| *u != Unknown::Amps);
        }
        rated
    }

    /// What a breaker is made for, typed on the device: its current, and from how many times that it trips at once.
    fn typed_rating(&self) -> (Option<f64>, Option<f64>) {
        let DeviceType::Protection(p) = &self.is else { return (None, None) };
        let from = match p {
            Protection::Mcb(Rating { curve, .. }) => curve.map(at_once),
            Protection::Rcbo(r) => r.curve.map(at_once),
            Protection::MotorBreaker(_) => Some(MOTOR_BREAKER_AT_ONCE),
            Protection::Fuse(_)
            | Protection::FuseTerminalBlock(_)
            | Protection::FuseBank(_)
            | Protection::ElectronicProtector(_)
            | Protection::Rcd(_)
            | Protection::Overload(_) => None,
        };
        (p.rated_current(None).map(|a| a.0), from)
    }

    fn drive_given(&self, kind: &GivenKind, at: &At, unknown: &mut Vec<Unknown>) -> Option<Kind> {
        let all = |role: PointUse| kind.role(role).iter().map(|label| self.source.at(*at.get(label.trim())?)).collect::<Option<Vec<Point>>>();
        let pair = |role: PointUse| Some(<[Point; 2]>::try_from(all(role)?).ok());
        let enable = pair(PointUse::Enable)?;
        unknown.extend(enable.is_none().then_some(Unknown::Enable));
        unknown.extend(kind.voltage.is_none().then_some(Unknown::Volts));
        unknown.extend((kind.up_ms.is_none() || kind.down_ms.is_none()).then_some(Unknown::Time));
        let speed = match (&kind.signal, pair(PointUse::SpeedSignal)?) {
            (Some(signal), Some(ends)) => DriveSpeed::Signal { signal: signal.clone(), ends },
            (Some(_), None) | (None, _) => DriveSpeed::Fixed(kind.speed_percent.unwrap_or(100.0) / 100.0),
        };
        let rated = Volts::rated(kind.voltage);
        Some(Kind::Drive(Drive {
            input: all(PointUse::Input)?,
            rated: Rated { volts: rated.size, dc: Some(false), amps: None },
            output: <[Point; 3]>::try_from(all(PointUse::Output)?).ok()?,
            output_volts: Volts::rated(kind.gives).size,
            enable,
            direction: pair(PointUse::Direction)?,
            safe_stop: all(PointUse::SafeStop)?.as_chunks::<2>().0.to_vec(),
            speed,
            up_ms: kind.up_ms,
            down_ms: kind.down_ms,
        }))
    }

    fn kind_given(&self, kind: &GivenKind, at: &At, ways: &[Way], has_figures: bool, unknown: &mut Vec<Unknown>) -> Option<Kind> {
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
        let coil = |role: PointUse, unknown: &mut Vec<Unknown>| {
            Some(Coil { ends: fed(kind.role(role))?, rated: self.given_rating(kind, 2, has_figures, unknown) })
        };
        let feed = |unknown: &mut Vec<Unknown>| {
            Some(Feed { ends: fed(kind.role(PointUse::Supply))?, rated: self.given_rating(kind, 2, has_figures, unknown) })
        };
        let is_delayed = ways.iter().any(|w| w.moves == Moves::AfterItsTime);
        let trips = |at_once: Option<f64>, by_hand: bool, unknown: &mut Vec<Unknown>| {
            let rated = kind.rated_amps.or(self.typed_rating().0);
            unknown.extend(rated.is_none().then_some(Unknown::Rating));
            Some(Kind::Breaker(Breaker { rated, at_once, residual: false, by_hand }))
        };
        let load = |shows: Shows, unknown: &mut Vec<Unknown>| {
            let labels = kind.role(PointUse::Points);
            let ends = if labels.len() == 2 { fed(labels)?.to_vec() } else { self.source.all(&ids(labels)?).collect() };
            Some(Kind::Load(Load { shows, rated: self.given_rating(kind, ends.len(), has_figures, unknown), ends }))
        };
        match kind.is {
            FunctionKind::Passthrough => Some(Kind::Passthrough),
            FunctionKind::Disconnect => Some(Kind::Disconnect),
            FunctionKind::Breaker => trips(kind.curve.map(at_once).or(self.typed_rating().1), true, unknown),
            FunctionKind::Fuse => trips(Some(FUSE_AT_ONCE), false, unknown),
            FunctionKind::OverloadRelay => trips(None, false, unknown),
            FunctionKind::ResidualCurrentDevice => Some(Kind::Breaker(Breaker { rated: None, at_once: None, residual: true, by_hand: true })),
            FunctionKind::Button => Some(Kind::Hand(Hand::SpringsBack)),
            FunctionKind::Switch => Some(Kind::Hand(Hand::Stays)),
            FunctionKind::Selector => Some(Kind::Hand(Hand::Turns {
                positions: kind.positions?,
                rest: kind.rests_in(),
                springs: kind.springs.clone().unwrap_or(Springs::AllStay),
            })),
            FunctionKind::Sensor => Some(Kind::Sensor),
            FunctionKind::SwitchedSensor => Some(Kind::FedSensor(feed(unknown)?)),
            FunctionKind::Transmitter => {
                let signal = kind.signal.clone()?;
                let takes = Span::of_sensor(&signal, kind.range.as_ref())?;
                let wired = match carries(&signal)? {
                    Carries::Temperature => {
                        let points = ids(kind.role(PointUse::Points))?;
                        let marked = if let [a, b] = points[..] { is_marked([self.polarity(a), self.polarity(b)]) } else { false };
                        By::Thermometer(Probe { points: self.source.all(&points).collect(), marked })
                    }
                    Carries::Current if kind.role(PointUse::Output).is_empty() => {
                        let mut in_loop = feed(unknown)?;
                        // It draws what its signal is.
                        in_loop.rated.amps = None;
                        unknown.retain(|u| *u != Unknown::Amps);
                        By::Loop(in_loop)
                    }
                    Carries::Current | Carries::Voltage => By::Fed { feed: feed(unknown)?, ends: two(kind.role(PointUse::Output))? },
                };
                Some(Kind::Transmitter(Made { signal, takes, wired }))
            }
            FunctionKind::Relay => Some(Kind::Coil(coil(PointUse::Coil, unknown)?)),
            FunctionKind::PulseRelay => Some(Kind::Impulse(coil(PointUse::Coil, unknown)?)),
            FunctionKind::LatchingRelay => {
                Some(Kind::Latching(Latching { set: coil(PointUse::Set, unknown)?, reset: coil(PointUse::Reset, unknown)? }))
            }
            FunctionKind::Timer => {
                unknown.extend(kind.time_ms.is_none().then_some(Unknown::Time));
                Some(Kind::Timer(Timer { coil: coil(PointUse::Coil, unknown)?, function: kind.timing?, time_ms: kind.time_ms }))
            }
            FunctionKind::SafetyRelay => {
                unknown.extend((is_delayed && kind.time_ms.is_none()).then_some(Unknown::Time));
                let pair = |labels: &[String]| if labels.is_empty() { Some(None) } else { two(labels).map(Some) };
                let at = || match kind.role(PointUse::Reset) {
                    [one] => Some(ResetAt::Fed(self.source.at(*at.get(one.trim())?)?)),
                    both => two(both).map(ResetAt::Joined),
                };
                let reset = match kind.resets() {
                    Resets::ByItself => SafetyReset::ByItself,
                    Resets::ByHand => SafetyReset::ByHand(at()?),
                    Resets::ByHandLetGo => SafetyReset::ByHandLetGo(at()?),
                };
                Some(Kind::SafetyRelay(SafetyRelay {
                    feed: feed(unknown)?,
                    channel: two(kind.channels.first()?)?,
                    second: pair(kind.channels.get(1).map(Vec::as_slice).unwrap_or_default())?,
                    feedback: pair(kind.role(PointUse::Feedback))?,
                    reset,
                    delay_ms: kind.time_ms,
                }))
            }
            FunctionKind::PowerSupply => {
                let (input, output) = (ids(kind.role(PointUse::Input))?, ids(kind.role(PointUse::Output))?);
                let input = (!input.is_empty()).then_some(input.as_slice());
                let (made, _) = self.makes(input, output, Volts::rated(kind.voltage).size, Volts::rated(kind.gives), kind.rated_amps);
                unknown.extend(made.unknown);
                made.kind
            }
            FunctionKind::Lamp => load(Shows::Lights, unknown),
            FunctionKind::Motor => load(Shows::Turns, unknown),
            FunctionKind::Load => load(Shows::Works, unknown),
            FunctionKind::Drive => self.drive_given(kind, at, unknown),
            FunctionKind::ShuntRelease => Some(Kind::Release(Release { coil: coil(PointUse::Coil, unknown)?, trips: Releases::WithVoltage })),
            FunctionKind::UndervoltageRelease => {
                Some(Kind::Release(Release { coil: coil(PointUse::Coil, unknown)?, trips: Releases::WithoutVoltage }))
            }
        }
    }
}

/// A supply with more windings than one, each with what is typed for the device. Of windings in a row, fed by the same points, as the halves
/// beside a centre tap, each has its share: what is typed is over the whole row. `None`: it is no such thing.
fn windings(kind: &GivenKind) -> Option<GivenKind> {
    if kind.is != FunctionKind::PowerSupply || !kind.also.iter().any(|x| x.is == FunctionKind::PowerSupply) {
        return None;
    }
    let mut out = kind.clone();
    let of = |x: &GivenKind, role: PointUse| x.role(role).iter().cloned().collect::<BTreeSet<String>>();
    let (fed, first) = (of(kind, PointUse::Input), of(kind, PointUse::Output));
    let mut row = 1.0;
    let mut met = first;
    for x in out.also.iter_mut().filter(|x| x.is == FunctionKind::PowerSupply && x.gives.is_none()) {
        let own = of(x, PointUse::Output);
        if of(x, PointUse::Input) == fed && met.intersection(&own).count() == 1 {
            row += 1.0;
            met.extend(own);
        }
        x.gives = kind.gives;
        x.rated_amps = x.rated_amps.or(kind.rated_amps);
    }
    if row > 1.0 {
        let in_row = |x: &GivenKind| of(x, PointUse::Input) == fed;
        let share = |gives: &mut Option<RatedVoltage>| gives.iter_mut().for_each(|v| v.volts.0 /= row);
        share(&mut out.gives);
        out.also.iter_mut().filter(|x| in_row(x)).for_each(|x| share(&mut x.gives));
    }
    Some(out)
}

/// When the poles and the contacts of a device that is `is` move, where nothing says it.
fn moves_of(is: FunctionKind) -> (Moves, Moves) {
    let (poles, contacts) = usual_moves(is);
    (moves(poles), moves(contacts))
}

fn moves(said: WayMoves) -> Moves {
    match said {
        WayMoves::WithDevice => Moves::WithDevice,
        WayMoves::OnTrip => Moves::OnTrip,
        WayMoves::Never => Moves::Never,
        WayMoves::AfterItsTime => Moves::AfterItsTime,
    }
}
