//! The usual supplies (`library/iso/supplies.csv`), and how the project's incoming supply and what it is protected at are typed and
//! stored. What they are for is in [`super::incoming`].

use crate::devices::ratings::{dataset, parse};
use crate::error::CmdError;
use ecad_library::lists::ListedSupply;
use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::Amps;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The word no incoming supply is stored as.
pub const NONE: &str = "none";

/// A usual supply, as it is offered.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UsualSupply {
    /// As `setdefault` takes it: `400/230 V 3~ 50 Hz`.
    pub supply: String,
    /// Where its values are published.
    pub source: String,
}

/// The supplies of the libraries that have a place by `at`, in the order of it.
fn placed(at: impl Fn(&ListedSupply) -> Option<u16>) -> impl Iterator<Item = UsualSupply> {
    let mut all: Vec<(u16, &ListedSupply)> = ecad_iso::supplies().iter().filter_map(|s| Some((at(s)?, s))).collect();
    all.sort_by_key(|(place, _)| *place);
    all.into_iter().filter_map(|(_, s)| Some(UsualSupply { supply: s.supply()?.to_string(), source: s.source.clone() }))
}

/// The usual supplies a project is fed with, in their order.
pub fn usual() -> &'static [UsualSupply] {
    static READ: OnceLock<Vec<UsualSupply>> = OnceLock::new();
    READ.get_or_init(|| placed(|s| s.incoming).collect())
}

/// The supplies a circuit is tried with, one after the other, where a person gave none. The first is offered before any was given.
pub fn for_a_trial() -> &'static [String] {
    static READ: OnceLock<Vec<String>> = OnceLock::new();
    READ.get_or_init(|| placed(|s| s.simulation).map(|s| s.supply).collect())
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

    /// Each is typed as it is shown, and one a project is fed with names where its values are published.
    #[test]
    fn every_usual_supply_reads_back() {
        assert!(!usual().is_empty() && !for_a_trial().is_empty());
        for s in usual().iter().map(|u| &u.supply).chain(for_a_trial()) {
            assert_eq!(read(s).ok().flatten().map(|read| read.to_string()).as_ref(), Some(s));
        }
        assert!(usual().iter().all(|u| !u.source.trim().is_empty()));
    }
}
