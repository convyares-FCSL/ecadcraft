//! User fields, and typed links between devices.
//!
//! # Semantics
//! - A device, cable, enclosure, loose item, page, wire, terminal block, connector, PLC node or slot and location each have
//!   five user fields, known by number ([`UserFieldNo`]). An object holds its values by number ([`UserValues`]); a blank one is
//!   not in the map. A connector, a PLC node and a slot are devices: their values are in the device's one map, and what the
//!   device is says whose fields they are ([`object_of`]).
//! - A field's name is no part of a value. It is the display name of the field's [`FieldId`]
//!   (`device.user_1`), kept in the project's settings and its standard as every other field's is
//!   ([`crate::objects::fields`]), so a rename changes no object, and a value whose field has no name is kept.
//! - A field's kind ([`UserFieldKind`]) is beside its name. A value is kept as typed whatever the kind; one that does not fit
//!   is told, never refused.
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

/// Most values a list has.
pub const MAX_CHOICES: usize = 100;

/// What the values of a user field are.
///
/// # Example
/// ```
/// use ecad_model::UserFieldKind;
/// assert!(UserFieldKind::Number.fits("-2.5"));
/// assert!(!UserFieldKind::Number.fits("2.5 Nm"));
/// let list = UserFieldKind::List(vec!["CvA".parse().unwrap(), "JS".parse().unwrap()]);
/// assert_eq!(serde_json::to_string(&list).unwrap(), r#"{"list":["CvA","JS"]}"#);
/// assert!(list.fits("JS") && !list.fits("AB"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserFieldKind {
    #[default]
    Text,
    /// A number, with a point or a comma before its decimals. Its unit is in the field's name.
    Number,
    /// One of these, in this order.
    List(Vec<UserText>),
}

impl UserFieldKind {
    /// Whether `value` is one of this kind.
    pub fn fits(&self, value: &str) -> bool {
        match self {
            UserFieldKind::Text => true,
            UserFieldKind::Number => is_number(value.trim()),
            UserFieldKind::List(all) => all.iter().any(|v| v.as_str() == value.trim()),
        }
    }

    /// Why it is none a field can have, if it is not: a list with no value, too many, or one twice.
    pub fn problem(&self) -> Option<String> {
        let UserFieldKind::List(all) = self else { return None };
        if all.is_empty() || all.len() > MAX_CHOICES {
            return Some(format!("a list has 1 to {MAX_CHOICES} values"));
        }
        let mut seen = std::collections::BTreeSet::new();
        all.iter().find(|v| !seen.insert(v.as_str())).map(|v| format!("the list has \"{v}\" twice"))
    }
}

/// Whether `t` is a number as a person types one: a sign, digits, and a point or a comma before its decimals.
fn is_number(t: &str) -> bool {
    let t = t.strip_prefix(['-', '+', '\u{2212}']).unwrap_or(t);
    let (whole, decimals) = t.split_once(['.', ',']).map_or((t, None), |(w, d)| (w, Some(d)));
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && decimals.is_none_or(digits)
}

/// Whose user fields a device has by what it is: a connector's, a PLC node's or slot's, else a device's.
pub fn object_of(device: &crate::DeviceType) -> Object {
    use crate::DeviceType as D;
    match device {
        D::Connector(_) => Object::Connector,
        D::PlcNode(_) | D::PlcSlot(_) => Object::Plc,
        D::PowerSupply(_)
        | D::Protection(_)
        | D::Switching(_)
        | D::Sensor(_)
        | D::Motor(_)
        | D::Load(_)
        | D::Indicator(_)
        | D::TerminalStrip(_)
        | D::Busbar(_)
        | D::General => Object::Device,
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
    /// assert_eq!(UserFieldNo::Two.field(Object::Strip), None);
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
