//! The points between which a device is a load.

use ecad_model::objects::devices::Operator;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document};

use crate::devices::poles::{Poles, Use};

/// Point `t`'s label.
pub(crate) fn label(doc: &Document, t: ConnectionPointId) -> &str {
    doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).unwrap_or("")
}

/// The points between which device `c` is a load: a load's, lamp's or motor's points and a coil's, the protective earth
/// left out; none for any other device.
pub(crate) fn load_points(doc: &Document, c: DeviceId, poles: &Poles) -> Vec<ConnectionPointId> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let of_pole = |t: ConnectionPointId| poles.iter().any(|p| p.used != Use::Electronic && p.points().any(|x| x == t));
    let coil = match &d.device_type {
        DeviceType::Load(_) | DeviceType::Indicator(_) | DeviceType::Motor(_) => false,
        DeviceType::Switching(s) if s.operator != Operator::Manual => true,
        _ => return Vec::new(),
    };
    doc.connection_points_of(c).filter(|(t, x)| !x.protective_earth && !(coil && of_pole(*t))).map(|(t, _)| t).collect()
}

/// [`load_points`] of device `c`, its poles worked out only for a coil's device.
pub(crate) fn sides_of_load(doc: &Document, c: DeviceId) -> Vec<ConnectionPointId> {
    let switching = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Switching(_)));
    load_points(doc, c, &if switching { Poles::of(doc, c) } else { Poles::default() })
}
