//! Parts: what is bought for a device, a loose BOM item, a cable or a cable type, in one shape.
//!
//! # Semantics
//! - A [`PartRef`] is a company's code for an item: the manufacturer and its part number, or a supplier and its
//!   order code. Both are always given.
//! - A [`PartLine`] is one thing to buy: who makes it (`made_by`, required), who it is bought from when that is
//!   decided (`bought_from`), what it is in words, how many and in what unit, and the pack size when it is bought
//!   in packs (the quantity then counts packs).
//! - A device has a main part (`None`: no part chosen yet, its own slot) and [`Accessory`] lines; an accessory may
//!   come from another maker. There is no shared manufacturer at device level, and nothing fills a company in
//!   silently.
//! - `company` is text; a typed company list may replace it later, in this one place.

use serde::{Deserialize, Serialize};

use crate::objects::devices::PartText;
use crate::objects::loose_part::{ItemUnit, MAX_PACK, MAX_QTY_MILLI, Pack, Qty};

/// A company's code for an item: the manufacturer's part number or a supplier's order code.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartRef {
    pub company: PartText,
    pub part_number: PartText,
}

/// One thing to buy.
///
/// # Example
/// ```
/// use ecad_model::objects::parts::{PartLine, PartRef};
/// let made_by = PartRef { company: "Maker".parse().unwrap(), part_number: "CT-9A".parse().unwrap() };
/// let l = PartLine::one(made_by);
/// assert_eq!(serde_json::to_string(&l).unwrap(), r#"{"made_by":{"company":"Maker","part_number":"CT-9A"},"quantity":"1"}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartLine {
    pub made_by: PartRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bought_from: Option<PartRef>,
    /// What it is, in words (a device's main part may leave it to the device's description).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<PartText>,
    pub quantity: Qty,
    #[serde(default, skip_serializing_if = "ItemUnit::is_pcs")]
    pub unit: ItemUnit,
    /// Pieces per pack, when it is bought in packs: `quantity` then counts packs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<Pack>,
}

impl PartLine {
    /// One piece made by `made_by`.
    pub fn one(made_by: PartRef) -> PartLine {
        PartLine { made_by, bought_from: None, description: None, quantity: Qty::ONE, unit: ItemUnit::Pcs, pack: None }
    }

    /// Why it is not well formed, if it is not: a quantity out of range, pieces that are not whole, a pack too large
    /// or not of pieces.
    pub fn problem(&self) -> Option<String> {
        if self.quantity.0 == 0 || self.quantity.0 > MAX_QTY_MILLI {
            return Some(format!("quantity {} is out of range (more than 0, at most 9999)", self.quantity));
        }
        if self.unit == ItemUnit::Pcs && !self.quantity.whole() {
            return Some(format!("quantity {} pieces is not whole", self.quantity));
        }
        if let Some(p) = self.pack
            && (p.get() > MAX_PACK || self.unit != ItemUnit::Pcs)
        {
            return Some(format!("a pack of {p} is more than {MAX_PACK} pieces, or not of pieces"));
        }
        None
    }
}

/// The longest kit name.
pub const MAX_KIT: usize = 64;
/// A kit's name: the lines bought together under one heading.
pub type KitName = crate::naming::text::Text<MAX_KIT>;
/// The longest sub-item name (a strip label or a fuse number).
pub const MAX_SUB: usize = 12;
/// A sub-item an accessory is counted per: a strip position's label or a fuse number.
pub type SubName = crate::naming::text::Text<MAX_SUB>;
/// Most sub-items one accessory names.
pub const MAX_SUBS: usize = 999;

crate::word_enum! {
    /// A connector's half.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Half {
        /// The socket half.
        #[strum(serialize = "s")]
        Socket,
        /// The plug half.
        #[strum(serialize = "p")]
        Plug,
    }
}

/// A device's accessory: an aux contact, a handle, a suppressor, a brake, end plates on a strip.
///
/// # Semantics
/// - `applies_to`, when given, names the sub-items it is bought for (a strip's positions, a fuse bank's fuses): its
///   quantity is per sub-item, and a sub-item the device lacks is a Checks row.
/// - `half`: on a connector, the half it belongs to (its tag and location then follow that half).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accessory {
    pub line: PartLine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<KitName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applies_to: Vec<SubName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half: Option<Half>,
}

impl Accessory {
    /// `line`, with no kit, sub-items or half.
    pub fn of(line: PartLine) -> Accessory {
        Accessory { line, kit: None, applies_to: Vec::new(), half: None }
    }
}

/// Most accessories one device has.
pub const MAX_ACCESSORIES: usize = 99;
