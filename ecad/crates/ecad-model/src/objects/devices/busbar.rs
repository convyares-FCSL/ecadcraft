//! A busbar's data: its poles and rated current, typed fields.
//!
//! # Semantics
//! - A busbar (a comb busbar over a row of breakers, an N or PE bar) is a bought bar that joins
//!   device terminals as one conductor. What it joins is drawn as runs: lines whose wire names the
//!   busbar ([`crate::Wire::busbar`]). Its part is stored as any device's.
//! - `poles` is how many poles the bar has (`1P` to `4P`, `3P+N`), the protective devices' type.
//! - `rated_current` is the bar's rated current, from its datasheet.
//! - Every field may be empty (not typed yet).
//!
//! This module excludes what its runs mean for the wire list, the labels and the BOM
//! (`ecad-electrical`).
#![deny(clippy::wildcard_enum_match_arm)]

use serde::{Deserialize, Serialize};

use crate::DeviceType;
use crate::geometry::units::Amps;
use crate::objects::devices::{Poles, RatingField};

/// The largest rated current of a busbar, in amperes.
pub const MAX_AMPS: f64 = 10_000.0;

/// A busbar.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{Busbar, Poles};
/// use ecad_model::geometry::units::Amps;
/// let b = Busbar { poles: Some(Poles::Three), rated_current: Some(Amps(63.0)) };
/// assert_eq!(serde_json::to_string(&b).unwrap(), r#"{"poles":"3p","rated_current":63.0}"#);
/// assert_eq!(serde_json::to_string(&Busbar::default()).unwrap(), "{}");
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Busbar {
    /// Its poles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poles: Option<Poles>,
    /// Its rated current.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<Amps>,
}

impl Busbar {
    /// Why it is not well formed, if it is not: a rated current out of range.
    pub fn problem(&self) -> Option<String> {
        self.rated_current
            .is_some_and(|a| !(a.0.is_finite() && a.0 > 0.0 && a.0 <= MAX_AMPS))
            .then(|| "the rated current of a busbar is out of range".to_string())
    }
}

/// A busbar's rating fields, in the rating line's order.
pub(super) static FIELDS: &[RatingField] = &[
    rating_field!("poles", "Poles", Plate, Poles, DeviceType::Busbar(b) => b.poles),
    rating_field!("current", "Rated current", Plate, Amps, DeviceType::Busbar(b) => b.rated_current),
];
