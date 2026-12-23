//! Wiring that can't work: a load or a contact with both sides on one net.
//!
//! These are facts of the circuit, read from typed device types, drawn poles and nets; nothing is read from a tag or a
//! description, and no rule knows a particular device. A row says something is wrong; no row does not say the wiring is
//! right: what each check does not see is in the user guide (`docs/user/checks.md`).
//!
//! # Semantics
//! - **A load shorted** ([`device_shorts`]): a coil, lamp or other load with two points (the protective earth not
//!   counted), or a motor with three winding points, with two of them on one net. A load with more points is not
//!   judged: two of them may belong together.
//! - **A contact bypassed**: pole by pole, both sides of one pole on one net; a change-over's common against each side.
//!   Poles in series or in parallel share nets between them, never across one pole.
//! - Two points the symbol itself bridges are one point of the device, never a fault.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::Operator;
use ecad_model::{DeviceType, NetData};

use super::places::connection_point_place;
use super::*;

/// One pole of a device: its line or common point, and the other side (a change-over has two).
struct Pole {
    a: ConnectionPointId,
    others: Vec<ConnectionPointId>,
}

/// Point `t`'s label.
fn label(doc: &Document, t: ConnectionPointId) -> &str {
    doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).unwrap_or("")
}

/// The poles of device `c`: those drawn, and by IEC 60947 pin pairs those of a protective device and of any other device
/// a trace crosses by pairs.
fn poles(doc: &Document, c: DeviceId) -> Vec<Pole> {
    let mut by_label: BTreeMap<&str, ConnectionPointId> = BTreeMap::new();
    for (t, _) in doc.connection_points_of(c) {
        by_label.entry(label(doc, t)).or_insert(t);
    }
    let mut out: Vec<Pole> = Vec::new();
    for p in crate::references::devices::classify::device(doc, c).poles {
        let mut points = p.labels.iter().filter_map(|l| by_label.get(l.as_str()).copied());
        if let Some(a) = points.next() {
            out.push(Pole { a, others: points.collect() });
        }
    }
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(_)));
    if protects || crate::circuits::trace::crossed(doc, c) {
        let drawn: BTreeSet<ConnectionPointId> = out.iter().flat_map(|p| p.others.iter().copied().chain([p.a])).collect();
        for (l, a) in by_label.iter().filter(|(_, t)| !drawn.contains(t)) {
            if let Some(b) = crate::circuits::trace::pair(l).and_then(|o| by_label.get(o.as_str()).copied())
                && !drawn.contains(&b)
                && label(doc, *a) < label(doc, b)
            {
                out.push(Pole { a: *a, others: vec![b] });
            }
        }
    }
    out
}

/// The points between which device `c` is a load: a load's, lamp's or motor's points and a coil's, the protective earth
/// left out; none for any other device.
fn load_points(doc: &Document, c: DeviceId, poles: &[Pole]) -> Vec<ConnectionPointId> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let of_pole = |t: ConnectionPointId| poles.iter().any(|p| p.a == t || p.others.contains(&t));
    let coil = match &d.device_type {
        DeviceType::Load(_) | DeviceType::Indicator(_) | DeviceType::Motor(_) => false,
        DeviceType::Switching(s) if s.operator != Operator::Manual => true,
        _ => return Vec::new(),
    };
    doc.connection_points_of(c).filter(|(t, x)| !x.protective_earth && !(coil && of_pole(*t))).map(|(t, _)| t).collect()
}

fn net_of(doc: &Document, t: ConnectionPointId) -> Option<(NetKey, &NetData)> {
    let conn = doc.connectivity();
    conn.net_of_connection_point(t).and_then(|n| Some((n, conn.net(n)?)))
}

/// Whether device `c`'s symbol joins its points `a` and `b` inside.
fn bridged_inside(doc: &Document, c: DeviceId, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let key = |t| doc.connection_points().get(&t).and_then(|x| x.key.as_ref());
    let (Some(a), Some(b)) = (key(a), key(b)) else { return false };
    let def = doc.devices().get(&c).and_then(|d| d.definition).and_then(|d| doc.definitions().get(&d));
    def.is_some_and(|d| d.bridges.iter().any(|g| g.contains(a) && g.contains(b)))
}

/// Whether points `a` and `b` of device `c` are on one net, joined outside it.
fn joined(doc: &Document, c: DeviceId, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let (na, nb) = (net_of(doc, a), net_of(doc, b));
    na.is_some() && na.map(|n| n.0) == nb.map(|n| n.0) && !bridged_inside(doc, c, a, b)
}

/// The rows of device `c`: a load with two of its points on one net, a pole with both sides on one net.
pub(super) fn device_shorts(doc: &Document, c: DeviceId) -> Vec<Check> {
    let mut out = Vec::new();
    let poles = poles(doc, c);
    let points = load_points(doc, c, &poles);
    if poles.is_empty() && points.len() < 2 {
        return out;
    }
    let tag = || crate::devices::tags::tag_words(doc, c);
    let row = |kind, t, said| {
        let (page, at) = connection_point_place(doc, t);
        Check { kind, page, at, object: Object::ConnectionPoint(t), said, fix: None }
    };
    let motor = crate::devices::supply::motor_of(doc, c).is_some();
    if points.len() == 2 || (motor && points.len() == 3) {
        for (i, a) in points.iter().enumerate() {
            for b in points.iter().skip(i + 1).filter(|b| joined(doc, c, *a, **b)) {
                let s = if motor {
                    Sentence::new("{tag}: {a} and {b} are on one net")
                } else {
                    Sentence::new("{tag}: {a} and {b} are on one net, so it can never work")
                };
                let said = s.with("tag", tag()).with("a", label(doc, *a).to_string()).with("b", label(doc, *b).to_string());
                out.push(row(Kind::LoadShorted, *a, said));
            }
        }
    }
    for p in &poles {
        for b in p.others.iter().filter(|b| joined(doc, c, p.a, **b)) {
            let said = Sentence::new("{tag}:{a}-{b} is bypassed: both sides are on one net")
                .with("tag", tag())
                .with("a", label(doc, p.a).to_string())
                .with("b", label(doc, *b).to_string());
            out.push(row(Kind::ContactBypassed, p.a, said));
        }
    }
    out
}

/// The devices with two or more points on net `net`: the ones it could short.
pub(super) fn on_twice(doc: &Document, net: &NetData) -> BTreeSet<DeviceId> {
    let mut once = BTreeSet::new();
    net.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()).filter(|c| !once.insert(*c)).collect()
}
