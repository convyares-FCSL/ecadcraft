//! What goes wrong while a circuit is tried.
//!
//! # Semantics
//! - A notice is said once and stays while its cause does. A device that tripped, shut down or broke is its own cause until it is
//!   switched on, given back or mended.

use std::fmt;

use ecad_model::{DeviceId, WireId};

/// Something wrong, since when, and with what.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notice {
    pub at_ms: u64,
    pub about: About,
    pub what: What,
}

/// What a notice is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Device(DeviceId),
    Wire(WireId),
    /// By its place in the circuit.
    Mains(usize),
}

/// What is wrong, with its figures in volts and amperes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    /// It tripped by itself.
    Tripped(Trip),
    /// A supply gave more than it can for too long, and shut down.
    Overloaded {
        amps: f64,
        rated: f64,
    },
    /// The two sides of a supply are joined with nothing between and no breaker in the way, and it shut down.
    Shorted {
        amps: f64,
    },
    TooHigh {
        volts: f64,
        rated: f64,
    },
    /// It has a voltage, but not enough to work: two coils in series, a tapping too low, a supply for another device.
    TooLow {
        volts: f64,
        rated: f64,
    },
    /// Broken by too much voltage.
    Broken {
        volts: f64,
        rated: f64,
    },
    /// It is made for DC and has AC (`needs_dc`), or the other way round. It does not work.
    WrongSort {
        needs_dc: bool,
    },
    /// A phase is missing, or two of its points are on the same one.
    PhaseMissing,
    /// Its contacts keep switching its own coil.
    Chatters,
    /// AC and DC on one point.
    Mixed {
        ac: f64,
        dc: f64,
    },
}

/// Why a breaker, a fuse or an overload relay tripped by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trip {
    /// Too much for too long.
    AfterItsTime { amps: f64, rated: f64 },
    /// So much that it trips at once.
    AtOnce { amps: f64, rated: f64 },
    /// A short circuit.
    Short { amps: f64, rated: f64 },
}

impl What {
    /// Whether two of them say the same, whatever their figures.
    pub(super) fn is_like(&self, other: &What) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            What::Tripped(Trip::AfterItsTime { amps, rated }) => write!(f, "tripped: {amps:.1} A for too long, rated {rated:.1} A"),
            What::Tripped(Trip::AtOnce { amps, rated }) => write!(f, "tripped at once: {amps:.1} A, rated {rated:.1} A"),
            What::Tripped(Trip::Short { rated, .. }) => write!(f, "tripped on a short circuit, rated {rated:.1} A"),
            What::Overloaded { amps, rated } => write!(f, "shut down: {amps:.1} A for too long, gives {rated:.1} A"),
            What::Shorted { .. } => write!(f, "shorted, with no breaker in the way: shut down"),
            What::TooHigh { volts, rated } => write!(f, "voltage too high: {volts:.0} V, made for {rated:.0} V"),
            What::TooLow { volts, rated } => write!(f, "voltage too low: {volts:.0} V, made for {rated:.0} V"),
            What::Broken { volts, rated } => write!(f, "broken by {volts:.0} V, made for {rated:.0} V"),
            What::WrongSort { needs_dc: true } => write!(f, "made for DC, and has AC"),
            What::WrongSort { needs_dc: false } => write!(f, "made for AC, and has DC"),
            What::PhaseMissing => write!(f, "a phase is missing"),
            What::Chatters => write!(f, "chatters: its own contacts keep switching it"),
            What::Mixed { ac, dc } => write!(f, "{ac:.0} V AC and {dc:.0} V DC on one point"),
        }
    }
}
