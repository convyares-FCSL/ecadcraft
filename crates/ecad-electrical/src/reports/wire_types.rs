//! The wire type list ([`ecad_model::objects::report::WIRE_TYPES`]): the wire to buy, by its type.
//!
//! # Semantics
//! - A row per wire type, size and colour its wires have, by the type's name, with its description, its manufacturer, the
//!   part number it gives that size and colour, and how many wires are of it. Wires with no type share the last rows, `(no type)`.
//! - In a place, it counts the wires with both ends in it.
//! - Only wires to cut count ([`is_cut`]): a cable's core is bought with its cable, a busbar's run with its bar.
//! - **Run length** sums the lengths typed on its wires and says how many have none (`12.5 + 3 without length`).
//! - **Estimate** is what the BOM lists for them ([`super::supply::WireMetres`]): the typed lengths, and the type's
//!   allowance for each wire with none; empty when neither is known.

use std::borrow::Cow;
use std::collections::BTreeMap;

use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::WireTypeColumn;
use ecad_model::{Document, StyleRef, WireId, Word};

use super::kept::join::{self, Adds, NO_QUANTITY};
use super::kept::{Judge, ListRows, Read, RowsOf};
use super::{Cell, Qty, ReportColumn, Table, WireRow};
use crate::checks::Sentence;
use crate::locations::natural_key;

/// Whether `w` is a wire to cut from a reel: not a core of a cable, nor a run of a busbar.
pub(crate) fn is_cut(doc: &Document, w: WireId) -> bool {
    doc.wires().get(&w).is_some_and(|x| x.busbar.is_none()) && !ecad_model::connectivity::wiring::is_core(doc, w)
}

/// `metres` rounded up to 0.5 m.
pub(crate) fn up_to_half(metres: f64) -> Qty {
    // To the millimetre first: a sum a hair over a half metre is not another half.
    let metres = ((metres * 1000.0).round() / 500.0).ceil() / 2.0;
    if metres.is_finite() && metres > 0.0 { Qty((metres * 1000.0).round().min(u64::MAX as f64 / 2.0) as u64) } else { Qty(0) }
}

/// One row of the wire-type list.
#[derive(Debug, Clone, PartialEq)]
pub struct WireTypeRow {
    /// The type, and its name; `None` for the wires with no type.
    pub wire_type: Option<(StyleRef, String)>,
    pub description: String,
    pub manufacturer: String,
    pub manufacturer_part_no: String,
    pub size: String,
    /// In the project's colour words.
    pub colour: String,
    /// Its wires, in the wire list's order.
    pub wires: Vec<WireId>,
    /// Metres: the sum of the lengths typed on its wires.
    pub length: f64,
    /// How many of its wires have no typed length.
    pub without_length: usize,
    /// Metres, as the BOM counts them; `None` when no length is typed and its type has no allowance.
    pub estimate: Option<Qty>,
}

impl WireTypeRow {
    /// The Run length cell: `12.5`, `12.5 + 3 without length`, `3 without length`.
    pub fn length_text(&self) -> Sentence {
        super::cable_types::length_text(self.length, self.wires.len(), self.without_length)
    }
}

/// The wire types of `wires` (the report's rows, in the wire list's order).
pub fn rows<'a>(doc: &Document, wires: impl IntoIterator<Item = &'a WireRow>) -> Vec<WireTypeRow> {
    // The wires of one type, size and colour are all bought as one.
    let mut by: BTreeMap<(Option<StyleRef>, String, String), (Option<String>, Vec<WireId>)> = BTreeMap::new();
    for w in wires.into_iter().filter(|w| is_cut(doc, w.conductor)) {
        let key = (w.wire_type.as_ref().map(|c| c.0.clone()), w.cross_section.clone().unwrap_or_default(), w.colour.clone().unwrap_or_default());
        by.entry(key).or_insert_with(|| (w.part.as_ref().and_then(|p| p.manufacturer_part_no.clone()), Vec::new())).1.push(w.conductor);
    }
    let words = doc.settings().wiring.colour_style();
    let catalogue = &crate::styles::wire::CATALOGUE;
    let mut out: Vec<WireTypeRow> = by
        .into_iter()
        .map(|((ty, size, colour), (part_no, wires))| {
            let field = |k: &str| ty.as_ref().and_then(|id| ecad_model::registry::styles::field_of(doc, catalogue, id, k, None));
            let text = |k: &str| field(k).and_then(|r| crate::styles::wire::filled(&r)).unwrap_or_default();
            let lengths: Vec<f64> = wires.iter().filter_map(|w| doc.wires().get(w)?.length).map(|q| q.0 as f64 / 1000.0).collect();
            let allowance = field("allowance").map_or(0.0, |r| r.number());
            let mut metres = super::supply::WireMetres::default();
            for w in &wires {
                metres.add(doc.wires().get(w).and_then(|w| w.length).map(|q| Qty(q.0)), allowance);
            }
            let metres = metres.qty();
            WireTypeRow {
                wire_type: ty.as_ref().map(|id| (id.clone(), ecad_model::registry::styles::name(doc, catalogue, id))),
                description: text("description"),
                manufacturer: text("manufacturer"),
                manufacturer_part_no: part_no.unwrap_or_default(),
                size,
                colour: if colour.is_empty() { colour } else { ecad_model::connectivity::wiring::colour_text(words, &colour) },
                length: lengths.iter().sum(),
                without_length: wires.len() - lengths.len(),
                wires,
                estimate: (metres.0 > 0).then_some(metres),
            }
        })
        .collect();
    out.sort_by_cached_key(|r| {
        (r.wire_type.is_none(), r.wire_type.as_ref().map(|(_, name)| natural_key(name)), natural_key(&r.size), r.colour.clone())
    });
    out
}

impl ListRows for WireTypeColumn {
    type Row<'a> = WireTypeRow;
    const COUNT: [&'static str; 2] = ["{n} wire types", "{n} of {total} wire types"];
    const NONE: [&'static str; 2] = ["No wires yet.", "No wires to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<WireTypeRow>, usize) {
        let mine = rows(x.doc, x.m.wires().into_iter().filter(|r| judge.wire(r)));
        let all = if judge.is_all() { mine.len() } else { rows(x.doc, x.m.wires_unordered()).len() };
        (mine, all)
    }

    fn cell(self, _: &Read<'_>, r: &WireTypeRow) -> Cell {
        cell(self, r)
    }

    const COUNTED_BY: Option<Self> = Some(WireTypeColumn::Wires);

    /// A run length says itself how many wires have none.
    fn adds(self, _: &Read<'_>, r: &WireTypeRow) -> Adds {
        match self {
            WireTypeColumn::Wires | WireTypeColumn::RunLength => Adds::In("".into()),
            WireTypeColumn::Estimate if r.estimate.is_none() => NO_QUANTITY,
            WireTypeColumn::Estimate => Adds::In("m".into()),
            _ => Adds::Says,
        }
    }

    fn sum(self, _: &Read<'_>, rows: &[&WireTypeRow]) -> Cell {
        let wires: usize = rows.iter().map(|r| r.wires.len()).sum();
        match self {
            WireTypeColumn::Wires => Cell::ok(wires.to_string()),
            WireTypeColumn::RunLength => {
                let (length, without) = (rows.iter().map(|r| r.length).sum(), rows.iter().map(|r| r.without_length).sum());
                Cell::said(super::cable_types::length_text(length, wires, without))
            }
            _ => join::total(rows.iter().map(|r| r.estimate)),
        }
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<WireTypeRow>) -> RowsOf {
        RowsOf::WireTypes(columns, rows.into_iter().map(|r| r.wires).collect())
    }

    fn width(self) -> Option<f64> {
        match self {
            WireTypeColumn::WireType => Some(55.0),
            WireTypeColumn::Description => None,
            WireTypeColumn::Manufacturer => Some(45.0),
            WireTypeColumn::ManufacturerPartNo => Some(50.0),
            WireTypeColumn::Size | WireTypeColumn::Wires => Some(16.0),
            WireTypeColumn::Colour => Some(24.0),
            WireTypeColumn::RunLength => Some(48.0),
            WireTypeColumn::Estimate => Some(28.0),
        }
    }

    fn wraps(self) -> bool {
        !matches!(self, WireTypeColumn::Size | WireTypeColumn::Wires | WireTypeColumn::Estimate)
    }
}

/// The cell of column `c` for row `r`.
fn cell(c: WireTypeColumn, r: &WireTypeRow) -> Cell {
    Cell::ok(match c {
        WireTypeColumn::WireType => match &r.wire_type {
            Some((id, name)) => return Cell::said(crate::language::wire_type(id, name)),
            None => return Cell::word(super::NO_TYPE),
        },
        WireTypeColumn::Description => r.description.clone(),
        WireTypeColumn::Manufacturer => r.manufacturer.clone(),
        WireTypeColumn::ManufacturerPartNo => r.manufacturer_part_no.clone(),
        WireTypeColumn::Size => r.size.clone(),
        WireTypeColumn::Colour => return Cell::said(crate::language::colour(&r.colour)),
        WireTypeColumn::Wires => r.wires.len().to_string(),
        WireTypeColumn::RunLength => return Cell::said(r.length_text()),
        WireTypeColumn::Estimate => r.estimate.map(|q| q.to_string()).unwrap_or_default(),
    })
}

impl ReportColumn for WireTypeColumn {
    fn header(self) -> &'static str {
        match self {
            WireTypeColumn::WireType => FieldId::WireType.label(),
            WireTypeColumn::Description => "Description",
            WireTypeColumn::Manufacturer => FieldId::PartMaker.label(),
            WireTypeColumn::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            WireTypeColumn::Size => FieldId::WireSize.label(),
            WireTypeColumn::Colour => "Colour",
            WireTypeColumn::Wires => "Wires",
            WireTypeColumn::RunLength => "Run length (m)",
            WireTypeColumn::Estimate => "Estimate (m)",
        }
    }
    fn field(self) -> Option<FieldId> {
        match self {
            WireTypeColumn::WireType => Some(FieldId::WireType),
            WireTypeColumn::Manufacturer => Some(FieldId::PartMaker),
            WireTypeColumn::ManufacturerPartNo => Some(FieldId::ManufacturerPartNo),
            WireTypeColumn::Size => Some(FieldId::WireSize),
            WireTypeColumn::Colour => Some(FieldId::WireColours),
            WireTypeColumn::Description | WireTypeColumn::Wires | WireTypeColumn::RunLength | WireTypeColumn::Estimate => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn number(self) -> bool {
        matches!(self, WireTypeColumn::Wires | WireTypeColumn::Estimate)
    }
    fn unit(self) -> Option<&'static str> {
        match self {
            WireTypeColumn::Size => Some("mm\u{b2}"),
            WireTypeColumn::Wires | WireTypeColumn::RunLength | WireTypeColumn::Estimate => Some(""),
            _ => None,
        }
    }
}

/// `rows` as a table, for the window and the CSV.
pub(crate) fn table(rows: &[WireTypeRow]) -> Table {
    Table::of_columns(WireTypeColumn::ALL, rows, |c, r| cell(c, r))
}
