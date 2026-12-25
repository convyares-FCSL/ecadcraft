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

/// `bom.column.cable_user`: the user field columns of the cable report and its CSV, the same way.
pub(crate) static CABLE_COLUMN_USER: Entry = entry("bom.column.cable_user", "User field columns of the cable report", USER_COLUMNS);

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

ecad_model::word_enum! {
    /// The level the BOM by location is rolled up to: every location its own rows, or the locations under one of that
    /// level listed as that one.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum RollUp {
        #[default]
        All,
        #[strum(serialize = "1")]
        One,
        #[strum(serialize = "2")]
        Two,
        #[strum(serialize = "3")]
        Three,
        #[strum(serialize = "4")]
        Four,
        #[strum(serialize = "5")]
        Five,
        #[strum(serialize = "6")]
        Six,
        #[strum(serialize = "7")]
        Seven,
        #[strum(serialize = "8")]
        Eight,
    }
}

impl RollUp {
    /// The level it stops at, from 1; `None`: every one.
    pub fn level(self) -> Option<usize> {
        <RollUp as ecad_model::Word>::ALL.iter().position(|r| *r == self).filter(|n| *n > 0)
    }

    /// The full designation a row at `location` is listed under.
    pub fn place(self, location: &str) -> &str {
        let Some(level) = self.level() else { return location };
        let levels = crate::locations::designations::levels(location);
        levels.get(level - 1).copied().unwrap_or(location)
    }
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
    columns_words(text, PageColumn::Description)
}

/// `bom.page.columns`: the ruled BOM page's columns, as words in order (`item, tag, description, manufacturer, manufacturer_part_no,
/// supplier, article, qty, order, unit` built in; `part_type`, `location` and `function` can be added).
pub(crate) static PAGE_COLUMNS: Entry =
    entry("bom.page.columns", "BOM page columns", Kind::Parsed { max_chars: 200, parse: |s| page_columns_words(s).is_some() });

/// `bom.lists.supplier`: Supplier and Supplier Part No columns on the fuse list page (off until the user adds them).
/// The two cable lists choose theirs among their columns ([`CABLES_COLUMNS`], [`CABLE_TYPES_COLUMNS`]).
pub(crate) static LISTS_SUPPLIER: Entry = entry("bom.lists.supplier", "Supplier columns on the fuse list", Kind::Flag);

/// Whether the fuse list page shows Supplier and Supplier Part No ([`LISTS_SUPPLIER`]).
pub fn lists_supplier(doc: &ecad_model::Document) -> bool {
    ecad_model::registry::resolve(doc, &LISTS_SUPPLIER, ecad_model::registry::Scope::project()).flag()
}

ecad_model::word_enum! {
    /// A column of the cable list page ([`CABLES_COLUMNS`]), named by its word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CableListColumn {
        Tag,
        /// Its cable type's name, else its type as typed.
        Type,
        /// Its own words, else its part line's.
        Description,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        /// The supplier's number for it.
        SupplierPartNo,
        Cores,
        Used,
        /// Its cores less the used ones; blank when its core count is unknown.
        Spare,
        /// Each end as its location and the devices there.
        From,
        To,
        /// Each end's location as its code and description.
        FromLocation,
        ToLocation,
        Length,
    }
}

impl CableListColumn {
    /// Its heading, in English (the key the translation system and a renamed field take it by).
    pub fn heading(self) -> &'static str {
        match self {
            CableListColumn::Tag => "Tag",
            CableListColumn::Type => FieldId::CableType.label(),
            CableListColumn::Description => FieldId::CableDescription.label(),
            CableListColumn::Manufacturer => FieldId::CableMaker.label(),
            CableListColumn::ManufacturerPartNo => FieldId::CableNumber.label(),
            CableListColumn::Supplier => FieldId::CableSupplier.label(),
            CableListColumn::SupplierPartNo => FieldId::CableOrderCode.label(),
            CableListColumn::Cores => "Cores",
            CableListColumn::Used => "Used",
            CableListColumn::Spare => "Spare",
            CableListColumn::From => "From",
            CableListColumn::To => "To",
            CableListColumn::FromLocation => "From location",
            CableListColumn::ToLocation => "To location",
            CableListColumn::Length => "Length (m)",
        }
    }

    /// The cable's field it shows, whose display name (Settings ▸ Checks) heads it when one is given.
    pub fn field(self) -> Option<FieldId> {
        match self {
            CableListColumn::Type => Some(FieldId::CableType),
            CableListColumn::Description => Some(FieldId::CableDescription),
            CableListColumn::Manufacturer => Some(FieldId::CableMaker),
            CableListColumn::ManufacturerPartNo => Some(FieldId::CableNumber),
            CableListColumn::Supplier => Some(FieldId::CableSupplier),
            CableListColumn::SupplierPartNo => Some(FieldId::CableOrderCode),
            CableListColumn::Cores => Some(FieldId::CableCores),
            CableListColumn::Length => Some(FieldId::CableLength),
            _ => None,
        }
    }

    /// Its width on A3 in millimetres; Description takes what is left.
    pub fn width(self) -> Option<f64> {
        match self {
            CableListColumn::Tag => Some(20.0),
            CableListColumn::Type => Some(35.0),
            CableListColumn::Description => None,
            CableListColumn::ManufacturerPartNo => Some(35.0),
            CableListColumn::Manufacturer | CableListColumn::Supplier | CableListColumn::SupplierPartNo => Some(30.0),
            CableListColumn::Cores | CableListColumn::Used => Some(12.0),
            CableListColumn::Spare => Some(14.0),
            CableListColumn::From | CableListColumn::To | CableListColumn::FromLocation | CableListColumn::ToLocation => Some(55.0),
            CableListColumn::Length => Some(18.0),
        }
    }

    /// Whether its text wraps onto more lines when it is wider than the column (a number never does).
    pub fn wraps(self) -> bool {
        !matches!(self, CableListColumn::Cores | CableListColumn::Used | CableListColumn::Spare | CableListColumn::Length)
    }
}

ecad_model::word_enum! {
    /// A column of the cable-type list page ([`CABLE_TYPES_COLUMNS`]), named by its word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CableTypeColumn {
        /// The cable type's name.
        Type,
        Description,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// The sum of its cables' lengths.
        UsedLength,
        /// How many cables have it.
        Cables,
    }
}

impl CableTypeColumn {
    /// Its heading, in English.
    pub fn heading(self) -> &'static str {
        match self {
            CableTypeColumn::Type => FieldId::CableType.label(),
            CableTypeColumn::Description => FieldId::TypeDescription.label(),
            CableTypeColumn::Manufacturer => FieldId::TypeMaker.label(),
            CableTypeColumn::ManufacturerPartNo => FieldId::TypeNumber.label(),
            CableTypeColumn::Supplier => FieldId::TypeSupplier.label(),
            CableTypeColumn::SupplierPartNo => FieldId::TypeOrderCode.label(),
            CableTypeColumn::UsedLength => "Used length (m)",
            CableTypeColumn::Cables => "Cables",
        }
    }

    /// The cable type's field it shows, whose display name (Settings ▸ Checks) heads it when one is given.
    pub fn field(self) -> Option<FieldId> {
        match self {
            CableTypeColumn::Description => Some(FieldId::TypeDescription),
            CableTypeColumn::Manufacturer => Some(FieldId::TypeMaker),
            CableTypeColumn::ManufacturerPartNo => Some(FieldId::TypeNumber),
            CableTypeColumn::Supplier => Some(FieldId::TypeSupplier),
            CableTypeColumn::SupplierPartNo => Some(FieldId::TypeOrderCode),
            _ => None,
        }
    }

    /// Its width on A3 in millimetres; Description takes what is left.
    pub fn width(self) -> Option<f64> {
        match self {
            CableTypeColumn::Type => Some(60.0),
            CableTypeColumn::Description => None,
            CableTypeColumn::Manufacturer | CableTypeColumn::Supplier => Some(40.0),
            CableTypeColumn::ManufacturerPartNo | CableTypeColumn::SupplierPartNo | CableTypeColumn::UsedLength => Some(45.0),
            CableTypeColumn::Cables => Some(25.0),
        }
    }

    /// Whether its text wraps onto more lines when it is wider than the column (a number never does).
    pub fn wraps(self) -> bool {
        !matches!(self, CableTypeColumn::Cables)
    }
}

/// A list page's column list as typed: words separated by commas, in order, each once, `required` among them;
/// `None` when it does not read. The BOM page's, the cable list's and the cable-type list's read alike.
///
/// # Example
/// ```
/// use ecad_electrical::defaults::bom::{CableTypeColumn as C, columns_words};
/// assert_eq!(columns_words("description, cables", C::Description), Some(vec![C::Description, C::Cables]));
/// assert_eq!(columns_words("type, cables", C::Description), None, "Description is one of them");
/// ```
pub fn columns_words<C: ecad_model::Word + Copy + PartialEq>(text: &str, required: C) -> Option<Vec<C>> {
    let mut out: Vec<C> = Vec::new();
    for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let c = C::parse(w)?;
        if out.contains(&c) {
            return None;
        }
        out.push(c);
    }
    out.contains(&required).then_some(out)
}

/// `bom.cables.columns`: the cable list page's columns, as words in order.
pub(crate) static CABLES_COLUMNS: Entry = entry(
    "bom.cables.columns",
    "Cable list columns",
    Kind::Parsed { max_chars: 300, parse: |s| columns_words(s, CableListColumn::Description).is_some() },
);

/// `bom.cable_types.columns`: the cable-type list page's columns, as words in order.
pub(crate) static CABLE_TYPES_COLUMNS: Entry = entry(
    "bom.cable_types.columns",
    "Cable type list columns",
    Kind::Parsed { max_chars: 200, parse: |s| columns_words(s, CableTypeColumn::Description).is_some() },
);

/// The project's cable list columns ([`CABLES_COLUMNS`]).
pub fn cable_list_columns(doc: &ecad_model::Document) -> Vec<CableListColumn> {
    let v = ecad_model::registry::resolve(doc, &CABLES_COLUMNS, ecad_model::registry::Scope::project());
    columns_words(&v.text(), CableListColumn::Description).unwrap_or_default()
}

/// The project's cable-type list columns ([`CABLE_TYPES_COLUMNS`]).
pub fn cable_type_columns(doc: &ecad_model::Document) -> Vec<CableTypeColumn> {
    let v = ecad_model::registry::resolve(doc, &CABLE_TYPES_COLUMNS, ecad_model::registry::Scope::project());
    columns_words(&v.text(), CableTypeColumn::Description).unwrap_or_default()
}

/// The BOM entries, in Standards order.
pub(crate) static ENTRIES: &[&Entry] = &[
    &COLUMN_ARTICLE,
    &COLUMN_DATASHEET,
    &COLUMN_LINK,
    &COLUMN_PART_TYPE,
    &COLUMN_RATING,
    &COLUMN_USER,
    &CABLE_COLUMN_USER,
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
    &CABLES_COLUMNS,
    &CABLE_TYPES_COLUMNS,
    &LISTS_SUPPLIER,
];
