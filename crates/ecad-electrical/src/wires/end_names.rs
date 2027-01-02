//! A potential's name at the open ends of its lines: drawn past each free end, for a potential whose row asks for it
//! ([`ecad_model::connectivity::wiring::PotentialDef::name_at_ends`]). Worked out on every draw of the page, never stored.

use ecad_model::{Document, PageId, Pt, RouteEnd, RouteId};

use super::joining::{is_quiet, line_potential};
use super::labels::reading_angle;

/// One potential's name at an open end.
#[derive(Debug, Clone, PartialEq)]
pub struct EndName {
    /// The line it ends.
    pub route: RouteId,
    /// Which of its ends: 0 the first, 1 the last.
    pub end: u8,
    /// The end of the text nearest the line, half way up it.
    pub at: Pt,
    /// Radians, within (−90°, 90°].
    pub rotation: f64,
    /// The text ends at `at`, not starts there: the line comes in from its right.
    pub ends_here: bool,
    pub text: String,
}

/// The names at the open ends of `page`, `h` high. A cable end that stops at a reference (`quiet`) is not an open end.
pub fn on_page(doc: &Document, page: PageId, quiet: &[Pt], h: f64) -> Vec<EndName> {
    let table = &doc.settings().wiring.potentials;
    if !table.iter().any(|p| p.name_at_ends) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        if !route.ends.contains(&RouteEnd::Free) {
            continue;
        }
        let Some(text) = line_potential(doc, r).filter(|n| table.iter().any(|p| p.name_at_ends && p.name.as_str() == n)) else { continue };
        let v = &route.points;
        let ends = [(v.first(), v.get(1)), (v.last(), v.len().checked_sub(2).and_then(|i| v.get(i)))];
        for ((end, lands), points) in (0u8..).zip(route.ends).zip(ends) {
            let (RouteEnd::Free, (Some(&at), Some(&from))) = (lands, points) else { continue };
            let len = from.dist(at);
            if !at.is_finite() || !from.is_finite() || len <= 0.0 || is_quiet(doc, quiet, at) {
                continue;
            }
            let out_of = Pt::new((at.x - from.x) / len, (at.y - from.y) / len);
            let rotation = reading_angle(from, at);
            let gap = super::gap(h);
            out.push(EndName {
                route: r,
                end,
                at: Pt::new(at.x + out_of.x * gap, at.y + out_of.y * gap),
                rotation,
                ends_here: out_of.x * rotation.cos() + out_of.y * rotation.sin() < 0.0,
                text: text.clone(),
            });
        }
    }
    out
}
