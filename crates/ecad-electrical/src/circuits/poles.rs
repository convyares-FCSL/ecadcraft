//! The poles of a device, and the points between which it is a load.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::Operator;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document};

/// One pole of a device: its line or common point, and the other side (a change-over has two).
pub(crate) struct Pole {
    pub(crate) a: ConnectionPointId,
    pub(crate) others: Vec<ConnectionPointId>,
    /// A main pole: it carries the load, and switches with the device's other main poles.
    pub(crate) main: bool,
}

/// Point `t`'s label.
pub(crate) fn label(doc: &Document, t: ConnectionPointId) -> &str {
    doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).unwrap_or("")
}

/// Whether pin `label` is a main pole's by IEC 60947: one digit (`1`, `5`) or a letter's (`L1`); an auxiliary's has two digits.
fn is_main(label: &str) -> bool {
    label.parse::<u32>().map_or(true, |n| n < 10)
}

/// The poles of device `c`: those drawn, and by IEC 60947 pin pairs those of a protective device and of any other device
/// a trace crosses by pairs.
pub(crate) fn poles(doc: &Document, c: DeviceId) -> Vec<Pole> {
    use DeviceType as T;
    match doc.devices().get(&c).map(|d| &d.device_type) {
        None | Some(T::TerminalStrip(_) | T::Connector(_) | T::PlcNode(_) | T::PlcSlot(_) | T::Busbar(_)) => return Vec::new(),
        Some(_) => {}
    }
    let mut by_label: BTreeMap<&str, ConnectionPointId> = BTreeMap::new();
    for (t, _) in doc.connection_points_of(c) {
        by_label.entry(label(doc, t)).or_insert(t);
    }
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(_)));
    let mut out: Vec<Pole> = Vec::new();
    for p in crate::references::devices::classify::device(doc, c).poles.into_iter().filter(|p| !p.channel) {
        let mut points = p.points.into_iter();
        if let Some(a) = points.next() {
            let main = p.power || (protects && is_main(label(doc, a)));
            out.push(Pole { a, others: points.collect(), main });
        }
    }
    if protects || crate::circuits::trace::crossed(doc, c) {
        let drawn: BTreeSet<ConnectionPointId> = out.iter().flat_map(|p| p.others.iter().copied().chain([p.a])).collect();
        // Two outputs of a fuse bank or an electronic circuit protector are no pole.
        let outputs = crate::symbols::rules::outputs(doc, c);
        for (l, a) in by_label.iter().filter(|(l, t)| !drawn.contains(t) && !outputs.contains(**l)) {
            if let Some(b) = crate::circuits::trace::pair(l).and_then(|o| by_label.get(o.as_str()).copied())
                && !drawn.contains(&b)
                && label(doc, *a) < label(doc, b)
            {
                out.push(Pole { a: *a, others: vec![b], main: is_main(l) });
            }
        }
    }
    out
}

/// The points between which device `c` is a load: a load's, lamp's or motor's points and a coil's, the protective earth
/// left out; none for any other device.
pub(crate) fn load_points(doc: &Document, c: DeviceId, poles: &[Pole]) -> Vec<ConnectionPointId> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let of_pole = |t: ConnectionPointId| poles.iter().any(|p| p.a == t || p.others.contains(&t));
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
    load_points(doc, c, &if switching { poles(doc, c) } else { Vec::new() })
}
