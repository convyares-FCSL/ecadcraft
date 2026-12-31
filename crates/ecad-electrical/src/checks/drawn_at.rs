//! Where a connection point is drawn: the page and the place a check, or a row of a list, points at.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{ConnectionPointId, Document, PageId, Pt};

/// The first of `pages` in book order. The project's pages are gone through only when there are several to choose from:
/// this is asked for every wire and connection point.
pub(super) fn first_page(doc: &Document, pages: impl Iterator<Item = PageId>) -> Option<PageId> {
    let pages: BTreeSet<PageId> = pages.collect();
    if pages.len() < 2 {
        return pages.first().copied();
    }
    doc.page_order().iter().find(|p| pages.contains(p)).copied()
}

/// Where a connection point is shown first (book order).
pub(crate) fn connection_point_place(doc: &Document, t: ConnectionPointId) -> (Option<PageId>, Option<Pt>) {
    // A device's point or a drawing aid's (a continuation's).
    let Some(owner) = doc.connection_points().get(&t).map(|x| x.owner.subject()) else { return (None, None) };
    let mut shown: BTreeMap<PageId, Pt> = BTreeMap::new();
    for page in doc.representations_of(owner).map(|(_, r)| r.page).collect::<BTreeSet<_>>() {
        if let Some(at) = ecad_model::connectivity::derive::connection_point_position(doc, page, t) {
            shown.insert(page, at);
        }
    }
    let page = first_page(doc, shown.keys().copied());
    (page, page.and_then(|p| shown.get(&p)).copied())
}
