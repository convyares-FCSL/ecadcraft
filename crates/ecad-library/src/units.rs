//! The units a figure may be given in: one table for every file of a library.
//!
//! # Semantics
//! - A unit is compared without its spaces, its brackets and its case, and `ohm` is Ω.
//! - [`Unit::to`] turns a figure into another unit of the same quantity. A figure already in that unit stays as it is written.
//! - A gauge is a size and no figure: it is turned into nothing, and [`ecad_model::objects::wire::WireSize`] reads it.

use Quantity as Q;

/// What a unit measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quantity {
    Length,
    Current,
    Voltage,
    Power,
    ApparentPower,
    Frequency,
    Speed,
    CrossSection,
    Gauge,
    Share,
    Time,
    Weight,
    /// What a length of wire weighs.
    LinearWeight,
    /// The resistance of a length of wire.
    LinearResistance,
    Temperature,
}

/// One unit.
#[derive(Debug, PartialEq)]
pub struct Unit {
    /// How it is written.
    pub written: &'static str,
    /// Other ways, as [`plain`] leaves them.
    also: &'static [&'static str],
    pub of: Quantity,
    /// How many of the first unit of its quantity one is.
    times: f64,
}

const fn unit(written: &'static str, of: Quantity, times: f64, also: &'static [&'static str]) -> Unit {
    Unit { written, also, of, times }
}

const MM_PER_INCH: f64 = 25.4;
const KG_PER_LB: f64 = 0.453_592_37;
/// Kilometres in a thousand feet.
const KM_PER_1000_FT: f64 = 0.3048;

/// Every unit, the first of each quantity being the one the others are counted in.
pub const UNITS: &[Unit] = &[
    unit("mm", Q::Length, 1.0, &[]),
    unit("cm", Q::Length, 10.0, &[]),
    unit("m", Q::Length, 1000.0, &[]),
    unit("in", Q::Length, MM_PER_INCH, &["inch", "inches"]),
    unit("ft", Q::Length, 12.0 * MM_PER_INCH, &["foot", "feet"]),
    unit("A", Q::Current, 1.0, &["amp", "amps"]),
    unit("mA", Q::Current, 0.001, &[]),
    unit("kA", Q::Current, 1000.0, &[]),
    unit("V", Q::Voltage, 1.0, &[]),
    unit("V AC", Q::Voltage, 1.0, &[]),
    unit("V DC", Q::Voltage, 1.0, &[]),
    unit("kV", Q::Voltage, 1000.0, &[]),
    unit("W", Q::Power, 1.0, &[]),
    unit("kW", Q::Power, 1000.0, &[]),
    unit("hp", Q::Power, 745.699_872, &[]),
    unit("VA", Q::ApparentPower, 1.0, &[]),
    unit("kVA", Q::ApparentPower, 1000.0, &[]),
    unit("Hz", Q::Frequency, 1.0, &[]),
    unit("rpm", Q::Speed, 1.0, &["1/min"]),
    unit("mm²", Q::CrossSection, 1.0, &["mm2", "mm^2"]),
    unit("AWG", Q::Gauge, 1.0, &[]),
    unit("%", Q::Share, 1.0, &[]),
    unit("s", Q::Time, 1.0, &[]),
    unit("ms", Q::Time, 0.001, &[]),
    unit("min", Q::Time, 60.0, &[]),
    unit("kg", Q::Weight, 1.0, &[]),
    unit("g", Q::Weight, 0.001, &[]),
    unit("lb", Q::Weight, KG_PER_LB, &["lbs"]),
    unit("kg/km", Q::LinearWeight, 1.0, &["g/m"]),
    unit("kg/100 m", Q::LinearWeight, 10.0, &[]),
    unit("kg/m", Q::LinearWeight, 1000.0, &[]),
    unit("lb/1000 ft", Q::LinearWeight, KG_PER_LB / KM_PER_1000_FT, &["lbs/1000ft", "lb/kft", "lbs/kft"]),
    unit("Ω/km", Q::LinearResistance, 1.0, &["ohms/km", "mohm/m"]),
    unit("Ω/1000 ft", Q::LinearResistance, 1.0 / KM_PER_1000_FT, &["ohms/1000ft", "ohm/kft", "ohms/kft"]),
    unit("°C", Q::Temperature, 1.0, &[]),
];

/// A unit as it is compared: lower case, with no spaces, brackets or commas, and `ohm` for Ω.
fn plain(text: &str) -> String {
    let kept = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '[' | ']' | ','));
    kept.flat_map(char::to_lowercase).collect::<String>().replace(['\u{3c9}', '\u{2126}'], "ohm")
}

/// The unit `text` names.
///
/// # Example
/// ```
/// use ecad_library::units::{Quantity, known};
/// let inch = known("inches").unwrap();
/// assert_eq!((inch.written, inch.of), ("in", Quantity::Length));
/// assert_eq!(inch.to(2.0, known("mm").unwrap()), Some(50.8));
/// assert!(known("furlong").is_none());
/// ```
pub fn known(text: &str) -> Option<&'static Unit> {
    let text = plain(text);
    UNITS.iter().find(|u| plain(u.written) == text || u.also.contains(&text.as_str()))
}

/// The units of `of` as a message lists them.
pub(crate) fn listed(of: &[Quantity]) -> String {
    UNITS.iter().filter(|u| of.contains(&u.of)).map(|u| u.written).collect::<Vec<_>>().join(", ")
}

impl Unit {
    /// `x` of this unit in `other`; `None` when they measure different things.
    pub fn to(&self, x: f64, other: &Unit) -> Option<f64> {
        if self.of != other.of {
            return None;
        }
        if self.times == other.times {
            return Some(x);
        }
        // Nine figures: more than any datasheet gives, and none of what binary fractions add.
        format!("{:.8e}", x * self.times / other.times).parse().ok()
    }
}
