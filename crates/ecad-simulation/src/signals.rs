//! Values: what an analogue signal carries, and which values a thing takes.
//!
//! # Semantics
//! - **What a signal carries** follows from the signal alone ([`carries`]): a current, a voltage, or the value of a thermometer, for which
//!   no volts are worked out. Nobody knows what a signal of the person's own carries.
//! - **The values a thing takes** ([`Circuit::takes`]): a channel of a PLC those of its signal (`4..20 mA`), a sensor those of its measuring
//!   range (`0..10 bar`), else of its signal. A thermometer without a range takes what its type can measure.
//! - A range can run downwards (`100..0 %`): its low end is what the low end of the signal stands for.
//! - A thermometer is read in °C, in whatever unit of temperature its range is.
//! - **Beyond its range** ([`Beyond`]) is what a source gives that failed, and what an input reads that no whole sensor gives.
//!
//! Excluded: volts and amps ([`super::solve`]), and what a value does over time ([`super::run`]).

use std::fmt;

use ecad_model::objects::plc::{AnalogSensor, AnalogSignal};
use ecad_model::objects::signal_range::{EngineeringUnit as Unit, Quantity, SignalRange};

use super::model::{Circuit, Kind, Thing, Transmitter};

/// The values a thing takes, from the low end of its signal to the high one.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub low: f64,
    pub high: f64,
    /// `None`: its range does not say one.
    pub unit: Option<Unit>,
}

/// A value as it is now: `5.2 bar`.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    /// `None`: nothing is given or read.
    pub is: Option<f64>,
    pub unit: Option<Unit>,
}

ecad_model::word_enum! {
    /// An end of a range that a value is beyond.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Side {
        Under,
        Over,
    }
}

/// What is given or read outside the range of a signal.
#[derive(Debug, Clone, PartialEq)]
pub struct Beyond {
    pub side: Side,
    /// In the unit of the signal, on its wires. A thermometer has none there.
    pub is: Value,
}

/// How far over its high end a source that failed goes, as a part of that end: 22 mA of 20, 11 V of 10.
const OVER: f64 = 1.1;
/// What one of a signal that begins above nothing gives when it fails low, as a part of its low end: 3.5 mA of 4.
const UNDER: f64 = 0.875;

/// What a source of `signal` gives that is beyond `side` of its range, in the unit of the signal. `None`: a thermometer, which has nothing on its
/// wires, or a signal that begins at 0, which has nothing under it.
pub(super) fn beyond(signal: &AnalogSignal, side: Side) -> Option<f64> {
    let Span { low, high, .. } = Span::of_signal(signal)?;
    if carries(signal)? == Carries::Temperature {
        return None;
    }
    match side {
        Side::Over => Some(OVER * high),
        Side::Under if low > 0.0 => Some(UNDER * low),
        Side::Under => (low < 0.0).then_some(OVER * low),
    }
}

/// Whether a source of `signal` can be beyond `side`. Under one that begins at 0 there is nothing: 0 is a value of it. A thermometer can be both:
/// it is shorted, or a wire of it is broken.
pub(super) fn has_side(signal: &AnalogSignal, side: Side) -> bool {
    carries(signal) == Some(Carries::Temperature) || beyond(signal, side).is_some()
}

/// What a signal is, on its wires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carries {
    Current,
    Voltage,
    /// A resistance thermometer or a thermocouple.
    Temperature,
}

/// What `signal` carries. `None`: it is one of the person's own.
pub fn carries(signal: &AnalogSignal) -> Option<Carries> {
    match signal {
        AnalogSignal::Custom(_) => None,
        AnalogSignal::Current4To20 | AnalogSignal::Current0To20 => Some(Carries::Current),
        AnalogSignal::Voltage0To10 | AnalogSignal::VoltagePlusMinus10 | AnalogSignal::Voltage0To5 => Some(Carries::Voltage),
        AnalogSignal::Pt100
        | AnalogSignal::Pt1000
        | AnalogSignal::Ni100
        | AnalogSignal::Ni1000
        | AnalogSignal::ThermocoupleB
        | AnalogSignal::ThermocoupleE
        | AnalogSignal::ThermocoupleJ
        | AnalogSignal::ThermocoupleK
        | AnalogSignal::ThermocoupleN
        | AnalogSignal::ThermocoupleR
        | AnalogSignal::ThermocoupleS
        | AnalogSignal::ThermocoupleT => Some(Carries::Temperature),
    }
}

/// The exact name of `signal`; none for one of the person's own.
pub(super) fn name(signal: &AnalogSignal) -> &'static str {
    let at = AnalogSignal::LISTED.iter().position(|s| s == signal);
    at.and_then(|i| AnalogSignal::LABELS.get(i)).copied().unwrap_or_default()
}

impl Span {
    fn new(low: f64, high: f64, unit: Unit) -> Span {
        Span { low, high, unit: Some(unit) }
    }

    /// The values of `signal` itself, in mA, V or °C. `None`: it is one of the person's own.
    pub fn of_signal(signal: &AnalogSignal) -> Option<Span> {
        let current = |low: f64| Span::new(low, 20.0, Unit::Milliampere);
        let voltage = |low: f64, high: f64| Span::new(low, high, Unit::Volt);
        let celsius = |low: f64, high: f64| Span::new(low, high, Unit::Celsius);
        Some(match signal {
            AnalogSignal::Custom(_) => return None,
            AnalogSignal::Current4To20 => current(4.0),
            AnalogSignal::Current0To20 => current(0.0),
            AnalogSignal::Voltage0To10 => voltage(0.0, 10.0),
            AnalogSignal::VoltagePlusMinus10 => voltage(-10.0, 10.0),
            AnalogSignal::Voltage0To5 => voltage(0.0, 5.0),
            // What each type can measure.
            AnalogSignal::Pt100 | AnalogSignal::Pt1000 => celsius(-200.0, 850.0),
            AnalogSignal::Ni100 | AnalogSignal::Ni1000 => celsius(-60.0, 250.0),
            AnalogSignal::ThermocoupleB => celsius(0.0, 1820.0),
            AnalogSignal::ThermocoupleE => celsius(-270.0, 1000.0),
            AnalogSignal::ThermocoupleJ => celsius(-210.0, 1200.0),
            AnalogSignal::ThermocoupleK | AnalogSignal::ThermocoupleN => celsius(-270.0, 1300.0),
            AnalogSignal::ThermocoupleR | AnalogSignal::ThermocoupleS => celsius(-50.0, 1768.0),
            AnalogSignal::ThermocoupleT => celsius(-270.0, 400.0),
        })
    }

    /// What a sensor takes that gives `signal` over `range`. A range without both its ends says nothing, nor does one of a thermometer
    /// that is no temperature. `None`: neither says it.
    pub fn of_sensor(signal: &AnalogSignal, range: Option<&SignalRange>) -> Option<Span> {
        let by_signal = Span::of_signal(signal)?;
        let ends = range.filter(|r| !r.is_flat()).and_then(|r| Some((r.min?.value(), r.max?.value(), r.unit.clone())));
        let Some((low, high, unit)) = ends else { return Some(by_signal) };
        match signal.sensor() {
            AnalogSensor::Electrical => Some(Span { low, high, unit }),
            AnalogSensor::Rtd | AnalogSensor::Thermocouple => {
                let unit = unit.unwrap_or(Unit::Celsius);
                Some(if unit.quantity() == Some(Quantity::Temperature) { Span::new(low, high, unit) } else { by_signal })
            }
        }
    }

    /// Whether `value` is one of them, both ends too.
    pub fn holds(&self, value: f64) -> bool {
        value >= self.low.min(self.high) && value <= self.low.max(self.high)
    }

    /// The value of `to` that `value` of these stands for.
    pub(super) fn across(&self, value: f64, to: &Span) -> f64 {
        let part = (value - self.low) / (self.high - self.low);
        to.low + part * (to.high - to.low)
    }
}

/// `value`, a temperature in `unit`, in °C. `None`: the unit is of something else.
pub(super) fn celsius(value: f64, unit: Option<&Unit>) -> Option<f64> {
    let is = |of: Unit| unit == Some(&of);
    if is(Unit::Celsius) {
        Some(value)
    } else if is(Unit::Fahrenheit) {
        Some((value - 32.0) / 1.8)
    } else if is(Unit::Kelvin) {
        Some(value - 273.15)
    } else {
        None
    }
}

impl Circuit {
    /// The signal of `thing`: of a sensor that gives a value, or of an analogue channel.
    pub(super) fn signal(&self, thing: Thing) -> Option<&AnalogSignal> {
        let kind = |part: super::model::Part| self.devices.get(part.0)?.kind.as_ref();
        match thing {
            Thing::Part(part) => {
                if let Kind::Transmitter(made) = kind(part)? {
                    Some(&made.signal)
                } else {
                    None
                }
            }
            Thing::Output(part, channel) => {
                let Kind::Card(card) = kind(part)? else { return None };
                card.value_outputs.iter().find(|o| o.channel == channel).map(|o| &o.signal)
            }
            Thing::Input(part, channel) => {
                let Kind::Card(card) = kind(part)? else { return None };
                card.value_inputs.iter().find(|i| i.channel == channel).map(|i| &i.signal)
            }
            Thing::Wire(_) | Thing::Mains(_) => None,
        }
    }

    /// Whether what `thing` gives or reads can be beyond `side` of the range of its signal.
    pub fn has_side(&self, thing: Thing, side: Side) -> bool {
        self.signal(thing).is_some_and(|signal| has_side(signal, side))
    }
}

impl Transmitter {
    /// The amperes or volts it gives for `value`, one of those it takes.
    pub(super) fn gives(&self, value: f64) -> Option<f64> {
        electrical(&self.signal, self.takes.across(value, &Span::of_signal(&self.signal)?))
    }
}

/// `value`, in the unit of `signal`, in amperes or volts. `None`: the signal is neither.
pub(super) fn electrical(signal: &AnalogSignal, value: f64) -> Option<f64> {
    match carries(signal)? {
        Carries::Current => Some(value / 1000.0),
        Carries::Voltage => Some(value),
        Carries::Temperature => None,
    }
}

impl Circuit {
    /// The values `thing` takes: what a sensor that gives a value and an analogue output can be set to, and an analogue input forced to.
    /// `None`: it takes none.
    pub fn takes(&self, thing: Thing) -> Option<Span> {
        if let Thing::Part(part) = thing
            && let Some(Kind::Transmitter(made)) = &self.devices.get(part.0)?.kind
        {
            return Some(made.takes.clone());
        }
        Span::of_signal(self.signal(thing)?)
    }
}

/// A value to three decimals: more is only rounding of the calculation.
pub(super) fn tidy(value: f64) -> f64 {
    // Zero is `0`, never `-0`.
    (value * 1000.0).round() / 1000.0 + 0.0
}

/// `0..10 bar`.
impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", tidy(self.low), tidy(self.high))?;
        self.unit.as_ref().map_or(Ok(()), |unit| write!(f, " {}", unit.label()))
    }
}

/// `5.2 bar`, or `no value`.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(is) = self.is else { return f.write_str("no value") };
        write!(f, "{}", tidy(is))?;
        self.unit.as_ref().map_or(Ok(()), |unit| write!(f, " {}", unit.label()))
    }
}
