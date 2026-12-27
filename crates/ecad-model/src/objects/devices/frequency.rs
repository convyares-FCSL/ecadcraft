//! A device's rated frequency as its plate gives it.
//!
//! # Semantics
//! - [`RatedFrequency`] is one frequency (`50 Hz`), either of two (`50/60 Hz`: a device made for both) or all from one to
//!   another (`47–63 Hz`). Two and a range are kept low to high.
//! - In a file it is a number, a list of two, or `{low, high}`, in hertz.
//!
//! This module excludes a supply's frequency, which is one ([`crate::connectivity::supply`]).
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Serialize};

use super::fields::{FieldError, FieldType, FieldValue};
use super::reading::number_unit;
use crate::geometry::units::{Hertz, number_text};

/// The largest rated frequency, in hertz.
pub(crate) const MAX_FREQUENCY_HERTZ: f64 = 1_000.0;

/// A rated frequency: one, either of two, or a range.
///
/// # Example
/// ```
/// use ecad_model::geometry::units::Hertz;
/// use ecad_model::objects::devices::RatedFrequency;
/// let both = RatedFrequency::Either([Hertz(50.0), Hertz(60.0)]);
/// assert_eq!(both.to_string(), "50/60 Hz");
/// assert!(both.covers(Hertz(60.0), 0.5) && !both.covers(Hertz(55.0), 0.5));
/// assert_eq!(serde_json::to_string(&both).unwrap(), "[50.0,60.0]");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RatedFrequency {
    One(Hertz),
    Either([Hertz; 2]),
    Range(FrequencyRange),
}

/// All frequencies from `low` to `high`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrequencyRange {
    pub low: Hertz,
    pub high: Hertz,
}

impl RatedFrequency {
    /// Whether it is rated for `f`, within `tolerance` hertz.
    pub fn covers(&self, f: Hertz, tolerance: f64) -> bool {
        let near = |x: &Hertz| (x.0 - f.0).abs() <= tolerance;
        match self {
            RatedFrequency::One(x) => near(x),
            RatedFrequency::Either(both) => both.iter().any(near),
            RatedFrequency::Range(r) => f.0 >= r.low.0 - tolerance && f.0 <= r.high.0 + tolerance,
        }
    }

    /// Whether it is well formed: each frequency above 0 and at most [`MAX_FREQUENCY_HERTZ`], two of them low to high.
    pub fn is_valid(&self) -> bool {
        let ok = |x: Hertz| x.0.is_finite() && x.0 > 0.0 && x.0 <= MAX_FREQUENCY_HERTZ;
        match *self {
            RatedFrequency::One(x) => ok(x),
            RatedFrequency::Either([low, high]) | RatedFrequency::Range(FrequencyRange { low, high }) => ok(low) && ok(high) && low.0 < high.0,
        }
    }
}

impl fmt::Display for RatedFrequency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let two = |low: Hertz, sep: &str, high: Hertz| format!("{}{sep}{}", number_text(low.0, ""), number_text(high.0, Hertz::SYMBOL));
        match *self {
            RatedFrequency::One(x) => x.fmt(f),
            RatedFrequency::Either([low, high]) => f.write_str(&two(low, "/", high)),
            RatedFrequency::Range(FrequencyRange { low, high }) => f.write_str(&two(low, "–", high)),
        }
    }
}

/// `50 Hz`, `50/60 Hz` (either way round), `47-63 Hz`, `47..63 Hz`; a bare number is in hertz.
impl FieldValue for RatedFrequency {
    const TYPE: FieldType = FieldType::Frequency;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let bad = || FieldError::Bad("a frequency, such as 50 Hz, 50/60 Hz or 47–63 Hz".into());
        let lower = text.trim().to_lowercase();
        let one = |t: &str| {
            let (x, unit) = number_unit(t.trim())?;
            (x > 0.0 && matches!(unit.trim(), "" | "hz")).then_some(Hertz(x))
        };
        let two = |sep: &str| lower.split_once(sep).map(|(a, b)| one(a).zip(one(b)));
        if let Some(both) = two("/") {
            let (a, b) = both.filter(|(a, b)| a != b).ok_or_else(bad)?;
            return Ok(RatedFrequency::Either(if a.0 < b.0 { [a, b] } else { [b, a] }));
        }
        if let Some(ends) = ["–", "..", "-"].into_iter().find_map(two) {
            let (low, high) = ends.filter(|(low, high)| low.0 < high.0).ok_or_else(bad)?;
            return Ok(RatedFrequency::Range(FrequencyRange { low, high }));
        }
        one(&lower).map(RatedFrequency::One).ok_or_else(bad)
    }

    fn show(self) -> String {
        self.to_string()
    }
}
