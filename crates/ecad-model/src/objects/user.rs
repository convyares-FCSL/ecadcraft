//! User fields, and typed links between devices.
//!
//! # Semantics
//! - A device, cable, enclosure, loose item and page each have five user fields, known by number
//!   ([`UserFieldNo`]). An object holds its values by number ([`UserValues`]); a blank one is not in the map.
//! - A field's name is no part of a value. It is the display name of the field's [`FieldId`]
//!   (`device.user_1`), kept in the project's settings and its standard as every other field's is
//!   ([`crate::objects::fields`]), so a rename changes no object, and a value whose field has no name is kept.
//! - A device link ([`DeviceLink`]) joins two different devices with a kind (a mechanical
//!   interlock, an auxiliary block). It lives at project level ([`crate::Document::device_links`])
//!   and changes only through [`crate::Op::AddDeviceLink`] and [`crate::Op::RemoveDeviceLink`]; a
//!   device with links cannot be deleted until they are removed.
//!
//! This module excludes the commands and how a value is shown in reports.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::naming::id::DeviceId;
use crate::naming::text::Text;
use crate::objects::fields::{FieldId, Object};

/// Most characters of a user field's value.
pub const MAX_USER_TEXT: usize = 256;

/// A user field's value, as typed.
pub type UserText = Text<MAX_USER_TEXT>;

crate::word_enum! {
    /// Which of its type's five user fields a value is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum UserFieldNo {
        #[strum(serialize = "1")]
        One,
        #[strum(serialize = "2")]
        Two,
        #[strum(serialize = "3")]
        Three,
        #[strum(serialize = "4")]
        Four,
        #[strum(serialize = "5")]
        Five,
    }
}

/// An object's values of its type's user fields, by number; one left blank is not there.
pub type UserValues = BTreeMap<UserFieldNo, UserText>;

impl UserFieldNo {
    /// The field of this number that a `object` has, if its type has user fields.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::fields::{FieldId, Object};
    /// use ecad_model::UserFieldNo;
    /// assert_eq!(UserFieldNo::Two.field(Object::Cable), Some(FieldId::CableUser2));
    /// assert_eq!(UserFieldNo::Two.field(Object::Plc), None);
    /// ```
    pub fn field(self, object: Object) -> Option<FieldId> {
        FieldId::of(object).find(|f| f.user_no() == Some(self))
    }
}

crate::word_enum! {
    /// What joins two devices.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum LinkKind {
        /// Two contactors that must not close together (a reversing pair).
        MechanicalInterlock,
        /// An auxiliary contact block fitted to a device.
        AuxiliaryBlock,
        /// Two devices that belong together: a breaker and the motor it protects, a drive and its brake resistor.
        BelongTogether,
    }
}

impl LinkKind {
    /// As a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            LinkKind::MechanicalInterlock => "mechanical interlock",
            LinkKind::AuxiliaryBlock => "auxiliary block",
            LinkKind::BelongTogether => "belong together",
        }
    }
}

/// A typed link between two different devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceLink {
    pub kind: LinkKind,
    pub a: DeviceId,
    pub b: DeviceId,
}

impl DeviceLink {
    /// Whether the link names device `d`.
    pub fn names(&self, d: DeviceId) -> bool {
        self.a == d || self.b == d
    }

    /// The device at the other end from `d`.
    pub fn other(&self, d: DeviceId) -> DeviceId {
        if self.a == d { self.b } else { self.a }
    }

    /// Whether `other` joins the same two devices (in either order) with the same kind.
    pub fn same_as(&self, other: &DeviceLink) -> bool {
        self.kind == other.kind && ((self.a, self.b) == (other.a, other.b) || (self.a, self.b) == (other.b, other.a))
    }
}
