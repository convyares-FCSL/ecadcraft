//! What a person decides on the bill of materials: how much of a row is ordered.
//!
//! # Semantics
//! - The BOM itself is worked out, never stored. Its Qty is what the design needs. The **Order qty** of a row is worked
//!   out too, in whole packs of one size. What a person decides about it is an [`OrderQty`]: the pack size it is ordered
//!   in, or an order of their own. It is kept in `Document.bom_orders` and written by the op `SetBomOrder`.
//! - A row is known by a [`BomRowId`]: what it buys ([`RowPart`]), which of the BOM's sections it is in ([`Section`]) and
//!   which group it is listed under ([`BomGroup`]), by ids where there are any, so a renamed location keeps its rows. A
//!   quantity typed for one location says nothing about the whole project: with the BOM grouped another way it is not
//!   shown, and it is there again when the grouping comes back.
//! - A size picked is no number: when the Qty changes the packs are counted again. An order typed ([`TypedOrder`]) stays,
//!   and `typed_for`, the row's Qty when it was typed, lets the BOM say that the design needs another Qty now.
//! - [`PackSizes`] is how a part is sold ([`crate::objects::parts::PartLine::packs`]); how many packs cover a row is worked
//!   out by ecad-electrical's `reports`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::id::{CableId, DeviceId, EnclosureId, FunctionId, LocationId, LoosePartId, PanelItemId};
use crate::naming::text::Text;
use crate::objects::devices::DeviceGroup;
use crate::objects::loose_part::{MAX_PACK, Pack, Qty};

/// The most characters a typed order has.
pub const MAX_ORDER: usize = 60;
/// Most pack sizes one part has.
pub const MAX_PACK_SIZES: usize = 12;
const MAX_KEY: usize = crate::objects::parts::MAX_PART_DESCRIPTION;

/// The pack sizes a part is sold in, each a whole number of what its quantity counts (pieces, or metres for a reel). A
/// size of 1 says it is sold singly too. None: not known.
///
/// # Example
/// ```
/// use ecad_model::objects::bom::PackSizes;
/// let sizes = PackSizes::parse("10, 1,5").unwrap();
/// assert_eq!(sizes.to_string(), "1, 5, 10");
/// assert_eq!(serde_json::to_string(&sizes).unwrap(), "[1,5,10]");
/// assert!(PackSizes::parse("0").is_none() && PackSizes::parse("ten").is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct PackSizes(BTreeSet<Pack>);

impl PackSizes {
    /// The sizes `text` lists, separated by commas (blank: none); `None` when one is no whole number from 1 to
    /// [`MAX_PACK`], or there are more than [`MAX_PACK_SIZES`].
    pub fn parse(text: &str) -> Option<PackSizes> {
        let size = |w: &str| crate::naming::words::uint_canonical(w, MAX_PACK).and_then(Pack::new);
        let list = text.split(',').map(str::trim).filter(|w| !w.is_empty()).map(size).collect::<Option<BTreeSet<_>>>()?;
        (list.len() <= MAX_PACK_SIZES).then_some(PackSizes(list))
    }

    /// One size.
    pub fn one(size: Pack) -> PackSizes {
        PackSizes(BTreeSet::from([size]))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The sizes, smallest first.
    pub fn sizes(&self) -> impl Iterator<Item = Pack> + '_ {
        self.0.iter().copied()
    }

    /// The sizes of `other` too.
    pub fn add(&mut self, other: &PackSizes) {
        self.0.extend(other.0.iter().copied());
    }

    /// Why it is not well formed, if it is not.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.0.len() > MAX_PACK_SIZES {
            return Some(format!("more than {MAX_PACK_SIZES} pack sizes"));
        }
        self.0.iter().find_map(|p| too_large(*p))
    }
}

/// Why a pack of `size` is not well formed, if it is not.
fn too_large(size: Pack) -> Option<String> {
    (size.get() > MAX_PACK).then(|| format!("a pack of {size} is more than {MAX_PACK}"))
}

impl fmt::Display for PackSizes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
    }
}

impl Serialize for PackSizes {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(&self.0)
    }
}

impl<'de> Deserialize<'de> for PackSizes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let list = Vec::<Pack>::deserialize(d)?;
        let sizes = PackSizes(list.iter().copied().collect());
        match sizes.problem() {
            Some(m) => Err(serde::de::Error::custom(m)),
            // Only the form it is written in: each size once, smallest first.
            None if !sizes.0.iter().eq(&list) => Err(serde::de::Error::custom("pack sizes are listed smallest first, each once")),
            None => Ok(sizes),
        }
    }
}

crate::word_enum! {
    /// The sections of the BOM, in the order it lists them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Section {
        /// Devices, terminals, enclosures and items.
        #[default]
        Parts,
        /// Cables, and wire by the metre.
        WiresAndCables,
        /// What is cut or used up.
        Consumables,
    }
}

/// The group a BOM row is listed under. The word says what the BOM is grouped by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BomGroup {
    /// The whole project's: the BOM is not grouped, or this row is under no group of it.
    Project,
    /// One location's (`None`: what has no location).
    Location(Option<LocationId>),
    /// One function's (`None`: what has no function).
    Function(Option<FunctionId>),
    /// One device type's (`None`: what is no device).
    DeviceType(Option<DeviceGroup>),
    /// One supplier's (`None`: what has no supplier).
    Supplier(Option<RowText>),
}

/// What a row's quantity counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowCounts {
    Pieces,
    Metres,
    /// Pieces of one stock length, in metres.
    Lengths(Qty),
}

/// A word of a row's identity: as the BOM compares it, in lower case.
pub type RowText = Text<MAX_KEY>;

/// What a BOM row buys.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum RowPart {
    /// A part by its number: of its manufacturer, or with none given, by its description too.
    Number {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        manufacturer: Option<RowText>,
        manufacturer_part_no: RowText,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<RowText>,
        counts: RowCounts,
    },
    /// Wire: its part in one size and colour.
    Wire {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        manufacturer: Option<RowText>,
        manufacturer_part_no: RowText,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<RowText>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        colour: Option<RowText>,
    },
    /// What a panel layout or a cable's end draws, with no part number yet: by what it is.
    Drawn {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        manufacturer: Option<RowText>,
        description: RowText,
        counts: RowCounts,
    },
    /// A part of one thing, with no part number yet: by the thing, and the part's words when it has any.
    Of {
        owner: RowOwner,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<RowText>,
    },
}

impl RowPart {
    /// What it buys, in words: its part number, else its description.
    pub fn words(&self) -> String {
        match self {
            RowPart::Number { manufacturer_part_no, .. } | RowPart::Wire { manufacturer_part_no, .. } => manufacturer_part_no.to_string(),
            RowPart::Drawn { description, .. } => description.to_string(),
            RowPart::Of { description, .. } => description.as_ref().map_or_else(|| "a part with no number".into(), ToString::to_string),
        }
    }

    /// Whether its quantity is a length in metres.
    pub fn metres(&self) -> bool {
        match self {
            RowPart::Number { counts, .. } | RowPart::Drawn { counts, .. } => *counts == RowCounts::Metres,
            RowPart::Wire { .. } => true,
            RowPart::Of { .. } => false,
        }
    }
}

/// The thing a row with no part number belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowOwner {
    Device(DeviceId),
    Item(LoosePartId),
    Enclosure(EnclosureId),
    PanelItem(PanelItemId),
    Cable(CableId),
}

/// Which row of the BOM (see the module docs).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomRowId {
    pub section: Section,
    pub group: BomGroup,
    pub part: RowPart,
}

/// A quantity a BOM row adds up to, in thousandths, written as [`Qty`] is but with no upper limit. Never 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Total(u64);

impl Total {
    /// `thousandths`, or `None` for 0.
    pub fn new(thousandths: u64) -> Option<Total> {
        (thousandths > 0).then_some(Total(thousandths))
    }

    pub fn thousandths(self) -> u64 {
        self.0
    }

    /// As written: digits with at most three decimals.
    pub fn parse(text: &str) -> Option<Total> {
        let (w, frac) = text.split_once('.').unwrap_or((text, "0"));
        if w.len() > 15 || frac.len() > 3 || !crate::naming::words::is_digits(w) || !crate::naming::words::is_digits(frac) {
            return None;
        }
        Total::new(w.parse::<u64>().ok()?.checked_mul(1000)?.checked_add(format!("{frac:0<3}").parse().ok()?)?)
    }
}

impl fmt::Display for Total {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Qty(self.0).fmt(f)
    }
}

impl Serialize for Total {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Total {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Total::parse(&text).filter(|t| t.to_string() == text).ok_or_else(|| serde::de::Error::custom("not a total: digits, at most three decimals"))
    }
}

/// How much a person orders, in their own words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderAmount {
    /// So many of what the row counts.
    Qty(Total),
    /// In words: `1 x 25 m reel`.
    Words(Text<MAX_ORDER>),
}

impl OrderAmount {
    /// An amount as typed on a row that counts pieces, or `metres`: a quantity (`12`, `12 each`, `30 m`), else words.
    /// `None` when it is blank, too long, or 0.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::bom::OrderAmount;
    /// assert_eq!(OrderAmount::parse("12 each", false), OrderAmount::parse("12", false));
    /// assert_eq!(OrderAmount::parse("30", true).unwrap().text(true), "30 m");
    /// assert!(matches!(OrderAmount::parse("1 x 25 m reel", true), Some(OrderAmount::Words(_))));
    /// assert_eq!((OrderAmount::parse(" ", false), OrderAmount::parse("0", false)), (None, None));
    /// ```
    pub fn parse(text: &str, metres: bool) -> Option<OrderAmount> {
        let t = text.trim();
        let number = if metres { t.strip_suffix('m').unwrap_or(t) } else { t.strip_suffix("each").unwrap_or(t) }.trim_end();
        // A number that is no quantity (0, `1.2345`) is refused, not kept as words.
        if crate::naming::words::is_digits(&number.replace('.', "")) {
            return Total::parse(number).map(OrderAmount::Qty);
        }
        Text::new(t).ok().map(OrderAmount::Words)
    }

    /// As the BOM shows it, for a row that counts pieces, or `metres`.
    pub fn text(&self, metres: bool) -> String {
        match self {
            OrderAmount::Qty(q) if metres => format!("{q} m"),
            OrderAmount::Qty(q) => q.to_string(),
            OrderAmount::Words(t) => t.to_string(),
        }
    }
}

/// An order a person typed: it stays as typed while the design changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypedOrder {
    pub amount: OrderAmount,
    /// The row's Qty when it was typed; `None` when it had none (a length not known).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed_for: Option<Total>,
}

/// What a person decided about the Order qty of a BOM row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderQty {
    /// Whole packs of this size, as many as cover the row's Qty; 1: singly.
    PacksOf(Pack),
    /// Their own order.
    Typed(TypedOrder),
}

impl OrderQty {
    /// The order typed, when it is one.
    pub fn typed(&self) -> Option<&TypedOrder> {
        match self {
            OrderQty::PacksOf(_) => None,
            OrderQty::Typed(t) => Some(t),
        }
    }

    /// The choice in words, for a row that counts pieces, or `metres`: `packs of 5`, or the order typed.
    pub fn text(&self, metres: bool) -> String {
        match self {
            OrderQty::PacksOf(size) => format!("packs of {size}"),
            OrderQty::Typed(t) => t.amount.text(metres),
        }
    }

    /// Why it is not well formed, if it is not.
    pub(crate) fn problem(&self) -> Option<String> {
        match self {
            OrderQty::PacksOf(size) => too_large(*size),
            OrderQty::Typed(_) => None,
        }
    }
}

/// The orders decided on the BOM, by row.
pub type BomOrders = BTreeMap<BomRowId, OrderQty>;

/// [`BomOrders`] as a list of `{row, order}`.
pub mod as_list {
    use super::{BomOrders, BomRowId, OrderQty};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize)]
    struct RowRef<'a> {
        row: &'a BomRowId,
        order: &'a OrderQty,
    }

    #[derive(Deserialize)]
    struct Row {
        row: BomRowId,
        order: OrderQty,
    }

    /// # Errors
    /// The serializer's own.
    pub fn serialize<S: Serializer>(v: &BomOrders, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|(row, order)| RowRef { row, order }))
    }

    /// # Errors
    /// A row that does not read, one that is not well formed, or one row listed twice.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BomOrders, D::Error> {
        let mut out = BomOrders::new();
        for r in Vec::<Row>::deserialize(d)? {
            if let Some(m) = r.order.problem() {
                return Err(D::Error::custom(m));
            }
            if out.insert(r.row, r.order).is_some() {
                return Err(D::Error::custom("one BOM row has two orders"));
            }
        }
        Ok(out)
    }
}
