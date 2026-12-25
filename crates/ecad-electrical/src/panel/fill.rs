//! A trunking run's fill, estimated from the devices beside it: there is no routing, so a wire counts
//! for a run when a connection point at either end belongs to a device whose footprint lies within the
//! standard's reach of the run, on the same face.
//!
//! # Semantics
//! - A wire's area is its outer diameter squared × π/4; the diameter comes from the standard's table by
//!   the wire's cross-section (its own, else its wire type's). A wire whose cross-section has no
//!   diameter in the table, or that has none at all, makes the fill `no data` and is listed by its
//!   cross-section.
//! - Fill is the wires' areas over width × depth, in whole per cent.
//! - The suggested size is the smallest of the standard's sizes, same depth first, then deeper, whose
//!   fill is under the limit.
//!
//! This module records nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::wire::WireSize;
use ecad_model::{ConnectionPointOwner, DeviceId, Document, EnclosureId, PanelItemId, WireId};

use crate::panel::geometry::item_rect;
use crate::panel::{footprint_area, footprints};

/// A trunking run's estimated fill.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub run: PanelItemId,
    /// The wires counted, in ID order.
    pub wires: Vec<WireId>,
    /// Whole per cent; `None` while a counted wire has no outer diameter.
    pub percent: Option<u32>,
    /// The run's limit: its own, else the standard's.
    pub limit: f64,
    /// Cross-sections (as written, `none` when unknown) with no outer diameter in the standard.
    pub missing: BTreeSet<String>,
    /// The smallest standard size whose fill would be under the limit, when this one is over it.
    pub suggested: Option<(f64, f64)>,
}

impl Fill {
    /// Whether the estimate is over the limit.
    pub fn is_over(&self) -> bool {
        self.percent.is_some_and(|p| f64::from(p) > self.limit)
    }
}

/// The word a wire with no cross-section is listed under.
pub const NO_SIZE: &str = "none";

/// The fill of every trunking run of enclosure `e`, in ID order: one pass over the wires.
pub fn fills(doc: &Document, e: EnclosureId) -> Vec<Fill> {
    let reach = crate::defaults::panel::reach(doc);
    let table = crate::defaults::panel::outer_diameter_table(doc);
    let sizes = crate::defaults::panel::sizes(doc);
    let default_limit = crate::defaults::panel::fill_limit(doc);
    let placed: Vec<_> = footprints(doc, e).into_iter().map(|f| (f.device, f.place.face, footprint_area(doc, &f))).collect();
    let runs: Vec<_> = doc
        .panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == e)
        .filter_map(|(id, it)| match &it.kind {
            PanelItemKind::Trunking { width, depth, fill_limit, .. } => {
                let area = item_rect(&it.kind)?;
                let beside: BTreeSet<DeviceId> =
                    placed.iter().filter(|(_, f, r)| *f == it.face && r.gap(&area) <= reach).map(|(d, _, _)| *d).collect();
                Some((*id, width.0, depth.0, fill_limit.map_or(default_limit, |p| p.0), beside))
            }
            _ => None,
        })
        .collect();
    if runs.is_empty() {
        return Vec::new();
    }
    let owner = |cp| match doc.connection_points().get(&cp).map(|c| c.owner) {
        Some(ConnectionPointOwner::Device(d)) => Some(d),
        _ => None,
    };
    let draws = crate::styles::wire::WireDraws::new(doc);
    let mut by_run: BTreeMap<PanelItemId, Vec<WireId>> = BTreeMap::new();
    let mut size_of: BTreeMap<WireId, Option<f64>> = BTreeMap::new();
    for (w, wire) in doc.wires() {
        let ends = wire.ends.map(owner);
        let mut counted = false;
        for (run, _, _, _, beside) in &runs {
            if ends.iter().flatten().any(|d| beside.contains(d)) {
                by_run.entry(*run).or_default().push(*w);
                counted = true;
            }
        }
        if counted {
            let size = draws.draw(doc, *w).cross_section.and_then(|(t, _)| WireSize::parse(&t)).and_then(|s| s.mm2());
            size_of.insert(*w, size);
        }
    }
    runs.into_iter()
        .map(|(run, width, depth, limit, _)| {
            let wires = by_run.remove(&run).unwrap_or_default();
            let mut area = 0.0;
            let mut missing = BTreeSet::new();
            for w in &wires {
                let size = size_of.get(w).copied().flatten();
                match size.and_then(|s| table.iter().find(|(a, _)| (a - s).abs() < 1e-9).map(|(_, d)| *d)) {
                    Some(d) => area += d * d * std::f64::consts::PI / 4.0,
                    None => {
                        missing.insert(size.map_or_else(|| NO_SIZE.to_string(), |s| s.to_string()));
                    }
                }
            }
            let percent = missing.is_empty().then(|| percent_of(area, width, depth));
            let over = percent.is_some_and(|p| f64::from(p) > limit);
            let suggested = if over { suggest(&sizes, area, depth, limit) } else { None };
            Fill { run, wires, percent, limit, missing, suggested }
        })
        .collect()
}

fn percent_of(area: f64, width: f64, depth: f64) -> u32 {
    let p = (area / (width * depth) * 100.0).round();
    if p.is_finite() && p >= 0.0 { p.min(f64::from(u32::MAX)) as u32 } else { 0 }
}

/// The smallest size whose fill is within `limit`: sizes of depth `depth` first, then deeper ones, each
/// by area.
fn suggest(sizes: &[(f64, f64)], area: f64, depth: f64, limit: f64) -> Option<(f64, f64)> {
    let fits = |(w, d): &(f64, f64)| f64::from(percent_of(area, *w, *d)) <= limit;
    let by_area = |a: &&(f64, f64), b: &&(f64, f64)| (a.0 * a.1).total_cmp(&(b.0 * b.1));
    let same = sizes.iter().filter(|(_, d)| (d - depth).abs() < 1e-9).filter(|s| fits(s)).min_by(by_area);
    same.or_else(|| sizes.iter().filter(|(_, d)| *d > depth).filter(|s| fits(s)).min_by(by_area)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_suggested_size_keeps_the_depth_first() {
        let sizes = [(40.0, 60.0), (60.0, 60.0), (60.0, 80.0), (100.0, 60.0)];
        // 1800 mm² of wire: 60 × 60 is 50 %, 40 × 60 is 75 %.
        assert_eq!(suggest(&sizes, 1800.0, 60.0, 50.0), Some((60.0, 60.0)));
        assert_eq!(suggest(&sizes, 3000.0, 60.0, 50.0), Some((100.0, 60.0)));
        assert_eq!(suggest(&sizes, 4000.0, 60.0, 50.0), None);
    }
}
