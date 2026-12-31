//! The BOM defaults: append `pub static` entries
//! and list them in [`ENTRIES`].
//!
//! Read them through `bom::lines_nested` and `bom::item_unit_metres`, not
//! by key. A part line's quantity default (1) is the meaning of an absent `qty`, not a preference,
//! and is not an entry; the guards (99 lines, 999 sub-items, 10 000 items…) are constants in
//! `bom.rs`.

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

ecad_model::word_enum! {
    /// Whether part lines are listed flat or under their device.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BomLines {
        Flat,
        Nested,
    }
}

const GROUP: &str = "BOM";
/// Standard and project.
const SP: &[Level] = &[Level::Standard, Level::Project];

const fn entry(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// `bom.lines`: part lines merged with equal parts (`flat`) or listed under their device
/// (`nested`, By location only).
pub(crate) static LINES: Entry = entry("bom.lines", "Part lines", Kind::Choice(<BomLines as ecad_model::Word>::WORDS));

/// `bom.item.unit`: the unit of a new item when none is given.
pub(crate) static ITEM_UNIT: Entry =
    entry("bom.item.unit", "Unit of a new item", Kind::Choice(<ecad_model::objects::loose_part::ItemUnit as ecad_model::Word>::WORDS));

/// `bom.saw_cut`: what one saw cut takes from a piece of a part with a stock length; 0 (built in) counts none.
pub(crate) static SAW_CUT: Entry = entry("bom.saw_cut", "Lost at each saw cut", Kind::Length { min: 0.0, max: 20.0 });

ecad_model::word_enum! {
    /// Which cables the BOM lists, when neither the cable nor its type says.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum CablesOnBom {
        #[default]
        Premade,
        All,
        None,
    }
}

ecad_model::word_enum! {
    /// Whether the BOM lists the wire, when its type does not say.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum WiresOnBom {
        #[default]
        Out,
        In,
    }
}

pub use ecad_model::objects::report::RollUp;

/// The full designation a row at `location` is listed under when locations are rolled up to `level`.
pub fn place(level: RollUp, location: &str) -> &str {
    let Some(level) = level.level() else { return location };
    let levels = crate::locations::designations::levels(location);
    levels.get(level - 1).copied().unwrap_or(location)
}

/// `bom.cables`: the cables listed.
pub(crate) static CABLES: Entry = entry("bom.cables", "Cables on the BOM", Kind::Choice(<CablesOnBom as ecad_model::Word>::WORDS));

/// `bom.wires`: whether the wire is listed.
pub(crate) static WIRES: Entry = entry("bom.wires", "Wires on the BOM", Kind::Choice(<WiresOnBom as ecad_model::Word>::WORDS));

/// The heading of what to buy, beside Qty (an English key).
pub const ORDER_QTY: &str = "Order qty";

/// The BOM entries, in the order of the full list.
pub(crate) static ENTRIES: &[&Entry] = &[&LINES, &ITEM_UNIT, &SAW_CUT, &CABLES, &WIRES];
