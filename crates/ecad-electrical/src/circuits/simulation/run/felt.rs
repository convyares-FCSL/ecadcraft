//! What a device makes of the voltage at its points.

use super::super::model::{Point, Rated, Volts};
use super::super::solve::{CLEAR_VOLTS, Solution};

/// A voltage and what the device is made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Over {
    pub(super) volts: f64,
    pub(super) rated: f64,
}

/// The volts between two points; none when nothing joins them.
pub(super) fn across(now: &Solution, ends: [Point; 2]) -> Volts {
    now.between(ends[0], ends[1]).unwrap_or_default()
}

/// Whether a voltage is at least `part` of what is needed; any clear one, when that is not known.
pub(super) fn is_enough(volts: Volts, rated: Option<f64>, part: f64) -> bool {
    let size = volts.size();
    size >= CLEAR_VOLTS && rated.is_none_or(|rated| size >= part * rated)
}

/// Whether a device can work from what it has between two points: enough, and of the right sort.
pub(super) fn feeds(now: &Solution, ends: [Point; 2], rated: Rated, part: f64) -> bool {
    let volts = across(now, ends);
    wrong_sort(volts, rated.dc).is_none() && is_enough(volts, rated.volts, part)
}

/// The voltage, when it is over `part` of what the device is made for.
pub(super) fn over(volts: Volts, rated: Option<f64>, part: f64) -> Option<Over> {
    let (volts, rated) = (volts.size(), rated?);
    (volts >= CLEAR_VOLTS && volts > part * rated).then_some(Over { volts, rated })
}

/// The voltage, when there is a clear one but under `part` of what the device is made for.
pub(super) fn too_little(volts: Volts, rated: Option<f64>, part: f64) -> Option<Over> {
    let (volts, rated) = (volts.size(), rated?);
    (volts >= CLEAR_VOLTS && volts < part * rated).then_some(Over { volts, rated })
}

/// Whether there is a voltage of the wrong sort: `Some(true)` when DC is needed and it is AC.
pub(super) fn wrong_sort(volts: Volts, needs_dc: Option<bool>) -> Option<bool> {
    needs_dc.filter(|needs| volts.size() >= CLEAR_VOLTS && *needs != is_dc(volts))
}

pub(super) fn is_dc(volts: Volts) -> bool {
    volts.dc.abs() > volts.ac_size()
}
