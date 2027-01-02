//! What goes wrong while a circuit is tried.
//!
//! # Semantics
//! - A notice is said once and stays while its cause does. A device that tripped, shut down or broke is its own cause until it is
//!   switched on, given back or mended.
//! - What is wrong is a [`Sentence`]: a screen says it in its own language, and English is what an agent and a file get.

use std::fmt;

use ecad_model::WireId;

use super::super::model::Part;
use super::super::pulses::{PulseAt, PulseName, WrongPulse};
use super::super::signals::Side;
use ecad_electrical::checks::{Fill, Sentence};

/// Something wrong, since when, and with what.
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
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
    /// Both coils of a latching relay have their voltage: the one that resets it wins.
    BothCoils,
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
    /// Something that expects a test pulse has not just that.
    WrongPulse {
        at: PulseAt,
        expects: PulseName,
        is: WrongPulse,
    },
    /// A wrong test pulse came to a safety relay, and is gone again. `resets`: its reset clears that, and not only its supply.
    InFault {
        resets: bool,
    },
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
    /// An analogue input has more or less than a whole source gives.
    Beyond {
        channel: u32,
        side: Side,
        reads: f64,
        low: f64,
        high: f64,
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
    /// A drive had its safe stop opened or tripped, and its enable stayed on: it does not start again by itself.
    WaitsForEnable,
    /// The signal a drive takes its speed from is lost.
    SpeedLost,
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
    /// The release in it did.
    ByRelease,
}

impl What {
    /// Whether two of them say the same, whatever their figures.
    pub(in super::super) fn is_like(&self, other: &What) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other) && self.channel() == other.channel() && self.pulse_at() == other.pulse_at()
    }

    /// The input it tells something of a pulse of.
    fn pulse_at(&self) -> Option<PulseAt> {
        if let What::WrongPulse { at, .. } = self { Some(*at) } else { None }
    }

    /// The channel of a PLC card it is about.
    fn channel(&self) -> Option<u32> {
        match self {
            What::InputUnclear { channel, .. }
            | What::LoopBroken { channel, .. }
            | What::NoSignal { channel }
            | What::Beyond { channel, .. }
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
            | What::BothCoils
            | What::Mixed { .. }
            | What::ChannelsJoined
            | What::ChannelStayed { .. }
            | What::FeedbackOpen
            | What::WrongPulse { .. }
            | What::InFault { .. }
            | What::OutputSwapped
            | What::WaitsForEnable
            | What::SpeedLost => None,
        }
    }
}

/// Whose signal it is: `the signal of channel 2`.
fn signal(channel: Option<u32>) -> Sentence {
    match channel {
        None => Sentence::new("its signal"),
        Some(channel) => Sentence::new("the signal of channel {channel}").with("channel", channel),
    }
}

/// A figure with one decimal, also when that is 0, and one with none.
fn tenths(figure: f64) -> Fill {
    Fill::Text(format!("{figure:.1}"))
}

fn whole(figure: f64) -> Fill {
    Fill::digits(figure, 0)
}

impl Trip {
    fn sentence(self) -> Sentence {
        match self {
            Trip::AfterItsTime { amps, rated } => {
                Sentence::new("tripped: {amps} A for too long, rated {rated} A").with("amps", tenths(amps)).with("rated", tenths(rated))
            }
            Trip::AtOnce { amps, rated } => {
                Sentence::new("tripped at once: {amps} A, rated {rated} A").with("amps", tenths(amps)).with("rated", tenths(rated))
            }
            Trip::Short { rated, .. } => Sentence::new("tripped on a short circuit, rated {rated} A").with("rated", tenths(rated)),
            Trip::ByRelease => Sentence::new("tripped by its release"),
        }
    }
}

impl What {
    /// It in words, with its figures filled in.
    pub fn sentence(&self) -> Sentence {
        match self.clone() {
            What::Tripped(trip) => trip.sentence(),
            What::Overloaded { amps, rated } => {
                Sentence::new("shut down: {amps} A for too long, gives {rated} A").with("amps", tenths(amps)).with("rated", tenths(rated))
            }
            What::Shorted { .. } => Sentence::new("shorted, with no breaker in the way: shut down"),
            What::TooHigh { volts, rated } => {
                Sentence::new("voltage too high: {volts} V, made for {rated} V").with("volts", whole(volts)).with("rated", whole(rated))
            }
            What::TooLow { volts, rated } => {
                Sentence::new("voltage too low: {volts} V, made for {rated} V").with("volts", whole(volts)).with("rated", whole(rated))
            }
            What::Broken { volts, rated } => {
                Sentence::new("broken by {volts} V, made for {rated} V").with("volts", whole(volts)).with("rated", whole(rated))
            }
            What::WrongSort { needs_dc: true } => Sentence::new("made for DC, and has AC"),
            What::WrongSort { needs_dc: false } => Sentence::new("made for AC, and has DC"),
            What::Reversed => Sentence::new("plus and minus are the wrong way round"),
            What::PhaseMissing => Sentence::new("a phase is missing"),
            What::WindingsWrong => Sentence::new("its windings are joined wrongly: they give no field that turns"),
            What::Chatters => Sentence::new("chatters: its own contacts keep switching it"),
            What::BothCoils => Sentence::new("its set coil and its reset coil have a voltage at once: reset wins"),
            What::Mixed { ac, dc } => Sentence::new("{ac} V AC and {dc} V DC on one point").with("ac", whole(ac)).with("dc", whole(dc)),
            What::InputUnclear { channel, volts, rated } => Sentence::new("input {channel} is neither 0 nor 1: {volts} V, made for {rated} V")
                .with("channel", channel)
                .with("volts", tenths(volts))
                .with("rated", whole(rated)),
            What::ChannelsJoined => Sentence::new("its two channels are joined to each other"),
            What::ChannelStayed { channel } => Sentence::new("only one channel opened: channel {channel} did not").with("channel", channel),
            What::FeedbackOpen => Sentence::new("its reset came while its feedback loop is open"),
            What::WrongPulse { at, expects, is } => is.sentence(at, &expects),
            What::InFault { resets: true } => {
                Sentence::new("in fault since a wrong test pulse came to it: press its reset, or switch its supply off and on again")
            }
            What::InFault { resets: false } => Sentence::new("in fault since a wrong test pulse came to it: switch its supply off and on again"),
            What::OutputSwapped => Sentence::new("plus and minus of its output are wired the wrong way round"),
            What::GoesNowhere { channel } => {
                Sentence::new("{signal} goes nowhere: nothing leads from its one point back to the other").with("signal", signal(channel))
            }
            What::SignalShorted { channel } => {
                Sentence::new("the two sides of {signal} are joined with nothing between").with("signal", signal(channel))
            }
            What::NotDriven { channel, milliamps, wanted } => {
                Sentence::new("{signal} is {milliamps} mA where it should be {wanted} mA: there is too much in its loop")
                    .with("signal", signal(channel))
                    .with("milliamps", tenths(milliamps))
                    .with("wanted", tenths(wanted))
            }
            What::LoopBroken { channel, milliamps: Some(milliamps) } => {
                Sentence::new("input {channel} reads {milliamps} mA: a wire of its loop is broken or missing")
                    .with("channel", channel)
                    .with("milliamps", tenths(milliamps))
            }
            What::LoopBroken { channel, milliamps: None } => {
                Sentence::new("input {channel} reads nothing: a wire to its sensor is broken or missing").with("channel", channel)
            }
            What::NoSignal { channel } => {
                Sentence::new("input {channel} reads nothing: what gives its signal does not have its supply").with("channel", channel)
            }
            What::Beyond { channel, side, reads, low, high, unit } => {
                let sentence = match side {
                    Side::Under => Sentence::new("input {channel} has {reads} {unit}, under its range of {low} to {high} {unit}"),
                    Side::Over => Sentence::new("input {channel} has {reads} {unit}, over its range of {low} to {high} {unit}"),
                };
                let sentence = sentence.with("channel", channel).with("reads", tenths(reads)).with("unit", unit);
                sentence.with("low", whole(low)).with("high", whole(high))
            }
            What::InputReversed { channel } => Sentence::new("input {channel} has its signal the wrong way round").with("channel", channel),
            What::OtherSignal { channel, gives, reads } => Sentence::new("input {channel} is for {reads}, and what it is wired to gives {gives}")
                .with("channel", channel)
                .with("reads", reads)
                .with("gives", gives),
            What::TwoSensors { channel } => Sentence::new("input {channel} is wired to more than one sensor").with("channel", channel),
            What::OtherPoint { channel, reads } => Sentence::new("input {channel} is for {reads}, and is wired at its point for another signal")
                .with("channel", channel)
                .with("reads", reads),
            What::WaitsForEnable => Sentence::new("does not start again by itself: its enable has to go off and come on again"),
            What::SpeedLost => Sentence::new("the signal of its speed is lost, so it stands"),
        }
    }
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}
