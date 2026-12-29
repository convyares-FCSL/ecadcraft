//! What goes wrong while a circuit is tried.
//!
//! # Semantics
//! - A notice is said once and stays while its cause does. A device that tripped, shut down or broke is its own cause until it is
//!   switched on, given back or mended.

use std::fmt;

use ecad_model::WireId;

use super::super::model::Part;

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
    Device(Part),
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
    /// It is made for DC one way round and has it the other way. It does not work.
    Reversed,
    /// A phase is missing, or two of its points are on the same one.
    PhaseMissing,
    /// The windings of a motor with six ends each have their voltage and give no field that turns: one is joined the wrong way
    /// round, or two are on the same phases.
    WindingsWrong,
    /// Its contacts keep switching its own coil.
    Chatters,
    /// AC and DC on one point.
    Mixed {
        ac: f64,
        dc: f64,
    },
    /// An input of a PLC has a voltage between its 0 and its 1, and stays as it was.
    InputUnclear {
        channel: u32,
        volts: f64,
        rated: f64,
    },
    /// The two channels of a safety relay are joined to each other: a cross fault, or a mistake in the drawing.
    ChannelsJoined,
    /// One channel of a safety relay opened and this one, 1 or 2, did not. It stays off until both are open together.
    ChannelStayed {
        channel: u32,
    },
    /// The reset of a safety relay came while its feedback loop was open: a contactor that hangs, or a contact missing in the loop.
    FeedbackOpen,
    /// The output of a supply is marked + and - and wired the other way round, so all that it feeds has them swapped.
    OutputSwapped,
    /// The signal of a sensor, or of an output of a PLC, finds no way from its one point to the other.
    GoesNowhere {
        channel: Option<u32>,
    },
    /// The two points of a signal are joined with nothing between.
    SignalShorted {
        channel: Option<u32>,
    },
    /// A current cannot be driven through its loop: there is too much in it, or too little voltage.
    NotDriven {
        channel: Option<u32>,
        milliamps: f64,
        wanted: f64,
    },
    /// An analogue input finds its loop broken: by the current it reads, or because a thermometer is not there with all its points.
    LoopBroken {
        channel: u32,
        milliamps: Option<f64>,
    },
    /// The sensor or the output an analogue input is wired to gives nothing.
    NoSignal {
        channel: u32,
    },
    OverEnd {
        channel: u32,
        reads: f64,
        end: f64,
        unit: &'static str,
    },
    /// An analogue input has its signal the wrong way round.
    InputReversed {
        channel: u32,
    },
    /// An analogue input is wired to something that gives another signal than it reads.
    OtherSignal {
        channel: u32,
        gives: &'static str,
        reads: &'static str,
    },
    TwoSensors {
        channel: u32,
    },
    /// An analogue input is wired at its point for the other sort of signal.
    OtherPoint {
        channel: u32,
        reads: &'static str,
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
    pub(in super::super) fn is_like(&self, other: &What) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other) && self.channel() == other.channel()
    }

    /// The channel of a PLC card it is about.
    fn channel(&self) -> Option<u32> {
        match self {
            What::InputUnclear { channel, .. }
            | What::LoopBroken { channel, .. }
            | What::NoSignal { channel }
            | What::OverEnd { channel, .. }
            | What::InputReversed { channel }
            | What::OtherSignal { channel, .. }
            | What::TwoSensors { channel }
            | What::OtherPoint { channel, .. } => Some(*channel),
            What::GoesNowhere { channel } | What::SignalShorted { channel } | What::NotDriven { channel, .. } => *channel,
            What::Tripped(_)
            | What::Overloaded { .. }
            | What::Shorted { .. }
            | What::TooHigh { .. }
            | What::TooLow { .. }
            | What::Broken { .. }
            | What::WrongSort { .. }
            | What::Reversed
            | What::PhaseMissing
            | What::WindingsWrong
            | What::Chatters
            | What::Mixed { .. }
            | What::ChannelsJoined
            | What::ChannelStayed { .. }
            | What::FeedbackOpen
            | What::OutputSwapped => None,
        }
    }
}

/// Whose signal it is: `the signal of channel 2`.
fn signal(channel: Option<u32>) -> String {
    channel.map_or_else(|| "its signal".to_string(), |channel| format!("the signal of channel {channel}"))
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
            What::Reversed => write!(f, "plus and minus are the wrong way round"),
            What::PhaseMissing => write!(f, "a phase is missing"),
            What::WindingsWrong => write!(f, "its windings are joined wrongly: they give no field that turns"),
            What::Chatters => write!(f, "chatters: its own contacts keep switching it"),
            What::Mixed { ac, dc } => write!(f, "{ac:.0} V AC and {dc:.0} V DC on one point"),
            What::InputUnclear { channel, volts, rated } => {
                write!(f, "input {channel} is neither 0 nor 1: {volts:.1} V, made for {rated:.0} V")
            }
            What::ChannelsJoined => write!(f, "its two channels are joined to each other"),
            What::ChannelStayed { channel } => write!(f, "only one channel opened: channel {channel} did not"),
            What::FeedbackOpen => write!(f, "its reset came while its feedback loop is open"),
            What::OutputSwapped => write!(f, "plus and minus of its output are wired the wrong way round"),
            What::GoesNowhere { channel } => write!(f, "{} goes nowhere: nothing leads from its one point back to the other", signal(*channel)),
            What::SignalShorted { channel } => write!(f, "the two sides of {} are joined with nothing between", signal(*channel)),
            What::NotDriven { channel, milliamps, wanted } => {
                write!(f, "{} is {milliamps:.1} mA where it should be {wanted:.1} mA: there is too much in its loop", signal(*channel))
            }
            What::LoopBroken { channel, milliamps: Some(milliamps) } => {
                write!(f, "input {channel} reads {milliamps:.1} mA: a wire of its loop is broken or missing")
            }
            What::LoopBroken { channel, milliamps: None } => write!(f, "input {channel} reads nothing: a wire to its sensor is broken or missing"),
            What::NoSignal { channel } => write!(f, "input {channel} reads nothing: what gives its signal does not have its supply"),
            What::OverEnd { channel, reads, end, unit } => write!(f, "input {channel} has {reads:.1} {unit}, past its end of {end:.0} {unit}"),
            What::InputReversed { channel } => write!(f, "input {channel} has its signal the wrong way round"),
            What::OtherSignal { channel, gives, reads } => write!(f, "input {channel} is for {reads}, and what it is wired to gives {gives}"),
            What::TwoSensors { channel } => write!(f, "input {channel} is wired to more than one sensor"),
            What::OtherPoint { channel, reads } => write!(f, "input {channel} is for {reads}, and is wired at its point for another signal"),
        }
    }
}
