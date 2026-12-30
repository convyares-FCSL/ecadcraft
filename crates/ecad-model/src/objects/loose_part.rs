//! Loose parts: panel-only material on the bill of materials.
//!
//! # Semantics
//! - A [`LoosePart`] is a part that belongs to no device and is not drawn: trunking, DIN rail,
//!   cable ties, crimps. It has no symbol and no connection point, and
//!   a tag only when a person gives it one (`-WD1` on a trunking). It is listed on the BOM
//!   with its quantity and unit, in its location and function.
//! - Its identity is its id: every field may be blank while the design is built, the description too. A
//!   missing description is a Checks row (`item-no-description`, on by default), never a refusal.
//! - Its tag is a name to find it by, not its identity: two items may have one tag, and numbering never changes it.
//! - A quantity ([`Qty`]) is kept in thousandths and written as a decimal text (`"3.6"`): more
//!   than 0, at most 9 999, at most three decimals, read only in the form it is written in. A count of pieces is whole; a length in metres
//!   need not be.
//! - Loose parts are kept in `Document.loose_parts` by [`crate::naming::id::LoosePartId`], made, changed
//!   and removed by `CreateLoosePart`, `ModifyLoosePart` and `DeleteLoosePart` (the whole part
//!   recorded), as drawing aids are.
//!
//! - [`Bom`] is what goes on the bill of materials: a loose part gives one
//!   [`BomLine`], a device its main part.
//!
//! This module excludes the BOM itself (ecad-electrical's outputs: grouping, locations, part lines
//! of a device, which are still properties), the commands that add and edit loose parts, and layout.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Device;
use crate::naming::id::{FunctionId, LocationId};
use crate::naming::tag::Tag;
use crate::objects::parts::{PartDescription, PartLine};

/// The largest quantity, in thousandths (9 999): keeps sums far from overflow.
pub const MAX_QTY_MILLI: u64 = 9_999_000;

crate::word_enum! {
    /// What a loose part is counted in: pieces or metres.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum ItemUnit {
        /// Pieces: a whole count.
        #[default]
        Each,
        /// Metres: a length, with up to three decimals.
        #[strum(serialize = "m")]
        Metres,
    }
}

/// A quantity in thousandths: a count of pieces, or metres. Written as a decimal text (`"3.6"`).
///
/// # Example
/// ```
/// use ecad_model::objects::loose_part::Qty;
/// let q = Qty::parse("3.6").unwrap();
/// assert_eq!(q, Qty(3600));
/// assert_eq!(serde_json::to_string(&q).unwrap(), r#""3.6""#);
/// assert!(serde_json::from_str::<Qty>(r#""0""#).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Qty(pub u64);

impl Qty {
    /// One piece.
    pub const ONE: Qty = Qty(1000);

    /// Whether it is a whole number.
    pub fn whole(self) -> bool {
        self.0.is_multiple_of(1000)
    }

    /// A quantity as written: plain digits with at most three decimals, more than 0 and at most
    /// 9 999 (no sign, no exponent, so never NaN or infinity). `None` for anything else.
    pub fn parse(text: &str) -> Option<Qty> {
        let t = text.trim();
        let (w, frac) = t.split_once('.').unwrap_or((t, ""));
        let digits_or_none = |t: &str| t.is_empty() || crate::naming::words::is_digits(t);
        if (w.is_empty() && frac.is_empty()) || w.len() > 6 || frac.len() > 3 || !digits_or_none(w) || !digits_or_none(frac) {
            return None;
        }
        let whole: u64 = if w.is_empty() { 0 } else { w.parse().ok()? };
        let thousandths: u64 = if frac.is_empty() { 0 } else { format!("{frac:0<3}").parse().ok()? };
        let q = whole.checked_mul(1000)?.checked_add(thousandths)?;
        (q > 0 && q <= MAX_QTY_MILLI).then_some(Qty(q))
    }
}

impl Default for Qty {
    fn default() -> Self {
        Qty::ONE
    }
}

impl schemars::JsonSchema for Qty {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Qty".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "pattern": "^[0-9]+(\\.[0-9]{1,3})?$"})
    }
}

impl fmt::Display for Qty {
    /// `4`, `5.6`, `0.75`: at most three decimals, trailing zeros trimmed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (w, r) = (self.0 / 1000, self.0 % 1000);
        if r == 0 {
            return write!(f, "{w}");
        }
        let frac = format!("{r:03}");
        write!(f, "{w}.{}", frac.trim_end_matches('0'))
    }
}

impl Serialize for Qty {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Qty {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        // Strict: only the form it is written in (`3.6`, never ` 3.6`, `3.60` or `03.6`).
        Qty::parse(&text).filter(|q| q.to_string() == text).ok_or_else(|| {
            let shown: String = text.chars().take(20).collect();
            serde::de::Error::custom(format!(
                "\"{shown}\" is not a quantity: write a number more than 0 and at most 9999, with at most three decimals"
            ))
        })
    }
}

/// The size of a pack, 1 to [`MAX_PACK`].
pub type Pack = std::num::NonZeroU32;

/// Most pieces in a pack.
pub const MAX_PACK: u32 = 10_000;

/// A part on the BOM that is no device (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::loose_part::{LoosePart, Qty};
/// use ecad_model::objects::parts::PartDescription;
/// let p = LoosePart::new(PartDescription::new("DIN rail").unwrap(), Qty(2000));
/// assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"part":{"description":"DIN rail","qty":"2","unit":"each"}}"#);
/// assert!(serde_json::from_str::<LoosePart>(r#"{"colour":"red"}"#).is_err());
/// assert!(serde_json::from_str::<LoosePart>(r#"{"description":"x"}"#).is_err(), "its description is its part's");
/// assert!(serde_json::from_str::<LoosePart>("{}").is_ok(), "a blank item is stored");
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoosePart {
    /// Its tag (`-WD1`), when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
    /// What it is and what is bought ([`crate::objects::parts::PartLine`]): its description (blank: a Checks row), manufacturer and part number, supplier and order
    /// code, quantity, unit and pack.
    #[serde(default, skip_serializing_if = "crate::objects::parts::PartLine::is_blank")]
    pub part: crate::objects::parts::PartLine,
    /// Where it goes (an entry of the project's location list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<LocationId>,
    /// What it is for (an entry of the project's function list).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<FunctionId>,
    /// Its values of a loose item's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub user: crate::objects::user::UserValues,
}

impl LoosePart {
    /// `qty` pieces of `description`, with no part, location or function.
    pub fn new(description: PartDescription, qty: Qty) -> LoosePart {
        LoosePart {
            tag: None,
            part: PartLine { description: Some(description), qty: Some(qty), unit: Some(ItemUnit::Each), ..PartLine::default() },
            location: None,
            function: None,
            user: Default::default(),
        }
    }

    /// What it is, in words, when given.
    pub fn description(&self) -> Option<&str> {
        self.part.description.as_ref().map(|d| d.as_str())
    }

    /// How many, for sums (one when blank).
    pub fn qty(&self) -> Qty {
        self.part.count()
    }

    /// What its quantity counts (pieces when blank).
    pub fn unit(&self) -> ItemUnit {
        self.part.counted_in()
    }

    /// Why it is not well formed, if it is not: its part's quantity, unit or pack
    /// ([`crate::objects::parts::PartLine::problem`]).
    pub fn problem(&self) -> Option<String> {
        let contacts = || (!self.part.contacts.is_empty()).then(|| crate::objects::parts::NO_CONTACTS.to_string());
        let behaviour = || self.part.behaviour.is_some().then(|| crate::objects::parts::NO_BEHAVIOUR.to_string());
        self.part.problem().or_else(contacts).or_else(behaviour)
    }
}

/// One line on the bill of materials: what the part is and how many.
#[derive(Debug, Clone, PartialEq)]
pub struct BomLine {
    /// What it is, in words.
    pub description: Option<String>,
    /// Its part number.
    pub manufacturer_part_no: Option<String>,
    /// Its manufacturer.
    pub manufacturer: Option<String>,
    /// The supplier's order number.
    pub supplier_part_no: Option<String>,
    /// Who it is ordered from.
    pub supplier: Option<String>,
    /// The sizes it is sold in.
    pub pack_size: crate::objects::bom::PackSizes,
    /// How many, in `unit`.
    pub qty: Qty,
    /// What `qty` counts.
    pub unit: ItemUnit,
    /// Where the BOM lists it, when that was chosen.
    pub on_bom: Option<crate::objects::parts::OnBom>,
    /// The length one piece is sold in, in metres.
    pub stock_length: Option<Qty>,
}

/// What an object puts on the bill of materials.
///
/// # Semantics
/// - A loose part gives one line: its description, part, quantity and unit.
/// - A device gives one line, always: its main part ([`crate::objects::parts::PartLine`]), or its description while
///   no part is chosen yet, or neither (a blank line the BOM names by its symbol); its accessories are lines of their
///   own (ecad-electrical's `bom::lines`).
///
/// # Example
/// ```
/// use ecad_model::objects::loose_part::{Bom, LoosePart, Qty};
/// let p = LoosePart::new(ecad_model::objects::parts::PartDescription::new("Cable ties").unwrap(), Qty(100_000));
/// let lines = p.bom_lines();
/// assert_eq!((lines.len(), lines[0].qty), (1, Qty(100_000)));
/// ```
pub trait Bom {
    /// Its lines, in order.
    fn bom_lines(&self) -> Vec<BomLine>;
}

fn text<const N: usize>(t: &Option<crate::naming::text::Text<N>>) -> Option<String> {
    t.as_ref().map(|t| t.as_str().to_string())
}

impl Bom for LoosePart {
    fn bom_lines(&self) -> Vec<BomLine> {
        let own = |v: Option<&str>| v.map(str::to_string);
        vec![BomLine {
            description: own(self.description()),
            manufacturer_part_no: own(self.part.manufacturer_part_no()),
            manufacturer: own(self.part.manufacturer()),
            supplier_part_no: own(self.part.supplier_part_no()),
            supplier: own(self.part.supplier()),
            pack_size: self.part.pack_size.clone(),
            qty: self.qty(),
            unit: self.unit(),
            on_bom: self.part.on_bom,
            stock_length: self.part.stock_length,
        }]
    }
}

impl Bom for Device {
    fn bom_lines(&self) -> Vec<BomLine> {
        // A device with no part and no description still has its row: what it lacks is a Check, and it is shown
        // by its symbol's name, which the model does not know.
        let own = |v: Option<&str>| v.map(str::to_string);
        let m = self.main.as_deref();
        vec![BomLine {
            description: m.and_then(|m| m.description.as_ref()).map(|t| t.as_str().to_string()).or_else(|| text(&self.description)),
            manufacturer_part_no: own(self.manufacturer_part_no()),
            manufacturer: own(self.manufacturer()),
            supplier_part_no: own(self.supplier_part_no()),
            supplier: own(self.supplier()),
            pack_size: m.map(|m| m.pack_size.clone()).unwrap_or_default(),
            qty: m.map_or(Qty::ONE, |m| m.count()),
            unit: m.map_or(ItemUnit::Each, |m| m.counted_in()),
            on_bom: m.and_then(|m| m.on_bom),
            stock_length: m.and_then(|m| m.stock_length),
        }]
    }
}
