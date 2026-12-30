//! **Custom**: the values typed for one cable, one wire or the gland at one cable end, instead of a type from the list.
//!
//! # Semantics
//! - The values are a style record of the project like any type's, so whatever reads a type reads them too. The record
//!   says it is [`RecordKind::Custom`]: it has no name, is on no list and is never chosen by a rule.
//! - A wire's size and colours are typed on the wire itself, and what goes by them (its amps, resistance and part number) is
//!   in the line of that size ([`WIRE_LINE`]).
//! - It belongs to the one object that uses it. A copied object names the same record until either is edited: the edit
//!   gives it a record of its own first ([`crate::styles::commands::custom`]).
//! - It goes when nothing uses it ([`follow`], a pass of every edit and merge).
//! - What is blank gives no result where it would be used, and no check says so.

use ecad_model::objects::styles::{RecordKind, StyleBody, StyleRecord};
use ecad_model::registry::styles::{Catalogue, is_custom};
use ecad_model::{CableId, Document, IdAllocator, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRef, WireId};

use crate::cables::Side;

/// The word that picks it where a type's name is typed (any case).
pub const WORD: &str = "custom";

/// Whether `text` picks **Custom**.
pub fn is_word(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case(WORD)
}

/// The catalogues whose lists offer **Custom**.
static CATALOGUES: [&Catalogue; 3] = [&super::cable::CATALOGUE, &super::wire::CATALOGUE, &super::gland::CATALOGUE];

/// Whether the lists of `cat` offer **Custom**.
pub fn offered(cat: &Catalogue) -> bool {
    CATALOGUES.iter().any(|c| c.catalogue == cat.catalogue)
}

/// What takes a type from a list that offers **Custom**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// A cable's cable type.
    Cable(CableId),
    /// The gland type at a cable's end.
    Gland(CableId, Side),
    /// A wire's wire type.
    Wire(WireId),
}

impl On {
    /// The catalogue its type is of.
    pub fn catalogue(self) -> &'static Catalogue {
        match self {
            On::Cable(_) => &super::cable::CATALOGUE,
            On::Gland(..) => &super::gland::CATALOGUE,
            On::Wire(_) => &super::wire::CATALOGUE,
        }
    }

    /// The type it names itself.
    pub fn type_of(self, doc: &Document) -> Option<StyleRef> {
        match self {
            On::Cable(k) => doc.cables().get(&k)?.cable_type.clone(),
            On::Gland(k, side) => side.plan(&doc.cables().get(&k)?.ends).gland.picked().cloned(),
            On::Wire(w) => doc.wires().get(&w)?.wire_type.clone(),
        }
    }

    /// The values typed for it, when it has its own.
    pub fn values(self, doc: &Document) -> Option<StyleRef> {
        self.type_of(doc).filter(|id| is_custom(doc, self.catalogue(), id))
    }
}

/// Whether cable `k` has values of its own (**Custom**) and its shield is typed neither there nor on the cable.
pub(crate) fn shield_unsaid(doc: &Document, k: CableId) -> bool {
    let Some(id) = On::Cable(k).values(doc) else { return false };
    let record = ecad_model::objects::styles::record(doc, StyleLayer::Project, StyleCatalogue::Cable, &id);
    doc.cables().get(&k).is_some_and(|c| c.shield.is_none())
        && record.is_some_and(|r| ecad_model::registry::styles::record_text(r, super::cable::TYPE_SHIELD).is_none())
}

/// The op making a custom record holding `body`, pushed on `ops`; its reference.
pub(crate) fn make(ids: &mut IdAllocator, body: StyleBody, ops: &mut Vec<Op>) -> StyleRef {
    let id = StyleRef::Own(ids.fresh::<u128>());
    let catalogue = body.catalogue();
    ops.push(Op::SetStyle { layer: StyleLayer::Project, catalogue, id: id.clone(), before: None, after: Some(StyleRecord::custom(body)) });
    id
}

/// How many cables, wires or cable ends use `id` of `cat`.
pub(crate) fn uses(doc: &Document, cat: &Catalogue, id: &StyleRef) -> usize {
    let users = super::explicit_users(doc, cat, id);
    if cat.catalogue != StyleCatalogue::Gland {
        return users.len();
    }
    // The index names a cable once, whichever of its ends has it.
    let ends = |o: &ObjectRef| match o {
        ObjectRef::Cable(k) => Side::BOTH.into_iter().filter(|s| On::Gland(*k, *s).type_of(doc).as_ref() == Some(id)).count(),
        _ => 0,
    };
    users.iter().map(|(_, o)| ends(o)).sum()
}

/// The ops deleting the custom records nothing uses any more, on the document after an edit's ops.
pub fn follow(doc: &Document) -> Vec<Op> {
    let mut out = Vec::new();
    for cat in CATALOGUES {
        let Some(records) = ecad_model::objects::styles::layer_of(doc, StyleLayer::Project).and_then(|l| l.get(&cat.catalogue)) else { continue };
        for (id, r) in records.iter().filter(|(_, r)| r.kind == RecordKind::Custom) {
            if super::explicit_users(doc, cat, id).is_empty() {
                out.push(Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: id.clone(), before: Some(r.clone()), after: None });
            }
        }
    }
    out
}

/// A value of a wire with **Custom** that is not a field of a wire type: its key, its name, and the kind of text.
pub const WIRE_LINE: [(&str, &str); 5] = [
    ("size", "Size"),
    ("colours", "Colours"),
    ("manufacturer_part_no", "Manufacturer Part No"),
    ("amps", "Amps (A)"),
    ("resistance", "Resistance (\u{3a9}/km)"),
];

/// What wire `w` has of [`WIRE_LINE`] value `key`, as typed: the size and colours on the wire itself, the others of its size
/// in its own values.
pub fn wire_line_value(doc: &Document, w: WireId, key: &str) -> Option<String> {
    let wire = doc.wires().get(&w)?;
    let draw = super::wire::wire_draw(doc, w);
    let figures = || super::figures::Figures::of_draw(doc, &draw);
    match key {
        "size" => wire.size.map(|s| s.to_string()),
        "colours" => wire.colours.as_ref().map(ToString::to_string),
        "manufacturer_part_no" => draw.part_no(doc),
        "amps" => figures().amps().map(|a| a.to_string()),
        "resistance" => figures().resistance().map(|r| r.to_string()),
        _ => None,
    }
}

/// Sets the values of [`WIRE_LINE`] in `given` for wire `w`, whose own type is the record `body` is of: the wire's size and
/// colours (as they are after it), and the line of that size.
///
/// # Errors
/// A value that does not read, or a figure or part number with no size, or no colour, to be of.
pub(crate) fn set_wire_line(
    doc: &Document, w: WireId, given: &[(String, Option<String>)], body: &mut ecad_model::objects::styles::WireType,
) -> Result<ecad_model::Wire, crate::CmdError> {
    use crate::CmdError;
    use ecad_model::geometry::units::{Amps, OhmsPerKm};
    use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine};
    let mut wire = doc.wires().get(&w).ok_or(CmdError::NotFound(ecad_model::Noun::Wire))?.clone();
    let value = |key: &str| given.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_deref().map(str::trim).filter(|v| !v.is_empty()));
    if let Some(v) = value("size") {
        wire.size = v.map(crate::wires::minimum::read).transpose()?;
    }
    if let Some(v) = value("colours") {
        wire.colours = v.map(crate::wires::minimum::read_colour).transpose()?;
    }
    let (part, amps, resistance) = (value("manufacturer_part_no"), value("amps"), value("resistance"));
    if part.is_none() && amps.is_none() && resistance.is_none() {
        return Ok(wire);
    }
    let draw = super::wire::wire_draw(doc, w);
    let size = wire
        .size
        .or(draw.cross_section.map(|(s, _)| s))
        .ok_or_else(|| CmdError::refused("Give the wire a size first: its figures are those of a size."))?;
    let mut line = body.sizes.line(size).cloned().unwrap_or_else(|| SizeLine::new(size));
    let figure = |v: Option<&str>| {
        let read = |t: &str| ecad_model::objects::devices::reading::decimal(t).filter(|x| *x > 0.0);
        v.map(|t| read(t).ok_or_else(|| CmdError::refused(format!("{t:?} is no number above 0.")))).transpose()
    };
    if let Some(v) = amps {
        line.amps = figure(v)?.map(Amps);
    }
    if let Some(v) = resistance {
        line.resistance = figure(v)?.map(OhmsPerKm);
    }
    if let Some(v) = part {
        let colours = wire.colours.clone().or(draw.colour.map(|(c, _)| c));
        let colours = colours.ok_or_else(|| CmdError::refused("Give the wire a colour first: a part number is that of a size in a colour."))?;
        let no = v.map(ecad_model::naming::text::Text::new).transpose().map_err(|e| CmdError::refused(format!("{e}.")))?;
        let mut of_colour = line.colour(&colours).cloned().unwrap_or_else(|| SizeColour::new(colours));
        of_colour.manufacturer_part_no = no;
        line.colours.retain(|c| c.colours != of_colour.colours);
        if of_colour.manufacturer_part_no.is_some() || of_colour.supplier_part_no.is_some() {
            line.colours.push(of_colour);
        }
    }
    if line == SizeLine::new(size) {
        body.sizes.remove(size);
    } else {
        body.sizes.put(line).map_err(|e| CmdError::refused(format!("{e}.")))?;
    }
    Ok(wire)
}
