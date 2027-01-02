//! A type of cable or wire taken from a library: the project's own copy of it, among its cable types or its wire types, and what gets it.
//!
//! # Semantics
//! - The copy is a type as any other of the project, with the library it came from. So the cores, the lists, the BOM and the checks read it as
//!   they read a type that a person made, and nothing of it is said twice.
//! - A maker's cable has one place, by its manufacturer and its number, whichever library says it; a type without a number has one for its key
//!   in its library. Taking it again, from a newer library too, takes what the project has.
//! - **What was typed on a cable or a wire stays,** over its type: its cores, sizes, colours, shield and length. Of what is bought, what went
//!   with a number typed before goes with that number.
//! - A cable never loses a core that is used: a type with too few is refused, with the cores named, as when one is chosen in the project.
//! - The copy stays among the types of the project when nothing uses it, until a person takes it away.
//! - What can't be taken is said ([`Taken::left`]) and never guessed.
//!
//! Excluded: which libraries a computer has and finding a type in them (`ecad-engine`).

use std::borrow::Cow;

use ecad_library::contents::Header;
use ecad_library::lists::{CableType, WireType};
use ecad_model::naming::id::id_of;
use ecad_model::objects::parts::PartLine;
use ecad_model::registry::styles::{Catalogue, called};
use ecad_model::{CableId, Document, LibraryId, Op, StyleLayer, StyleRecord, StyleRef, WireId};

use super::parts::{Offered, Taken, picked_from};
use crate::checks::Sentence;
use crate::error::CmdError;
use crate::styles;
use crate::styles::commands::styles::{FieldInput, fields};

/// A type as a library has it.
#[derive(Debug, Clone, Copy)]
pub enum Row<'a> {
    Cable(&'a CableType),
    Wire(&'a WireType),
}

impl Row<'_> {
    fn catalogue(self) -> &'static Catalogue {
        match self {
            Row::Cable(_) => &styles::cable::CATALOGUE,
            Row::Wire(_) => &styles::wire::CATALOGUE,
        }
    }
}

/// `row` of `library` as the project `doc` keeps it.
///
/// # Errors
/// It can't be kept.
pub fn offered(doc: &Document, library: LibraryId, row: Row<'_>) -> Result<Offered, CmdError> {
    let cat = row.catalogue();
    let (key, name, said) = match row {
        Row::Cable(t) => (&t.row.key, &t.name, &t.fields),
        Row::Wire(t) => (&t.row.key, &t.name, &t.fields),
    };
    let (mut record, mut left) = (styles::with_fields(cat, None, Some(name), &[])?, Vec::new());
    for (word, value) in said {
        let read = fields(doc, cat, vec![((*word).to_string(), FieldInput::Value(value.clone()))]);
        match read.and_then(|f| styles::with_fields(cat, Some(&record), None, &f)) {
            Ok(with) => record = with,
            Err(why) => left.push(
                Sentence::new("Its {field}, {value}, is not taken: {why}")
                    .with("field", cat.field(word).map_or(*word, |f| f.label))
                    .with("value", value.clone())
                    .with("why", why.to_string()),
            ),
        }
    }
    let number = said.get("manufacturer_part_no").map(|n| (said.get("manufacturer").map(String::as_str).unwrap_or_default(), n.as_str()));
    let place = match number {
        Some((maker, number)) => format!("{}\n{}\n{}", cat.catalogue, maker.trim().to_lowercase(), number.trim().to_lowercase()),
        None => format!("{}\n{}\n{key}", cat.catalogue, library.hex()),
    };
    let id = StyleRef::Own(id_of(place.bytes()));
    let record =
        super::style_from(library, key, record).ok_or_else(|| CmdError::refused("The type can't be taken into a project: its key can't be used."))?;
    Ok(Offered { id, record, left })
}

/// The copy that `doc` has of the type `name` (its Manufacturer Part No, else its name) of a library, as [`offered`] gives one; for a computer
/// that the library is not on.
#[must_use]
pub fn kept(doc: &Document, catalogue: ecad_model::StyleCatalogue, name: &str) -> Option<Offered> {
    let number = |r: &StyleRecord| r.body.cable().and_then(|t| t.part.as_ref()).and_then(PartLine::manufacturer_part_no).map(str::to_string);
    let named = |r: &StyleRecord| number(r).unwrap_or_else(|| r.name_str().to_string()).trim().eq_ignore_ascii_case(name.trim());
    let mut all = doc.styles().get(&catalogue)?.iter().filter(|(_, r)| r.origin.is_some());
    all.find(|(_, r)| named(r)).map(|(id, r)| Offered { id: id.clone(), record: r.clone(), left: Vec::new() })
}

/// The ops that bring the type `of`, out of the library with the header `from`, into `doc`; none when the project has it.
fn brought(doc: &Document, of: &Offered, from: Option<&Header>) -> Result<Vec<Op>, CmdError> {
    let cat = match of.record.catalogue() {
        ecad_model::StyleCatalogue::Cable => &styles::cable::CATALOGUE,
        _ => &styles::wire::CATALOGUE,
    };
    if doc.styles().get(&cat.catalogue).is_some_and(|all| all.contains_key(&of.id)) {
        return Ok(Vec::new());
    }
    let mut ops = Vec::new();
    if let Some((h, library)) = from.and_then(|h| Some((h, picked_from(h)?))).filter(|(h, _)| !doc.libraries().contains_key(&h.id)) {
        ops.push(Op::SetLibrary { id: h.id, before: None, after: Some(Box::new(library)) });
    }
    let mut record = of.record.clone();
    let name = record.name_str().to_string();
    if !called(doc, cat, &name).is_empty() {
        // Another type of the project has the name.
        let short = from.map(|h| h.short.to_uppercase()).unwrap_or_default();
        let free = |n: &String| called(doc, cat, n).is_empty();
        let other = (1..=99).map(|n| if n == 1 { format!("{name} ({short})") } else { format!("{name} ({short} {n})") }).find(free);
        let other = other.ok_or_else(|| CmdError::in_use(name.clone(), format!("A {} is already called {name:?}.", cat.one.to_lowercase())))?;
        let origin = record.origin.take().ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
        let named = StyleRecord { origin: None, ..styles::with_fields(cat, Some(&record), Some(&other), &[])? };
        // Its name here is no edit.
        record = super::style_from(origin.library, origin.key.as_str(), named).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    }
    styles::check_record(doc, cat, &of.id, StyleLayer::Project, &record)?;
    ops.push(Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: of.id.clone(), before: None, after: Some(record) });
    Ok(ops)
}

/// `doc` with `ops` done.
fn with<'d>(doc: &'d Document, ops: &[Op]) -> Result<Cow<'d, Document>, CmdError> {
    let mut after = Cow::Borrowed(doc);
    for op in ops {
        op.apply(after.to_mut()).map_err(|e| CmdError::refused(e.to_string()))?;
    }
    Ok(after)
}

/// Gives cable `k` the type `of`, which is the project's already or comes from the library with the header `from`.
///
/// # Errors
/// No such cable, or one that uses more cores than the type has.
pub fn for_cable(doc: &Document, k: CableId, of: &Offered, from: Option<&Header>) -> Result<Taken, CmdError> {
    let mut ops = brought(doc, of, from)?;
    let after = with(doc, &ops)?;
    let cable = doc.cables().get(&k).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
    let bought = styles::cable::type_text(&after, &of.id, "manufacturer_part_no");
    let mut next = ecad_model::Cable { cable_type: Some(of.id.clone()), ..cable.clone() };
    next.part = next.part.and_then(|line| under(*line, bought.as_deref(), cable.length)).map(Box::new);
    crate::cables::commands::cables::check_offer(&after, k, &next)?;
    styles::cable::sync_offered_cores(&after, cable, &mut next);
    ops.extend(Op::modify_cable(k, cable, next));
    Ok(Taken { ops, left: of.left.clone() })
}

/// What a person typed of what is bought, `own`, under a type that is bought by the number `number`: its manufacturer and number give way to
/// the type's, and with another number what was that number's.
fn under(own: PartLine, number: Option<&str>, run: Option<ecad_model::objects::loose_part::Qty>) -> Option<PartLine> {
    let Some(number) = number else { return Some(own) };
    let other = own.manufacturer_part_no().is_some_and(|n| !n.trim().eq_ignore_ascii_case(number.trim()));
    let mut line = PartLine { manufacturer: None, manufacturer_part_no: None, ..own };
    if other {
        line = PartLine { supplier: line.supplier, qty: line.qty, unit: line.unit, on_bom: line.on_bom, ..PartLine::default() };
    }
    // The length ordered alone says something where it is not the cable's own.
    let typed = PartLine { qty: line.qty.filter(|q| Some(*q) != run), unit: None, ..line.clone() };
    (!typed.is_blank()).then_some(line)
}

/// Gives `wires` the type `of`, which is the project's already or comes from the library with the header `from`.
///
/// # Errors
/// No such wire.
pub fn for_wires(doc: &Document, wires: &[WireId], of: &Offered, from: Option<&Header>) -> Result<Taken, CmdError> {
    let mut ops = brought(doc, of, from)?;
    ops.extend(crate::wires::commands::wires::wire_type_ops(doc, wires, Some(&of.id))?);
    Ok(Taken { ops, left: of.left.clone() })
}
