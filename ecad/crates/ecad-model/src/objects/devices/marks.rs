//! The words a rating value is written after (`cos φ 0.85`, `eff 91 %`, `curve C`): one list per
//! marker, each a field's [`super::Marker`]. A field edited on its own strips any of its marker's
//! words from the front of the text (`fields::put_after`), and the rating reader
//! ([`super::reading`]) reads the value after them. A word added here is read everywhere.
//!
//! A list is in the order a field strips it: a longer word before a word it starts with (`cosφ`
//! before `cos`). A marker of two words (`cos φ`) is read as its two pieces; [`second_word`] says
//! which pieces finish one.
//!
//! This module holds words only; it excludes the reader and the field types.

/// A motor's power factor: `cos φ 0.85`, `pf 0.85`.
pub const POWER_FACTOR: &[&str] = &["cos φ", "cos phi", "cosφ", "cosphi", "cos", "φ", "phi", "pf"];
/// An efficiency in percent: `eff 91 %`, `η 91 %`.
pub const EFFICIENCY: &[&str] = &["eff", "η"];
/// A motor's insulation class: `class F`.
pub const INSULATION_CLASS: &[&str] = &["class"];
/// A transformer's impedance voltage: `uk 4 %`.
pub const IMPEDANCE_VOLTAGE: &[&str] = &["uk"];
/// A breaker's trip curve: `curve C`.
pub const CURVE: &[&str] = &["curve"];
/// An overload relay's trip class: `class 10`.
pub const TRIP_CLASS: &[&str] = &["class"];
/// An RCD's residual type: `type A`.
pub const RESIDUAL_TYPE: &[&str] = &["type"];
/// An RCD's conditional short-circuit current: `Inc 10 kA`.
pub const CONDITIONAL_CURRENT: &[&str] = &["inc"];
/// A contactor's AC-3 rating: `AC-3 9 A`.
pub const AC3: &[&str] = &["ac-3", "ac3"];
/// A contactor's rated operational voltage: `Ue 400 V`.
pub const OPERATIONAL_VOLTAGE: &[&str] = &["ue"];
/// A contactor's conventional thermal current: `Ith 20 A`.
pub const THERMAL_CURRENT: &[&str] = &["ith"];
/// A contactor's rated insulation voltage: `Ui 690 V`.
pub const INSULATION_VOLTAGE: &[&str] = &["ui"];
/// A sensor's supply voltage: `supply 24 V DC` (the word may be left out).
pub const SUPPLY: &[&str] = &["supply"];

/// Whether `piece` (lower case) is one of `marker`'s words on its own.
pub fn is(marker: &[&str], piece: &str) -> bool {
    marker.contains(&piece)
}

/// Whether `piece` (lower case) is the second word of one of `marker`'s two-word forms (`φ` of
/// `cos φ`), so it finishes the marker its first word began.
pub fn second_word(marker: &[&str], piece: &str) -> bool {
    marker.iter().any(|m| m.split_once(' ').is_some_and(|(_, second)| second == piece))
}
