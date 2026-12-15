//! The cable-type list (`cable-types` page): the cable types the project uses.
//!
//! # Semantics
//! - A row per cable type a cable takes (its `cable_type`), with the type's maker and part number, the used length
//!   (the sum of its cables' typed lengths, metres) and how many cables have it. Cables with no type share one
//!   last row, `(no type)`.
//! - A cable with no typed length adds nothing to the length but counts as a cable.

use std::collections::BTreeMap;

use ecad_model::{CableId, Document};

use crate::cables::CableField;

/// One row of the cable-type list.
#[derive(Debug, Clone, PartialEq)]
pub struct CableTypeRow {
    /// The type's name; `None` for the cables with no type.
    pub cable_type: Option<String>,
    pub maker: String,
    pub part_number: String,
    /// Who it is ordered from, and its number there.
    pub supplier: String,
    pub supplier_part: String,
    /// Metres.
    pub length: f64,
    pub cables: usize,
}

/// The cable types of `doc`, by name, then the cables with no type.
pub fn rows(doc: &Document) -> Vec<CableTypeRow> {
    let mut by: BTreeMap<Option<String>, (Vec<CableId>, f64)> = BTreeMap::new();
    for k in doc.cables().keys() {
        let name = crate::cables::read(doc, *k, CableField::CableType).filter(|t| !t.trim().is_empty());
        let len = crate::cables::read(doc, *k, CableField::Length).as_deref().and_then(crate::cables::length_of).unwrap_or(0.0);
        let e = by.entry(name).or_default();
        e.0.push(*k);
        e.1 += len;
    }
    // Named types first, then the cables with no type.
    let mut out: Vec<CableTypeRow> = by
        .into_iter()
        .map(|(name, (cables, length))| {
            let first = cables.first().copied();
            let part = |f: CableField| first.and_then(|k| crate::cables::part_value(doc, k, f)).map(|(v, _)| v).unwrap_or_default();
            let (supplier, supplier_part) = first.map(|k| crate::cables::supplier_of(doc, k)).unwrap_or_default();
            CableTypeRow {
                maker: part(CableField::Maker),
                part_number: part(CableField::PartNumber),
                supplier,
                supplier_part,
                cable_type: name,
                length,
                cables: cables.len(),
            }
        })
        .collect();
    out.sort_by_key(|r| r.cable_type.is_none());
    out
}
