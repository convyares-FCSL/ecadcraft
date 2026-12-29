//! What a built-in symbol is in a simulation, where the stored drawing cannot say it.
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
//!
//! Excluded: whether a contact is open or closed at rest, which the symbol catalogue has ([`crate::symbols::Starter::poles`]).

use ecad_model::{Definition, Document, Representation};

use super::model::Hand;
use crate::devices::tags::rep_definition;
use crate::symbols::catalogue::{STARTERS, of_definition};
use crate::symbols::{Starter, StarterKey as K};

/// How a switch worked by hand works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Worked {
    Hand(Hand),
    /// It is opened and closed and stays so: no control switch, but one that isolates.
    Disconnect,
}

const WORKED: &[(K, Worked)] = &[
    (K::Pbno, Worked::Hand(Hand::SpringsBack)),
    (K::Pbnc, Worked::Hand(Hand::SpringsBack)),
    (K::Sel, Worked::Hand(Hand::Stays)),
    (K::Swco, Worked::Hand(Hand::Stays)),
    (K::Isolator3, Worked::Disconnect),
];

/// The main symbols that draw their points pole by pole, the two sides of each one after the other; of a valve, its coils.
const IN_PAIRS: &[K] = &[K::Isolator3, K::Overload3, K::Rcd2, K::Rcd4, K::Valve2];

/// How the switch that symbol `key` draws is worked; `None` for a symbol that does not say.
pub(crate) fn worked(key: K) -> Option<Worked> {
    WORKED.iter().find(|(k, _)| *k == key).map(|(_, w)| *w)
}

/// Whether symbol `key` draws its points two by two ([`IN_PAIRS`]).
pub(crate) fn in_pairs(key: K) -> bool {
    IN_PAIRS.contains(&key)
}

/// The built-in symbol that `d` is a copy of; `None` for a symbol of the project's own and for one of another library.
pub(crate) fn built_in(d: &Definition) -> Option<&'static Starter> {
    if d.origin.is_some() || d.derived_from.is_some() {
        return of_definition(d);
    }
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
    STARTERS.iter().find(|s| s.definition().is_ok_and(is_like))
}

/// The built-in symbol that `r` shows.
pub(crate) fn built_in_of(doc: &Document, r: &Representation) -> Option<&'static Starter> {
    built_in(rep_definition(doc, r)?.0)
}

/// What the symbol `r` shows is called: a built-in one by its key, any other by its own key, else by its name.
pub(crate) fn symbol_name(doc: &Document, r: &Representation) -> Option<String> {
    let (d, _) = rep_definition(doc, r)?;
    let own = || d.defaults.key.as_ref().map_or_else(|| d.name.to_string(), ToString::to_string);
    Some(built_in(d).map_or_else(own, |s| s.key.to_string()))
}
