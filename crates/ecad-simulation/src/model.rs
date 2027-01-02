//! A circuit as a simulation sees it: points, what joins them, and devices with their kinds and ways.
//!
//! # Semantics
//! - A **point** is a number, `0..Circuit::points`: one connection point of a device, or one potential of the mains.
//! - A **wire** joins two points until it is cut. A **join** always does: a bridge in a symbol, a jumper bar, a potential
//!   drawn again elsewhere.
//! - A **way** is a pole or a contact of a device: it joins two points while it is closed. A change-over is two ways from
//!   its common, one closed at rest and one open. A way that its device's [`Kind`] cannot move is a mistake of whoever made the
//!   circuit: it stays as at rest.
//! - Every figure is as the drawing or the part gives it. One it does not give is `None`, never a made-up value.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ecad_model::objects::behaviour::{Springs, TimerFunction};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::{DeviceId, PotentialId, WireId};

use super::held::Kept;
use super::names::PositionNames;
use super::pulses::Pulses;
use super::signals::Span;
use ecad_electrical::checks::Sentence;

/// A point's number in its [`Circuit`].
pub type Point = usize;

/// A device by its place in [`Circuit::devices`]. Several can have the same [`Device::id`]: each fuse of a bank, each output of a
/// protector, each coil of a valve, the button and the lamp of one push button is one of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Part(pub usize);

/// Something of a circuit a person can name: what a test turns on, cuts or looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    Part(Part),
    /// A channel of a PLC card, by the number it has there.
    Output(Part, u32),
    Input(Part, u32),
    Wire(WireId),
    /// By its place in [`Circuit::mains`].
    Mains(usize),
}

/// The names of a circuit's things, as a person reads them on the drawing.
pub trait Names {
    /// What `name` stands for. `None`: nothing, or more than one thing.
    fn find(&self, name: &str) -> Option<Thing>;

    /// The name of `thing`: [`Names::find`] leads back to it.
    fn name(&self, thing: Thing) -> String;

    /// What the project knows `thing` by: [`Names::with_id`] leads back to it. `None`: there is no project, or nothing in it tells the thing
    /// from another.
    fn id(&self, _thing: Thing) -> Option<Kept> {
        None
    }

    /// The thing that `id` stands for. `None`: there is none.
    fn with_id(&self, _id: &Kept) -> Option<Thing> {
        None
    }

    /// What the positions of the selector `part` are called. `None`: the drawing does not say, or it is none.
    fn positions(&self, _part: Part) -> Option<&PositionNames> {
        None
    }
}

/// A circuit read from a drawing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Circuit {
    /// How many points it has.
    pub points: usize,
    pub wires: Vec<Wire>,
    pub joins: Vec<[Point; 2]>,
    pub mains: Vec<Mains>,
    pub devices: Vec<Device>,
    /// The two points of a feed, a coil, a load or a supply's input that are marked + and -, the one marked + first, in the order
    /// that thing has them. It works with DC this way round only. Two points with no marks are not here: either way will do.
    pub polarised: BTreeSet<[Point; 2]>,
    /// The points of what nothing is known of, each with its device: all of one with no kind, a contact that can be open or closed at rest,
    /// a channel of a PLC that is not tried. Any point of one device can lead to any other, and none lets anything through. What a signal
    /// does that comes to one is not known either.
    pub not_known: BTreeMap<Point, Part>,
    /// The test pulses that points give and expect.
    pub pulses: Pulses,
}

/// One wire: a single link between two points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wire {
    pub id: WireId,
    pub ends: [Point; 2],
}

/// A supply that comes in from outside: there until it is lost.
#[derive(Debug, Clone, PartialEq)]
pub struct Mains {
    /// Its conductors. Volts between two of them are the difference of theirs.
    pub lines: Vec<MainsLine>,
}

/// One conductor of the mains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MainsLine {
    pub potential: PotentialId,
    pub point: Point,
    /// Against the return of its mains, which has none itself.
    pub volts: Volts,
}

/// A voltage: an AC one by its size and its angle, and a DC one. Both at once is a mistake in the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Volts {
    /// The two parts of the AC voltage, in phase with the first line of its supply and a quarter turn behind it.
    pub ac: [f64; 2],
    pub dc: f64,
}

/// A device in the circuit.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// The device of the project it is, or is a part of.
    pub id: DeviceId,
    /// `None`: nothing says what it is. It is drawn grey and lets nothing through, whatever its ways say.
    pub kind: Option<Kind>,
    /// Its poles and contacts, on whichever page each is drawn.
    pub ways: Vec<Way>,
    /// What the drawing does not say and the simulation tells the person.
    pub unknown: Vec<Unknown>,
}

/// A pole or a contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    pub ends: [Point; 2],
    /// Closed at rest: with the coil dead, the button not pressed, the breaker off.
    pub closed_at_rest: bool,
    pub moves: Moves,
    /// A main pole rather than an auxiliary contact.
    pub power: bool,
}

/// When a way moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moves {
    /// With its device.
    WithDevice,
    /// Only when its device trips.
    OnTrip,
    /// Never: an overload relay's main poles.
    Never,
    /// After its device's time: the delayed contacts of a timer, the delayed outputs of a safety relay.
    AfterItsTime,
    /// With this output channel of its PLC card.
    Channel(u32),
    /// Closed while a switch that turns stands in one of these positions. `closed_at_rest` says the same for position 0.
    InPositions(Positions),
}

/// Some of the positions of a switch that turns, counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Positions(u64);

impl Positions {
    /// How many positions a switch can have.
    pub const MOST: u32 = ecad_model::objects::behaviour::MOST_POSITIONS;

    /// These positions. One from [`Positions::MOST`] on is left out.
    pub fn of(positions: &[u32]) -> Positions {
        Positions(positions.iter().filter_map(|p| 1_u64.checked_shl(*p)).fold(0, |all, one| all | one))
    }

    pub fn has(self, position: u32) -> bool {
        1_u64.checked_shl(position).is_some_and(|one| self.0 & one != 0)
    }

    /// Whether some position is one of both.
    pub(super) fn meets(self, other: Positions) -> bool {
        self.0 & other.0 != 0
    }
}

/// What a device is in a simulation.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Joins its points by [`Circuit::joins`]; it has no way.
    Passthrough,
    /// Opened and closed by hand; it never trips.
    Disconnect,
    Breaker(Breaker),
    Hand(Hand),
    /// A contact a person or a test switches.
    Sensor,
    /// A sensor with a switched output, and what feeds it. Its way goes from its plus to its output (PNP) or from its minus (NPN).
    /// Without its supply every way that moves with it is open, also one that is closed at rest.
    FedSensor(Feed),
    Transmitter(Transmitter),
    Coil(Coil),
    /// A coil whose ways change over each time it pulls in, and stay so when it lets go.
    Impulse(Coil),
    Latching(Latching),
    Timer(Timer),
    SafetyRelay(SafetyRelay),
    /// A PLC card. Its outputs are its ways ([`Moves::Channel`]).
    Card(Card),
    Supply(Supply),
    Load(Load),
    /// The coil in a breaker that trips it: every breaker with the same [`Device::id`].
    Release(Release),
    Drive(Drive),
}

/// A device that opens by itself on too much current: a breaker, a fuse, an overload relay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breaker {
    /// The current it is made or set for, in amperes. `None`: it never trips by itself.
    pub rated: Option<f64>,
    /// It trips at once from this many times its rating. `None`: only after its time, as an overload relay does.
    pub at_once: Option<f64>,
    /// Worked by a residual current too: it can be tripped by a click, never by itself.
    pub residual: bool,
    /// A person switches it on and off. A fuse, an overload relay and a channel of an electronic protector are always in until they trip.
    pub by_hand: bool,
}

impl Device {
    /// Whether a person switches it on and off as a whole: a breaker, a disconnect.
    pub fn is_switched_on(&self) -> bool {
        match &self.kind {
            Some(Kind::Disconnect) => true,
            Some(Kind::Breaker(breaker)) => breaker.by_hand && self.ways.iter().any(|w| w.moves == Moves::WithDevice),
            Some(
                Kind::Passthrough
                | Kind::Hand(_)
                | Kind::Sensor
                | Kind::FedSensor(_)
                | Kind::Transmitter(_)
                | Kind::Coil(_)
                | Kind::Impulse(_)
                | Kind::Latching(_)
                | Kind::Timer(_)
                | Kind::SafetyRelay(_)
                | Kind::Card(_)
                | Kind::Supply(_)
                | Kind::Load(_)
                | Kind::Release(_)
                | Kind::Drive(_),
            )
            | None => false,
        }
    }
}

/// How a switch worked by hand behaves when it is let go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hand {
    SpringsBack,
    /// Stays until it is worked again: a selector of two positions, an emergency stop.
    Stays,
    /// Turns through so many positions, and begins in the one it rests in. Its ways are [`Moves::InPositions`].
    Turns {
        positions: u32,
        rest: u32,
        springs: Springs,
    },
}

/// Where a device with electronics in it is fed. It draws its own current there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Feed {
    pub ends: [Point; 2],
    pub rated: Rated,
}

/// A coil that moves its device's ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coil {
    pub ends: [Point; 2],
    pub rated: Rated,
}

/// A coil that trips the breaker it is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Release {
    pub coil: Coil,
    pub trips: Releases,
}

/// When a release trips its breaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Releases {
    /// While it has its voltage.
    WithVoltage,
    /// While it has none, so the breaker cannot be switched on without it.
    WithoutVoltage,
}

/// A frequency converter, or with no speed to set a soft starter. The ways that move with it are its ready contacts: moved while it has its
/// supply, its safe stop is closed and it has not tripped. Its fault contacts are [`Moves::OnTrip`].
///
/// Each pair of points that switches it is on while a voltage lies between the two, or while a contact joins them and they have none of
/// their own: then it is the drive's own voltage that comes back.
#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    /// Where it is fed: two points, or three phases.
    pub input: Vec<Point>,
    /// What its input is made for. What it draws is what its motor does.
    pub rated: Rated,
    /// Its three phases, in the order in which a motor turns forward.
    pub output: [Point; 3],
    /// What it gives, in volts from line to line. `None`: as much as it is fed.
    pub output_volts: Option<f64>,
    /// `None`: it runs as soon as it is fed.
    pub enable: Option<[Point; 2]>,
    /// While it is on the motor turns backward. `None`: always forward.
    pub direction: Option<[Point; 2]>,
    /// One pair for each channel. It runs only while all of them are on. Empty: it has no safe stop.
    pub safe_stop: Vec<[Point; 2]>,
    pub speed: DriveSpeed,
    /// From a stand to its full speed and back, in milliseconds. `None`: [`Figures::run_up_ms`].
    pub up_ms: Option<u32>,
    pub down_ms: Option<u32>,
}

/// The speed a drive is set to.
#[derive(Debug, Clone, PartialEq)]
pub enum DriveSpeed {
    /// A part of its full speed, up to 1.
    Fixed(f64),
    /// A current or a voltage from the first of `ends` to the second: its low end is a stand, or full speed backward for one that goes below
    /// nothing, and its high end full speed.
    Signal { signal: AnalogSignal, ends: [Point; 2] },
}

impl Drive {
    /// The pairs of points it looks at as at an input of a PLC.
    pub(super) fn switched_by(&self) -> impl Iterator<Item = [Point; 2]> + '_ {
        self.enable.into_iter().chain(self.direction).chain(self.safe_stop.iter().copied())
    }

    /// The pairs of points it is fed between.
    pub(super) fn fed_between(&self) -> Vec<[Point; 2]> {
        match self.input[..] {
            [a, b] => vec![[a, b]],
            [a, b, c] => vec![[a, b], [b, c], [c, a]],
            _ => Vec::new(),
        }
    }
}

/// Two coils on one set of contacts, which stay where they were put, also with no supply. With a voltage on both, reset wins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Latching {
    pub set: Coil,
    pub reset: Coil,
}

/// A coil with a time. Its ways move with the coil ([`Moves::WithDevice`]) or as its function says ([`Moves::AfterItsTime`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timer {
    pub coil: Coil,
    pub function: TimerFunction,
    /// In milliseconds. `None`: [`Figures::timer_ms`].
    pub time_ms: Option<u32>,
}

/// A safety relay. A pair of points of it is **made** while wires, joins and closed ways alone join the two. Its ways move at once
/// or, for the delayed ones, open after its time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafetyRelay {
    pub feed: Feed,
    pub channel: [Point; 2],
    /// `None`: it has one channel. Two that share a point cannot be told from each other, so a cross fault is not seen.
    pub second: Option<[Point; 2]>,
    /// Must be made for the outputs to close. `None`: it has no such loop.
    pub feedback: Option<[Point; 2]>,
    pub reset: SafetyReset,
    /// Of its delayed outputs, in milliseconds. `None`: [`Figures::timer_ms`].
    pub delay_ms: Option<u32>,
}

impl SafetyRelay {
    /// The one point of its reset that a voltage comes to, if it is reset so.
    pub(super) fn reset_fed_at(&self) -> Option<Point> {
        match self.reset {
            SafetyReset::ByHand(ResetAt::Fed(at)) | SafetyReset::ByHandLetGo(ResetAt::Fed(at)) => Some(at),
            SafetyReset::ByHand(ResetAt::Joined(_)) | SafetyReset::ByHandLetGo(ResetAt::Joined(_)) | SafetyReset::ByItself => None,
        }
    }

    /// The pairs of points it looks at: its channels, its feedback loop and its reset.
    pub(super) fn contacts(&self) -> impl Iterator<Item = [Point; 2]> {
        let reset = match self.reset {
            SafetyReset::ByItself => None,
            SafetyReset::ByHand(at) | SafetyReset::ByHandLetGo(at) => at.joined(),
        };
        [Some(self.channel), self.second, self.feedback, reset].into_iter().flatten()
    }
}

/// How a safety relay is reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyReset {
    ByItself,
    /// While it is there.
    ByHand(ResetAt),
    /// When it was there and is gone again.
    ByHandLetGo(ResetAt),
}

/// Where the reset of a safety relay comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetAt {
    /// Two points that a button joins.
    Joined([Point; 2]),
    /// One point that a voltage comes to, against the minus it is fed with: through a button, or from an output of a PLC.
    Fed(Point),
}

impl ResetAt {
    /// The two points a button joins.
    pub(super) fn joined(self) -> Option<[Point; 2]> {
        match self {
            ResetAt::Joined(ends) => Some(ends),
            ResetAt::Fed(_) => None,
        }
    }
}

/// A sensor that gives a value as a signal.
#[derive(Debug, Clone, PartialEq)]
pub struct Transmitter {
    pub signal: AnalogSignal,
    /// The values it can be set to. It begins at the low one.
    pub takes: Span,
    pub wired: Wired,
}

/// How a sensor that gives a value is wired.
#[derive(Debug, Clone, PartialEq)]
pub enum Wired {
    /// By two wires: it is fed by the loop it lies in, and lets its current through from its plus to its minus.
    Loop(Feed),
    /// It has a supply of its own. Its signal comes out of the first of `ends` and goes back into the second, which can be the minus of
    /// its supply.
    Fed { feed: Feed, ends: [Point; 2] },
    /// It is a thermometer, which needs no supply.
    Thermometer(Probe),
}

/// The points of a resistance thermometer or a thermocouple, or of an input for one.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub points: Vec<Point>,
    /// They are two that are marked, the first one +: it reads one way round only.
    pub marked: bool,
}

/// A PLC card. Its channels are told apart by their numbers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    /// `None`: nothing says where it is fed, and it counts as fed.
    pub feed: Option<Feed>,
    pub inputs: Vec<Input>,
    /// Its analogue inputs.
    pub value_inputs: Vec<ValueInput>,
    /// Its analogue outputs.
    pub value_outputs: Vec<ValueOutput>,
}

/// An analogue input of a PLC card.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueInput {
    pub channel: u32,
    pub signal: AnalogSignal,
    pub at: ReadsAt,
    /// It is wired at the point for the other sort of signal: that for a current while it reads a voltage, or the other way round.
    pub at_other_point: bool,
}

/// Where an analogue input reads.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadsAt {
    /// A current or a voltage, from the first to the second.
    Ends([Point; 2]),
    Thermometer(Probe),
}

/// The points an analogue input reads at.
pub(super) fn reads_at(input: &ValueInput) -> &[Point] {
    match &input.at {
        ReadsAt::Ends(ends) => ends,
        ReadsAt::Thermometer(probe) => &probe.points,
    }
}

/// The points the signal of a sensor is at.
pub(super) fn signal_points(made: &Transmitter) -> &[Point] {
    match &made.wired {
        Wired::Loop(feed) => &feed.ends,
        Wired::Fed { ends, .. } => ends,
        Wired::Thermometer(probe) => &probe.points,
    }
}

/// An analogue output of a PLC card: it gives its signal out of the first point, back into the second.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueOutput {
    pub channel: u32,
    pub signal: AnalogSignal,
    pub ends: [Point; 2],
}

/// An input of a PLC card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    pub channel: u32,
    /// Where it reads its voltage. With DC the first is to be the positive one.
    pub ends: [Point; 2],
    /// Without its amps it draws 3 mA; without its volts it reads 1 at any voltage.
    pub rated: Rated,
}

/// A device that makes one voltage out of another.
#[derive(Debug, Clone, PartialEq)]
pub struct Supply {
    /// Where it is fed. None for a battery, which gives its voltage by itself.
    pub input: Option<[Point; 2]>,
    /// What its input is made for, in volts.
    pub input_volts: Option<f64>,
    /// Its output: the side that goes out to loads first.
    pub output: [Point; 2],
    pub output_volts: f64,
    /// An AC output is in phase with the input, if it has one.
    pub output_dc: bool,
    /// The most it gives, in amperes.
    pub output_amps: Option<f64>,
    /// What is wired to its output has plus and minus the other way round.
    pub is_swapped: bool,
}

/// What draws current and shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Load {
    pub shows: Shows,
    /// Two points, the three phases of a motor in order (U, V, W), or both ends of its three windings (U1, V1, W1, U2, V2, W2).
    pub ends: Vec<Point>,
    /// With six ends, as for the motor in delta.
    pub rated: Rated,
}

/// What a load does while it has its voltage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    Lights,
    Turns,
    Works,
}

/// What a coil or a load is made for.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rated {
    /// Between two of its points; for three phases, from line to line.
    pub volts: Option<f64>,
    /// `Some(true)`: DC. `None`: not said, either will do.
    pub dc: Option<bool>,
    /// What it draws at that voltage, in each line.
    pub amps: Option<f64>,
}

/// What a drawing does not say, told to the person beside the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unknown {
    /// What it is: it is grey.
    Kind,
    /// Whether a contact of it is open or closed at rest: that contact lets nothing through.
    Contact,
    /// Where this channel of a PLC card is fed, or where its current goes back: nothing comes out of it or is read there.
    Channel(u32),
    /// Its rated current: it never trips by itself.
    Rating,
    /// Its voltage: a coil pulls in at any, a load is never broken by too much.
    Volts,
    /// Its current: the amps that pass through what feeds it are too low.
    Amps,
    /// The voltage a supply gives, or a supply out of a PLC card: it gives none.
    Output,
    /// Its time: it has [`Figures::timer_ms`].
    Time,
    /// That it is a timer, which has a delayed contact: that contact never moves.
    Delay,
    /// What its signal carries: no value is given or read there.
    Signal,
    /// Which points of a sensor are its supply, and which its signal: it gives nothing.
    Points,
    /// Whether a coil in a breaker trips it with its voltage or without: it does nothing.
    Release,
    /// The kind that it, its part and its symbol say together lacks points or figures it cannot do without: it is grey.
    Misfit,
    /// It is a latching relay, and only the coil that sets it or the one that resets it is drawn: it is grey.
    OneCoil,
    /// Where a drive is enabled: it runs as soon as it is fed.
    Enable,
    /// Nothing is missing: IO-Link, a position and a measurement are not tried.
    NotTried,
}

impl Unknown {
    /// What is not known, what follows from it, and where to say it.
    pub fn sentence(self) -> Sentence {
        match self {
            Unknown::Kind => Sentence::new("It is not known what it does in a circuit, so it lets nothing through. Draw it with the built-in symbol of what it is; one that needs a supply has its points marked + and -. For a trial its kind can be given too"),
            Unknown::Contact => Sentence::new("It is not known which of its contacts are open and which closed at rest, so those let nothing through. Draw them with the built-in contact symbols"),
            Unknown::Channel(channel) => Sentence::new("It is not known where channel {channel} is fed or where its current goes back, so it does nothing. Give the slot its supply groups and commons, with Set terminals in its Properties").with("channel", channel),
            Unknown::Rating => Sentence::new("The most current it carries or gives is not known, so it never trips by itself. Type its rated current in its Properties"),
            Unknown::Volts => Sentence::new("Its rated voltage is not known, so it works at any voltage and too much never breaks it. Type the voltage it is made for in its Properties"),
            Unknown::Amps => Sentence::new("The current it draws is not known, so the amps of all that feeds it are too low. Type its current or its power in its Properties"),
            Unknown::Output => Sentence::new("It is not known what voltage it gives, so it gives none. Type its output voltage in its Properties, or a supply for the potential it feeds in the potentials table"),
            Unknown::Time => Sentence::new("Its time is not known, so it takes 1 s. Type it at Timer time in Device properties, or with Change its kind here"),
            Unknown::Delay => Sentence::new("Nothing says that it is a timer, so its delayed contacts never move. Draw it with a timer coil, or choose its Timer function in Device properties"),
            Unknown::Signal => Sentence::new("It is not known what its signal carries, so no value is given or read there. Choose one of the listed signals in its Properties, as 4..20 mA, 0..10 V or Pt100"),
            Unknown::Points => Sentence::new("It is not known which of its points are its supply and which its signal, so it gives nothing. Mark the two points of its supply + and - on its symbol. A signal with two points of its own needs those marked too, and set to be outputs. A sensor with two points in all gives a current"),
            Unknown::Release => Sentence::new("It is not known whether this coil trips its breaker when its voltage comes or when it goes, so it does nothing. For a trial it can be given as a shunt release or an undervoltage release of the breaker"),
            Unknown::Misfit => Sentence::new("The kind it was given does not fit its symbol: something that kind cannot do without is not said there. So it lets nothing through. Give its symbol the points and contacts of that kind, or give it another one"),
            Unknown::OneCoil => Sentence::new("Only one coil of this latching relay is drawn. It is tried with two, one that sets it and one that resets it, so it lets nothing through. Place the other one with the same tag: Latching relay coil, set, or Latching relay coil, reset"),
            Unknown::Enable => Sentence::new("It is not known where it is enabled, so it runs as soon as it is fed. Give the points of its enable"),
            Unknown::NotTried => Sentence::new("IO-Link, position and measurement signals are not part of a simulation, so nothing is given or read there. The drawing needs no change"),
        }
    }
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

/// The round figures a simulation starts with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
    /// A coil pulls in, and a supply works, from this part of its voltage.
    pub pull_in: f64,
    /// A coil lets go under this part of its voltage.
    pub let_go: f64,
    /// Milliseconds from a coil's voltage to its contacts moving, and from its loss.
    pub pull_in_ms: u32,
    pub let_go_ms: u32,
    /// Over this part of its voltage a device says it is too high.
    pub too_high: f64,
    /// Over this part of its voltage a device breaks.
    pub breaks: f64,
    /// A breaker, a fuse or a supply carries this many times its rating for good.
    pub holds: f64,
    /// Above that it trips after so many milliseconds.
    pub trips_ms: u32,
    /// Milliseconds a motor takes to its full speed, and from it to a stand; a drive too that does not say its times.
    pub run_up_ms: u32,
    /// Milliseconds of a timer or a delayed output that does not say its time.
    pub timer_ms: u32,
    /// An input of a PLC reads 1 from this part of its voltage, and 0 under the other. Between them it stays as it was.
    pub input_on: f64,
    pub input_off: f64,
}

impl Default for Figures {
    fn default() -> Figures {
        Figures {
            pull_in: 0.85,
            let_go: 0.5,
            pull_in_ms: 20,
            let_go_ms: 10,
            too_high: 1.1,
            breaks: 1.3,
            holds: 1.13,
            trips_ms: 5_000,
            run_up_ms: 1_000,
            timer_ms: 1_000,
            input_on: 15.0 / 24.0,
            input_off: 5.0 / 24.0,
        }
    }
}
