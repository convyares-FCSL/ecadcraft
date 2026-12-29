//! A wire drawn over a connection point of a symbol without being joined to it: it looks wired, and is not.
//!
//! # Semantics
//! - A wire passes a point where a straight piece or a corner of its line lies on it and the line does not end on the point.
//! - A point on the wire's own net is wired, whichever line does it: no row.
//! - One row for each symbol a wire passes, at the first of its points there. A line's end on a point is
//!   [`Kind::OpenEnd`]'s, or [`Kind::DrawnAway`]'s.
//!
//! This module reads the document; it changes nothing.

use super::places::{NetNames, conductor_sentence};
use super::*;
use crate::wires::in_line::{Body, Line, passes};

/// The rows of `page`, by its lines and, along each, its symbols.
pub(crate) fn on_page(doc: &Document, page: PageId) -> Vec<Check> {
    let (routes, lines): (Vec<RouteId>, Vec<Line>) = doc.routes_on(page).filter_map(|r| Some((r, Line::of(doc, r)?))).unzip();
    if routes.is_empty() {
        return Vec::new();
    }
    let symbols: Vec<(Body, Vec<ConnectionPointId>)> = doc.representations_on(page).filter_map(|(_, r)| Body::of(doc, r)).collect();
    let bodies: Vec<Body> = symbols.iter().map(|(b, _)| b.clone()).collect();
    let conn = doc.connectivity();
    let names = NetNames::default();
    let mut out = Vec::new();
    for ((l, b), points) in passes(&bodies, &lines) {
        let (Some(r), Some((body, own))) = (routes.get(l).copied(), symbols.get(b)) else { continue };
        let Some(route) = doc.routes().get(&r) else { continue };
        let wire = wires::routes::wire_of_route(doc, r);
        let net = wire.and_then(|w| conn.net_of_conductor(w));
        let loose = |t: &ConnectionPointId| !route.ends.contains(&RouteEnd::Point(*t)) && (net.is_none() || conn.net_of_connection_point(*t) != net);
        let Some((t, at)) = points.iter().filter_map(|i| Some((*own.get(*i)?, *body.points().get(*i)?))).find(|(t, _)| loose(t)) else { continue };
        let point = Fill::name(About::ConnectionPoint(t), wires::words::point_words(doc, t));
        let said = match wire {
            Some(w) => {
                Sentence::new("{wire} runs over {point} and is not connected to it: move the symbol off the wire and back, or draw the wire to it")
                    .with("wire", Fill::own(conductor_sentence(doc, &names, w)))
            }
            None => {
                Sentence::new("A line runs over {point} and is not connected to it: move the symbol off the line and back, or draw the line to it")
            }
        };
        out.push(Check {
            kind: Kind::PassesPoint,
            page: Some(page),
            at: Some(at),
            object: Object::Route(r),
            said: said.with("point", point),
            fix: None,
        });
    }
    out
}
