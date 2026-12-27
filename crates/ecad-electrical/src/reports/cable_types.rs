//! The cable type list ([`ecad_model::objects::report::CABLE_TYPES`]): the cable types the project uses.
//!
//! # Semantics
//! - A row per cable type a cable takes (its `cable_type`), by the type's name, with its description, manufacturer and part
//!   number, the used length (the sum of its cables' typed lengths, metres) and how many cables have it. Cables with
//!   no type share one last row, `(no type)`.
//! - In a place, it counts the cables with an end in it.
//! - The used length sums the lengths that are known and counts the cables that have none: the page prints
//!   `90 + 2 without length`, never a sum that hides the cables it leaves out. Each cable with no length is a Checks
//!   row of its own.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::fields::FieldId;
use ecad_model::objects::report::CableTypeColumn;
use ecad_model::{CableId, Document, StyleRef, Word};

use super::kept::{Judge, ListRows, Read, RowsOf};
use super::{Cell, NO_TYPE, ReportColumn};
use crate::cables::CableField;
use crate::checks::Sentence;

/// One row of the cable-type list.
#[derive(Debug, Clone, PartialEq)]
pub struct CableTypeRow {
    /// The type's name; `None` for the cables with no type.
    pub cable_type: Option<String>,
    /// The type's description.
    pub description: String,
    pub manufacturer: String,
    pub manufacturer_part_no: String,
    /// Who it is ordered from, and its number there.
    pub supplier: String,
    pub supplier_part: String,
    /// Metres: the sum of the typed lengths of its cables that have one.
    pub length: f64,
    /// How many of its cables have no typed length.
    pub without_length: usize,
    pub cables: usize,
}

impl CableTypeRow {
    /// The Used length cell: the sum in metres (`12.5`), then `+ 2 without length` when cables have none; only
    /// `2 without length` when none has one.
    pub fn used_length(&self) -> Sentence {
        length_text(self.length, self.cables, self.without_length)
    }
}

/// The metres `length` of `all` cables or wires, `without` of which have no length: `12.5`, `90 + 2 without length`, or
/// `2 without length` when none has one.
pub(crate) fn length_text(length: f64, all: usize, without: usize) -> Sentence {
    match (without, all.saturating_sub(without)) {
        (0, _) => Sentence::subject(crate::cables::marks::metres(length)),
        (n, 0) => Sentence::new("{n} without length").with("n", n),
        (n, _) => Sentence::new("{metres} + {n} without length").with("metres", crate::cables::marks::metres(length)).with("n", n),
    }
}

/// The types of `cables`, by name, then those with no type.
pub fn rows(doc: &Document, cables: impl IntoIterator<Item = CableId>) -> Vec<CableTypeRow> {
    let mut by: BTreeMap<Option<StyleRef>, (Vec<CableId>, f64, usize)> = BTreeMap::new();
    for k in cables {
        let ty = crate::styles::cable::of(doc, k);
        let len = crate::cables::read(doc, k, CableField::Length).as_deref().and_then(crate::cables::length_of);
        let e = by.entry(ty).or_insert_with(|| (Vec::new(), 0.0, 0));
        e.0.push(k);
        match len {
            Some(l) => e.1 += l,
            None => e.2 += 1,
        }
    }
    let mut out: Vec<CableTypeRow> = by
        .into_iter()
        .map(|(ty, (cables, length, without_length))| {
            let first = cables.first().copied();
            let part = |f: CableField| first.and_then(|k| crate::cables::part_value(doc, k, f)).map(|(v, _)| v).unwrap_or_default();
            let (supplier, supplier_part) = first.map(|k| crate::cables::supplier_of(doc, k)).unwrap_or_default();
            let description = ty.as_ref().and_then(|id| crate::styles::cable::type_text(doc, id, "description")).unwrap_or_default();
            CableTypeRow {
                cable_type: ty.map(|id| ecad_model::registry::styles::name(doc, &crate::styles::cable::CATALOGUE, &id)),
                description,
                manufacturer: part(CableField::Manufacturer),
                manufacturer_part_no: part(CableField::ManufacturerPartNo),
                supplier,
                supplier_part,
                length,
                without_length,
                cables: cables.len(),
            }
        })
        .collect();
    // Named types first, by name, then the cables with no type.
    out.sort_by(|a, b| (a.cable_type.is_none(), &a.cable_type).cmp(&(b.cable_type.is_none(), &b.cable_type)));
    out
}

impl ReportColumn for CableTypeColumn {
    fn header(self) -> &'static str {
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
    fn field(self) -> Option<FieldId> {
        match self {
            CableTypeColumn::Description => Some(FieldId::TypeDescription),
            CableTypeColumn::Manufacturer => Some(FieldId::TypeMaker),
            CableTypeColumn::ManufacturerPartNo => Some(FieldId::TypeNumber),
            CableTypeColumn::Supplier => Some(FieldId::TypeSupplier),
            CableTypeColumn::SupplierPartNo => Some(FieldId::TypeOrderCode),
            CableTypeColumn::Type | CableTypeColumn::UsedLength | CableTypeColumn::Cables => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }
    fn number(self) -> bool {
        self == CableTypeColumn::Cables
    }
    fn unit(self) -> Option<&'static str> {
        matches!(self, CableTypeColumn::Cables | CableTypeColumn::UsedLength).then_some("")
    }
}

impl ListRows for CableTypeColumn {
    type Row<'a> = CableTypeRow;
    const COUNT: [&'static str; 2] = ["{n} cable types", "{n} of {total} cable types"];
    const NONE: [&'static str; 2] = ["No cables yet.", "No cables to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<CableTypeRow>, usize) {
        // By their ids: a type's part is read from its first cable.
        let mine: BTreeSet<CableId> = x.m.cables_unordered().filter(|r| judge.cable(r)).map(|r| r.cable).collect();
        let all: BTreeSet<Option<StyleRef>> = x.doc.cables().keys().map(|k| crate::styles::cable::of(x.doc, *k)).collect();
        (rows(x.doc, mine), all.len())
    }

    fn cell(self, _: &Read<'_>, r: &CableTypeRow) -> Cell {
        Cell::ok(match self {
            CableTypeColumn::Type => return r.cable_type.clone().map_or_else(|| Cell::word(NO_TYPE), Cell::ok),
            CableTypeColumn::Description => r.description.clone(),
            CableTypeColumn::Manufacturer => r.manufacturer.clone(),
            CableTypeColumn::ManufacturerPartNo => r.manufacturer_part_no.clone(),
            CableTypeColumn::Supplier => r.supplier.clone(),
            CableTypeColumn::SupplierPartNo => r.supplier_part.clone(),
            CableTypeColumn::UsedLength => return Cell::said(r.used_length()),
            CableTypeColumn::Cables => r.cables.to_string(),
        })
    }

    fn rows_of(_: Vec<Self>, _: Vec<CableTypeRow>) -> RowsOf {
        RowsOf::CableTypes
    }

    fn width(self) -> Option<f64> {
        match self {
            CableTypeColumn::Type => Some(60.0),
            CableTypeColumn::Description => None,
            CableTypeColumn::Manufacturer | CableTypeColumn::Supplier => Some(40.0),
            CableTypeColumn::ManufacturerPartNo | CableTypeColumn::SupplierPartNo | CableTypeColumn::UsedLength => Some(45.0),
            CableTypeColumn::Cables => Some(25.0),
        }
    }

    fn wraps(self) -> bool {
        self != CableTypeColumn::Cables
    }
}
