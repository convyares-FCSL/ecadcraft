//! The cable-type list (`cable-types` page): the cable types the project uses.
//!
//! # Semantics
//! - A row per cable type a cable takes (its `cable_type`), by the type's name, with its description, maker and part
//!   number, the used length (the sum of its cables' typed lengths, metres) and how many cables have it. Cables with
//!   no type share one last row, `(no type)`.
//! - The used length is known only when every cable of the row has a typed length; otherwise it is missing (`?` on the
//!   page), never a sum that leaves cables out.

use std::collections::BTreeMap;

use ecad_model::{CableId, Document, StyleRef};

use crate::cables::CableField;

/// One row of the cable-type list.
#[derive(Debug, Clone, PartialEq)]
pub struct CableTypeRow {
    /// The type's name; `None` for the cables with no type.
    pub cable_type: Option<String>,
    /// The type's description.
    pub description: String,
    pub maker: String,
    pub part_number: String,
    /// Who it is ordered from, and its number there.
    pub supplier: String,
    pub supplier_part: String,
    /// Metres; `None` when a cable of the row has no typed length.
    pub length: Option<f64>,
    pub cables: usize,
}

/// The cable types of `doc`, by name, then the cables with no type.
pub fn rows(doc: &Document) -> Vec<CableTypeRow> {
    let mut by: BTreeMap<Option<StyleRef>, (Vec<CableId>, Option<f64>)> = BTreeMap::new();
    for k in doc.cables().keys() {
        let ty = crate::styles::cable::of(doc, *k);
        let len = crate::cables::read(doc, *k, CableField::Length).as_deref().and_then(crate::cables::length_of);
        let e = by.entry(ty).or_insert_with(|| (Vec::new(), Some(0.0)));
        e.0.push(*k);
        e.1 = e.1.zip(len).map(|(a, b)| a + b);
    }
    let mut out: Vec<CableTypeRow> = by
        .into_iter()
        .map(|(ty, (cables, length))| {
            let first = cables.first().copied();
            let part = |f: CableField| first.and_then(|k| crate::cables::part_value(doc, k, f)).map(|(v, _)| v).unwrap_or_default();
            let (supplier, supplier_part) = first.map(|k| crate::cables::supplier_of(doc, k)).unwrap_or_default();
            let description = ty.as_ref().and_then(|id| crate::styles::cable::type_text(doc, id, "description")).unwrap_or_default();
            CableTypeRow {
                cable_type: ty.map(|id| ecad_model::registry::styles::name(doc, &crate::styles::cable::CATALOGUE, &id)),
                description,
                maker: part(CableField::Maker),
                part_number: part(CableField::PartNumber),
                supplier,
                supplier_part,
                length,
                cables: cables.len(),
            }
        })
        .collect();
    // Named types first, by name, then the cables with no type.
    out.sort_by(|a, b| (a.cable_type.is_none(), &a.cable_type).cmp(&(b.cable_type.is_none(), &b.cable_type)));
    out
}
