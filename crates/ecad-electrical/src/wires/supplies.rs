//! The usual supplies (`defaults/supplies.toml`), and how the project's incoming supply and what it is protected at are typed and
//! stored. What they are for is in [`super::incoming`].

use crate::devices::ratings::{dataset, parse};
use crate::error::CmdError;
use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::{Amps, Hertz, Volts};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The word no incoming supply is stored as.
pub const NONE: &str = "none";

const DATA: &str = include_str!("../../defaults/supplies.toml");

/// One supply of the data (see the file's own description).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usual {
    line_to_line: Option<f64>,
    line_to_neutral: f64,
    phases: u8,
    frequency: f64,
    source: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    supply: Vec<Usual>,
}

impl Usual {
    /// The supply it describes; none for phases and voltages that do not go together.
    fn supply(&self) -> Option<Supply> {
        let (line_to_neutral, frequency) = (Volts(self.line_to_neutral), Some(Hertz(self.frequency)));
        match (self.phases, self.line_to_line) {
            (3, Some(v)) => Some(Supply::Ac3 { line_to_line: Volts(v), line_to_neutral: Some(line_to_neutral), frequency }),
            (1, v) => Some(Supply::Ac1 { line_to_neutral, line_to_line: v.map(Volts), frequency }),
            _ => None,
        }
    }
}

/// A usual supply, as it is offered.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UsualSupply {
    /// As `setdefault` takes it: `400/230 V 3~ 50 Hz`.
    pub supply: String,
    /// Where its values are published.
    pub source: String,
}

/// The usual supplies, in the file's order.
pub fn usual() -> &'static [UsualSupply] {
    static READ: OnceLock<Vec<UsualSupply>> = OnceLock::new();
    // A damaged built-in file offers none; `usual_supplies_data_reads` keeps it from shipping.
    READ.get_or_init(|| {
        let file = toml::from_str::<File>(DATA).unwrap_or_default();
        file.supply.iter().filter_map(|u| Some(UsualSupply { supply: u.supply()?.to_string(), source: u.source.clone() })).collect()
    })
}

/// The supplies a circuit is tried with, one after the other, where a person gave none. The first is offered before any was given.
pub fn for_a_trial() -> &'static [String] {
    static READ: OnceLock<Vec<String>> = OnceLock::new();
    READ.get_or_init(|| ["400/230 V 3~ 50 Hz", "230 V 1~ 50 Hz", "24 V DC"].map(str::to_string).to_vec())
}

/// A typed incoming supply: `none` is no supply.
///
/// # Errors
/// What is missing or does not read, in words.
pub(crate) fn read(text: &str) -> Result<Option<Supply>, CmdError> {
    if text.trim().eq_ignore_ascii_case(NONE) { Ok(None) } else { crate::devices::typed_supply::read(text).map(Some) }
}

/// The text a typed incoming supply is stored as.
///
/// # Errors
/// As [`read`].
pub(crate) fn stored(text: &str) -> Result<String, CmdError> {
    Ok(read(text)?.map_or_else(|| NONE.to_string(), |s| s.to_string()))
}

/// A typed current that a supply is protected at: `none` is not known.
///
/// # Errors
/// It is no current, in words.
pub(crate) fn read_amps(text: &str) -> Result<Option<Amps>, CmdError> {
    if text.trim().eq_ignore_ascii_case(NONE) {
        return Ok(None);
    }
    let amps = parse::current(text).ok_or_else(|| {
        CmdError::refused(format!("Protected at is a current above 0 A and at most {} A, such as `32 A`.", dataset::fmt_num(parse::MAX_AMPS)))
    })?;
    Ok(Some(Amps(amps)))
}

/// The text a typed current that a supply is protected at is stored as.
///
/// # Errors
/// As [`read_amps`].
pub(crate) fn stored_amps(text: &str) -> Result<String, CmdError> {
    Ok(read_amps(text)?.map_or_else(|| NONE.to_string(), |a| dataset::amps_text(a.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_supplies_data_reads() {
        let file: File = toml::from_str(DATA).unwrap();
        assert!(!file.supply.is_empty());
        for u in &file.supply {
            let s = u.supply().unwrap_or_else(|| panic!("{u:?}: its phases and voltages do not go together"));
            assert_eq!(s.problem(), None, "{s}");
            assert_eq!(read(&s.to_string()).ok().flatten(), Some(s), "{s} reads back");
            assert!(!u.source.trim().is_empty(), "{s} names its source");
        }
    }
}
