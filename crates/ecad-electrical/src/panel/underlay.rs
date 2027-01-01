//! Background drawings: the rules for which page may take an underlay and how it is fitted there.
//!
//! # Semantics
//! - An underlay goes on any page of the project, at most one per page ([`check_page`]).
//! - A new underlay is fitted into the page's room ([`room`]: inside its frame, above its title block), inside a
//!   margin of [`MARGIN`] mm, at the largest scale of [`scales`] that fits, centred ([`fit`]).
//!
//! Excludes: reading the DXF and drawing it (the engine's).

use std::sync::OnceLock;

use ecad_model::{Document, PageId, Pt, Underlay, UnderlayId};

use crate::CmdError;
use crate::defaults::unlisted;

/// The scales a new underlay is placed at (paper mm per mm of the DXF), largest first: the steps from one sheet size to the
/// next, then those a thing drawn at its full size is shown at.
pub fn scales() -> &'static [f64] {
    static ALL: OnceLock<Vec<f64>> = OnceLock::new();
    unlisted::figures(&unlisted::UNDERLAY_SCALES, &ALL)
}
/// The margin kept free around a fitted underlay inside the page's room, paper millimetres.
pub const MARGIN: f64 = 5.0;
/// The most shapes an underlay's DXF may hold.
pub const MAX_SHAPES: usize = 200_000;

/// Whether `page` can take a new underlay.
///
/// # Errors
/// No such page; a page that has one.
pub fn check_page(doc: &Document, page: PageId) -> Result<(), CmdError> {
    if !doc.pages().contains_key(&page) {
        return Err(CmdError::NotFound(ecad_model::Noun::Page));
    }
    if doc.underlay_on(page).is_some() {
        return Err(CmdError::refused("That page already has a background drawing. Delete it first."));
    }
    Ok(())
}

/// The room an underlay has on `page`, in drawing units: (bottom-left, top-right) of the space inside the
/// frame's margins and above its title block.
pub fn room(doc: &Document, page: PageId) -> (Pt, Pt) {
    use ecad_model::document::sheet;
    let spec = sheet::sheet_of(doc, page);
    let m = sheet::margins_of(doc, page);
    let k = sheet::unit_scale(doc.settings().length_unit);
    let (w, h) = (f64::from(spec.width), f64::from(spec.height));
    let lo = Pt::new(m.left * k, (m.bottom + sheet::keep_out(doc, page)) * k);
    let hi = Pt::new((w - m.right).max(m.left) * k, (h - m.top) * k);
    (lo, Pt::new(hi.x.max(lo.x), hi.y.max(lo.y)))
}

/// Where and at what scale a drawing of `size` (mm) sits on `page`: centred in its [`room`] inside the
/// margin, at the largest of [`scales`] that fits (the smallest when none does).
pub fn fit(doc: &Document, page: PageId, size: [f64; 2]) -> (Pt, f64) {
    let (lo, hi) = room(doc, page);
    let k = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    let (w, h) = (hi.x - lo.x - 2.0 * MARGIN * k, hi.y - lo.y - 2.0 * MARGIN * k);
    let scale = scales().iter().find(|s| size[0] * *s <= w && size[1] * *s <= h).or_else(|| scales().last()).copied().unwrap_or(1.0);
    (centred(doc, page, size, scale), scale)
}

/// Where a drawing of `size` (mm) at `scale` sits centred in `page`'s [`room`].
pub fn centred(doc: &Document, page: PageId, size: [f64; 2], scale: f64) -> Pt {
    let (lo, hi) = room(doc, page);
    Pt::new(lo.x + (hi.x - lo.x - size[0] * scale) / 2.0, lo.y + (hi.y - lo.y - size[1] * scale) / 2.0)
}

/// A scale as people read it: `1:1`, `1:1.41`, `1:5` (at most two decimals, no trailing zeros).
pub fn scale_words(scale: f64) -> String {
    let n = format!("{:.2}", 1.0 / scale);
    format!("1:{}", n.trim_end_matches('0').trim_end_matches('.'))
}

/// The underlay a command names, by its id or by its page.
///
/// # Errors
/// Neither or both given; no underlay there.
pub fn named(doc: &Document, underlay: Option<UnderlayId>, page: Option<PageId>) -> Result<(UnderlayId, Underlay), CmdError> {
    let found = match (underlay, page) {
        (Some(id), None) => doc.underlays().get(&id).map(|u| (id, u.clone())),
        (None, Some(page)) => doc.underlay_on(page).map(|(id, u)| (id, u.clone())),
        _ => return Err(CmdError::input("Give `underlay` or `page`.")),
    };
    found.ok_or_else(|| CmdError::refused("There is no background drawing there."))
}
