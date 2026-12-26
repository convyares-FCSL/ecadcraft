//! The BOM defaults: append `pub static` entries
//! and list them in [`ENTRIES`].
//!
//! Read them through `bom::article_column`, `bom::rating_columns`, `bom::lines_nested` and `bom::item_unit_metres`, not
//! by key. A part line's quantity default (1) is the meaning of an absent `qty`, not a preference,
//! and is not an entry; the guards (99 lines, 999 sub-items, 10 000 items…) are constants in
//! `bom.rs`.

use ecad_model::objects::fields::FieldId;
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

/// `bom.column.supplier_part_no`: the Supplier Part No column of the BOM window, BOM page and CSV:
/// off until the user adds it.
pub(crate) static COLUMN_ARTICLE: Entry = entry("bom.column.supplier_part_no", "Supplier Part No column", Kind::Flag);

/// `bom.column.datasheet`: the Datasheet column of the BOM window, the BOM page as a list and the CSV: off until the user
/// adds it.
pub(crate) static COLUMN_DATASHEET: Entry = entry("bom.column.datasheet", "Datasheet column", Kind::Flag);

/// `bom.column.link`: the Link column of the same places: off until the user adds it.
pub(crate) static COLUMN_LINK: Entry = entry("bom.column.link", "Link column", Kind::Flag);

/// `bom.column.part_type`: the Part type column of the BOM window, the BOM page as a list and the CSV: off until the
/// user adds it (the ruled page has its own list, `bom.page.columns`).
pub(crate) static COLUMN_PART_TYPE: Entry = entry("bom.column.part_type", "Part type column", Kind::Flag);

/// `bom.column.rating`: the rating columns of the BOM window, BOM page and CSV, as rating field
/// words separated by commas (`current, power`), or `none` (built in).
pub(crate) static COLUMN_RATING: Entry =
    entry("bom.column.rating", "Rating columns", Kind::Parsed { max_chars: 200, parse: |s| crate::reports::bom::rating_column_words(s).is_some() });

/// `bom.column.user`: the user field columns of the BOM window, BOM page and CSV, as field words separated by commas
/// (`device.user_1`), or `none` (built in). A column takes the field of that name of every type of object.
pub(crate) static COLUMN_USER: Entry = entry("bom.column.user", "User field columns", USER_COLUMNS);

const USER_COLUMNS: Kind = Kind::Parsed { max_chars: 400, parse: |s| crate::reports::bom::user_column_words(s).is_some() };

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

/// `bom.roll_up`: the level of locations the BOM is rolled up to.
pub(crate) static ROLL_UP: Entry = entry("bom.roll_up", "Roll up to level", Kind::Choice(<RollUp as ecad_model::Word>::WORDS));

/// `bom.cables`: the cables listed.
pub(crate) static CABLES: Entry = entry("bom.cables", "Cables on the BOM", Kind::Choice(<CablesOnBom as ecad_model::Word>::WORDS));

/// `bom.wires`: whether the wire is listed.
pub(crate) static WIRES: Entry = entry("bom.wires", "Wires on the BOM", Kind::Choice(<WiresOnBom as ecad_model::Word>::WORDS));

ecad_model::word_enum! {
    /// How the generated BOM page draws: today's list, or a ruled table per group with the parts' columns.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum PageForm {
        #[default]
        List,
        Ruled,
    }
}

ecad_model::word_enum! {
    /// What the ruled BOM page groups its rows by: nothing (one table), location, function or device type.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum PageGroup {
        None,
        #[default]
        Location,
        Function,
        Type,
    }
}

ecad_model::word_enum! {
    /// How the ruled BOM page writes a row's tags: each one, or runs of three or more consolidated (`-X1…-X5`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum PageTags {
        #[default]
        Each,
        Runs,
    }
}

/// `bom.page.form`: the generated BOM page's form, `list` (built in) or `ruled`.
pub(crate) static PAGE_FORM: Entry = entry("bom.page.form", "BOM page form", Kind::Choice(<PageForm as ecad_model::Word>::WORDS));

/// `bom.page.group`: what the ruled BOM page groups by.
pub(crate) static PAGE_GROUP: Entry = entry("bom.page.group", "BOM page grouped by", Kind::Choice(<PageGroup as ecad_model::Word>::WORDS));

/// `bom.page.tags`: how the ruled BOM page writes a row's tags.
pub(crate) static PAGE_TAGS: Entry = entry("bom.page.tags", "BOM page tags", Kind::Choice(<PageTags as ecad_model::Word>::WORDS));

ecad_model::word_enum! {
    /// A column of the ruled BOM page ([`PAGE_COLUMNS`]), named by its word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PageColumn {
        /// The row's number on the page, which a BOM ref on a drawing points to.
        Item,
        /// The tags that use the part.
        Tag,
        /// The part's own words.
        Description,
        /// What the part is on its device: its main part, or what an accessory is.
        PartType,
        /// Its manufacturer.
        Manufacturer,
        /// The manufacturer's part number.
        ManufacturerPartNo,
        /// Who it is bought from.
        Supplier,
        /// The supplier part number, which the part is bought by.
        SupplierPartNo,
        Qty,
        /// What to buy.
        Order,
        /// `m`, `each`.
        Unit,
        Location,
        Function,
    }
}

/// The heading of what to buy, beside Qty (an English key).
pub const ORDER_QTY: &str = "Order qty";

impl PageColumn {
    /// Its heading, in English (the key the translation system and a renamed field take it by).
    pub fn heading(self) -> &'static str {
        match self {
            PageColumn::Item => "Item",
            PageColumn::Tag => "Tag",
            PageColumn::Description => "Description",
            PageColumn::PartType => ecad_model::objects::parts::PART_TYPE,
            PageColumn::Manufacturer => FieldId::PartMaker.label(),
            PageColumn::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            PageColumn::Supplier => FieldId::PartSupplier.label(),
            PageColumn::SupplierPartNo => FieldId::PartOrderCode.label(),
            PageColumn::Qty => FieldId::PartQuantity.label(),
            PageColumn::Order => ORDER_QTY,
            PageColumn::Unit => FieldId::PartUnit.label(),
            PageColumn::Location => "Location",
            PageColumn::Function => "Function",
        }
    }

    /// The part line's field it shows, whose display name (Settings ▸ Checks) heads it when one is given.
    pub fn field(self) -> Option<FieldId> {
        match self {
            PageColumn::Description => Some(FieldId::PartDescription),
            PageColumn::Qty => Some(FieldId::PartQuantity),
            PageColumn::Unit => Some(FieldId::PartUnit),
            PageColumn::Manufacturer => Some(FieldId::PartMaker),
            PageColumn::ManufacturerPartNo => Some(FieldId::ManufacturerPartNo),
            PageColumn::Supplier => Some(FieldId::PartSupplier),
            PageColumn::SupplierPartNo => Some(FieldId::PartOrderCode),
            _ => None,
        }
    }

    /// Its width on A3 in millimetres; Description takes what is left.
    pub fn width(self) -> Option<f64> {
        match self {
            PageColumn::Item => Some(12.0),
            PageColumn::Tag => Some(50.0),
            PageColumn::Description => None,
            PageColumn::PartType => Some(35.0),
            PageColumn::Manufacturer => Some(35.0),
            PageColumn::ManufacturerPartNo => Some(45.0),
            PageColumn::Supplier => Some(30.0),
            PageColumn::SupplierPartNo => Some(35.0),
            PageColumn::Qty => Some(15.0),
            PageColumn::Order => Some(48.0),
            PageColumn::Unit => Some(20.0),
            PageColumn::Location | PageColumn::Function => Some(22.0),
        }
    }
}

/// A ruled BOM page column list as typed: words separated by commas, in order, each once, Description among them;
/// `None` when it does not read.
///
/// # Example
/// ```
/// use ecad_electrical::defaults::bom::{PageColumn, page_columns_words};
/// assert_eq!(page_columns_words("tag, description, qty"), Some(vec![PageColumn::Tag, PageColumn::Description, PageColumn::Qty]));
/// assert_eq!(page_columns_words("tag, qty"), None, "Description is one of them");
/// assert_eq!(page_columns_words("tag, description, tag"), None, "each once");
/// ```
pub fn page_columns_words(text: &str) -> Option<Vec<PageColumn>> {
    let mut out: Vec<PageColumn> = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let c = <PageColumn as ecad_model::Word>::parse(w)?;
        if out.contains(&c) {
            return None;
        }
        out.push(c);
    }
    out.contains(&PageColumn::Description).then_some(out)
}

/// `bom.page.columns`: the ruled BOM page's columns, as words in order (`item, tag, description, manufacturer, manufacturer_part_no,
/// supplier, article, qty, order, unit` built in; `part_type`, `location` and `function` can be added).
pub(crate) static PAGE_COLUMNS: Entry =
    entry("bom.page.columns", "BOM page columns", Kind::Parsed { max_chars: 200, parse: |s| page_columns_words(s).is_some() });

/// The BOM entries, in Standards order.
pub(crate) static ENTRIES: &[&Entry] = &[
    &COLUMN_ARTICLE,
    &COLUMN_DATASHEET,
    &COLUMN_LINK,
    &COLUMN_PART_TYPE,
    &COLUMN_RATING,
    &COLUMN_USER,
    &LINES,
    &ITEM_UNIT,
    &SAW_CUT,
    &CABLES,
    &WIRES,
    &ROLL_UP,
    &PAGE_FORM,
    &PAGE_GROUP,
    &PAGE_TAGS,
    &PAGE_COLUMNS,
];
