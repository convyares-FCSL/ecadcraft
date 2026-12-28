//! What an analogue signal stands for in the plant ([`SignalRange`]): the values at its two ends and their
//! unit ([`EngineeringUnit`]), as `0..10 bar` over a 4..20 mA signal.
//!
//! # Semantics
//! - A range is one value and one text ([`SignalRange::parse`] reads what its `Display` writes). Each part can still be
//!   missing: `°C`, `0..10`, `0.. bar`. One with none of them is not stored.
//! - A unit is one of those listed or one of the person's own, by its name.
//! - Whether the low end is below the high one is a check's to say, never a read error.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::naming::text::Text;
use crate::objects::devices::reading::decimal;

/// The largest value at an end of a range, either side of zero.
const MAX_VALUE: f64 = 1e12;
/// The most characters of a value as typed.
const MAX_DIGITS: usize = 24;
/// Between the two ends as a range is written.
const TO: &str = "..";
/// Before the name of a unit of the person's own, where a unit is written as text (`custom: pulses`).
pub const CUSTOM_UNIT: &str = "custom:";

/// A unit of the person's own, as they name it (`pulses`).
pub type UnitText = Text<16>;

/// What a unit measures: the groups a list shows them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Temperature,
    Pressure,
    Flow,
    Ratio,
    Length,
    Speed,
    Electrical,
    Force,
    Volume,
}

/// Units by their symbols, and one of the person's own.
macro_rules! units {
    ($($v:ident = $word:literal, $label:literal, $q:ident $(, $also:literal)*;)*) => {
        /// The unit a range is in.
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum EngineeringUnit {
            $(#[serde(rename = $word)] $v,)*
            /// One of the person's own.
            #[serde(rename = "custom")]
            Custom(UnitText),
        }

        impl EngineeringUnit {
            /// Every one with a symbol here, those of one [`Quantity`] together.
            pub const LISTED: &'static [EngineeringUnit] = &[$(EngineeringUnit::$v),*];

            /// Its symbol, as a person reads it (`m³/h`).
            pub fn label(&self) -> &str {
                match self {
                    $(EngineeringUnit::$v => $label,)*
                    EngineeringUnit::Custom(t) => t.as_str(),
                }
            }

            /// What it measures; `None` for one of the person's own.
            pub fn quantity(&self) -> Option<Quantity> {
                match self {
                    $(EngineeringUnit::$v => Some(Quantity::$q),)*
                    EngineeringUnit::Custom(_) => None,
                }
            }

            /// Every way a listed unit is written: its symbol, its stored word, and as it is typed on a plain keyboard.
            const WRITTEN: &'static [(EngineeringUnit, &'static [&'static str])] =
                &[$((EngineeringUnit::$v, &[$label, $word $(, $also)*])),*];
        }
    };
}

units! {
    Celsius = "celsius", "°C", Temperature, "degC", "C";
    Fahrenheit = "fahrenheit", "°F", Temperature, "degF", "F";
    Kelvin = "kelvin", "K", Temperature;
    Bar = "bar", "bar", Pressure;
    Millibar = "mbar", "mbar", Pressure;
    Pascal = "pa", "Pa", Pressure;
    Kilopascal = "kpa", "kPa", Pressure;
    Megapascal = "mpa", "MPa", Pressure;
    Psi = "psi", "psi", Pressure;
    LitresPerMinute = "l_per_min", "l/min", Flow, "lpm";
    LitresPerHour = "l_per_h", "l/h", Flow;
    CubicMetresPerHour = "m3_per_h", "m³/h", Flow, "m3/h";
    KilogramsPerHour = "kg_per_h", "kg/h", Flow;
    Percent = "percent", "%", Ratio;
    PartsPerMillion = "ppm", "ppm", Ratio;
    Ph = "ph", "pH", Ratio;
    Millimetre = "mm", "mm", Length;
    Metre = "m", "m", Length;
    Rpm = "rpm", "rpm", Speed, "1/min", "min-1";
    MetresPerSecond = "m_per_s", "m/s", Speed;
    Hertz = "hz", "Hz", Speed;
    Volt = "volt", "V", Electrical;
    Millivolt = "millivolt", "mV", Electrical;
    Ampere = "ampere", "A", Electrical;
    Milliampere = "milliampere", "mA", Electrical;
    Watt = "watt", "W", Electrical;
    Kilowatt = "kilowatt", "kW", Electrical;
    Kilogram = "kg", "kg", Force;
    Tonne = "tonne", "t", Force;
    Newton = "newton", "N", Force;
    Kilonewton = "kilonewton", "kN", Force;
    NewtonMetre = "newton_metre", "Nm", Force;
    Litre = "litre", "l", Volume;
    CubicMetre = "m3", "m³", Volume;
}

impl EngineeringUnit {
    /// The unit `text` names: its symbol first as written, then in any case (`BAR`, `m3/h`, `degC`), or `custom:` and a
    /// name of the person's own.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::signal_range::EngineeringUnit;
    /// assert_eq!(EngineeringUnit::parse("m3/h"), Some(EngineeringUnit::CubicMetresPerHour));
    /// assert_eq!(EngineeringUnit::parse("custom: pulses").unwrap().label(), "pulses");
    /// assert_eq!(EngineeringUnit::parse("pulses"), None);
    /// ```
    pub fn parse(text: &str) -> Option<EngineeringUnit> {
        let t = text.trim();
        if let Some(own) = t.get(..CUSTOM_UNIT.len()).filter(|p| p.eq_ignore_ascii_case(CUSTOM_UNIT)).and_then(|p| t.get(p.len()..)) {
            return UnitText::new(own.trim()).ok().map(EngineeringUnit::Custom);
        }
        let named = |same: fn(&str, &str) -> bool| Self::WRITTEN.iter().find(|(_, ways)| ways.iter().any(|w| same(w, t))).map(|(u, _)| u.clone());
        named(|w, t| w == t).or_else(|| named(str::eq_ignore_ascii_case))
    }

    /// As [`EngineeringUnit::parse`] reads it back: its symbol, or `custom:` and its name.
    pub fn text(&self) -> String {
        match self.quantity() {
            Some(_) => self.label().to_string(),
            None => format!("{CUSTOM_UNIT} {}", self.label()),
        }
    }
}

/// The value at one end of a range: a plain number, at most 10¹² either side of zero.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct RangeEnd(f64);

/// It is never "not a number", so it equals itself.
impl Eq for RangeEnd {}

impl RangeEnd {
    /// `value` as an end, unless it is out of range or not a number.
    pub fn new(value: f64) -> Option<RangeEnd> {
        // Zero is `0`, never `-0`.
        (value.is_finite() && value.abs() <= MAX_VALUE).then_some(RangeEnd(value + 0.0))
    }

    /// The number itself.
    pub fn value(self) -> f64 {
        self.0
    }

    /// The end `text` writes: digits, with one `.` or `,`.
    pub fn parse(text: &str) -> Option<RangeEnd> {
        Some(text.trim()).filter(|t| t.len() <= MAX_DIGITS).and_then(decimal).and_then(RangeEnd::new)
    }
}

impl fmt::Display for RangeEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<'de> Deserialize<'de> for RangeEnd {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = f64::deserialize(d)?;
        RangeEnd::new(v).ok_or_else(|| serde::de::Error::custom(format!("{v} is not a value of a range")))
    }
}

/// Why a text is not a range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeError {
    /// This is not a number.
    Value(String),
    /// This is not a unit.
    Unit(String),
}

/// What a signal stands for: the value at its low end, the one at its high end, and their unit.
///
/// # Example
/// ```
/// use ecad_model::objects::signal_range::SignalRange;
/// let r = SignalRange::parse("0 .. 2,5 BAR").unwrap();
/// assert_eq!(r.to_string(), "0..2.5 bar");
/// assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"min":0.0,"max":2.5,"unit":"bar"}"#);
/// assert_eq!(SignalRange::parse("°C").unwrap().to_string(), "°C");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<RangeEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<RangeEnd>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<EngineeringUnit>,
}

impl SignalRange {
    /// Whether nothing of it is said (and so it is not stored).
    pub fn is_empty(&self) -> bool {
        *self == SignalRange::default()
    }

    /// Whether it spans nothing: its minimum and maximum are the same. One that runs downwards (`100..0 %`) is a signal that
    /// acts in reverse.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.min.is_some() && self.min == self.max
    }

    /// As [`SignalRange::parse`] reads it back: as it is shown, with `custom:` before a unit of the person's own.
    pub fn text(&self) -> String {
        let ends = SignalRange { unit: None, ..self.clone() }.to_string();
        let unit = self.unit.as_ref().map(EngineeringUnit::text).unwrap_or_default();
        format!("{ends} {unit}").trim().to_string()
    }

    /// Whether `text` writes the ends of a range, not one value or a unit.
    pub fn has_ends(text: &str) -> bool {
        split(text).is_some()
    }

    /// The range `text` writes: both ends with `..` (or `…`, or `to`) between them and the unit after, any of them left
    /// out; without ends, the unit alone. An empty text is an empty range.
    ///
    /// # Errors
    /// What in it is not a number, or not a unit.
    pub fn parse(text: &str) -> Result<SignalRange, RangeError> {
        let t = text.trim();
        let unit = |t: &str| -> Result<Option<EngineeringUnit>, RangeError> {
            let t = t.trim();
            if t.is_empty() { Ok(None) } else { EngineeringUnit::parse(t).map(Some).ok_or_else(|| RangeError::Unit(t.to_string())) }
        };
        let end = |t: &str| -> Result<Option<RangeEnd>, RangeError> {
            let t = t.trim();
            if t.is_empty() { Ok(None) } else { RangeEnd::parse(t).map(Some).ok_or_else(|| RangeError::Value(t.to_string())) }
        };
        let Some((min, rest)) = split(t) else { return Ok(SignalRange { unit: unit(t)?, ..SignalRange::default() }) };
        let at = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '.' | ','))).unwrap_or(rest.len());
        let (max, after) = rest.split_at(at);
        Ok(SignalRange { min: end(min)?, max: end(max)?, unit: unit(after)? })
    }
}

/// What is before and after the mark between a range's two ends.
fn split(text: &str) -> Option<(&str, &str)> {
    let (min, rest) = [TO, "\u{2026}", " to "].iter().find_map(|mark| text.split_once(mark))?;
    // Three dots are as good as two.
    Some((min, rest.trim_start_matches('.').trim_start()))
}

/// `0..10 bar`; without ends, `bar`.
impl fmt::Display for SignalRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let end = |v: Option<RangeEnd>| v.map(|v| v.to_string()).unwrap_or_default();
        let ends = self.min.is_some() || self.max.is_some();
        if ends {
            write!(f, "{}{TO}{}", end(self.min), end(self.max))?;
        }
        match &self.unit {
            Some(u) if ends => write!(f, " {}", u.label()),
            Some(u) => f.write_str(u.label()),
            None => Ok(()),
        }
    }
}
