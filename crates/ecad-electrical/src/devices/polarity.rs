//! Whether a device has a polarity: it works one way round only, so Checks reports one whose + and - are swapped.
//!
//! # Semantics
//! - Its symbol says so ([`ecad_model::SymbolDefaults::has_polarity`]), and the device may say otherwise for itself: the
//!   `setprop` key `has_polarity`, `yes`, `no`, or `as_symbol` for its symbol's again.
//! - A device drawn by several symbols has a polarity when one of them does (a coil, not its contacts).
//! - Which point is + and which is - is the symbol's, set in the symbol builder.
//!
//! Excludes: what is wrong with a reversed one ([`crate::checks`]).

use ecad_model::naming::words::{flag, flag_word};
use ecad_model::{Device, DeviceId, Document, ObjectRef, Op, Subject};

use crate::CmdError;
use crate::properties::{DevicePlace, Row};

/// The device's own setting.
pub const HAS_POLARITY_KEY: &str = "has_polarity";
/// The word that gives a device its symbol's setting again.
pub const AS_SYMBOL: &str = "as_symbol";

/// Whether a symbol device `c` is drawn with has a polarity.
fn of_symbols(doc: &Document, c: DeviceId) -> bool {
    doc.representations_of(Subject::Device(c)).filter_map(|(_, r)| crate::devices::tags::rep_definition(doc, r)).any(|(d, _)| d.defaults.has_polarity)
}

/// Whether device `c` has a polarity: its own setting, else its symbols'.
pub fn has_polarity(doc: &Document, c: DeviceId) -> bool {
    doc.devices().get(&c).and_then(|d| d.has_polarity).unwrap_or_else(|| of_symbols(doc, c))
}

/// Whether a point of device `c` is marked + or -.
fn marked(doc: &Document, c: DeviceId) -> bool {
    doc.connection_points_of(c).any(|(_, t)| t.polarity.is_some())
}

/// The Properties row of device `c`, faint while it is its symbol's; none when none of its points is + or -.
pub(crate) fn row(doc: &Document, c: DeviceId) -> Option<Row> {
    marked(doc, c).then(|| Row {
        choices: [AS_SYMBOL, flag_word(true), flag_word(false)].map(String::from).to_vec(),
        inherited: doc.devices().get(&c).is_some_and(|d| d.has_polarity.is_none()),
        place: DevicePlace::Shown,
        ..Row::rw(HAS_POLARITY_KEY, "Has polarity", flag_word(has_polarity(doc, c)).to_string())
    })
}

/// The `ModifyDevice` setting device `o`'s own to `value`; empty or [`AS_SYMBOL`] clears it. `None` when nothing changes.
///
/// # Errors
/// Another word, or a device none of whose points is + or -, in words.
pub(crate) fn value(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let ObjectRef::Device(c) = o else { return Err(CmdError::NotFound(ecad_model::Noun::Object)) };
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let has_polarity = match value.map(str::trim).filter(|v| !v.is_empty() && *v != AS_SYMBOL) {
        Some(v) => Some(flag(v).ok_or_else(|| CmdError::refused(format!("Has polarity is yes, no or {AS_SYMBOL}, not {v:?}.")))?),
        None => None,
    };
    if has_polarity.is_some() && !marked(doc, c) {
        let tag = crate::devices::tags::tag_words(doc, c);
        return Err(CmdError::refused(format!("No connection point of {tag} is marked + or -: mark them on its symbol, in the symbol builder.")));
    }
    let after = Device { has_polarity, ..d.clone() };
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}
