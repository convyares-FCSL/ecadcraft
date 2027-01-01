//! The readings of a device's poles and contacts that only this crate asks, for the test that puts one device to every reading
//! (`references::poles` of `ecad-mcp`). Built only with the `test-counts` feature.

use ecad_model::{ConnectionPointId, DeviceId, Document};

use crate::circuits::{paths::Paths, trace};
use crate::devices::poles::Poles;

/// The poles and contacts of device `c` as the wiring checks read them: the line or common point of each, and the points across.
pub fn poles_checked(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, Vec<ConnectionPointId>)> {
    super::miswired::contacts(&Poles::of(doc, c)).map(|p| (p.a, p.others.clone())).collect()
}

/// The contacts of device `c` as the check of test pulses follows them: the points of each, the common of a change-over first.
pub fn contacts_followed(doc: &Document, c: DeviceId) -> Vec<Vec<ConnectionPointId>> {
    super::pulses::contacts(&Paths::new(doc), c).iter().map(|p| p.points().collect()).collect()
}

/// The points that the trace of what protects a wire goes on to from point `t`; none where it ends.
pub fn followed_from(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    match trace::step(&Paths::new(doc), t) {
        trace::Step::Cross(to) => to,
        trace::Step::Found(..) | trace::Step::Stop => Vec::new(),
    }
}
