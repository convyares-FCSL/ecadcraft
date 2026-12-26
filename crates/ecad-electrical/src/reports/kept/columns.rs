//! The columns of the wire, cable and BOM reports, one type per report. Each column says its header (the
//! table, the CSV and the app read it), its key in the agent's JSON rows (its word) and its cell of a
//! row, so a table's headers, cells and keys all come from one list of columns ([`crate::reports::Table::of_columns`],
//! [`crate::reports::rows`]). A report that shows only some columns (the cable report's optional ones,
//! the BOM's settings, a sheet of a paged report) picks them from that list.

use std::borrow::Cow;

use ecad_model::Word;
use ecad_model::objects::fields::FieldId;

use super::ReportModels;
use crate::checks::Sentence;
use crate::reports::{BomRow, BomView, CableRow, Cell, EndCell, Group, ReportColumn, WireRow, cuts, ends_text};

ecad_model::word_enum! {
    /// A column of the wire report, by what it shows. Its word is its key in the agent's rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WireColumn {
        WireNumber,
        From,
        FromLocation,
        To,
        ToLocation,
        CrossSection,
        Colour,
        Potential,
        WireType,
        Cable,
        Page,
    }
}

impl WireColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            WireColumn::WireNumber => "Wire number",
            WireColumn::From => "From",
            WireColumn::FromLocation => "From location",
            WireColumn::To => "To",
            WireColumn::ToLocation => "To location",
            WireColumn::CrossSection => FieldId::WireSize.label(),
            WireColumn::Colour => "Colour",
            WireColumn::Potential => "Potential",
            WireColumn::WireType => FieldId::WireType.label(),
            WireColumn::Cable => "Cable",
            WireColumn::Page => "Page",
        }
    }

    /// The cell of wire row `r`.
    pub(crate) fn cell(self, m: &ReportModels, r: &WireRow) -> Cell {
        let style = m.style;
        let end_loc = |e: &EndCell| match (&e.device, &e.location) {
            (Some(_), None) => Cell::unknown(format!("{} has no location.", e.text(style).unwrap_or_default())),
            (_, Some(l)) => Cell::ok(l.clone()),
            (None, None) => Cell::default(),
        };
        // A busbar run is not a wire to cut: no number, size or colour is asked of it.
        if r.busbar.is_some() && matches!(self, WireColumn::WireNumber | WireColumn::CrossSection | WireColumn::Colour | WireColumn::WireType) {
            return Cell::default();
        }
        match self {
            // A core the project does not number has none to miss.
            WireColumn::WireNumber if r.wire_number.is_none() && !r.takes_number => Cell::default(),
            WireColumn::WireNumber => Cell::opt(&r.wire_number, || "The wire has no number.".into()),
            WireColumn::From => Cell::opt(&r.from.text(style), || "Loose end.".into()),
            WireColumn::FromLocation => end_loc(&r.from),
            WireColumn::To => Cell::opt(&r.to.text(style), || "Loose end.".into()),
            WireColumn::ToLocation => end_loc(&r.to),
            // The wire's own value or its wire type's.
            WireColumn::CrossSection => Cell::opt(&r.cross_section, || "No cross-section, and its wire type gives none.".into()),
            WireColumn::Colour => match &r.colour {
                Some(c) => Cell::said(crate::language::colour(&ecad_model::connectivity::wiring::colour_text(m.colour_style, c))),
                None => Cell::unknown("No colour, and its wire type gives none.".into()),
            },
            WireColumn::Potential => Cell::ok(r.potential.clone().unwrap_or_default()),
            WireColumn::WireType => r.wire_type.as_ref().map(|(id, name)| Cell::said(crate::language::wire_type(id, name))).unwrap_or_default(),
            WireColumn::Cable => Cell::ok(r.cable.clone()),
            WireColumn::Page => Cell::opt(&r.page.as_ref().map(|p| p.text(style)), || "The wire has no route.".into()),
        }
    }
}

impl ReportColumn for WireColumn {
    fn header(self) -> &'static str {
        WireColumn::header(self)
    }
    fn field(self) -> Option<FieldId> {
        match self {
            WireColumn::WireNumber => Some(FieldId::WireNumber),
            WireColumn::CrossSection => Some(FieldId::WireSize),
            WireColumn::Colour => Some(FieldId::WireColours),
            WireColumn::Potential => Some(FieldId::WirePotential),
            WireColumn::WireType => Some(FieldId::WireType),
            _ => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn unit(self) -> Option<&'static str> {
        (self == WireColumn::CrossSection).then_some("mm\u{b2}")
    }
}

ecad_model::word_enum! {
    /// A column of the cable report, by what it shows: the nine every report has (`Tag` to `To`), then the
    /// optional ones, shown when a listed cable has something for them ([`ReportModels::cable_columns`]).
    /// Its word is its key in the agent's rows; `used_text` and `spare_text` are the cells as text, beside
    /// the counts `used` and `spare` each row gives.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CableColumn {
        Tag,
        Type,
        Cores,
        FromLocation,
        ToLocation,
        #[strum(serialize = "used_text")]
        Used,
        #[strum(serialize = "spare_text")]
        Spare,
        From,
        To,
        Manufacturer,
        Length,
        Glands,
        Shield,
        PlannedFrom,
        PlannedTo,
        Drawn,
        #[strum(serialize = "cable.user_1")]
        User1,
        #[strum(serialize = "cable.user_2")]
        User2,
        #[strum(serialize = "cable.user_3")]
        User3,
        #[strum(serialize = "cable.user_4")]
        User4,
        #[strum(serialize = "cable.user_5")]
        User5,
    }
}

impl CableColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            CableColumn::Tag => "Tag",
            CableColumn::Type => FieldId::CableType.label(),
            CableColumn::Cores => "Cores",
            CableColumn::FromLocation => "From location",
            CableColumn::ToLocation => "To location",
            CableColumn::Used => "Used",
            CableColumn::Spare => "Spare",
            CableColumn::From => "From",
            CableColumn::To => "To",
            CableColumn::Manufacturer => FieldId::CableMaker.label(),
            CableColumn::Length => "Length",
            CableColumn::Glands => "Glands",
            CableColumn::Shield => "Shield",
            CableColumn::PlannedFrom => "Planned from",
            CableColumn::PlannedTo => "Planned to",
            CableColumn::Drawn => "Drawn",
            // Shown only with a name of its own, which heads it.
            CableColumn::User1 | CableColumn::User2 | CableColumn::User3 | CableColumn::User4 | CableColumn::User5 => {
                self.user_field().map_or("", FieldId::word)
            }
        }
    }

    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        match self {
            CableColumn::User1 => Some(FieldId::CableUser1),
            CableColumn::User2 => Some(FieldId::CableUser2),
            CableColumn::User3 => Some(FieldId::CableUser3),
            CableColumn::User4 => Some(FieldId::CableUser4),
            CableColumn::User5 => Some(FieldId::CableUser5),
            _ => None,
        }
    }

    /// Whether the report shows this column for `rows`: every report has the nine fixed ones; an optional
    /// one when any of `rows` has something to show in it.
    pub(crate) fn shown(self, rows: &[&CableRow]) -> bool {
        match self {
            CableColumn::Tag
            | CableColumn::Type
            | CableColumn::Cores
            | CableColumn::FromLocation
            | CableColumn::ToLocation
            | CableColumn::Used
            | CableColumn::Spare
            | CableColumn::From
            | CableColumn::To
            | CableColumn::User1
            | CableColumn::User2
            | CableColumn::User3
            | CableColumn::User4
            | CableColumn::User5 => true,
            CableColumn::Manufacturer => rows.iter().any(|r| r.manufacturer.is_some()),
            CableColumn::Length => rows.iter().any(|r| r.length.is_some()),
            CableColumn::Glands => rows.iter().any(|r| r.glands.iter().any(Option::is_some)),
            CableColumn::Shield => rows.iter().any(|r| r.shield.is_some()),
            CableColumn::PlannedFrom | CableColumn::PlannedTo => rows.iter().any(|r| r.planned.iter().any(Option::is_some)),
            CableColumn::Drawn => rows.iter().any(|r| !r.drawn),
        }
    }

    /// The cell of cable row `r`. A planned end reads `(planned)`.
    pub(crate) fn cell(self, r: &CableRow) -> Cell {
        let loc = |v: &Option<String>| match v {
            Some(l) => Cell::ok(l.clone()),
            None => Cell::unknown(r.location_reason.clone().unwrap_or_default()),
        };
        let dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "\u{2014}".into());
        let planned = |i: usize| {
            r.planned[i].as_ref().map(|p| Cell::said(Sentence::new("{location} (planned)").with("location", p.as_str()))).unwrap_or_default()
        };
        match self {
            CableColumn::Tag => Cell::opt(&r.tag, || "The cable has no tag.".into()),
            CableColumn::Type => Cell::opt(&r.kind, || "The cable has no type.".into()),
            CableColumn::Cores => Cell::ok(r.core_total().to_string()),
            CableColumn::FromLocation => loc(&r.from_location),
            CableColumn::ToLocation => loc(&r.to_location),
            CableColumn::Used => Cell::ok(r.count.used().to_string()),
            CableColumn::Spare if r.custom => Cell::ok(r.count.spare_text().unwrap_or_default()),
            CableColumn::Spare => Cell::opt(&r.count.spare_text(), || "Set the cable's cores or type (7G1.5) to count spares.".into()),
            CableColumn::From => Cell::ok(ends_text(&r.from_location, &r.from_devices)),
            CableColumn::To => Cell::ok(ends_text(&r.to_location, &r.to_devices)),
            CableColumn::Manufacturer => Cell::ok(r.manufacturer.clone().unwrap_or_default()),
            CableColumn::Length => Cell::ok(r.length.clone().unwrap_or_default()),
            CableColumn::Glands => Cell::ok(format!("{}, {}", dash(&r.glands[0]), dash(&r.glands[1]))),
            CableColumn::Shield => Cell::ok(r.shield.clone().unwrap_or_default()),
            CableColumn::PlannedFrom => planned(0),
            CableColumn::PlannedTo => planned(1),
            CableColumn::Drawn => Cell::word(if r.drawn { "yes" } else { "no" }),
            CableColumn::User1 | CableColumn::User2 | CableColumn::User3 | CableColumn::User4 | CableColumn::User5 => {
                Cell::ok(self.user_field().and_then(FieldId::user_no).map(|n| crate::user_fields::text(&r.user, n)).unwrap_or_default())
            }
        }
    }
}

impl ReportColumn for CableColumn {
    fn header(self) -> &'static str {
        CableColumn::header(self)
    }
    fn field(self) -> Option<FieldId> {
        match self {
            CableColumn::Type => Some(FieldId::CableType),
            CableColumn::Cores => Some(FieldId::CableCores),
            CableColumn::Manufacturer => Some(FieldId::CableMaker),
            CableColumn::Length => Some(FieldId::CableLength),
            CableColumn::Shield => Some(FieldId::CableShield),
            _ => self.user_field(),
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn number(self) -> bool {
        self == CableColumn::Cores
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            CableColumn::Cores => Some(""),
            CableColumn::Length => Some("m"),
            _ => None,
        }
    }
}

ecad_model::word_enum! {
    /// A column of a cable's core table.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CoreColumn {
        Core,
        WireNumber,
        From,
        To,
        State,
    }
}

impl CoreColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            CoreColumn::Core => "Core",
            CoreColumn::WireNumber => "Wire number",
            CoreColumn::From => "From",
            CoreColumn::To => "To",
            CoreColumn::State => "State",
        }
    }

    /// The headers of every column, in order.
    pub fn headers() -> Vec<&'static str> {
        Self::ALL.iter().map(|c| c.header()).collect()
    }
}

ecad_model::word_enum! {
    /// A BOM column other than a rating, by what it shows, in the order the BOM shows them. Its word is its
    /// key in the agent's rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BomField {
        /// The Item number of the row, or rows, that list it on the BOM page ([`ReportModels::bom_table_numbered`]).
        Item,
        /// By location: the row's location.
        Location,
        /// By part: the locations the part is in, with how many in each.
        Locations,
        /// The CSV: the functions of the devices the row counts.
        Function,
        Qty,
        /// What to buy: typed on the row, else worked out.
        #[strum(serialize = "order")]
        OrderQty,
        /// `m` or `each` (the CSV, where `Qty` is a plain number).
        Unit,
        /// The CSV: the sizes the part is sold in.
        #[strum(serialize = "pack_size")]
        PackSize,
        Tags,
        /// The CSV of the nested layout: `0` a main part, `1`… a part line, blank for an item.
        Line,
        Description,
        /// What the part is on its device: its main part, or what an accessory is.
        PartType,
        Manufacturer,
        ManufacturerPartNo,
        /// Who the part is ordered from (shown with its number for the part).
        Supplier,
        SupplierPartNo,
        /// The web address of the part's datasheet.
        Datasheet,
        /// The web address of the company's own place for the part.
        Link,
        /// `yes` for a row of the Consumables, so a buyer can filter for them.
        Consumable,
        /// The CSV: the length one piece is sold in, in metres.
        StockLength,
        /// The CSV: the cuts to make from the pieces, longest first.
        CutLengths,
    }
}

impl BomField {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            BomField::Item => "Item",
            BomField::Location => "Location",
            BomField::Locations => "Locations",
            BomField::Function => FieldId::DeviceFunction.label(),
            BomField::Qty => FieldId::PartQuantity.label(),
            BomField::OrderQty => crate::defaults::bom::ORDER_QTY,
            BomField::Unit => FieldId::PartUnit.label(),
            BomField::PackSize => FieldId::PartPack.label(),
            BomField::Tags => "Tags",
            BomField::Line => "Line",
            BomField::Description => FieldId::PartDescription.label(),
            BomField::PartType => ecad_model::objects::parts::PART_TYPE,
            BomField::Manufacturer => FieldId::PartMaker.label(),
            BomField::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            BomField::SupplierPartNo => FieldId::PartOrderCode.label(),
            BomField::Supplier => FieldId::PartSupplier.label(),
            BomField::Datasheet => ecad_model::objects::parts::DATASHEET,
            BomField::Link => ecad_model::objects::parts::LINK,
            BomField::Consumable => ecad_model::objects::parts::CONSUMABLE,
            BomField::StockLength => ecad_model::objects::parts::STOCK_LENGTH,
            BomField::CutLengths => "Cut lengths",
        }
    }

    /// Whether a BOM grouped by `group` in `view` shows this column; `csv`: the CSV form, whose `Qty` is a
    /// plain number beside a `Unit` and a `Pack size`, with the `Function` and a `Line` in the nested layout.
    fn shown(self, group: Group, view: &BomView, csv: bool) -> bool {
        match self {
            BomField::Location => group == Group::Location,
            BomField::Locations => group == Group::Part,
            BomField::Unit | BomField::PackSize | BomField::Function | BomField::StockLength => csv,
            BomField::OrderQty => !(view.nested && group == Group::Location),
            BomField::Line => csv && view.nested && group == Group::Location,
            BomField::SupplierPartNo | BomField::Supplier => view.article,
            BomField::Datasheet => view.datasheet,
            BomField::Link => view.link,
            BomField::PartType => view.part_type,
            BomField::Item
            | BomField::Qty
            | BomField::Tags
            | BomField::Description
            | BomField::Manufacturer
            | BomField::ManufacturerPartNo
            | BomField::Consumable
            | BomField::CutLengths => true,
        }
    }
}

/// A column of the BOM: a [`BomField`], a rating column (a rating field word, `current`), or a user field's, which
/// every type of object with a field of that name fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BomColumn {
    Field(BomField),
    Rating(&'static str),
    User(FieldId),
}

impl BomColumn {
    /// The columns of a BOM grouped by `group` in `view` (`csv`: the CSV form), in order: the fields it shows,
    /// then its rating columns, then its user fields.
    pub fn columns(group: Group, view: &BomView, csv: bool) -> Vec<BomColumn> {
        let fields = BomField::ALL.iter().copied().filter(|f| f.shown(group, view, csv)).map(BomColumn::Field);
        fields.chain(view.ratings.iter().map(|w| BomColumn::Rating(w))).chain(view.user.iter().map(|f| BomColumn::User(*f))).collect()
    }

    /// The cell of BOM row `r` of `m`; `who` names the row in a `?`'s hover; `csv` the CSV form.
    pub(crate) fn cell(self, m: &ReportModels, r: &BomRow, who: &str, csv: bool) -> Cell {
        match self {
            BomColumn::Field(BomField::Item) => Cell::ok(super::rows::runs(&r.items)),
            BomColumn::Field(BomField::Function) => Cell::ok(m.functions_of(r)),
            BomColumn::Field(BomField::PackSize) => Cell::ok(r.pack_size.to_string()),
            // The whole project's: no location is missing.
            BomColumn::Field(BomField::Location | BomField::Locations) if r.nowhere() => Cell::ok(r.location.clone().unwrap_or_default()),
            BomColumn::Field(BomField::Location | BomField::Locations) => Cell::opt(&r.location, || format!("{who} has no location.")),
            BomColumn::Field(BomField::Qty) => {
                let qty = if r.no_qty() {
                    String::new()
                } else if csv {
                    r.qty.to_string()
                } else {
                    r.qty_text()
                };
                if r.overflow { Cell { flag: Some("The quantity is too large to add up.".into()), ..Cell::ok(qty) } } else { Cell::ok(qty) }
            }
            BomColumn::Field(BomField::OrderQty) => {
                let changed = r.order_changed().map(|_| "The Qty is not the one this Order qty was typed for.".to_string());
                Cell { flag: changed, ..Cell::said(r.order_printed()) }
            }
            BomColumn::Field(BomField::Unit) => Cell::said(r.unit_said()),
            BomColumn::Field(BomField::Tags) => Cell::ok(r.tags.join(", ")),
            BomColumn::Field(BomField::Line) => Cell::ok(match (r.line, r.item) {
                (Some(n), _) => n.to_string(),
                (None, true) => String::new(),
                (None, false) => "0".into(),
            }),
            BomColumn::Field(BomField::Description) => Cell::said(if csv { r.description_words() } else { r.description_shown() }),
            BomColumn::Field(BomField::PartType) => Cell::said(r.part_type_said()),
            BomColumn::Field(BomField::Manufacturer) => Cell::opt(&r.manufacturer, || format!("{who} has no {}.", FieldId::PartMaker.label())),
            BomColumn::Field(BomField::ManufacturerPartNo) => {
                Cell::opt(&r.manufacturer_part_no, || format!("{who} has no {}.", FieldId::ManufacturerPartNo.label()))
            }
            BomColumn::Field(BomField::SupplierPartNo) => Cell::agreed(r.article.as_ref()),
            BomColumn::Field(BomField::Supplier) => Cell::agreed(r.supplier.as_ref()),
            BomColumn::Field(BomField::Datasheet) => Cell::agreed(r.datasheet.as_ref()),
            BomColumn::Field(BomField::Link) => Cell::agreed(r.link.as_ref()),
            BomColumn::Field(BomField::Consumable) => Cell::word(if r.consumable() { "yes" } else { "" }),
            BomColumn::Field(BomField::StockLength) => Cell::ok(r.stock.as_ref().map(|s| s.length.to_string()).unwrap_or_default()),
            BomColumn::Field(BomField::CutLengths) => Cell::ok(r.stock.as_ref().map(cuts::Stock::lengths_text).unwrap_or_default()),
            BomColumn::Rating(w) => Cell::agreed(r.ratings.iter().find(|(x, _)| *x == w).map(|(_, v)| v)),
            BomColumn::User(f) => Cell::ok(m.user_of(r, f)),
        }
    }
}

impl ReportColumn for BomColumn {
    fn header(self) -> &'static str {
        match self {
            BomColumn::Field(f) => f.header(),
            BomColumn::Rating(w) => crate::reports::bom::rating_column_label(w),
            // Its name heads it: a field with none is no column.
            BomColumn::User(f) => f.word(),
        }
    }
    /// The BOM's part columns are headed by the part line's fields (a loose item's and a cable's lines
    /// sit under the same headings).
    fn field(self) -> Option<FieldId> {
        match self {
            BomColumn::Field(BomField::Description) => Some(FieldId::PartDescription),
            BomColumn::Field(BomField::Qty) => Some(FieldId::PartQuantity),
            BomColumn::Field(BomField::Unit) => Some(FieldId::PartUnit),
            BomColumn::Field(BomField::PackSize) => Some(FieldId::PartPack),
            BomColumn::Field(BomField::Function) => Some(FieldId::DeviceFunction),
            BomColumn::Field(BomField::Manufacturer) => Some(FieldId::PartMaker),
            BomColumn::Field(BomField::ManufacturerPartNo) => Some(FieldId::ManufacturerPartNo),
            BomColumn::Field(BomField::Supplier) => Some(FieldId::PartSupplier),
            BomColumn::Field(BomField::SupplierPartNo) => Some(FieldId::PartOrderCode),
            BomColumn::User(f) => Some(f),
            _ => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        match self {
            BomColumn::Field(f) => Cow::Borrowed(f.word()),
            BomColumn::Rating(w) => Cow::Owned(format!("{}{w}", ecad_model::objects::devices::RATING_OF_PREFIX)),
            BomColumn::User(f) => Cow::Borrowed(f.word()),
        }
    }
    fn number(self) -> bool {
        matches!(self, BomColumn::Field(BomField::Qty | BomField::StockLength))
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            BomColumn::Field(BomField::Item | BomField::Line | BomField::Qty | BomField::OrderQty | BomField::PackSize) => Some(""),
            BomColumn::Field(BomField::StockLength) => Some("m"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports::{CellValue, Table, rows};

    /// A row with no ids of its own.
    #[derive(Clone)]
    struct NoIds;

    /// The ids each report's rows carry (`WireRowIds`, `CableRowIds`, `BomRowIds`), which no cell
    /// key may hide; `flags` is in every row.
    const WIRE_IDS: &[&str] = &["wire", "flags"];
    const CABLE_IDS: &[&str] = &["cable", "used", "spare", "over", "from_devices", "to_devices", "slashes", "flags"];
    const BOM_IDS: &[&str] = &["row", "devices", "entries", "accessory", "strip", "kit", "flags"];

    /// Every list of columns a report can show: each column has one header and one key, no two alike, and no
    /// key hides a row id.
    fn distinct<C: ReportColumn>(what: &str, columns: &[C], ids: &[&str]) {
        let headers: Vec<_> = columns.iter().map(|c| c.header()).collect();
        let keys: Vec<_> = columns.iter().map(|c| c.key()).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[..i].contains(k), "{what}: key {k} twice");
            assert!(!ids.contains(&k.as_ref()), "{what}: key {k} hides a row id");
            assert!(!headers[..i].contains(&headers[i]), "{what}: header {} twice", headers[i]);
        }
    }

    #[test]
    fn every_report_column_has_its_own_header_and_key() {
        distinct("wire", WireColumn::ALL, WIRE_IDS);
        distinct("cable", CableColumn::ALL, CABLE_IDS);
        let ratings = vec!["current", "power"];
        for group in [Group::Location, Group::Part] {
            for (article, nested, csv) in [(false, false, false), (true, true, true), (true, false, true), (false, true, false)] {
                let view = BomView {
                    article,
                    datasheet: article,
                    link: article,
                    part_type: article,
                    ratings: ratings.clone(),
                    user: vec![FieldId::DeviceUser1, FieldId::CableUser1],
                    nested,
                    ..BomView::default()
                };
                distinct("bom", &BomColumn::columns(group, &view, csv), BOM_IDS);
            }
        }
    }

    /// A table made from columns gives one cell per column in every row, and its rows key each cell by its
    /// column.
    #[test]
    fn a_table_of_columns_keys_each_cell_by_its_column() {
        let t = Table::of_columns(WireColumn::ALL, [1, 2], |c, n| Cell::ok(format!("{}{n}", c.word())));
        assert_eq!(t.headers, WireColumn::ALL.iter().map(|c| c.header()).collect::<Vec<_>>());
        let rows = rows(&t, WireColumn::ALL, vec![NoIds; 2]).unwrap();
        assert_eq!(rows.len(), 2);
        for c in WireColumn::ALL {
            assert_eq!(rows[1].cells[c.word()], Some(CellValue::Text(format!("{}2", c.word()))));
        }
    }

    /// A table whose headers or row lengths are not its columns', or whose ids are not one per row,
    /// gives no rows: a key never names another column's cell, and ids never another row's.
    #[test]
    fn rows_refuses_a_table_that_is_not_of_its_columns() {
        let t = Table::of_columns(WireColumn::ALL, [1], |_, _| Cell::ok("x"));
        let fewer = &WireColumn::ALL[1..];
        assert!(rows(&t, fewer, vec![NoIds]).is_err(), "a column less");
        let mut swapped = WireColumn::ALL.to_vec();
        swapped.swap(0, 1);
        assert!(rows(&t, &swapped, vec![NoIds]).is_err(), "two columns swapped");
        let mut short = t.clone();
        short.rows[0].pop();
        assert!(rows(&short, WireColumn::ALL, vec![NoIds]).is_err(), "a row a cell short");
        assert!(rows(&t, WireColumn::ALL, Vec::<NoIds>::new()).is_err(), "no ids for its row");
        assert!(rows(&t, WireColumn::ALL, vec![NoIds; 2]).is_err(), "ids for a row it lacks");
        assert!(rows(&t, WireColumn::ALL, vec![NoIds]).is_ok());
    }
}
