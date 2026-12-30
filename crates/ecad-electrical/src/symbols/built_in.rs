//! What a built-in symbol says of the device it draws, in plain data, where the stored drawing cannot say it.
//!
//! # Semantics
//! - A drawing stores that a switch is worked by hand, and not whether it springs back, stays or is a disconnect; nor which
//!   points of a main symbol are the two sides of a pole. Both are here, by the built-in symbol.
//! - **A symbol is a built-in one** by where it came from ([`Definition::origin`]), whatever size it has: an older copy too. A copy that has
//!   lost that is one when all it stores but its size is as the built-in has it: its name, its type, its part, and its points in their
//!   order with their labels and marks ([`built_in`]). What a person edited always says that it is a symbol of the project, so it is never taken for one.
//! - **This table is made to be replaced.** When a symbol stores its own ways and how a hand switch works, they are read from
//!   there and it goes. Until then a symbol of the person's own, an edited copy of a built-in one too, has no row: what it is
//!   is told as unknown, never taken from what it was made from.
//! - Another crate asks here and nowhere else what a built-in symbol is: it gets a [`BuiltIn`], never the [`Starter`].
//!
//! Excluded: what a device is. That is its own stored type; a symbol says it only where the drawing leaves it open.

use ecad_model::objects::devices::PoleKind;
use ecad_model::{Definition, DeviceType, Word};

use super::StarterKey as K;
use super::catalogue::{STARTERS, of_definition};

#[cfg(doc)]
use super::Starter;

/// How a switch worked by hand works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worked {
    /// It goes back by itself when it is let go: a push button.
    SpringsBack,
    /// It stays where it is put: a selector.
    Stays,
    /// It is opened and closed and stays so: no control switch, but one that isolates.
    Disconnect,
}

/// What a built-in symbol says of the device it draws.
#[derive(Debug, Clone, Copy)]
pub struct BuiltIn {
    /// Its short key, as it is typed at a prompt and used in JSON (`coil`, `no`…).
    pub key: &'static str,
    /// The type a device placed from it starts with; `None` when the symbol could not be prepared.
    pub device_type: Option<&'static DeviceType>,
    /// The contact poles it draws, in the order of its points: which kind each is, and whether a power pole. Empty for one
    /// that draws no contact.
    pub poles: &'static [(PoleKind, bool)],
    /// How the switch it draws is worked; `None` for a symbol that does not say.
    pub worked: Option<Worked>,
    /// It is a main symbol that draws its points pole by pole, the two sides of each one after the other; of a valve, its coils.
    pub in_pairs: bool,
}

const WORKED: &[(K, Worked)] = &[
    (K::Pbno, Worked::SpringsBack),
    (K::Pbnc, Worked::SpringsBack),
    (K::Sel, Worked::Stays),
    (K::Swco, Worked::Stays),
    (K::Isolator3, Worked::Disconnect),
];

/// The symbols that are [`BuiltIn::in_pairs`].
const IN_PAIRS: &[K] = &[K::Isolator3, K::Overload3, K::Rcd2, K::Rcd4, K::Valve2];

/// What the built-in symbol that `d` is a copy of says; `None` for a symbol of the project's own and for one of another library.
pub fn built_in(d: &Definition) -> Option<BuiltIn> {
    // An older copy with no origin: its size is the one thing that may differ.
    let is_like = |own: &Definition| {
        let same_point = |(a, b): (&ecad_model::ConnectionPointDef, &ecad_model::ConnectionPointDef)| {
            a.key == b.key && a.label == b.label && a.polarity == b.polarity && a.role == b.role
        };
        d.name == own.name
            && d.device_type == own.device_type
            && d.part_role == own.part_role
            && d.bridges == own.bridges
            && d.connection_points.len() == own.connection_points.len()
            && d.connection_points.iter().zip(&own.connection_points).all(same_point)
    };
    let starter =
        if d.origin.is_some() || d.derived_from.is_some() { of_definition(d) } else { STARTERS.iter().find(|s| s.definition().is_ok_and(is_like)) }?;
    Some(BuiltIn {
        key: starter.key.word(),
        device_type: starter.definition().ok().map(|own| &own.device_type),
        poles: starter.poles,
        worked: WORKED.iter().find(|(k, _)| *k == starter.key).map(|(_, w)| *w),
        in_pairs: IN_PAIRS.contains(&starter.key),
    })
}
