//! How a strip's terminal blocks number the wires through them: the `setprop` keys `numbering` (the strip's),
//! `numbering.<position>` (a position's own) and `inside` (the side of its blocks that faces into the panel).
//!
//! The split itself is the numbering pass's ([`ecad_model::connectivity::wiring::units`]); this module only writes
//! the strip's fields.

use ecad_model::naming::words::Word;
use ecad_model::objects::devices::{DeviceType, PositionLabel, TerminalNumbering, TerminalSide};
use ecad_model::{Document, ObjectRef, Op};

use crate::CmdError;

/// The strip's numbering.
pub const NUMBERING_KEY: &str = "numbering";
/// A position's own numbering: `numbering.<position>`.
pub const NUMBERING_PREFIX: &str = "numbering.";
/// The side of its blocks that faces into the panel.
pub const INSIDE_KEY: &str = "inside";

/// Whether `key` is one of this module's keys.
pub fn is_key(key: &str) -> bool {
    key == NUMBERING_KEY || key == INSIDE_KEY || key.starts_with(NUMBERING_PREFIX)
}

/// The `ModifyDevice` setting strip `o`'s `key` to `value` (`pass_through`, `new_number`; `first`, `second`); empty
/// clears it back to the default (a position back to the strip's). `None` when nothing changes.
///
/// # Errors
/// A word the key does not take, or a position the strip does not have, in words.
pub(crate) fn value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let ObjectRef::Device(c) = o else { return Err(CmdError::NotFound(ecad_model::Noun::Object)) };
    let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let DeviceType::TerminalStrip(s) = &d.device_type else { return Err(CmdError::refused("Only a terminal strip numbers its blocks.")) };
    let mut s = s.clone();
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let numbering = |v: &str| {
        <TerminalNumbering as Word>::parse(v)
            .ok_or_else(|| CmdError::refused(format!("Numbering is {}, not {v:?}.", <TerminalNumbering as Word>::WORDS.join(" or "))))
    };
    match key.strip_prefix(NUMBERING_PREFIX) {
        Some(p) => {
            let held = doc.connection_points_of(c).any(|(_, t)| t.label.as_ref().is_some_and(|l| l.as_str() == p));
            let label = PositionLabel::new(p).ok().filter(|_| held).ok_or_else(|| CmdError::refused(format!("This strip has no position {p:?}.")))?;
            match v {
                Some(v) => {
                    s.numbering_at.insert(label, numbering(v)?);
                }
                None => {
                    s.numbering_at.remove(&label);
                }
            }
        }
        None if key == INSIDE_KEY => {
            s.inside = match v {
                Some(v) => <TerminalSide as Word>::parse(v)
                    .ok_or_else(|| CmdError::refused(format!("The inside side is first (top and left) or second (bottom and right), not {v:?}.")))?,
                None => TerminalSide::First,
            }
        }
        None => s.numbering = v.map(numbering).transpose()?.unwrap_or_default(),
    }
    let after = ecad_model::Device { device_type: DeviceType::TerminalStrip(s), ..d.clone() };
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}
