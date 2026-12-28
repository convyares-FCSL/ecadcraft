//! Where a page is open: the free ends of its lines and the connection points nothing is on.
//!
//! # Semantics
//! - The same rules as the Checks rows Open end, Loose wire and Connection point not connected, so what is ringed on the page
//!   is what the list names: a supply's feed, a line others hang from, a point its symbol leaves quiet and one marked not
//!   used are not open.

use super::nets::{is_feed, is_rail, loose_ends, point_is_open};
use super::*;

/// The open places of `page`, in the order of its lines, then its connection points.
pub fn on_page(doc: &Document, page: PageId) -> Vec<Pt> {
    let mut out = Vec::new();
    for (r, a, b) in crate::wires::routes::route_ends(doc, page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        let loose = loose_ends(route);
        if is_feed(doc, route, &loose) || is_rail(doc, r, &loose) {
            continue;
        }
        out.extend(loose.into_iter().map(|end| if end == End::A { a } else { b }));
    }
    for (t, _, at) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
        if point_is_open(doc, t) && !out.iter().any(|p: &Pt| p.near(at, 1e-6)) {
            out.push(at);
        }
    }
    out
}
