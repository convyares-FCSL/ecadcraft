//! The parts list a report can be of ([`PartColumn`]): what there is to buy, one row per part in each group. The ready-made
//! parts list (the BOM) and the ready-made purchase list are both of it.
//!
//! # Semantics
//! - Grouped by location, function, device type or supplier, a part has a row under each value it is used with, with the
//!   quantity that belongs there ([`Split`]). Otherwise it has one row with the total, and a value that is not the same
//!   everywhere it is used is `?`.
//! - The wires and cables, then what is cut or used up, are under headings of their own after the rest. Grouped by what is
//!   the part's own (its manufacturer, its supplier) they are with it.
//! - Of one location, the list has no wires and cables: they are counted for the whole project.
//! - With an order of a person's own ([`super::kept::item_order`]), the Item number of a part is its place there and the rows
//!   under each heading follow it. Grouped by the item group, the headings are the groups they named, Consumables and Not
//!   grouped, the wires and cables in the last.
//! - An Order qty typed on a row counts where that row is listed: in a list of one location, or rolled up otherwise than the
//!   ready-made parts list, Order qty is worked out from Qty.
//! - With its rows joined, a row stays a line of its own where a sum would not say what to do: under its device, with cuts shown,
//!   or with an Order qty a person typed. The packs to order are added up part by part.
//! - What has nothing bought is on the page alone, last, of a list of the whole project with a column of tags and no filter.
//!
//! The rows themselves are [`ReportModels`]'.

use std::borrow::Cow;

use ecad_model::Word;
use ecad_model::objects::bom::Section;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::{Form, PartColumn};

use super::kept::item_order::{NOT_GROUPED, Under as OwnUnder};
use super::kept::join::{Adds, NO_QUANTITY};
use super::kept::{BomColumn, BomField, Judge, ListRows, Read, RowsOf, Split, Under, group_labelled};
use super::{BomRow, Cell, ReportColumn, bom, bom::Qty};
use crate::checks::Sentence;
use crate::pages::generated::Goes;

/// The heading of what is cut or used up.
const CONSUMABLES: &str = "Consumables";
/// The heading of the project's wires and cables.
const WIRES_AND_CABLES: &str = "Wires and cables";
/// The heading of what has nothing bought, so nothing to order: named as its Checks row is.
const NO_PART: &str = "No part chosen";

/// A row of the parts list.
pub(crate) struct PartRow {
    /// What it is listed under: the value it was split by.
    key: Option<String>,
    row: BomRow,
    /// Its device's further parts are on rows of their own under it.
    nested: bool,
    /// It has the Item numbers of a person's own order.
    numbered: bool,
}

/// The BOM column with the same cell as `c`.
fn bom_column(c: PartColumn) -> Option<BomColumn> {
    let field = match c {
        PartColumn::Description => BomField::Description,
        PartColumn::PartType => BomField::PartType,
        PartColumn::Manufacturer => BomField::Manufacturer,
        PartColumn::ManufacturerPartNo => BomField::ManufacturerPartNo,
        PartColumn::Supplier => BomField::Supplier,
        PartColumn::SupplierPartNo => BomField::SupplierPartNo,
        PartColumn::Tags => BomField::Tags,
        PartColumn::Qty => BomField::Qty,
        PartColumn::OrderQty => BomField::OrderQty,
        PartColumn::Unit => BomField::Unit,
        PartColumn::PackSize => BomField::PackSize,
        PartColumn::Location => BomField::Location,
        PartColumn::Function => BomField::Function,
        PartColumn::Datasheet => BomField::Datasheet,
        PartColumn::Link => BomField::Link,
        PartColumn::Consumable => BomField::Consumable,
        PartColumn::StockLength => BomField::StockLength,
        PartColumn::CutLengths => BomField::CutLengths,
        _ => return c.rating().map(BomColumn::Rating).or_else(|| c.user_field().map(BomColumn::User)),
    };
    Some(BomColumn::Field(field))
}

/// What a list grouped by `c` has a row of its own for.
fn split_by(c: PartColumn) -> Split {
    match c {
        PartColumn::Location => Split::Location,
        PartColumn::Function => Split::Function,
        PartColumn::DeviceType => Split::DeviceType,
        PartColumn::Supplier => Split::Supplier,
        _ => Split::None,
    }
}

impl ReportColumn for PartColumn {
    fn header(self) -> &'static str {
        match self {
            PartColumn::Item => "Item",
            PartColumn::TagRuns => "Tags in runs",
            PartColumn::DeviceType => "Device type",
            PartColumn::ItemGroup => "Item group",
            _ => bom_column(self).map_or("", BomColumn::header),
        }
    }
    fn field(self) -> Option<FieldId> {
        bom_column(self).and_then(BomColumn::field)
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn number(self) -> bool {
        matches!(self, PartColumn::Qty | PartColumn::StockLength)
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            PartColumn::Item | PartColumn::Qty | PartColumn::OrderQty | PartColumn::PackSize => Some(""),
            PartColumn::StockLength => Some("m"),
            _ => None,
        }
    }
}

impl ListRows for PartColumn {
    type Row<'a> = PartRow;
    const COUNT: [&'static str; 2] = ["{n} rows", "{n} of {total} rows"];
    const NONE: [&'static str; 2] = ["No devices yet.", "No parts to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, by: Option<Self>) -> (Vec<PartRow>, usize) {
        // Grouped by the groups a person named, the numbers are those of their order, even before there is one.
        let numbered = x.m.has_own_order() || by == Some(PartColumn::ItemGroup);
        let by = by.map_or(Split::None, split_by);
        let nested = by == Split::Location && x.plain && judge.is_all() && x.level == x.m.view.setup.roll_up && x.m.view.nested;
        let rows: Vec<(Option<String>, BomRow)> = if nested {
            x.m.bom(super::Group::Location).into_iter().map(|r| (r.location.clone(), r)).collect()
        } else if !judge.is_all() {
            x.m.split_rows(x.doc, by, x.level, Some(&|l: &str| judge.location_once(l)))
        } else if by == Split::Location && x.level != x.m.view.setup.roll_up {
            x.m.split_rows(x.doc, by, x.level, None)
        } else {
            x.m.parts_by(x.doc, by)
        };
        let total = if judge.is_all() { rows.len() } else { x.m.split_rows(x.doc, by, x.level, None).len() };
        let mut rows = rows;
        if numbered {
            x.m.number(x.doc, true, rows.iter_mut().map(|(_, r)| r));
            // Under each heading in a person's own order; a device's further parts stay under it.
            if !nested {
                rows.sort_by_key(|(_, r)| r.items.first().copied().unwrap_or(usize::MAX));
            }
        }
        (rows.into_iter().map(|(key, row)| PartRow { key, row, nested, numbered }).collect(), total)
    }

    fn cell(self, x: &Read<'_>, r: &PartRow) -> Cell {
        let row = &r.row;
        match self {
            PartColumn::TagRuns => Cell::ok(bom::tag_runs(&row.tags, true)),
            // With its unit beside it, a plain number.
            PartColumn::Qty if x.shows_unit && !row.overflow => Cell::ok(if row.no_qty() { String::new() } else { row.qty.to_string() }),
            PartColumn::Unit if row.no_qty() => Cell::default(),
            PartColumn::OrderQty if r.nested => Cell::default(),
            PartColumn::ItemGroup => match x.m.item_under(row) {
                OwnUnder::Group(_, id) => Cell::ok(x.doc.bom_groups().get(&id).map(|g| g.name.to_string()).unwrap_or_default()),
                OwnUnder::Consumables => Cell::word(CONSUMABLES),
                OwnUnder::NotGrouped => Cell::word(NOT_GROUPED),
            },
            PartColumn::Location => Cell::ok(row.location.clone().unwrap_or_default()),
            PartColumn::DeviceType => {
                let of = |d| x.doc.devices().get(d).map(|d| d.device_type.group().label());
                let mut types: Vec<&'static str> = row.devices.iter().filter_map(of).collect();
                types.sort_unstable();
                types.dedup();
                match types.as_slice() {
                    [one] => Cell::word(one),
                    several => Cell::ok(several.join(", ")),
                }
            }
            _ => bom_column(self).map_or_else(Cell::default, |c| x.m.bom_cell(c, row)),
        }
    }

    const COUNTED_BY: Option<Self> = Some(PartColumn::Qty);

    fn adds(self, _: &Read<'_>, r: &PartRow) -> Adds {
        let row = &r.row;
        let unit = || row.unit_said().english();
        match self {
            _ if r.nested => Adds::Never,
            PartColumn::Description | PartColumn::CutLengths if row.stock.as_ref().is_some_and(|s| !s.cuts.is_empty()) => Adds::Never,
            PartColumn::Qty if row.overflow => Adds::Never,
            PartColumn::OrderQty if row.overflow || row.own_order().is_some() => Adds::Never,
            PartColumn::Qty | PartColumn::OrderQty if row.no_qty() => NO_QUANTITY,
            PartColumn::Qty => Adds::In(unit().into()),
            PartColumn::OrderQty => Adds::In(format!("{} {}", row.size(), unit()).into()),
            _ => Adds::Says,
        }
    }

    fn sum(self, x: &Read<'_>, rows: &[&PartRow]) -> Cell {
        let Some(first) = rows.first() else { return Cell::default() };
        // What is ordered is whole packs of each part.
        let pack = if self == PartColumn::OrderQty { 1000 * u64::from(first.row.size().get()) } else { 1 };
        let whole = |r: &&PartRow| r.row.qty.0.div_ceil(pack).checked_mul(pack).map(Qty);
        let qty = rows.iter().try_fold(Qty(0), |sum, r| sum.checked_add(whole(r)?));
        let row = BomRow { qty: qty.unwrap_or(first.row.qty), overflow: qty.is_none(), ..first.row.clone() };
        self.cell(x, &PartRow { key: None, row, nested: false, numbered: first.numbered })
    }

    fn is_item(self) -> bool {
        self == PartColumn::Item
    }

    fn number_of(r: &PartRow) -> Option<String> {
        r.numbered.then(|| super::kept::runs(&r.row.items))
    }

    fn under(by: Option<Self>, x: &Read<'_>, r: &PartRow) -> Under {
        // The groups a person named stand in their order, then what is in none.
        if by == Some(PartColumn::ItemGroup) {
            let groups = x.m.item_groups();
            let part = match x.m.item_under(&r.row) {
                OwnUnder::Group(_, id) => groups.iter().position(|(g, _)| *g == id).unwrap_or(groups.len()),
                OwnUnder::Consumables => groups.len(),
                OwnUnder::NotGrouped => groups.len() + 1,
            };
            return Under { part, words: Some(PartColumn::ItemGroup.cell(x, r)) };
        }
        let own = |c: Self| match (split_by(c), &r.key) {
            (Split::None, _) => c.cell(x, r),
            (_, None) => Cell::default(),
            (Split::DeviceType, Some(k)) => group_labelled(k).map_or_else(|| Cell::ok(k.clone()), |g| Cell::word(g.label())),
            (split @ (Split::Location | Split::Function), Some(k)) if x.form == Form::Ruled => {
                use crate::locations::designations::Aspect;
                let aspect = if split == Split::Location { Aspect::Location } else { Aspect::Function };
                Cell::ok(crate::pages::generated::with_description(x.doc, aspect, k))
            }
            (_, Some(k)) => Cell::ok(k.clone()),
        };
        // What is the part's own keeps the parts of one value together, whatever they are.
        if let Some(c) = by.filter(|c| !matches!(split_by(*c), Split::Location | Split::Function | Split::DeviceType)) {
            return Under { part: 0, words: Some(own(c)) };
        }
        match (r.row.section, by) {
            (Section::Parts, by) => Under { part: 0, words: by.map(own) },
            (Section::WiresAndCables, _) => Under { part: 1, words: Some(Cell::word(WIRES_AND_CABLES)) },
            (Section::Consumables, Some(PartColumn::Location)) => {
                let words = match &r.key {
                    Some(at) => Sentence::new("Consumables, {location}").with("location", at.as_str()),
                    None => Sentence::new(CONSUMABLES),
                };
                Under { part: 2, words: Some(Cell::said(words)) }
            }
            (Section::Consumables, _) => Under { part: 2, words: Some(Cell::word(CONSUMABLES)) },
        }
    }

    fn after(x: &Read<'_>, columns: &[Self]) -> Option<(Cell, Vec<Vec<(Self, Cell)>>)> {
        if ![PartColumn::Tags, PartColumn::TagRuns].iter().any(|c| columns.contains(c)) {
            return None;
        }
        let none = x.m.unbought(x.doc);
        let row = |(tag, what)| {
            let tags = [PartColumn::Tags, PartColumn::TagRuns].map(|c| (c, Cell::ok(String::clone(&tag))));
            tags.into_iter().chain([(PartColumn::Description, Cell::said(what))]).collect()
        };
        (!none.is_empty()).then(|| (Cell::word(NO_PART), none.into_iter().map(row).collect()))
    }

    /// The cuts of a part bought by its length.
    fn more(self, r: &PartRow) -> Option<String> {
        let cuts = (self == PartColumn::Description).then_some(r.row.stock.as_ref()).flatten();
        cuts.map(super::cuts::Stock::cuts_text)
    }

    /// The tags go to the part's datasheet.
    fn goes(self, r: &PartRow) -> Option<Goes> {
        let [datasheet, link] = r.row.web_addresses();
        let to = match self {
            PartColumn::Tags | PartColumn::TagRuns | PartColumn::Datasheet => datasheet,
            PartColumn::Link => link,
            _ => None,
        };
        to.map(Goes::Web)
    }

    fn to_the_right(self) -> bool {
        self == PartColumn::Qty
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<PartRow>) -> RowsOf {
        RowsOf::Parts(columns, rows.into_iter().map(|r| r.row).collect())
    }

    /// Those of the ready-made parts list fill the page.
    fn width(self) -> Option<f64> {
        Some(match self {
            PartColumn::Description => return None,
            PartColumn::Item => 12.0,
            PartColumn::Tags => 56.0,
            PartColumn::Manufacturer => 62.0,
            PartColumn::ManufacturerPartNo => 88.0,
            PartColumn::Qty => 19.0,
            PartColumn::OrderQty => 55.0,
            PartColumn::SupplierPartNo | PartColumn::Datasheet | PartColumn::Link => 50.0,
            PartColumn::TagRuns => 40.0,
            PartColumn::Supplier | PartColumn::ItemGroup | PartColumn::PartType | PartColumn::CutLengths => 35.0,
            PartColumn::Location | PartColumn::Function | PartColumn::DeviceType => 26.0,
            PartColumn::Unit | PartColumn::PackSize | PartColumn::Consumable | PartColumn::StockLength => 20.0,
            _ => 30.0,
        })
    }

    /// A number keeps to its one line.
    fn wraps(self) -> bool {
        !matches!(self, PartColumn::Item | PartColumn::Qty | PartColumn::StockLength | PartColumn::PackSize)
    }

    /// At its commas.
    fn is_list(self) -> bool {
        matches!(self, PartColumn::Tags | PartColumn::TagRuns)
    }
}
