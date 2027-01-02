//! What a device is, given by a person for a trial where the drawing does not say it, or says it wrong.
//!
//! # Semantics
//! - **It is a form** ([`GivenKind`]): what it is for (every device drawn with a symbol, or one device), which kind it is, and what that kind
//!   has to be told. What a person has not filled in is left out. The same form is JSON ([`GivenKind::to_value`]), and what a proposal
//!   ([`proposal`]) begins with.
//! - **The points** are called as they are labelled on the drawing. A pair with a plus and a minus has the plus first.
//! - **A way** ([`GivenWay`]) is one contact or one pole, as a contact list has it ([`PoleKind`]): its two points, or of a change-over the common,
//!   the closed side and the open side; power or auxiliary; and when it moves.
//! - What a kind takes, and what it cannot do without, is one table ([`FunctionKind::takes`]). Ways that are left out are the contacts and poles
//!   the drawing shows with built-in symbols; where it shows none and the kind cannot be without, that is said.
//! - All that is wrong with a form is told at once ([`GivenKind::wrong`]), and all that does not fit the drawing when it is read
//!   ([`super::super::read::wrong_kinds`]).
//! - **A further function** of the same device, as the lamp in a push button, is a kind of its own in `also`, with its own points. It says all of
//!   itself: no contact and no figure of the drawing is taken for it but one that is typed for just that function.
//! - A figure that is left out is that of the drawing, and else not known, as for any device.
//! - A card of a PLC is known from its slot, and cannot be given.
//!
//! Excluded: how a device is made of it ([`super::super::read`]).

mod json;
mod proposals;
pub(crate) mod stored;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::units::RatedVoltage;
use ecad_model::naming::words::Word;
pub use ecad_model::objects::behaviour::{FunctionKind, PointUse, Resets, WayMoves};
use ecad_model::objects::behaviour::{MOST_POSITIONS, PositionName, Springs, TimerFunction};
use ecad_model::objects::devices::{PoleKind, TripCurve};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::{DeviceId, Document};

use super::super::held::Held;
pub use super::super::kinds::symbol_name;
use super::super::names::{device_called, device_of, held_device};
use super::super::script::Wrong;
use super::super::signals::{Carries, carries};
pub(in super::super) use json::{form_schema, read_form, read_said};
pub use proposals::{can_be, named, proposal};

pub(super) use json::{read, schema};

/// What a kind is given for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// Every device drawn with this symbol, by its key, or by its name when it has none.
    Symbol(String),
    /// One device. It is heard before its symbol.
    Device(Held<DeviceId>),
}

impl Of {
    pub fn name(&self) -> &str {
        match self {
            Of::Symbol(name) => name,
            Of::Device(held) => &held.name,
        }
    }

    pub(in super::super) fn forget_id(&mut self) {
        if let Of::Device(held) = self {
            held.id = None;
        }
    }

    /// Whether both are the same. Capitals and the spaces around a name do not count.
    pub fn is(&self, other: &Of) -> bool {
        match (self, other) {
            (Of::Symbol(a), Of::Symbol(b)) => a.trim().to_lowercase() == b.trim().to_lowercase(),
            (Of::Device(a), Of::Device(b)) => a.is_like(b),
            (Of::Symbol(_), Of::Device(_)) | (Of::Device(_), Of::Symbol(_)) => false,
        }
    }
}

/// `kinds` with the id and the name each device has in `doc` now ([`Held`]). What is not found stays as it is.
pub fn held_kinds(doc: &Document, kinds: &[GivenKind]) -> Vec<GivenKind> {
    let held = |kind: &GivenKind| {
        let mut kind = kind.clone();
        if let Of::Device(of) = &mut kind.of
            && let Ok(c) = device_of(doc, of)
        {
            let now = held_device(doc, c);
            // One that still leads to it stays as it was written.
            let is_right = device_called(doc, &of.name) == Some(c);
            *of = if is_right { Held { id: now.id, name: of.name.clone() } } else { now };
        }
        for also in &mut kind.also {
            also.of = kind.of.clone();
        }
        kind
    };
    kinds.iter().map(held).collect()
}

ecad_model::word_enum! {
    /// What a kind can be told that is no points.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Told {
        Ways,
        Joins,
        Channels,
        Voltage,
        Gives,
        Amps,
        Watts,
        RatedAmps,
        Curve,
        Positions,
        PositionNames,
        Rest,
        Springs,
        Timing,
        TimeMs,
        Resets,
        Signal,
        Range,
        SpeedPercent,
        UpMs,
        DownMs,
        Also,
    }
}

/// One contact or pole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenWay {
    pub pole: PoleKind,
    /// Its two points; of a change-over the common, the closed side and the open side.
    pub points: Vec<String>,
    /// A main pole rather than an auxiliary contact.
    pub power: bool,
    pub moves: WayMoves,
    /// Of a switch that turns: the positions it is closed in, counted from 0. A change-over is over in them.
    pub closed_in: Vec<u32>,
}

impl GivenWay {
    /// An auxiliary contact that moves with its device.
    pub fn contact(pole: PoleKind, points: &[&str]) -> GivenWay {
        GivenWay { pole, points: points.iter().map(ToString::to_string).collect(), power: false, moves: WayMoves::WithDevice, closed_in: Vec::new() }
    }
}

/// A kind given by a person.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenKind {
    pub of: Of,
    pub is: FunctionKind,
    pub points: BTreeMap<PointUse, Vec<String>>,
    /// The channels of a safety relay, one or two.
    pub channels: Vec<Vec<String>>,
    /// The points a passthrough joins, group by group.
    pub joins: Vec<Vec<String>>,
    pub ways: Vec<GivenWay>,
    /// What it is made for: its coil, its electronics, its input, the load.
    pub voltage: Option<RatedVoltage>,
    /// What a power supply gives.
    pub gives: Option<RatedVoltage>,
    /// What it draws at its voltage: one of the two.
    pub amps: Option<f64>,
    pub watts: Option<f64>,
    /// The current a breaker is made or set for, or the most a power supply gives.
    pub rated_amps: Option<f64>,
    pub curve: Option<TripCurve>,
    /// How many positions a switch that turns has. Where they have names, as many as those.
    pub positions: Option<u32>,
    /// The names of its positions, in the order they stand in.
    pub position_names: Vec<String>,
    /// The position it rests in. Left out: the lowest it stays in.
    pub rest: Option<u32>,
    /// From which of them it goes back by itself. Left out: as its symbol, its part and the device say.
    pub springs: Option<Springs>,
    pub timing: Option<TimerFunction>,
    /// The time of a timer, or of the delayed outputs of a safety relay.
    pub time_ms: Option<u32>,
    pub resets: Option<Resets>,
    pub signal: Option<AnalogSignal>,
    /// What the ends of the signal stand for.
    pub range: Option<SignalRange>,
    /// The speed of a drive that has no signal for it, as a part of its full speed.
    pub speed_percent: Option<f64>,
    /// How long a drive takes to its full speed, and back to a stand.
    pub up_ms: Option<u32>,
    pub down_ms: Option<u32>,
    /// The further functions of the device, each a kind of its own for the same thing.
    pub also: Vec<GivenKind>,
}

/// One thing a kind takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Points(PointUse),
    Told(Told),
}

/// What a kind takes, and what it cannot do without.
#[derive(Debug, Clone, Copy)]
pub struct Table {
    pub must: &'static [Takes],
    pub may: &'static [Takes],
    /// It is nothing without a contact or a pole, given or drawn.
    pub needs_ways: bool,
}

const fn table(must: &'static [Takes], may: &'static [Takes], needs_ways: bool) -> Table {
    Table { must, may, needs_ways }
}

/// What a kind asks of the form it is given in.
pub trait Asks: Copy {
    /// What it takes. Every kind takes [`Told::Also`] beside that.
    fn takes(self) -> Table;

    /// Whether it opens a circuit by itself: a release can be in it.
    fn trips(self) -> bool;

    /// Whether it is nothing without a contact or a pole.
    fn needs_ways(self) -> bool {
        self.takes().needs_ways
    }
}

impl Asks for FunctionKind {
    fn takes(self) -> Table {
        use Takes::{Points as P, Told as T};
        const WAYS: Takes = T(Told::Ways);
        const DRAWS: [Takes; 4] = [WAYS, T(Told::Voltage), T(Told::Amps), T(Told::Watts)];
        const LOAD: &[Takes] = &[T(Told::Voltage), T(Told::Amps), T(Told::Watts)];
        match self {
            FunctionKind::Passthrough => table(&[T(Told::Joins)], &[], false),
            FunctionKind::Breaker => table(&[], &[WAYS, T(Told::RatedAmps), T(Told::Curve)], true),
            FunctionKind::Fuse | FunctionKind::OverloadRelay => table(&[], &[WAYS, T(Told::RatedAmps)], true),
            FunctionKind::Disconnect | FunctionKind::ResidualCurrentDevice | FunctionKind::Button | FunctionKind::Switch | FunctionKind::Sensor => {
                table(&[], &[WAYS], true)
            }
            FunctionKind::Selector => table(&[WAYS, T(Told::Positions)], &[T(Told::PositionNames), T(Told::Rest), T(Told::Springs)], true),
            FunctionKind::SwitchedSensor => table(&[P(PointUse::Supply)], &DRAWS, true),
            FunctionKind::Transmitter => table(
                &[T(Told::Signal)],
                &[P(PointUse::Supply), P(PointUse::Output), P(PointUse::Points), T(Told::Range), T(Told::Voltage), T(Told::Amps), T(Told::Watts)],
                false,
            ),
            FunctionKind::Relay | FunctionKind::PulseRelay => table(&[P(PointUse::Coil)], &DRAWS, false),
            FunctionKind::LatchingRelay => table(&[P(PointUse::Set), P(PointUse::Reset)], &DRAWS, false),
            FunctionKind::Timer => {
                table(&[P(PointUse::Coil), T(Told::Timing)], &[WAYS, T(Told::TimeMs), T(Told::Voltage), T(Told::Amps), T(Told::Watts)], false)
            }
            FunctionKind::SafetyRelay => table(
                &[P(PointUse::Supply), T(Told::Channels)],
                &[P(PointUse::Reset), T(Told::Resets), P(PointUse::Feedback), WAYS, T(Told::TimeMs), T(Told::Voltage), T(Told::Amps), T(Told::Watts)],
                true,
            ),
            FunctionKind::PowerSupply => {
                // A battery is not fed.
                table(&[P(PointUse::Output)], &[P(PointUse::Input), T(Told::Gives), T(Told::RatedAmps), T(Told::Voltage), WAYS], false)
            }
            FunctionKind::Lamp | FunctionKind::Motor | FunctionKind::Load => table(&[P(PointUse::Points)], LOAD, false),
            FunctionKind::Drive => table(
                &[P(PointUse::Input), P(PointUse::Output)],
                &[
                    P(PointUse::Enable),
                    P(PointUse::SpeedSignal),
                    T(Told::Signal),
                    T(Told::SpeedPercent),
                    P(PointUse::Direction),
                    P(PointUse::SafeStop),
                    T(Told::UpMs),
                    T(Told::DownMs),
                    WAYS,
                    T(Told::Voltage),
                    T(Told::Gives),
                ],
                false,
            ),
            FunctionKind::ShuntRelease | FunctionKind::UndervoltageRelease => table(&[P(PointUse::Coil)], LOAD, false),
        }
    }

    fn trips(self) -> bool {
        matches!(self, FunctionKind::Breaker | FunctionKind::Fuse | FunctionKind::OverloadRelay | FunctionKind::ResidualCurrentDevice)
    }
}

impl Takes {
    /// Its word in a form.
    pub fn word(self) -> &'static str {
        match self {
            Takes::Points(role) => role.word(),
            Takes::Told(told) => told.word(),
        }
    }

    /// What it is to be, for whoever left it out.
    pub fn needs(self) -> &'static str {
        match self {
            Takes::Points(PointUse::Coil) => "the two points of its coil, the plus first",
            Takes::Points(PointUse::Set) => "the two points of the coil that sets it",
            Takes::Points(PointUse::Reset) => RESET,
            Takes::Points(PointUse::Supply) => "the two points it is fed at, the plus first",
            Takes::Points(PointUse::Input) => "the two points it is fed at; of a drive also three phases",
            Takes::Points(PointUse::Output) => "the two points of what it gives, the plus first; of a drive its three phases",
            Takes::Points(PointUse::Feedback) => "the two points of its feedback loop",
            Takes::Points(PointUse::Points) => "the points it lies between",
            Takes::Points(PointUse::Enable) => "the two points a contact or a voltage enables it at",
            Takes::Points(PointUse::SpeedSignal) => "the two points of the signal of its speed, the plus first",
            Takes::Points(PointUse::Direction) => "the two points a contact or a voltage turns it backward at",
            Takes::Points(PointUse::SafeStop) => "the two points of its safe stop, or four for two channels",
            Takes::Told(told) => match told {
                Told::Ways => WAYS,
                Told::Joins => "the points it joins, as a list for each group",
                Told::Channels => "the two points of each channel, for one or two channels",
                Told::Voltage => VOLTAGE,
                Told::Gives => VOLTAGE,
                Told::Amps | Told::Watts | Told::RatedAmps => ABOVE_NONE,
                Told::Curve => "its trip curve",
                Told::Positions => "how many positions it has",
                Told::PositionNames => "the names of its positions, one for each, in order",
                Told::Rest => "the position it rests in, one it stays in, counted from 0",
                Told::Springs => SPRINGS,
                Told::Timing => "on_delay, off_delay, pulse or flashing",
                Told::TimeMs => "its time in milliseconds",
                Told::Resets => "by_itself, by_hand or by_hand_let_go",
                Told::Signal => SIGNAL,
                Told::Range => "a range as `0..10 bar`",
                Told::SpeedPercent => "a number above 0, to 100",
                Told::UpMs => "its time to full speed in milliseconds",
                Told::DownMs => "its time from full speed to a stand in milliseconds",
                Told::Also => "a list of further functions, each as a kind",
            },
        }
    }
}

const WAYS: &str = "its contacts and poles, each with its points";
const RESET: &str = "the two points of its reset";
const VOLTAGE: &str = "a voltage as `24 V DC` or `230 V AC`";
const ABOVE_NONE: &str = "a number above 0";
const SPRINGS: &str = "all_stay, or the positions it goes back from, each to one it stays in";
const SIGNAL: &str = "a listed signal, as `4..20 mA`, `0..10 V` or `Pt100`";

/// What `ways` is missing.
pub(in super::super) fn no_ways() -> Wrong {
    Wrong::Missing { word: Told::Ways.word(), needs: WAYS }
}

fn unfit(word: &'static str, needs: &'static str, found: impl ToString) -> Wrong {
    Wrong::Unfit { word, needs, found: found.to_string() }
}

fn shown(points: &[String]) -> String {
    format!("[{}]", points.join(", "))
}

impl GivenKind {
    /// A form with nothing filled in.
    pub fn new(of: Of, is: FunctionKind) -> GivenKind {
        GivenKind {
            of,
            is,
            points: BTreeMap::new(),
            channels: Vec::new(),
            joins: Vec::new(),
            ways: Vec::new(),
            voltage: None,
            gives: None,
            amps: None,
            watts: None,
            rated_amps: None,
            curve: None,
            positions: None,
            position_names: Vec::new(),
            rest: None,
            springs: None,
            timing: None,
            time_ms: None,
            resets: None,
            signal: None,
            range: None,
            speed_percent: None,
            up_ms: None,
            down_ms: None,
            also: Vec::new(),
        }
    }

    /// It and its further functions.
    pub(in super::super) fn functions(&self) -> impl Iterator<Item = &GivenKind> {
        std::iter::once(self).chain(&self.also)
    }

    /// Every group of points it names, without its further functions.
    pub(in super::super) fn groups(&self) -> impl Iterator<Item = &Vec<String>> {
        self.points.values().chain(&self.channels).chain(&self.joins).chain(self.ways.iter().map(|w| &w.points))
    }

    /// The points that are for `role`; none when they are not given.
    pub fn role(&self, role: PointUse) -> &[String] {
        self.points.get(&role).map(Vec::as_slice).unwrap_or_default()
    }

    fn has(&self, what: Takes) -> bool {
        match what {
            Takes::Points(role) => self.points.contains_key(&role),
            Takes::Told(told) => match told {
                Told::Ways => !self.ways.is_empty(),
                Told::Joins => !self.joins.is_empty(),
                Told::Channels => !self.channels.is_empty(),
                Told::Voltage => self.voltage.is_some(),
                Told::Gives => self.gives.is_some(),
                Told::Amps => self.amps.is_some(),
                Told::Watts => self.watts.is_some(),
                Told::RatedAmps => self.rated_amps.is_some(),
                Told::Curve => self.curve.is_some(),
                Told::Positions => self.positions.is_some(),
                Told::PositionNames => !self.position_names.is_empty(),
                Told::Rest => self.rest.is_some(),
                Told::Springs => self.springs.is_some(),
                Told::Timing => self.timing.is_some(),
                Told::TimeMs => self.time_ms.is_some(),
                Told::Resets => self.resets.is_some(),
                Told::Signal => self.signal.is_some(),
                Told::Range => self.range.is_some(),
                Told::SpeedPercent => self.speed_percent.is_some(),
                Told::UpMs => self.up_ms.is_some(),
                Told::DownMs => self.down_ms.is_some(),
                Told::Also => !self.also.is_empty(),
            },
        }
    }

    /// The position a switch that turns rests in: the one that is said, or the lowest it stays in.
    pub fn rests_in(&self) -> u32 {
        self.rest.unwrap_or_else(|| self.springs.as_ref().map(Springs::rests_in).unwrap_or_default())
    }

    /// How a safety relay is reset: by hand when let go, if nothing is said.
    pub(in super::super) fn resets(&self) -> Resets {
        self.resets.unwrap_or(Resets::ByHandLetGo)
    }

    /// All that is wrong with it by itself, whatever drawing it is for. Empty: it is complete, but for ways the drawing can have.
    pub fn wrong(&self) -> Vec<Wrong> {
        let mut wrong = self.wrong_alone();
        if matches!(self.is, FunctionKind::ShuntRelease | FunctionKind::UndervoltageRelease) {
            wrong.push(Wrong::NoBreaker(self.is.word()));
        }
        for (place, also) in self.also.iter().enumerate() {
            let mut of = also.wrong_alone();
            if matches!(also.is, FunctionKind::ShuntRelease | FunctionKind::UndervoltageRelease) && !self.is.trips() {
                of.push(Wrong::NoBreaker(also.is.word()));
            }
            // It has none of its own, and what the drawing shows is of the device.
            if also.ways.is_empty() && also.is.needs_ways() && !of.contains(&no_ways()) {
                of.push(no_ways());
            }
            if !also.also.is_empty() {
                of.push(Wrong::Stray(Told::Also.word().to_string()));
            }
            wrong.extend(of.into_iter().map(|why| Wrong::InAlso { place, why: Box::new(why) }));
        }
        wrong
    }

    /// All that is wrong with this one function.
    fn wrong_alone(&self) -> Vec<Wrong> {
        let takes = self.is.takes();
        let mut wrong: Vec<Wrong> = Vec::new();
        for what in takes.must.iter().filter(|what| !self.has(**what)) {
            wrong.push(Wrong::Missing { word: what.word(), needs: what.needs() });
        }
        let all = PointUse::ALL
            .iter()
            .map(|role| Takes::Points(*role))
            .chain(Told::ALL.iter().filter(|told| **told != Told::Also).map(|told| Takes::Told(*told)));
        let strays = all.filter(|what| self.has(*what) && !takes.must.contains(what) && !takes.may.contains(what));
        wrong.extend(strays.map(|what| Wrong::Stray(what.word().to_string())));
        self.wrong_points(&mut wrong);
        self.wrong_ways(&mut wrong);
        self.wrong_figures(&mut wrong);
        wrong
    }

    fn wrong_points(&self, wrong: &mut Vec<Wrong>) {
        for (role, points) in &self.points {
            let (fits, needs) = match (self.is, role) {
                (FunctionKind::Motor, PointUse::Points) => {
                    (matches!(points.len(), 2 | 3 | 6), "two points, three phases or both ends of three windings")
                }
                (FunctionKind::Load, PointUse::Points) => (matches!(points.len(), 2 | 3), "two points or three phases"),
                (FunctionKind::Transmitter, PointUse::Points) => (points.len() > 1, "two points or more"),
                (FunctionKind::Drive, PointUse::Input) => (matches!(points.len(), 2 | 3), "two points or three phases"),
                (FunctionKind::Drive, PointUse::Output) => (points.len() == 3, "three phases, in the order in which its motor turns forward"),
                (FunctionKind::Drive, PointUse::SafeStop) => (matches!(points.len(), 2 | 4), "two points, or four for two channels"),
                (FunctionKind::SafetyRelay, PointUse::Reset) => (matches!(points.len(), 1 | 2), "two points, or the one a voltage comes to"),
                _ => (points.len() == 2, "two points"),
            };
            if !fits {
                wrong.push(unfit(role.word(), needs, shown(points)));
            }
        }
        if self.channels.len() > 2 {
            wrong.push(unfit(Told::Channels.word(), "one or two channels", self.channels.len()));
        }
        wrong.extend(self.channels.iter().filter(|c| c.len() != 2).map(|c| unfit(Told::Channels.word(), "two points for each", shown(c))));
        wrong.extend(self.joins.iter().filter(|j| j.len() < 2).map(|j| unfit(Told::Joins.word(), "two points or more for each", shown(j))));

        // A point can be of two things, as the return of two coils. One thing does not have it twice, and no two things are the same pair.
        let mut twice: BTreeSet<&str> = BTreeSet::new();
        let mut met: BTreeSet<BTreeSet<&str>> = BTreeSet::new();
        let stops = self.role(PointUse::SafeStop);
        for group in self.groups() {
            let mut own: BTreeSet<&str> = BTreeSet::new();
            // The two channels of a safe stop can have one return.
            let is_return =
                |p: &&str| std::ptr::eq(group.as_slice(), stops) && stops.chunks(2).all(|pair| pair.iter().filter(|x| x.trim() == *p).count() == 1);
            twice.extend(group.iter().map(|p| p.trim()).filter(|p| !own.insert(p) && !is_return(p)));
            if own.len() > 1 && !met.insert(own) {
                wrong.push(Wrong::TwiceGiven(shown(group)));
            }
        }
        // What is always joined is so once.
        let mut joined: BTreeSet<&str> = BTreeSet::new();
        twice.extend(self.joins.iter().flatten().map(|p| p.trim()).filter(|p| !joined.insert(p)));
        wrong.extend(twice.into_iter().map(|point| Wrong::TwiceGiven(point.to_string())));
    }

    fn wrong_ways(&self, wrong: &mut Vec<Wrong>) {
        for way in &self.ways {
            let (count, needs) = match way.pole {
                PoleKind::No | PoleKind::Nc => (2, "two points for a contact that opens or closes"),
                PoleKind::Co => (3, "the common, the closed side and the open side of a change-over"),
            };
            if way.points.len() != count {
                wrong.push(unfit(Told::Ways.word(), needs, shown(&way.points)));
            }
            let fits = match way.moves {
                WayMoves::WithDevice => true,
                WayMoves::OnTrip => self.is.trips() || self.is == FunctionKind::Drive,
                WayMoves::Never => self.is.trips(),
                WayMoves::AfterItsTime => matches!(self.is, FunctionKind::Timer | FunctionKind::SafetyRelay),
            };
            if !fits {
                wrong.push(Wrong::MovesNot { way: shown(&way.points), moves: way.moves.word(), is: self.is.word() });
            }
            if self.is != FunctionKind::Selector && !way.closed_in.is_empty() {
                wrong.push(Wrong::Stray("closed_in".to_string()));
            }
            let positions = self.positions.unwrap_or(MOST_POSITIONS);
            if self.is == FunctionKind::Selector && (way.closed_in.is_empty() || way.closed_in.iter().any(|p| *p >= positions)) {
                let found = way.closed_in.iter().map(ToString::to_string).collect::<Vec<_>>();
                wrong.push(unfit("closed_in", "the positions a way is closed in, counted from 0", shown(&found)));
            }
        }
    }

    fn wrong_figures(&self, wrong: &mut Vec<Wrong>) {
        let figures = [(Told::Amps, self.amps), (Told::Watts, self.watts), (Told::RatedAmps, self.rated_amps)];
        let volts = [(Told::Voltage, self.voltage), (Told::Gives, self.gives)].map(|(told, v)| (told, v.map(|v| v.volts.0)));
        for (told, value) in figures.into_iter().chain(volts) {
            if let Some(value) = value.filter(|v| !(v.is_finite() && *v > 0.0)) {
                wrong.push(unfit(told.word(), Takes::Told(told).needs(), value));
            }
        }
        if self.amps.is_some() && self.watts.is_some() {
            wrong.push(Wrong::OneOf { one: Told::Amps.word(), other: Told::Watts.word() });
        }
        if self.positions.is_some_and(|n| !(2..=MOST_POSITIONS).contains(&n)) {
            wrong.push(unfit(Told::Positions.word(), "2 to 64", self.positions.unwrap_or_default()));
        }
        if let Some(springs) = self.springs.as_ref().filter(|s| s.problem(self.positions.unwrap_or(MOST_POSITIONS)).is_some()) {
            wrong.push(unfit(Told::Springs.word(), SPRINGS, serde_json::json!(springs)));
        }
        let is_name = |n: &String| PositionName::new(n.trim()).is_ok();
        let is_named = u32::try_from(self.position_names.len()).ok() == self.positions && self.position_names.iter().all(is_name);
        if !self.position_names.is_empty() && !is_named {
            wrong.push(unfit(Told::PositionNames.word(), "a short name for each of its positions", shown(&self.position_names)));
        }
        let stays = |p: u32| p < self.positions.unwrap_or(MOST_POSITIONS) && self.springs.as_ref().is_none_or(|s| s.back_from(p).is_none());
        if let Some(rest) = self.rest.filter(|p| !stays(*p)) {
            wrong.push(unfit(Told::Rest.word(), Takes::Told(Told::Rest).needs(), rest));
        }
        if self.speed_percent.is_some_and(|part| !(part > 0.0 && part <= 100.0)) {
            wrong.push(unfit(Told::SpeedPercent.word(), Takes::Told(Told::SpeedPercent).needs(), self.speed_percent.unwrap_or_default()));
        }
        if self.is == FunctionKind::Drive {
            self.wrong_speed(wrong);
        }
        if self.is == FunctionKind::SafetyRelay {
            match (self.points.contains_key(&PointUse::Reset), self.resets()) {
                (false, Resets::ByHand | Resets::ByHandLetGo) => {
                    wrong.push(Wrong::Missing { word: PointUse::Reset.word(), needs: "the two points of its reset, or \"resets\" with by_itself" });
                }
                (true, Resets::ByItself) => wrong.push(Wrong::OneOf { one: PointUse::Reset.word(), other: "resets by_itself" }),
                (true, Resets::ByHand | Resets::ByHandLetGo) | (false, Resets::ByItself) => {}
            }
        }
        self.wrong_signal(wrong);
    }

    /// A drive has the points of a signal and which one it is, or a fixed speed, or neither.
    fn wrong_speed(&self, wrong: &mut Vec<Wrong>) {
        let missing = |what: Takes| Wrong::Missing { word: what.word(), needs: what.needs() };
        match (self.points.contains_key(&PointUse::SpeedSignal), &self.signal) {
            (true, None) => wrong.push(missing(Takes::Told(Told::Signal))),
            (false, Some(_)) => wrong.push(missing(Takes::Points(PointUse::SpeedSignal))),
            (true, Some(signal)) if !matches!(carries(signal), Some(Carries::Current | Carries::Voltage)) => {
                wrong.push(unfit(Told::Signal.word(), "a current or a voltage", signal.label()));
            }
            (true, Some(_)) | (false, None) => {}
        }
        if self.points.contains_key(&PointUse::SpeedSignal) && self.speed_percent.is_some() {
            wrong.push(Wrong::OneOf { one: PointUse::SpeedSignal.word(), other: Told::SpeedPercent.word() });
        }
    }

    fn wrong_signal(&self, wrong: &mut Vec<Wrong>) {
        if self.is == FunctionKind::Transmitter
            && let Some(signal) = &self.signal
        {
            let has = |role: PointUse| self.points.contains_key(&role);
            let missing = |role: PointUse, needs: &'static str| Wrong::Missing { word: role.word(), needs };
            match carries(signal) {
                None => wrong.push(unfit(Told::Signal.word(), SIGNAL, signal.label())),
                Some(Carries::Temperature) => {
                    wrong.extend((!has(PointUse::Points)).then(|| missing(PointUse::Points, "all points of the thermometer")));
                    let strays = [PointUse::Supply, PointUse::Output].into_iter().filter(|role| has(*role));
                    wrong.extend(strays.map(|role| Wrong::Stray(role.word().to_string())));
                }
                Some(carries) => {
                    let supply = "the two points it is fed at, the plus first; with two points in all, those of its loop";
                    wrong.extend((!has(PointUse::Supply)).then(|| missing(PointUse::Supply, supply)));
                    let needs_output = carries == Carries::Voltage && !has(PointUse::Output);
                    wrong.extend(needs_output.then(|| missing(PointUse::Output, "the point of its signal and the one it goes back to")));
                    wrong.extend(has(PointUse::Points).then(|| Wrong::Stray(PointUse::Points.word().to_string())));
                }
            }
        }
    }
}
