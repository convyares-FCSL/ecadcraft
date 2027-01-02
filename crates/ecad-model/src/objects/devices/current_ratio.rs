//! The ratio of a current transformer: `400/5 A`.
//!
//! # Semantics
//! - It is a current transformer's own, and a meter's that reads through one.
//! - Both currents are as typed; the ratio is never reduced.
//!
//! This module excludes its class and its burden.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::geometry::units::Amps;

/// The largest primary current, in amperes.
const MAX_PRIMARY: f64 = 100_000.0;
/// The largest secondary current, in amperes: 1 A and 5 A are the usual ones. Two voltages (`400/230`) are no ratio.
const MAX_SECONDARY: f64 = 10.0;

/// The primary and the secondary current of a current transformer.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::CurrentRatio;
/// use ecad_model::objects::devices::fields::FieldValue;
/// let r = CurrentRatio::parse("400/5").unwrap();
/// assert_eq!(r.show(), "400/5 A");
/// assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"primary":400.0,"secondary":5.0}"#);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrentRatio {
    pub primary: Amps,
    pub secondary: Amps,
}

impl CurrentRatio {
    /// Whether both currents are numbers within range.
    pub(crate) fn is_valid(&self) -> bool {
        let within = |a: Amps, max: f64| a.0.is_finite() && a.0 > 0.0 && a.0 <= max;
        within(self.primary, MAX_PRIMARY) && within(self.secondary, MAX_SECONDARY)
    }
}

impl fmt::Display for CurrentRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.primary.0, self.secondary)
    }
}
