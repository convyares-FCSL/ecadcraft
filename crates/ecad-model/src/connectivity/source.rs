//! The connection points a net is fed from, told from the point and its device alone.
//!
//! # Semantics
//! - A **source** is an output of a power supply or a transformer (either pole, never its earth), or the load side of an
//!   overcurrent protective device ([`crate::objects::devices::ProtectionKind::load_side`]).
//! - It is the device's own stored kind and the point's own role or label that say it: nothing past the device is read.
//!
//! This module excludes what lies further upstream (through contacts, terminals and connectors), which takes a walk over
//! other nets.

use crate::Document;
use crate::document::doc::device::PointRole;
use crate::naming::id::{ConnectionPointId, DeviceId};
use crate::objects::devices::{DeviceType, PowerSupply};

/// The power supply or transformer that connection point `t` is an output of, with which of the two it is.
pub fn supply_output(doc: &Document, t: ConnectionPointId) -> Option<(DeviceId, &PowerSupply)> {
    let point = doc.connection_points.get(&t).filter(|x| x.role == Some(PointRole::Output) && !x.protective_earth)?;
    let c = point.device()?;
    match &doc.devices.get(&c)?.device_type {
        DeviceType::PowerSupply(p) => Some((c, p)),
        _ => None,
    }
}

/// The device that feeds connection point `t` from its own output or load side, if one does.
pub(super) fn source_at(doc: &Document, t: ConnectionPointId) -> Option<DeviceId> {
    if let Some((c, _)) = supply_output(doc, t) {
        return Some(c);
    }
    let point = doc.connection_points.get(&t).filter(|x| !x.protective_earth)?;
    let c = point.device()?;
    let DeviceType::Protection(p) = &doc.devices.get(&c)?.device_type else { return None };
    p.kind().load_side(point.label.as_deref()?).then_some(c)
}
