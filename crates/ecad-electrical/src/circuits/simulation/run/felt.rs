//! What a device makes of the voltage at its points.

use std::collections::BTreeSet;

use super::super::model::{Point, Rated, Volts};
use super::super::solve::{CLEAR_VOLTS, Solution};

/// A voltage and what the device is made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Over {
    pub(super) volts: f64,
    pub(super) rated: f64,
}

/// Two points a device takes its voltage between.
#[derive(Debug, Clone, Copy)]
pub(super) struct Taker {
    pub(super) ends: [Point; 2],
    pub(super) rated: Rated,
    /// They are marked + and -, the first one +.
    polarised: bool,
    /// As [`Felt::least`].
    least: f64,
}

/// What a device has between two of its points, and what it is made for.
#[derive(Debug, Clone, Copy)]
pub(super) struct Felt {
    pub(super) volts: Volts,
    pub(super) rated: Rated,
    pub(super) polarised: bool,
    /// The part of its voltage that a figure of 1 stands for: less than 1 for a motor that can be in star, 0 for what shares its voltage.
    pub(super) least: f64,
}

impl Taker {
    /// `marked`: [`Circuit::polarised`](super::super::model::Circuit::polarised).
    pub(super) fn new(ends: [Point; 2], rated: Rated, marked: &BTreeSet<[Point; 2]>) -> Taker {
        Taker { ends, rated, polarised: marked.contains(&ends), least: 1.0 }
    }

    /// It lies in a loop with something else, so any voltage will do.
    pub(super) fn in_a_loop(self) -> Taker {
        Taker { least: 0.0, ..self }
    }

    pub(super) fn felt(&self, now: &Solution) -> Felt {
        Felt { volts: across(now, self.ends), rated: self.rated, polarised: self.polarised, least: self.least }
    }

    /// Whether it can work from what it has: at least `part` of its voltage, of the right sort and the right way round.
    pub(super) fn feeds(&self, now: &Solution, part: f64) -> bool {
        let felt = self.felt(now);
        felt.is_right() && is_enough(felt.volts, felt.rated.volts, felt.least * part)
    }
}

impl Felt {
    /// Whether it is DC the wrong way round for points that are marked.
    pub(super) fn is_reversed(&self) -> bool {
        self.polarised && is_dc(self.volts) && self.volts.dc <= -CLEAR_VOLTS
    }

    /// Whether it is of the right sort and the right way round.
    pub(super) fn is_right(&self) -> bool {
        wrong_sort(self.volts, self.rated.dc).is_none() && !self.is_reversed()
    }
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
