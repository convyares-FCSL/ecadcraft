//! What a component of the design is to the panel.
//!
//! # Semantics
//! - A component is the mounting plate, the door, the enclosure or a device when a person assigned it: it carries the word in
//!   `ecad.role`.
//! - Rails and trunking are not assigned. They are what lies in a component of one of two names ([`Role::Runs`]), however SolidCraft
//!   numbered it.

use crate::exchange::Face;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Plate,
    Door,
    Enclosure,
    Device,
    /// It holds the rails and trunking of a face.
    Runs(Face),
}

/// The components that hold the rails and trunking of the plate and of the door.
pub(crate) const PLATE_RUNS: &str = "Rails and trunking";
pub(crate) const DOOR_RUNS: &str = "Door rails and trunking";

impl Role {
    /// The parts of the cabinet itself, in the order the list has them.
    pub(crate) const CABINET: [Role; 3] = [Role::Plate, Role::Door, Role::Enclosure];

    /// What a component is that has `property` as its `ecad.role` and is called `name`.
    pub(crate) fn of(property: Option<&str>, name: &str) -> Option<Role> {
        let assigned = property.and_then(|p| [Role::Plate, Role::Door, Role::Enclosure, Role::Device].into_iter().find(|r| r.word() == p));
        assigned.or_else(|| {
            let is = |folder: &str| plain(name).eq_ignore_ascii_case(folder);
            is(PLATE_RUNS).then_some(Role::Runs(Face::Plate)).or(is(DOOR_RUNS).then_some(Role::Runs(Face::Door)))
        })
    }

    /// The word kept in `ecad.role`.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Role::Plate => "plate",
            Role::Door => "door",
            Role::Enclosure => "enclosure",
            Role::Device => "device",
            Role::Runs(_) => "rails and trunking",
        }
    }

    /// What the list calls it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Role::Plate => "Mounting plate",
            Role::Door => "Door",
            Role::Enclosure => "Enclosure",
            Role::Device => "Device",
            Role::Runs(_) => PLATE_RUNS,
        }
    }

    pub(crate) fn is_runs(self) -> bool {
        matches!(self, Role::Runs(_))
    }
}

/// `name` without the number SolidCraft puts behind it: of a placement (`-F1:1`) or of a name already taken (`-F1 (2)`).
fn plain(name: &str) -> &str {
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let name = placed(name).trim();
    name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).filter(|(_, n)| is_number(n)).map_or(name, |(first, _)| first)
}

/// `name` without the number of a placement: `-F1` of `-F1:1`.
pub(crate) fn placed(name: &str) -> &str {
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    name.trim().rsplit_once(':').filter(|(_, n)| is_number(n)).map_or(name.trim(), |(first, _)| first)
}
