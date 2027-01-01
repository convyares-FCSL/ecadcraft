//! The pictures the project holds from 3D: which there are, whether one still fits its device, and which devices stand one before the other.

use ecad_model::Document;
use ecad_model::objects::panel::PanelPlacement;

use crate::panel::geometry::{SAME_MM, same_front};
use crate::panel::{Footprint, footprint_size};

/// Whether footprint `f`'s picture from 3D is of the size its device has; `None` for one with no picture. One of another size is drawn as
/// a plain rectangle.
pub fn picture_fits(doc: &Document, f: &Footprint) -> Option<bool> {
    let picture = f.place.in_3d.as_ref()?.shape?.picture;
    Some(same_front(&picture.fits, &footprint_size(doc, f.device).size))
}

/// Whether two footprints that both came from 3D stand one before the other, so that they do not meet though one covers the other.
pub(crate) fn clear_in_depth(a: &PanelPlacement, b: &PanelPlacement) -> bool {
    let reach = |p: &PanelPlacement| {
        let d = p.in_3d.as_ref().filter(|d| d.face == p.face)?;
        let s = d.shape?;
        Some((s.front.0 - s.size.depth?.0, s.front.0))
    };
    // Parts that touch are clear of each other.
    reach(a).zip(reach(b)).is_some_and(|(a, b)| a.1.min(b.1) - a.0.max(b.0) <= SAME_MM)
}

/// Every part view the project names.
pub fn views(doc: &Document) -> std::collections::BTreeSet<ecad_model::objects::underlay::AssetHash> {
    let of_enclosures = doc.enclosures().values().filter_map(|e| e.in_3d.as_ref()).flat_map(|s| s.views());
    of_enclosures.chain(doc.representations().values().flat_map(|r| r.form.views())).collect()
}
