//! The merge dialog's rules over the document: what a value typed in a
//! conflict's Edit field is stored as, and which devices stand in one place on a panel. The engine's `merging`
//! module runs the merge: these rules live here.
//!
//! This module excludes reading branches, planning and writing the merge.

use crate::CmdError;
use ecad_model::merge::state::Obj;
use ecad_model::{Document, PageId, RepresentationId, Subject};

use crate::panel::geometry::Rect;
use crate::panel::{Footprint, footprint_area};

/// Check a value typed in a conflict's Edit field as an ordinary property edit of that object
/// would be (the property's own rules): `Ok(value)` as stored.
///
/// # Errors
/// The property's own refusal, or an empty value.
pub fn edit_rule(doc: &Document, obj: Obj, key: &str, value: &str) -> Result<String, CmdError> {
    let checked = match obj {
        Obj::Device(c) if crate::properties::commands::is_device_property(ecad_model::ObjectRef::Device(c), key) => {
            crate::devices::json::property_value(doc, key, Some(value))?
        }
        Obj::Wire(c) => match crate::wires::commands::wires::setprop_rule(doc, ecad_model::ObjectRef::Wire(c), key, Some(value))? {
            Some(v) => v,
            None => crate::devices::json::property_value(doc, "", Some(value))?,
        },
        Obj::Cable(c) => match crate::wires::commands::wires::setprop_rule(doc, ecad_model::ObjectRef::Cable(c), key, Some(value))? {
            Some(v) => v,
            None => crate::devices::json::property_value(doc, "", Some(value))?,
        },
        _ => crate::devices::json::property_value(doc, "", Some(value))?,
    };
    checked.ok_or(CmdError::Refused("An Edit value cannot be empty: type one, or keep one side's value.".into()))
}

/// The pairs of one footprint of `ours` and one of `theirs` that stand in one place, as Checks counts it: on one face of one
/// panel, reaching into each other, and not one before the other in 3D.
pub fn in_one_place(doc: &Document, ours: &[RepresentationId], theirs: &[RepresentationId]) -> Vec<(RepresentationId, RepresentationId)> {
    struct Stands {
        own: bool,
        on: (PageId, ecad_model::Face),
        area: Rect,
        f: Footprint,
    }
    let read = |own: bool, id: &RepresentationId| {
        let r = doc.representations().get(id)?;
        let (Subject::Device(device), Some(place)) = (r.subject, r.form.footprint()) else { return None };
        let f = Footprint { rep: *id, device, place: place.clone() };
        Some(Stands { own, on: (r.page, place.face), area: footprint_area(doc, &f), f })
    };
    let mut all: Vec<Stands> = ours.iter().filter_map(|id| read(true, id)).chain(theirs.iter().filter_map(|id| read(false, id))).collect();
    all.sort_by(|x, y| x.on.cmp(&y.on).then(x.area.x0.total_cmp(&y.area.x0)));
    let mut out = Vec::new();
    // From left to right along each face, those not yet passed.
    let mut open: Vec<&Stands> = Vec::new();
    for x in &all {
        open.retain(|y| y.on == x.on && y.area.x1 > x.area.x0);
        for y in open.iter().filter(|y| y.own != x.own) {
            if y.area.overlaps(&x.area) && !crate::panel::from_3d::pictures::clear_in_depth(&x.f.place, &y.f.place) {
                out.push(if x.own { (x.f.rep, y.f.rep) } else { (y.f.rep, x.f.rep) });
            }
        }
        open.push(x);
    }
    out
}
