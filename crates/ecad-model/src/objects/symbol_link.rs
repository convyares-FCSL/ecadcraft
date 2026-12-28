//! Symbol links: a mechanical link between symbols of one device.
//!
//! # Semantics
//! A device drawn as several symbols that act together (the two contacts of an E-stop, a selector's
//! poles) can join them with a mechanical link: a [`SymbolLink`] on the device, an ordered list of
//! its own symbols (representations), the first one leading. The leading symbol keeps the device's
//! tag; the others' tags are hidden while they are linked, and a dashed line joins the symbols on
//! the page. Both are worked out from the group on every draw, never stored as drawing.
//!
//! A group holds 2 to [`MAX_LINKED`] symbols, each once, each a symbol of the device that holds
//! the group; one symbol is in at most one group of its device. Deleting a symbol drops it from its
//! group in the same transaction, and a group left with one symbol goes
//! ([`crate::connectivity::wire_order::unlinked_symbols`]).
//!
//! This module excludes a link between two devices (an interlock: [`crate::objects::user::DeviceLink`]).

use serde::{Deserialize, Serialize};

use crate::naming::id::RepresentationId;

/// Most symbols in one link group.
pub const MAX_LINKED: usize = 32;

/// A mechanical link between symbols of one device, in order: the first leads (it keeps the tag).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolLink {
    /// The linked symbols, the leading one first.
    pub symbols: Vec<RepresentationId>,
}

impl SymbolLink {
    /// The leading symbol (it keeps the device's tag).
    pub fn leader(&self) -> Option<RepresentationId> {
        self.symbols.first().copied()
    }

    /// Whether `rep` is linked and not the leader: its tag is hidden.
    pub fn follows(&self, rep: RepresentationId) -> bool {
        self.symbols.iter().skip(1).any(|r| *r == rep)
    }

    /// Why the group is not well formed, if it is not: fewer than 2 symbols, more than
    /// [`MAX_LINKED`], or one symbol twice.
    pub fn problem(&self) -> Option<&'static str> {
        let n = self.symbols.len();
        if n < 2 {
            return Some("a symbol link joins at least 2 symbols");
        }
        if n > MAX_LINKED {
            return Some("a symbol link joins at most 32 symbols");
        }
        let distinct: std::collections::BTreeSet<_> = self.symbols.iter().collect();
        (distinct.len() != n).then_some("a symbol link names one symbol twice")
    }
}

/// The groups of `links` without `gone`: each loses those symbols, and a group left with fewer than
/// 2 goes.
pub fn without(links: &[SymbolLink], gone: impl Fn(RepresentationId) -> bool) -> Vec<SymbolLink> {
    links.iter().map(|l| SymbolLink { symbols: l.symbols.iter().copied().filter(|r| !gone(*r)).collect() }).filter(|l| l.symbols.len() >= 2).collect()
}
