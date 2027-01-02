//! A sensor's kind and rating: typed fields, never a stored display string.
//!
//! # Semantics
//! - [`Sensing`] says what it senses (proximity, float level, position, a guard, temperature, pressure, flow, level, light,
//!   gas, or a thing of the person's own) and [`Output`] what it gives a PLC input (a volt-free contact, a PNP or NPN
//!   switched output, a thermocouple's or another signal). The symbol gives both to a new device; a person changes them.
//! - The signal is a PLC channel's own type ([`Signal`]: an analogue input's, or IO-Link), with a measuring range
//!   ([`SignalRange`]) and whether the output is a safety one ([`ChannelSafety`]).
//! - A PNP or NPN sensor is powered: its rating is its supply voltage (`24 V DC`). One that gives a signal may have a
//!   supply, and is not asked for it. A contact or a
//!   thermocouple has no supply and no typed rating; text typed on it is the device's note.
//! - From its datasheet: the current its output may drive (a PNP, NPN or contact output: what the
//!   PLC input or relay it feeds is checked against), a powered sensor's no-load current (`10 mA`:
//!   the supply budget for a field of sensors) and its degree of protection ([`IpCode`]: washdown
//!   or outdoor needs IP67 or above). The rating line shows them only when the group's template
//!   adds them.
//! - [`Sensor::is_unrated`] says when the supply is empty; [`fmt::Display`] writes the set fields
//!   (`24 V DC`), which is what the drawing and every command's answer show.
//!
//! This module excludes reading a typed rating text ([`super::reading`]) and the
//! check that a sensor's output suits its PLC channel.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DeviceType;
use crate::objects::devices::RatingField;
use crate::objects::devices::fields::{FieldError, FieldValue, put_after};

use crate::geometry::units::{Amps, MilliAmps, RatedVoltage};
use crate::naming::words::Word;
use crate::objects::devices::{CurrentRatio, IpCode};
use crate::objects::plc::{CUSTOM_SIGNAL, ChannelKind, ChannelSafety, Signal, SignalText};
use crate::objects::signal_range::SignalRange;

/// The largest supply voltage of a sensor, in volts.
pub const MAX_SUPPLY_VOLTS: f64 = 1000.0;
/// The largest current a sensor's output may drive, in amperes.
const MAX_OUTPUT_AMPS: f64 = 100.0;
/// The largest no-load current of a sensor, in milliamperes.
const MAX_NO_LOAD_MILLIAMPS: f64 = 10_000.0;

/// A sensor: what it senses, what it outputs and its supply.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{Output, Sensing, Sensor};
/// use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
/// let b = Sensor { sensing: Sensing::Proximity, output: Output::Pnp, supply: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }), ..Sensor::default() };
/// assert_eq!(b.to_string(), "24 V DC");
/// assert_eq!(
///     serde_json::to_string(&b).unwrap(),
///     r#"{"sensing":"proximity","output":"pnp","supply":{"volts":24.0,"current":"dc"}}"#
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sensor {
    pub sensing: Sensing,
    pub output: Output,
    /// The signal its value comes as, by a PLC channel's own names (`4..20 mA`, `Pt100`, IO-Link). A sensor with a
    /// switched output can have one too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<Signal>,
    /// What the two ends of its signal stand for (`0..10 bar`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<SignalRange>,
    /// Whether its output is part of a safety function (a light curtain's pair, a coded guard switch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<ChannelSafety>,
    /// A powered sensor's supply voltage; always empty on a contact or a thermocouple.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<RatedVoltage>,
    /// The contacts a switching sensor offers (limit, pressure and float switches).
    #[serde(default, skip_serializing_if = "super::ContactSet::is_empty")]
    pub contacts: crate::objects::devices::ContactSet,
    /// The current its output may drive, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_current: Option<Amps>,
    /// A powered sensor's no-load current, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_load_current: Option<MilliAmps>,
    /// A current transformer's ratio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratio: Option<CurrentRatio>,
    /// Its degree of protection, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_rating: Option<IpCode>,
}

crate::objects::plc::signals! {
    /// What a sensor senses, as a word and as a person reads it.
    #[derive(Default)]
    pub enum Sensing {
        #[default]
        Proximity = "proximity", "proximity switch";
        /// A liquid's level (a float switch).
        Float = "float", "float switch";
        /// A position (a limit or roller switch).
        Limit = "limit", "position switch";
        /// A guard or door (an interlock switch).
        Interlock = "interlock", "interlock switch";
        Temperature = "temperature", "temperature sensor";
        Pressure = "pressure", "pressure sensor";
        Flow = "flow", "flow sensor";
        /// A level read some other way than by a float.
        Level = "level", "level sensor";
        /// Light, or something that breaks a beam (a photoelectric sensor).
        Light = "light", "light sensor";
        Gas = "gas", "gas sensor";
        /// The current of a conductor, stepped down for a meter or a relay.
        CurrentTransformer = "current_transformer", "current transformer";
    }
}

crate::word_enum! {
    /// What a sensor gives a PLC input.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Output {
        /// A volt-free contact (NO or NC).
        #[default]
        Contact,
        /// A switched output sourcing current (PNP).
        Pnp,
        /// A switched output sinking current (NPN).
        Npn,
        /// A thermocouple's millivolt signal.
        Thermocouple,
        /// A value as a signal: [`Sensor::signal`] says which.
        Signal,
    }
}

impl Output {
    /// Whether a sensor with this output is always powered (and so has a supply voltage to fill in).
    pub fn is_powered(self) -> bool {
        match self {
            Output::Pnp | Output::Npn => true,
            Output::Contact | Output::Thermocouple | Output::Signal => false,
        }
    }

    /// Whether it may have a supply: a powered one, or one that gives a signal, which many transmitters are powered for.
    pub fn takes_supply(self) -> bool {
        self.is_powered() || self == Output::Signal
    }

    /// As a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            Output::Contact => "contact",
            Output::Pnp => "PNP",
            Output::Npn => "NPN",
            Output::Thermocouple => "thermocouple",
            Output::Signal => "signal",
        }
    }
}

impl Sensor {
    /// A sensor sensing `sensing` with `output`, with nothing rated.
    pub fn empty(sensing: Sensing, output: Output) -> Sensor {
        Sensor {
            sensing,
            output,
            signal: None,
            range: None,
            safety: None,
            supply: None,
            contacts: crate::objects::devices::ContactSet::default(),
            output_current: None,
            no_load_current: None,
            ratio: None,
            ip_rating: None,
        }
    }

    /// The same sensor with nothing rated (its contacts kept).
    pub fn unrated(&self) -> Sensor {
        Sensor { contacts: self.contacts.clone(), ..Sensor::empty(self.sensing.clone(), self.output) }
    }

    /// Whether no rating field is set.
    pub fn is_unrated(&self) -> bool {
        self.supply.is_none() && self.ratio.is_none()
    }

    /// Why it is not well formed, if it is not: a supply or a no-load current on an unpowered
    /// sensor, or a value out of range or not a number.
    pub fn problem(&self) -> Option<String> {
        if let Some(p) = self.contacts.problem() {
            return Some(p);
        }
        let within = |x: f64, max: f64| x.is_finite() && x > 0.0 && x <= max;
        if matches!(self.signal, Some(ref s) if !matches!(s.kind(), ChannelKind::AnalogIn | ChannelKind::IoLink)) {
            return Some(format!("a {} gives an analogue signal or IO-Link", self.sensing.label()));
        }
        if self.range.as_ref().is_some_and(SignalRange::is_empty) {
            return Some(format!("the measuring range of a {} is empty", self.sensing.label()));
        }
        if !self.output.takes_supply() && (self.supply.is_some() || self.no_load_current.is_some()) {
            return Some(format!("a {} with a {} output has no supply", self.sensing.label(), self.output.word()));
        }
        if self.output_current.is_some_and(|a| !within(a.0, MAX_OUTPUT_AMPS))
            || self.no_load_current.is_some_and(|m| !within(m.0, MAX_NO_LOAD_MILLIAMPS))
            || self.ratio.is_some_and(|r| !r.is_valid())
        {
            return Some(format!("a rating value of a {} is out of range", self.sensing.label()));
        }
        let v = self.supply?;
        (!within(v.volts.0, MAX_SUPPLY_VOLTS)).then(|| format!("the supply of a {} is out of range", self.sensing.label()))
    }
}

impl fmt::Display for Sensor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&super::join_parts(&DeviceType::Sensor(Box::new(self.clone())).rating_parts()))
    }
}

/// Why a field that always has a value was not cleared.
fn needed(what: &str) -> FieldError {
    FieldError::Bad(format!("{what}: it can't be empty"))
}

/// A sensor's field read and written by itself.
macro_rules! kept_field {
    ($word:literal, $label:literal, $source:ident, $ty:ty, $get:expr, |$s:ident, $v:ident| $set:expr) => {
        RatingField {
            word: $word,
            label: $label,
            source: crate::objects::devices::FieldSource::$source,
            ty: <$ty as FieldValue>::TYPE,
            marker: crate::objects::devices::Marker::None,
            get: |t| {
                let get: fn(&Sensor) -> Option<$ty> = $get;
                if let DeviceType::Sensor(s) = t { get(s).map(<$ty as FieldValue>::show) } else { None }
            },
            set: |t, text| {
                let DeviceType::Sensor($s) = t else { return Err(FieldError::NotHere) };
                let mut $v: Option<$ty> = None;
                put_after(&[], &mut $v, text)?;
                $set;
                Ok(())
            },
            // One of the person's own would read any text at all.
            reads: |v| match <$ty as FieldValue>::TYPE.choices() {
                [] => put_after::<$ty>(&[], &mut None, Some(v)).is_ok(),
                listed => listed.iter().any(|c| c.eq_ignore_ascii_case(v)),
            },
        }
    };
}

/// A sensor's rating fields: its supply and a current transformer's ratio from the nameplate, the rest from its datasheet.
pub(super) static FIELDS: &[RatingField] = &[
    // Only a powered sensor has a supply: on a contact or a thermocouple the field is not there.
    RatingField {
        word: "supply",
        label: "Supply voltage",
        source: crate::objects::devices::FieldSource::Plate,
        ty: <RatedVoltage as FieldValue>::TYPE,
        marker: crate::objects::devices::Marker::Allowed(super::marks::SUPPLY),
        get: |t| if let DeviceType::Sensor(s) = t { s.supply.map(RatedVoltage::show) } else { None },
        set: |t, v| match t {
            DeviceType::Sensor(s) if s.output.takes_supply() => put_after(super::marks::SUPPLY, &mut s.supply, v),
            DeviceType::Sensor(_)
            | DeviceType::PowerSupply(_)
            | DeviceType::Protection(_)
            | DeviceType::Switching(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => Err(FieldError::NotHere),
        },
        reads: |v| put_after::<RatedVoltage>(super::marks::SUPPLY, &mut None, Some(v)).is_ok(),
    },
    // A current transformer's; another keeps one it has until it is cleared.
    RatingField {
        word: "ratio",
        label: "Ratio",
        source: crate::objects::devices::FieldSource::Plate,
        ty: <CurrentRatio as FieldValue>::TYPE,
        marker: crate::objects::devices::Marker::None,
        get: |t| if let DeviceType::Sensor(s) = t { s.ratio.map(FieldValue::show) } else { None },
        set: |t, v| {
            if let DeviceType::Sensor(s) = t
                && (s.sensing == Sensing::CurrentTransformer || s.ratio.is_some())
            {
                return put_after(&[], &mut s.ratio, v);
            }
            Err(FieldError::NotHere)
        },
        reads: |v| put_after::<CurrentRatio>(&[], &mut None, Some(v)).is_ok(),
    },
    kept_field!("sensing", "Senses", Kind, Sensing, |s| Some(s.sensing.clone()), |s, v| s.sensing = v.ok_or_else(|| needed("what it senses"))?),
    kept_field!("output", "Output", Kind, Output, |s| Some(s.output), |s, v| s.output = v.ok_or_else(|| needed("an output"))?),
    kept_field!("signal", "Output signal", Datasheet, Signal, |s| s.signal.clone(), |s, v| s.signal = v),
    kept_field!("range", "Measuring range", Datasheet, SignalRange, |s| s.range.clone(), |s, v| s.range = v),
    kept_field!("safety", "Safety", Datasheet, ChannelSafety, |s| s.safety, |s, v| s.safety = v),
    rating_field!("output_current", "Output current", Datasheet, Amps, DeviceType::Sensor(s) => s.output_current),
    // The supply's own current: there where the supply is.
    RatingField {
        word: "no_load_current",
        label: "No-load current",
        source: crate::objects::devices::FieldSource::Datasheet,
        ty: <MilliAmps as FieldValue>::TYPE,
        marker: crate::objects::devices::Marker::None,
        get: |t| if let DeviceType::Sensor(s) = t { s.no_load_current.map(FieldValue::show) } else { None },
        set: |t, v| {
            if let DeviceType::Sensor(s) = t
                && s.output.takes_supply()
            {
                return put_after(&[], &mut s.no_load_current, v);
            }
            Err(FieldError::NotHere)
        },
        reads: |v| put_after::<MilliAmps>(&[], &mut None, Some(v)).is_ok(),
    },
    rating_field!("ip_rating", "IP rating", Datasheet, IpCode, DeviceType::Sensor(s) => s.ip_rating),
];
