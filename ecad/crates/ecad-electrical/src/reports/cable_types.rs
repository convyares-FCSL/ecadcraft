//! The cable-type list (`cable-types` page): the cable types the project uses.
//!
//! # Semantics
//! - A row per cable type a cable takes (its `cable_type`), by the type's name, with its description, manufacturer and part
//!   number, the used length (the sum of its cables' typed lengths, metres) and how many cables have it. Cables with
//!   no type share one last row, `(no type)`.
//! - The used length sums the lengths that are known and counts the cables that have none: the page prints
//!   `90 + 2 without length`, never a sum that hides the cables it leaves out. Each cable with no length is a Checks
//!   row of its own.

use std::collections::BTreeMap;

use ecad_model::{CableId, Document, StyleRef};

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

/// The cable types of `doc`, by name, then the cables with no type.
pub fn rows(doc: &Document) -> Vec<CableTypeRow> {
    let mut by: BTreeMap<Option<StyleRef>, (Vec<CableId>, f64, usize)> = BTreeMap::new();
    for k in doc.cables().keys() {
        let ty = crate::styles::cable::of(doc, *k);
        let len = crate::cables::read(doc, *k, CableField::Length).as_deref().and_then(crate::cables::length_of);
        let e = by.entry(ty).or_insert_with(|| (Vec::new(), 0.0, 0));
        e.0.push(*k);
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
