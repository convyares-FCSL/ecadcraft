//! A circuit as a simulation sees it: points, what joins them, and devices with their kinds and ways.
//!
//! # Semantics
//! - A **point** is a number, `0..Circuit::points`: one connection point of a device, or one potential of the mains.
//! - A **wire** joins two points until it is cut. A **join** always does: a bridge in a symbol, a jumper bar, a potential
//!   drawn again elsewhere.
//! - A **way** is a pole or a contact of a device: it joins two points while it is closed. A change-over is two ways from
//!   its common, one closed at rest and one open.
//! - Every figure is as the drawing or the part gives it. One it does not give is `None`, never a made-up value.

use ecad_model::{DeviceId, PotentialId, WireId};

/// A point's number in its [`Circuit`].
pub type Point = usize;

/// A circuit read from a drawing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Circuit {
    /// How many points it has.
    pub points: usize,
    pub wires: Vec<Wire>,
    pub joins: Vec<[Point; 2]>,
    pub mains: Vec<Mains>,
    pub devices: Vec<Device>,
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
    pub id: DeviceId,
    /// `None`: nothing says what it is. It is drawn grey and lets nothing through.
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
    Coil(Coil),
    Supply(Supply),
    Load(Load),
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
}

/// How a switch worked by hand behaves when it is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    SpringsBack,
    /// Stays until it is worked again: a selector of two positions, an emergency stop.
    Stays,
}

/// A coil that moves its device's ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coil {
    pub ends: [Point; 2],
    pub rated: Rated,
}

/// A device that makes one voltage out of another.
#[derive(Debug, Clone, PartialEq)]
pub struct Supply {
    /// Where it is fed.
    pub input: [Point; 2],
    /// What its input is made for, in volts.
    pub input_volts: Option<f64>,
    /// Its output: the side that goes out to loads first.
    pub output: [Point; 2],
    pub output_volts: f64,
    /// An AC output is in phase with the input.
    pub output_dc: bool,
    /// The most it gives, in amperes.
    pub output_amps: Option<f64>,
}

/// What draws current and shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Load {
    pub shows: Shows,
    /// Two points, or the three phases of a motor in order (U, V, W).
    pub ends: Vec<Point>,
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
    /// Its rated current: it never trips by itself.
    Rating,
    /// Its voltage: a coil pulls in at any, a load is never broken by too much.
    Volts,
    /// Its current: the amps that pass through what feeds it are too low.
    Amps,
    /// The voltage a supply gives: it gives none.
    Output,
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
    /// Milliseconds a motor takes to its full speed, and from it to a stand.
    pub run_up_ms: u32,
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
        }
    }
}
