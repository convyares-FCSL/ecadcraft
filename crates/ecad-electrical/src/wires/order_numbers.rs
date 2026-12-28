//! Wire order on the page: at each device a line lands on, the place its connection point has in the order its net is
//! wired in ([`Run`]), counted from 1. A branch says where it comes from too: `2→5` is the fifth, wired from the second.
//! Derived on every draw while Wire order is shown, never stored.
//!
//! A net of two points has one wire and no order to show. Each net on the page is read once.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wire_run::Run;
use ecad_model::naming::id::NetId;
use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, Document, PageId, Pt, RouteId};

/// How far along the line from the connection point a number stands, in millimetres.
const ALONG: f64 = 2.5;

/// The number at end `end` of route `route`.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderNumber {
    pub route: RouteId,
    pub end: u8,
    /// Half way up the text: its middle beside an upright line's left, or above any other line.
    pub at: Pt,
    /// The text ends at `at`; else it is centred on it.
    pub ends_here: bool,
    pub text: String,
}

/// What each connection point of net `net` shows; empty for a net of one wire.
pub fn numbers(doc: &Document, net: NetId) -> BTreeMap<ConnectionPointId, String> {
    let stops = Run::of(doc, net).stops;
    if stops.len() < 3 {
        return BTreeMap::new();
    }
    let place: BTreeMap<ConnectionPointId, usize> = (1..).zip(&stops).map(|(n, s)| (s.point, n)).collect();
    (1..)
        .zip(&stops)
        .map(|(n, s)| match s.from.and_then(|f| place.get(&f)) {
            Some(from) if from + 1 != n => (s.point, format!("{from}\u{2192}{n}")),
            _ => (s.point, n.to_string()),
        })
        .collect()
}

/// The numbers on `page`, `h` high.
pub fn on_page(doc: &Document, page: PageId, h: f64) -> Vec<OrderNumber> {
    let mut nets: BTreeMap<NetId, BTreeMap<ConnectionPointId, String>> = BTreeMap::new();
    let mut done: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let mut out = Vec::new();
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        let v = &route.points;
        let ends = [(v.first(), v.get(1)), (v.last(), v.len().checked_sub(2).and_then(|i| v.get(i)))];
        for ((end, lands), points) in (0u8..).zip(route.ends).zip(ends) {
            let (RouteEnd::Point(t), (Some(&at), Some(&next))) = (lands, points) else { continue };
            let Some(net) = doc.ends_at(t).first().and_then(|(w, _)| doc.wires().get(w)).map(|w| w.net) else { continue };
            let Some(text) = nets.entry(net).or_insert_with(|| numbers(doc, net)).get(&t) else { continue };
            let len = at.dist(next);
            if !at.is_finite() || !next.is_finite() || len <= 0.0 || !done.insert(t) {
                continue;
            }
            let (ux, uy) = ((next.x - at.x) / len, (next.y - at.y) / len);
            let along = Pt::new(at.x + ux * ALONG.min(len), at.y + uy * ALONG.min(len));
            let (upright, gap) = (uy.abs() > ux.abs(), super::gap(h));
            let at = if upright { Pt::new(along.x - gap, along.y) } else { Pt::new(along.x, along.y + gap + h / 2.0) };
            out.push(OrderNumber { route: r, end, at, ends_here: upright, text: text.clone() });
        }
    }
    out
}
