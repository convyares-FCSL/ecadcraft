//! The two coils of a latching relay: one sets it, the other resets it, and each is drawn as a symbol of its own.
//!
//! # Semantics
//! - A symbol says itself which of the two it draws ([`coils_of`]); nothing is read from its name, its letter or its points.
//! - Once one of them is drawn, the other is what its device still lacks ([`lacks`]). The coil of a relay with a single coil
//!   ([`K::CoilLatching`]) lacks none.

use std::collections::BTreeSet;

use ecad_model::objects::behaviour::{FunctionKind, PointUse};
use ecad_model::{Definition, DeviceId, Document, Subject};

use crate::symbols::{StarterKey as K, catalogue};

/// Which coils of a latching relay symbol `d` draws: [`PointUse::Set`], [`PointUse::Reset`] or both; none for any other symbol.
fn coils_of(d: &Definition) -> BTreeSet<PointUse> {
    let does = &d.behaviour.main;
    let coils = does.points.keys().copied().filter(|u| matches!(u, PointUse::Set | PointUse::Reset));
    coils.filter(|_| does.kind == Some(FunctionKind::LatchingRelay)).collect()
}

/// Whether `a` and `b` are the two coils of one latching relay: what one draws the other does not.
pub(crate) fn are_a_pair(a: &Definition, b: &Definition) -> bool {
    let (a, b) = (coils_of(a), coils_of(b));
    !a.is_empty() && !b.is_empty() && a.is_disjoint(&b)
}

/// The symbol of the coil that device `c` lacks: of a latching relay drawn with one of its two. O(its symbols).
pub fn lacks(doc: &Document, c: DeviceId) -> Option<K> {
    let mut drawn = BTreeSet::new();
    for (_, r) in doc.representations_of(Subject::Device(c)) {
        let Some((d, _)) = super::tags::rep_definition(doc, r) else { continue };
        if catalogue::of_definition(d).is_some_and(|s| s.key == K::CoilLatching) {
            return None;
        }
        drawn.extend(coils_of(d));
    }
    match (drawn.contains(&PointUse::Set), drawn.contains(&PointUse::Reset)) {
        (true, false) => Some(K::CoilReset),
        (false, true) => Some(K::CoilSet),
        (true, true) | (false, false) => None,
    }
}
