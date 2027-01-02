//! Who uses a style: the objects that name it, those it reaches through a project's choices, and the pages an edit of it changes.

use crate::styles::{cable, gland, plcpart};
use ecad_model::objects::parts::PART_TYPE_KEY;
use ecad_model::objects::styles::{StyleCatalogue, StyleRef};
use ecad_model::registry::Scope;
use ecad_model::registry::data::Registry;
use ecad_model::registry::styles::{Catalogue, Count, Reach, chosen};
use ecad_model::{Document, ObjectRef, Op, PageId, Subject};
use std::collections::BTreeSet;

/// Who uses style `id` of `cat`. Explicit users come from the document's style-choice index and
/// the location boxes; implicit ones are counted from the resolved choices, one
/// pass over the kind of object the catalogue styles. Asked for one style at a time (a selected
/// row, a consequence line), never per frame.
pub fn users(doc: &Document, cat: &Catalogue, id: &StyleRef) -> Count {
    let value = id.text();
    let mut c = Count::default();
    // A cable's type is its field (cables have no registry level).
    if cat.catalogue == StyleCatalogue::Cable {
        c.explicit = doc.style_users(cable::CABLE_TYPE, &value).count();
    }
    // So is a gland picked on a cable's end.
    if cat.catalogue == StyleCatalogue::Gland {
        c.explicit = doc.style_users(gland::PICKED, &value).count();
        let chosen = |k: &ecad_model::CableId| {
            let at = |side| matches!(crate::cables::glands::at(doc, *k, side), Some(crate::cables::glands::AtEnd::Chosen(g)) if g == *id);
            crate::cables::Side::BOTH.into_iter().any(at)
        };
        c.implicit = doc.cables().keys().filter(|k| chosen(k)).count();
    }
    // And an accessory's listed part type.
    if cat.catalogue == StyleCatalogue::PartType {
        c.explicit = doc.style_users(PART_TYPE_KEY, &value).count();
    }
    // A PLC part is used by the slots that have its number.
    if cat.catalogue == StyleCatalogue::PlcPart {
        c.explicit = plcpart::slots_of(doc, id).count();
    }
    // A wire takes its potential's type where it has none of its own.
    if cat.catalogue == StyleCatalogue::Wire {
        c.implicit = crate::wires::draws::given_type(doc, id);
    }
    for entry in (cat.choices)() {
        c.explicit += doc.style_users(entry.key, &value).count();
        c.implicit += (cat.implicit)(doc, entry, id);
    }
    c.explicit += box_users(doc, cat.catalogue, id).len();
    c
}

/// The location boxes whose own style is `id` (a box is a drawing aid, so it is not
/// in the document's style-choice index). Empty for other catalogues. Boxes
/// are few: one pass over the aids.
pub fn box_users(doc: &Document, catalogue: StyleCatalogue, id: &StyleRef) -> Vec<ecad_model::AidId> {
    if catalogue != StyleCatalogue::Location {
        return Vec::new();
    }
    doc.aids().iter().filter(|(_, a)| a.as_box().and_then(|b| b.style.as_ref()) == Some(id)).map(|(a, _)| *a).collect()
}

/// The explicit users of `id` (any choice key of `cat`), through the index.
pub fn explicit_users(doc: &Document, cat: &Catalogue, id: &StyleRef) -> Vec<(&'static str, ObjectRef)> {
    let value = id.text();
    let mut out = Vec::new();
    // A cable's type is its field (cables have no registry level).
    if cat.catalogue == StyleCatalogue::Cable {
        out.extend(doc.style_users(cable::CABLE_TYPE, &value).map(|o| (cable::CABLE_TYPE, o)));
    }
    if cat.catalogue == StyleCatalogue::Gland {
        out.extend(doc.style_users(gland::PICKED, &value).map(|o| (gland::PICKED, o)));
    }
    if cat.catalogue == StyleCatalogue::PartType {
        out.extend(doc.style_users(PART_TYPE_KEY, &value).map(|o| (PART_TYPE_KEY, o)));
    }
    for entry in (cat.choices)() {
        out.extend(doc.style_users(entry.key, &value).map(|o| (entry.key, o)));
    }
    out
}

/// The pages an object is drawn on.
fn pages_of(doc: &Document, o: ObjectRef, out: &mut BTreeSet<PageId>) {
    match o {
        ObjectRef::Device(c) => out.extend(doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page)),
        ObjectRef::Wire(c) => out.extend(crate::wires::routes::wire_pages(doc, c)),
        ObjectRef::Cable(c) => out.extend(doc.representations_of(Subject::Cable(c)).map(|(_, r)| r.page)),
        ObjectRef::Page(p) => {
            out.insert(p);
        }
        ObjectRef::Project | ObjectRef::Standard => {}
    }
}

/// The pages a style op changes the look of, or `None` for every page. `None`
/// for an op this module does not cover, and for a catalogue `registry` does not declare.
pub fn pages_touched(doc: &Document, registry: &Registry, op: &Op) -> Option<BTreeSet<PageId>> {
    match op {
        Op::SetStandard { before, after } => (before == after).then(BTreeSet::new),
        // A name and a version show on the Standard page only.
        Op::SetLibrary { before: Some(before), after: Some(after), .. } => (before.copy == after.copy).then(BTreeSet::new),
        Op::SetStyle { catalogue, id, .. } => {
            // What the project keeps of a part is drawn by the devices that have it, which have its values themselves.
            if *catalogue == StyleCatalogue::Part {
                return Some(BTreeSet::new());
            }
            let cat = registry.catalogue(*catalogue)?;
            if *catalogue == StyleCatalogue::Wire {
                return Some(crate::wires::draws::pages_of_type(doc, id));
            }
            let mut out = match (cat.reach)(doc, op, id) {
                Reach::Only(pages) => return Some(pages),
                Reach::Every => return None,
                Reach::Also(pages) => pages,
            };
            // A style the project (or standard, or built-in) choice resolves to is on every page.
            if (cat.choices)().iter().any(|e| chosen(doc, e, Scope::project()) == *id) {
                return None;
            }
            for (_, o) in explicit_users(doc, cat, id) {
                pages_of(doc, o, &mut out);
            }
            Some(out)
        }
        _ => None,
    }
}
