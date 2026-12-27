//! What a component of the design is to the panel.
//!
//! # Semantics
//! - A component is what a person assigned it as: it carries the word in `ecad.role`. Its name says nothing.
//! - Rails and trunking are the two roles that any number of components can have ([`Role::is_runs`]). Each body in one is a rail or a
//!   piece of trunking (`rails`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Plate,
    Door,
    Enclosure,
    Device,
    /// It holds DIN rails.
    Rails,
    /// It holds trunking.
    Trunking,
}

impl Role {
    /// The parts of the cabinet itself, in the order the list has them.
    pub(crate) const CABINET: [Role; 3] = [Role::Enclosure, Role::Door, Role::Plate];
    /// The roles that several components can have, in the order the list has them.
    pub(crate) const RUNS: [Role; 2] = [Role::Rails, Role::Trunking];

    /// What a component is that has `property` as its `ecad.role`.
    pub(crate) fn of(property: Option<&str>) -> Option<Role> {
        let word = property?;
        Role::CABINET.into_iter().chain(Role::RUNS).chain([Role::Device]).find(|r| r.word() == word)
    }

    /// The word kept in `ecad.role`.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Role::Plate => "plate",
            Role::Door => "door",
            Role::Enclosure => "enclosure",
            Role::Device => "device",
            Role::Rails => "rails",
            Role::Trunking => "trunking",
        }
    }

    /// What the list calls it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Role::Plate => "Mounting plate",
            Role::Door => "Door",
            Role::Enclosure => "Enclosure",
            Role::Device => "Device",
            Role::Rails => "Rails",
            Role::Trunking => "Trunking",
        }
    }

    pub(crate) fn is_runs(self) -> bool {
        Role::RUNS.contains(&self)
    }
}

/// `name` without the number of a placement: `-F1` of `-F1:1`.
pub(crate) fn placed(name: &str) -> &str {
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    name.trim().rsplit_once(':').filter(|(_, n)| is_number(n)).map_or(name.trim(), |(first, _)| first)
}
