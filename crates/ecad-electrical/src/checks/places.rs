//! Where a check's subject is on the drawing, and how it is named in a row.

use super::*;
/// Words for a net: its number, or its first device point.
pub(super) fn net_words(doc: &Document, net: &NetData) -> String {
    wiring::net_number(doc, net).unwrap_or_else(|| wires::words::net_points(doc, net).first().cloned().unwrap_or_default())
}

/// The first of `pages` in book order. The project's pages are gone through only when there are several to choose from:
/// this is asked for every wire and connection point.
fn first_page(doc: &Document, pages: impl Iterator<Item = PageId>) -> Option<PageId> {
    let pages: BTreeSet<PageId> = pages.collect();
    if pages.len() < 2 {
        return pages.first().copied();
    }
    doc.page_order().iter().find(|p| pages.contains(p)).copied()
}

/// Where a conductor is: the first page in book order of the routes drawing it
/// ([`wires::routes::routes_of_wire`]) and the midpoint of that route's longest segment, or where a given
/// end is drawn.
pub(crate) fn conductor_place(doc: &Document, c: WireId, end: Option<End>) -> (Option<PageId>, Option<Pt>) {
    if let (Some(e), Some(w)) = (end, doc.wires().get(&c)) {
        let ends = wires::routes::drawn_ends_at(doc, w.end(e));
        let page = first_page(doc, ends.iter().map(|(p, _)| *p));
        return ends.into_iter().find(|(p, _)| Some(*p) == page).map_or((None, None), |(p, a)| (Some(p), Some(a)));
    }
    let routes: Vec<RouteId> = wires::routes::routes_of_wire(doc, c);
    let drawn = || routes.iter().filter_map(|r| doc.routes().get(r));
    let page = first_page(doc, drawn().map(|r| r.page));
    let Some(r) = drawn().find(|r| Some(r.page) == page) else { return (None, None) };
    (Some(r.page), wires::labels::longest_segment(&r.points).map(|(a, b)| Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
}

/// Where a route is: its page and the midpoint of its longest segment, or a given end.
pub(crate) fn route_place(doc: &Document, r: RouteId, end: Option<End>) -> (Option<PageId>, Option<Pt>) {
    let Some(route) = doc.routes().get(&r) else { return (None, None) };
    let v = &route.points;
    let at = match end {
        Some(End::A) => v.first().copied(),
        Some(End::B) => v.last().copied(),
        None => wires::labels::longest_segment(v).map(|(a, b)| Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)),
    };
    (Some(route.page), at)
}

/// A route's sentence: the words of the wire it stands for, else `a wire with no connection point`.
pub(super) fn route_sentence(doc: &Document, r: RouteId) -> Sentence {
    wires::routes::wire_of_route(doc, r).map_or_else(|| Sentence::new("a wire with no connection point"), |w| conductor_sentence(doc, w))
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

/// A conductor's sentence: its cable and core, or its net's number.
pub(super) fn conductor_sentence(doc: &Document, c: WireId) -> Sentence {
    if let Some(k) = doc.cables_of(c).first() {
        let core = doc.cables().get(k).and_then(|x| x.cores.iter().find(|m| m.wire() == Some(c))).and_then(|m| m.label_str().map(str::to_string));
        let tag = crate::cables::cable_title(doc, *k);
        return match core.filter(|c| !c.is_empty()) {
            Some(core) => Sentence::new("Cable {tag} {core}").with("tag", Fill::own(tag)).with("core", Fill::own(core)),
            None => Sentence::new("Cable {tag}").with("tag", Fill::own(tag)),
        };
    }
    let conn = doc.connectivity();
    Sentence::subject(Fill::own(conn.net_of_conductor(c).and_then(|id| conn.net(id)).map(|n| net_words(doc, n)).unwrap_or_default()))
}
