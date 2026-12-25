//! Sub-parts: a device that belongs to another device and is named by it.
//!
//! # Semantics
//! A sub-part is a device whose identity is its parent device and a short name of its own: a
//! connector `X01` on sensor `-B07` is the device [`PartOf`] `{device: -B07, name: X01}` and prints
//! `-B07 X01`. It has no tag of its own (the document refuses one), so the tag index never holds it
//! and two connectors called `X01` on two sensors are two devices. One name names one sub-part of a
//! parent. A parent may be a sub-part itself (`-B07 X01 A1`); no device belongs to one of its own
//! sub-parts. Both are kept by the commands, and a merge or import that breaks them is a Checks row,
//! as is a parent that no longer exists.
//!
//! This module excludes how the full name prints (the separator is a project setting, read where
//! the tag is drawn) and any device kind: any device may be a sub-part.

use serde::{Deserialize, Serialize};

use crate::naming::id::DeviceId;

/// Most characters in a sub-part's name.
pub const MAX_SUB_NAME: usize = 16;

/// A sub-part's own name (`X01`, `Slot02`): 1 to [`MAX_SUB_NAME`] characters with no space, `.` or
/// `:` ([`PartOf::problem`]), so the printed form `-B07 X01.S:3` always reads back one way.
pub type SubName = crate::naming::text::Text<MAX_SUB_NAME>;

/// Refusal of a sub-part name that cannot be stored.
pub const BAD_SUB_NAME: &str = "A sub-part's name is 1 to 16 characters with no spaces, dots or colons, for example X01 or Slot02.";

/// The device a sub-part belongs to and its name there.
///
/// # Example
/// ```
/// use ecad_model::objects::sub_part::{PartOf, SubName};
/// use ecad_model::DeviceId;
/// let p = PartOf { device: DeviceId(7), name: SubName::new("X01").unwrap() };
/// assert_eq!(p.problem(), None);
/// assert!(PartOf { name: SubName::new("X 01").unwrap(), ..p }.problem().is_some());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartOf {
    /// The parent device.
    pub device: DeviceId,
    /// Its name on the parent.
    pub name: SubName,
}

impl PartOf {
    /// Why it is not well formed, if it is not: a name with a space, `.` or `:`.
    pub fn problem(&self) -> Option<&'static str> {
        (!name_ok(self.name.as_str())).then_some(BAD_SUB_NAME)
    }
}

/// Whether `name` (already a [`SubName`]) has none of the characters a sub-part name leaves out.
pub fn name_ok(name: &str) -> bool {
    !name.chars().any(|c| c.is_whitespace() || c == '.' || c == ':')
}

/// `text` as a sub-part name, trimmed and checked.
///
/// # Errors
/// [`BAD_SUB_NAME`]'s words.
pub fn sub_name(text: &str) -> Result<SubName, &'static str> {
    SubName::new(text).ok().filter(|n| name_ok(n.as_str())).ok_or(BAD_SUB_NAME)
}

/// The key two names compare under: one name names one sub-part of a parent, ignoring case.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}
