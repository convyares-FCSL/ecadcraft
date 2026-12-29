//! What a built-in symbol is in a simulation, where the stored drawing cannot say it.
//!
//! # Semantics
//! - A drawing stores that a switch is worked by hand, and not whether it springs back, stays or is a disconnect; nor which
//!   points of a main symbol are the two sides of a pole. Both are here, by the built-in symbol.
//! - **This table is made to be replaced.** When a symbol stores its own ways and how a hand switch works, they are read from
//!   there and it goes. Until then a symbol of the person's own, an edited copy of a built-in one too, has no row: what it is
//!   is told as unknown, never taken from what it was made from.
//!
//! Excluded: whether a contact is open or closed at rest, which the symbol catalogue has ([`crate::symbols::Starter::poles`]).

use super::model::Hand;
use crate::symbols::StarterKey as K;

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
