//! Analogue values between the drawing and a PLC.
//!
//! # Semantics
//! - In the drawing a value is in the unit of its signal: mA, V, or °C of a thermometer.
//! - **A whole number in the PLC is the raw value:** 0 to 32767 for the whole range of the signal. Of 4 to 20 mA 4 is 0 and 20 is 32767, so a
//!   broken loop is below 0. A signal that goes as far below 0 as above it, -10 to 10 V, has its 0 at 0: -32767 to 32767. The raw value is
//!   rounded to the nearest, and stops at the ends of its type.
//! - **A decimal number in the PLC is the value itself,** in that unit.
//! - A [`Scale`] of one's own takes the place of both.
//! - What a PLC gives outside the range of the signal stops at the end of it, and the [`Side`] is told.

use ecad_plc_link::value::{Value, ValueType};
use ecad_simulation::signals::{Side, Span};
use serde::{Deserialize, Serialize};

/// The raw value at the high end of a range.
const FULL: f64 = 32767.0;
/// A value over an end by less than this part of the range is only rounded.
const ROUNDING: f64 = 1e-6;

/// Two values in the PLC, and what each stands for in the unit of the signal: `[0, 27648]` for `[4, 20]` mA.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Pairs", into = "Pairs")]
pub struct Scale {
    raw: [f64; 2],
    range: [f64; 2],
}

/// A [`Scale`] as it is kept.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pairs {
    raw: [f64; 2],
    range: [f64; 2],
}

/// Two pairs that make no scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a scale needs two different values in the PLC, and two different ones of the signal")]
pub struct NoScale;

impl TryFrom<Pairs> for Scale {
    type Error = NoScale;

    fn try_from(pairs: Pairs) -> Result<Scale, NoScale> {
        Scale::new(pairs.raw, pairs.range)
    }
}

impl From<Scale> for Pairs {
    fn from(Scale { raw, range }: Scale) -> Pairs {
        Pairs { raw, range }
    }
}

impl Scale {
    /// `raw` in the PLC for `range` of the signal, the low one first in both. Either can run downwards.
    ///
    /// # Errors
    /// [`NoScale`] when two are the same or one is no number.
    pub fn new(raw: [f64; 2], range: [f64; 2]) -> Result<Scale, NoScale> {
        let is_one = |[low, high]: [f64; 2]| (high - low).is_finite() && high != low;
        if is_one(raw) && is_one(range) { Ok(Scale { raw, range }) } else { Err(NoScale) }
    }

    /// What a variable of type `kind` has for a signal over `span` when nobody says otherwise.
    pub fn usual(kind: ValueType, span: &Span) -> Scale {
        let range = [span.low, span.high];
        let raw = match kind.ends() {
            Some(_) if span.low == -span.high => [-FULL, FULL],
            Some(_) => [0.0, FULL],
            None => range,
        };
        Scale { raw, range }
    }

    /// The values in the PLC.
    pub fn raw(&self) -> [f64; 2] {
        self.raw
    }

    /// What they stand for.
    pub fn range(&self) -> [f64; 2] {
        self.range
    }

    fn to_raw(self, value: f64) -> f64 {
        between(value, self.range, self.raw)
    }

    fn to_range(self, raw: f64) -> f64 {
        between(raw, self.raw, self.range)
    }
}

/// The value of `to` that stands where `value` does in `from`.
fn between(value: f64, from: [f64; 2], to: [f64; 2]) -> f64 {
    if from == to {
        return value;
    }
    to[0] + (value - from[0]) / (from[1] - from[0]) * (to[1] - to[0])
}

/// `value` of the signal for a variable of type `kind`. `None`: that is no number, or the number is too large for it.
pub(super) fn to_plc(value: f64, kind: ValueType, scale: Scale) -> Option<Value> {
    let raw = scale.to_raw(value);
    match kind.ends() {
        // In between the ends of its type, which are far within those of `i128`.
        Some([low, high]) if raw.is_finite() => kind.whole((raw.round() as i128).clamp(low, high)).ok(),
        Some(_) => None,
        None => kind.decimal(raw).ok(),
    }
}

/// What the PLC gives, within `span`, and the side it was beyond. `None`: it is no number.
pub(super) fn from_plc(value: Value, span: &Span, scale: Scale) -> Option<(f64, Option<Side>)> {
    let is = scale.to_range(value.number()?);
    let slack = ROUNDING * (span.high - span.low).abs();
    let side = if is > span.high + slack {
        Some(Side::Over)
    } else if is < span.low - slack {
        Some(Side::Under)
    } else {
        None
    };
    is.is_finite().then(|| (is.clamp(span.low, span.high), side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_from_minus_to_plus_has_its_zero_at_zero_and_any_other_begins_at_zero() {
        let raw = |low: f64, high: f64, value: f64| {
            let span = Span { low, high, unit: None };
            let scale = Scale::usual(ValueType::Int, &span);
            let given = to_plc(value, ValueType::Int, scale).unwrap();
            let back = from_plc(given, &span, scale).unwrap();
            assert!((back.0 - value).abs() < (high - low) / 32767.0 && back.1.is_none(), "{value} came back as {back:?}");
            given
        };
        assert_eq!([-10.0, 0.0, 5.0, 10.0].map(|v| raw(-10.0, 10.0, v)), [-32767, 0, 16384, 32767].map(Value::Int));
        assert_eq!([4.0, 12.0, 20.0].map(|v| raw(4.0, 20.0, v)), [0, 16384, 32767].map(Value::Int));
    }
}
