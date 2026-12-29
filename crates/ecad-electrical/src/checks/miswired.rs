//! Wiring that can't work: a load or a contact with both sides on one net, a supply that goes nowhere, a strip's terminals
//! of one potential that were never linked, a supply's two outputs joined.
//!
//! These are facts of the circuit, read from typed device types, drawn poles and nets; nothing is read from a tag or a
//! description, and no rule knows a particular device. A row says something is wrong; no row does not say the wiring is
//! right: what each check does not see is in the user guide (`docs/user/checks/wiring.md`).
//!
//! # Semantics
//! - **A load shorted** ([`device_shorts`]): a coil, lamp or other load with two points (the protective earth not
//!   counted), or a motor with three winding points, with two of them on one net. With more points, two of them may belong
//!   together, so only what can never work is one: both ends of one winding (`A1`-`A2` of two coils `A` and `B`), two line
//!   ends of a motor with six (`U1`-`V1`), or all of its points on one net.
//! - **A contact bypassed**: pole by pole, both sides of one pole on one net; a change-over's common against each side.
//!   Poles in series or in parallel share nets between them, never across one pole.
//! - **A supply that goes nowhere** ([`dead_ends`]): a pole with a wire on one side and nothing on the other, while another
//!   pole of the device is wired through; the wired side carries a line or return potential or traces to a supply, and
//!   traced on ([`reach`]) it comes to nothing the trace can't judge. When it also feeds a load, only a main pole has the
//!   row: the main poles of a device switch together, so one left open is a phase lost, but a spare auxiliary contact is
//!   often commoned with the others.
//! - **Not linked** ([`strip_links`]): on one strip, terminals of one potential on separate nets, one of them fed and the
//!   other coming only to loads. An earth, a net of mixed potentials, one with a wire number of its own fixed by hand and
//!   one with a feed of its own are not this. A free line end does not count as a feed. The + and - of a sensor and of a PLC
//!   slot are loads; their other points can't be judged.
//! - **A supply's outputs joined**: a power supply, battery or transformer with outputs of two names (`+` and `-`), on one
//!   net. With outputs of more names some may be meant to be joined, so it is a + with a -, or all of them on one net.
//! - A load or a supply on a net where a terminal strip joins a line to a return has no row of its own: the bar's says it.
//! - A net that carries a potential left out of the checks has none of these rows.
//! - Two points the symbol itself bridges are one point of the device, never a fault.

use crate::circuits::paths::Paths;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::objects::devices::Operator;
use ecad_model::{DeviceType, NetData, Node, PointRole, Polarity};

use super::joined::joined_on_strips;
use super::places::connection_point_place;
use super::*;

/// One pole of a device: its line or common point, and the other side (a change-over has two).
pub(super) struct Pole {
    pub(super) a: ConnectionPointId,
    pub(super) others: Vec<ConnectionPointId>,
    /// A main pole: it carries the load, and switches with the device's other main poles.
    main: bool,
}

/// Point `t`'s label.
fn label(doc: &Document, t: ConnectionPointId) -> &str {
    doc.connection_points().get(&t).and_then(|x| x.label.as_deref()).unwrap_or("")
}

/// Whether pin `label` is a main pole's by IEC 60947: one digit (`1`, `5`) or a letter's (`L1`); an auxiliary's has two digits.
fn is_main(label: &str) -> bool {
    label.parse::<u32>().map_or(true, |n| n < 10)
}

/// The poles of device `c`: those drawn, and by IEC 60947 pin pairs those of a protective device and of any other device
/// a trace crosses by pairs.
pub(super) fn poles(doc: &Document, c: DeviceId) -> Vec<Pole> {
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
        let mut points = p.labels.iter().filter_map(|l| by_label.get(l.as_str()).copied());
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

/// [`load_points`] of device `c`, its poles worked out only for a coil's device.
pub(crate) fn sides_of_load(doc: &Document, c: DeviceId) -> Vec<ConnectionPointId> {
    let switching = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Switching(_)));
    load_points(doc, c, &if switching { poles(doc, c) } else { Vec::new() })
}

/// The side of a coil, or of a solid-state relay's input, across from its bare point `t`, when something is drawn to it.
pub(super) fn coil_wired_at(doc: &Document, t: ConnectionPointId) -> Option<ConnectionPointId> {
    let c = doc.connection_points().get(&t)?.device()?;
    coil_sides(doc, c).into_iter().find_map(|(a, b)| if a == t { Some(b) } else { (b == t).then_some(a) }).filter(|other| !bare(doc, *other))
}

/// The two sides of each coil of device `c`, or of its input; none for a device worked any other way.
pub(super) fn coil_sides(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, ConnectionPointId)> {
    let worked = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Switching(s)) if s.operator != Operator::Manual);
    if worked { never_joined(doc, &sides_of_load(doc, c), false) } else { Vec::new() }
}

pub(super) fn net_of(doc: &Document, t: ConnectionPointId) -> Option<(NetKey, &NetData)> {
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

/// The pairs of load `c`'s `points` that can never be on one net: every pair of a load with two points or a motor with
/// three. With more, both ends of a winding and a motor's line ends, where every point is an end (`1`, `2`) of a winding
/// with a letter; `L` is no winding, but a phase.
fn never_joined(doc: &Document, points: &[ConnectionPointId], motor: bool) -> Vec<(ConnectionPointId, ConnectionPointId)> {
    let pairs = |ts: &[ConnectionPointId]| -> Vec<(ConnectionPointId, ConnectionPointId)> {
        ts.iter().enumerate().flat_map(|(i, a)| ts.iter().skip(i + 1).map(move |b| (*a, *b))).collect()
    };
    if points.len() == 2 || (motor && points.len() == 3) {
        return pairs(points);
    }
    let mut windings: BTreeMap<char, [Option<ConnectionPointId>; 2]> = BTreeMap::new();
    for t in points {
        let mut l = label(doc, *t).chars();
        let (Some(w), Some(end), None) = (l.next().filter(|w| w.is_ascii_alphabetic() && *w != 'L'), l.next(), l.next()) else { return Vec::new() };
        let ends = windings.entry(w).or_default();
        match end {
            '1' => ends[0] = Some(*t),
            '2' => ends[1] = Some(*t),
            _ => return Vec::new(),
        }
    }
    let Some(ends) = windings.into_values().map(|[a, b]| Some((a?, b?))).collect::<Option<Vec<_>>>() else { return Vec::new() };
    let line_ends: Vec<ConnectionPointId> = ends.iter().filter(|_| motor).map(|e| e.0).collect();
    ends.into_iter().chain(pairs(&line_ends)).collect()
}

/// The first of `points` when every other one is joined to it.
fn all_joined(doc: &Document, c: DeviceId, points: &[ConnectionPointId]) -> Option<(ConnectionPointId, ConnectionPointId)> {
    let (a, rest) = points.split_first()?;
    let on = net_of(doc, *a)?.0;
    if !rest.iter().all(|b| net_of(doc, *b).is_some_and(|(n, _)| n == on)) {
        return None;
    }
    rest.iter().find(|b| joined(doc, c, *a, **b)).map(|b| (*a, *b))
}

/// Supply `c`'s outputs when two are joined that never may be: of outputs with two names, one of each; of more, a + and a -,
/// or all of them.
fn joined_outputs(doc: &Document, c: DeviceId) -> Option<(ConnectionPointId, ConnectionPointId)> {
    if !matches!(doc.devices().get(&c)?.device_type, DeviceType::PowerSupply(_)) {
        return None;
    }
    let outputs: Vec<_> = doc.connection_points_of(c).filter(|(_, x)| x.role == Some(PointRole::Output)).collect();
    let mut by_label: BTreeMap<&str, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, _) in &outputs {
        by_label.entry(label(doc, *t)).or_default().push(*t);
    }
    let between = |a: &[ConnectionPointId], b: &[ConnectionPointId]| {
        a.iter().flat_map(|a| b.iter().map(move |b| (*a, *b))).find(|(a, b)| joined(doc, c, *a, *b))
    };
    let mut names = by_label.values();
    match (names.next(), names.next(), names.next()) {
        (Some(a), Some(b), None) => between(a, b),
        (_, _, Some(_)) => {
            let of = |p| outputs.iter().filter(|(_, x)| x.polarity == Some(p)).map(|(t, _)| *t).collect::<Vec<_>>();
            let one_each: Vec<ConnectionPointId> = by_label.values().filter_map(|ts| ts.first().copied()).collect();
            between(&of(Polarity::Plus), &of(Polarity::Minus)).or_else(|| all_joined(doc, c, &one_each))
        }
        _ => None,
    }
}

/// Whether point `t`'s net carries a potential left out of the checks.
fn left_out(doc: &Document, t: ConnectionPointId) -> bool {
    net_of(doc, t).is_some_and(|(_, net)| choice::carries_left_out(doc, net))
}

/// Whether point `t`'s net is a line and a return joined on a terminal strip: that row says it ([`super::joined`]), and
/// what else is on the net only follows from it.
fn shorted_on_a_strip(doc: &Document, t: ConnectionPointId) -> bool {
    net_of(doc, t).is_some_and(|(id, net)| net.potentials.len() + net.names.len() > 1 && joined_on_strips(doc, id, net).shorts_a_line)
}

/// The rows of device `c`: a load with two of its points on one net, a pole with both sides on one net, a supply's outputs
/// joined, a connector's pin drawn more than once.
pub(super) fn device_shorts(doc: &Document, c: DeviceId) -> Vec<Check> {
    let mut out = crate::connectors::pins_drawn_twice(doc, c);
    if let Some((a, b)) = joined_outputs(doc, c).filter(|(a, _)| !left_out(doc, *a) && !shorted_on_a_strip(doc, *a)) {
        let said = Sentence::new("{tag}: its outputs {a} and {b} are joined")
            .with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)))
            .with("a", Fill::own(label(doc, a).to_string()))
            .with("b", Fill::name(About::ConnectionPoint(b), label(doc, b).to_string()));
        let (page, at) = connection_point_place(doc, a);
        out.push(Check { kind: Kind::SupplyShorted, page, at, object: Object::ConnectionPoint(a), said, fix: None });
    }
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
    let quiet = |t: ConnectionPointId| left_out(doc, t) || shorted_on_a_strip(doc, t);
    if points.len() > 2
        && !(motor && points.len() == 3)
        && let Some((a, _)) = all_joined(doc, c, &points)
    {
        if !quiet(a) {
            let said = Sentence::new("{tag}: all its points are on one net, so it can never work").with("tag", Fill::own(tag()));
            out.push(row(Kind::LoadShorted, a, said));
        }
    } else {
        for (a, b) in never_joined(doc, &points, motor).into_iter().filter(|(a, b)| joined(doc, c, *a, *b) && !quiet(*a)) {
            let s = if motor || points.len() > 2 {
                Sentence::new("{tag}: {a} and {b} are on one net")
            } else {
                Sentence::new("{tag}: {a} and {b} are on one net, so it can never work")
            };
            let said = s
                .with("tag", Fill::own(tag()))
                .with("a", Fill::own(label(doc, a).to_string()))
                .with("b", Fill::name(About::ConnectionPoint(b), label(doc, b).to_string()));
            out.push(row(Kind::LoadShorted, a, said));
        }
    }
    for p in &poles {
        for b in p.others.iter().filter(|b| joined(doc, c, p.a, **b) && !left_out(doc, p.a)) {
            let said = Sentence::new("{tag}:{a}-{b} is bypassed: both sides are on one net")
                .with("tag", Fill::own(tag()))
                .with("a", Fill::own(label(doc, p.a).to_string()))
                .with("b", Fill::name(About::ConnectionPoint(*b), label(doc, *b).to_string()));
            out.push(row(Kind::ContactBypassed, p.a, said));
        }
    }
    out
}

/// The connectors with a point on net `net`: a pin of theirs drawn twice is judged by its wires.
pub(super) fn connectors_on(doc: &Document, net: &NetData) -> BTreeSet<DeviceId> {
    let device = |t| doc.connection_points().get(t)?.device();
    net.connection_points.iter().filter_map(device).filter(|c| crate::connectors::connector_of(doc, *c).is_some_and(|x| x.mating)).collect()
}

/// The devices with two or more points on net `net`: the ones it could short.
pub(super) fn on_twice(doc: &Document, net: &NetData) -> BTreeSet<DeviceId> {
    let mut once = BTreeSet::new();
    net.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()).filter(|c| !once.insert(*c)).collect()
}

/// What a net comes to, traced through terminals, plugs and contacts.
#[derive(Default)]
struct Reach {
    nets: BTreeSet<NetKey>,
    /// A supply's output or the load side of a fuse or breaker.
    fed: bool,
    /// A load, or a supply's own input.
    load: bool,
    /// Another point of a fuse or breaker, such as its line side: the supply goes on from here, so it is neither a feed nor
    /// a load.
    protection: bool,
    /// Something the trace can't judge: a sensor, a PLC slot, a general device, a plug with no mate, an arrow with no
    /// partner, or more nets than a trace visits.
    unknown: bool,
    /// A line drawn on with a free end.
    free_end: bool,
}

/// Whether point `x` of a sensor or a PLC slot is its + or -, and no channel's.
pub(crate) fn supplied_at(x: &ecad_model::ConnectionPoint) -> bool {
    x.polarity.is_some() && x.key.as_ref().is_none_or(|k| k.role().is_none())
}

/// Trace from net `start`, as [`crate::circuits::trace`] does, to everything it comes to.
fn reach(doc: &Document, start: NetKey) -> Reach {
    use crate::circuits::trace::{MAX_TRACE_NETS, Step, step};
    let doc = &Paths::new(doc);
    let conn = doc.connectivity();
    let mut r = Reach::default();
    let mut next = vec![start];
    while let Some(n) = next.pop() {
        if r.nets.contains(&n) {
            continue;
        }
        if r.nets.len() >= MAX_TRACE_NETS {
            r.unknown = true;
            break;
        }
        r.nets.insert(n);
        let Some(net) = conn.net(n) else { continue };
        r.free_end |= net.routes.iter().filter_map(|x| doc.routes().get(x)).any(|x| x.ends.contains(&RouteEnd::Free));
        r.unknown |= net.names.iter().any(|k| doc.continuations_named(k).len() < 2);
        for t in &net.connection_points {
            let Some(x) = doc.connection_points().get(t) else { continue };
            let Some(d) = x.device().and_then(|c| doc.devices().get(&c)) else { continue };
            match step(doc, *t) {
                Step::Found(..) => r.fed = true,
                // A terminal drawn with one point goes nowhere else; a plug or contact with no other side might.
                Step::Cross(ts) if ts.is_empty() => r.unknown |= !matches!(d.device_type, DeviceType::TerminalStrip(_)),
                Step::Cross(ts) => next.extend(ts.into_iter().filter_map(|t| conn.net_of(&Node::ConnectionPoint(t)))),
                Step::Stop => match &d.device_type {
                    DeviceType::PowerSupply(_) => match x.role {
                        Some(PointRole::Output) => r.fed = true,
                        Some(PointRole::Supply) => r.load = true,
                        _ => r.unknown = true,
                    },
                    DeviceType::Protection(_) => r.protection = true,
                    DeviceType::Load(_) | DeviceType::Motor(_) | DeviceType::Indicator(_) => r.load = true,
                    DeviceType::Switching(s) if s.operator != Operator::Manual => r.load = true,
                    // Where a sensor or a PLC slot is supplied. A channel's own + and - supply what is on it.
                    DeviceType::Sensor(_) | DeviceType::PlcSlot(_) if supplied_at(x) => r.load = true,
                    _ => r.unknown = true,
                },
            }
        }
    }
    r
}

/// Whether a wire lands on point `t`'s net.
fn wired(doc: &Document, t: ConnectionPointId) -> bool {
    net_of(doc, t).is_some_and(|(_, n)| !n.wires.is_empty())
}

/// Whether nothing at all is drawn to point `t`: no wire, nor a line on its way somewhere.
fn bare(doc: &Document, t: ConnectionPointId) -> bool {
    net_of(doc, t).is_none_or(|(_, n)| n.wires.is_empty() && n.routes.is_empty())
}

/// The poles of device `c` with a wire on one side and nothing on the other, as the wired point, the bare ones and whether it
/// is a main pole, while another pole of it is wired through. A device with no pole wired through is still being drawn, or is a spare.
fn half_wired(doc: &Document, c: DeviceId) -> Vec<(ConnectionPointId, Vec<ConnectionPointId>, bool)> {
    let poles = poles(doc, c);
    if poles.len() < 2 || !poles.iter().any(|p| wired(doc, p.a) && p.others.iter().any(|t| wired(doc, *t))) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for p in poles {
        if wired(doc, p.a) {
            if p.others.iter().all(|t| bare(doc, *t)) {
                out.push((p.a, p.others, p.main));
            }
        } else if bare(doc, p.a) {
            out.extend(p.others.iter().filter(|t| wired(doc, **t)).map(|t| (*t, vec![p.a], p.main)));
        }
    }
    out
}

/// The rows of device `c`, a supply that reaches one of its half-wired poles ([`half_wired`]) and goes nowhere from there
/// (a main pole: whatever else it feeds),
/// and the nets traced to tell (none when it has no such pole).
pub(super) fn dead_ends(doc: &Document, c: DeviceId) -> (Vec<Check>, BTreeSet<NetKey>) {
    let mut out = Vec::new();
    let mut nets = BTreeSet::new();
    for (near, far, main) in &half_wired(doc, c) {
        let Some((id, net)) = net_of(doc, *near).filter(|(_, net)| !choice::carries_left_out(doc, net)) else { continue };
        let r = reach(doc, id);
        nets.extend(r.nets.iter().copied());
        if (r.load && !main)
            || r.unknown
            || r.free_end
            || !(r.fed || matches!(potential(doc, net).1, Some(PotentialKind::Line | PotentialKind::Neutral | PotentialKind::Return)))
        {
            continue;
        }
        let name = |t: &ConnectionPointId| wires::words::point_words(doc, *t);
        let said = if far.len() == 1 {
            Sentence::new("The line into {point} stops there: {far} has no wire")
        } else {
            Sentence::new("The line into {point} stops there: {far} have no wire")
        };
        let said = said
            .with("point", Fill::own(name(near)))
            .with("far", Fill::names(far.iter().map(|t| About::ConnectionPoint(*t)), far.iter().map(name).collect::<Vec<_>>().join(", ")));
        let (page, at) = connection_point_place(doc, *near);
        out.push(Check { kind: Kind::SupplyDeadEnd, page, at, object: Object::ConnectionPoint(*near), said, fix: None });
    }
    (out, nets)
}

/// The potential net `net` carries, and the kind given to it in the table.
fn potential(doc: &Document, net: &NetData) -> (Option<String>, Option<PotentialKind>) {
    let name = wiring::net_potential(doc, net).name;
    let kind = name.as_deref().and_then(|n| doc.settings().wiring.potential(n)).and_then(|p| p.kind);
    (name, kind)
}

/// The strips with a point on net `net`; none for an earth, which is never judged.
pub(super) fn strips_on(doc: &Document, net: &NetData) -> BTreeSet<DeviceId> {
    if potential(doc, net).1 == Some(PotentialKind::Earth) {
        return BTreeSet::new();
    }
    net.connection_points.iter().filter_map(|t| crate::terminal_strips::strip_of_connection_point(doc, *t)).collect()
}

/// Nets of strip `c` that carry one potential and are one circuit as traced.
struct Group {
    points: Vec<ConnectionPointId>,
    reach: Reach,
    /// The wire numbers fixed by hand on them.
    fixed: BTreeSet<String>,
}

/// The rows of strip `c`, a group of its terminals that shares a potential with a fed one and is linked to nothing that
/// feeds it, and the nets traced to tell (none when no potential of it is on two nets).
pub(super) fn strip_links(doc: &Document, c: DeviceId) -> (Vec<Check>, BTreeSet<NetKey>) {
    let mut out = Vec::new();
    let mut traced = BTreeSet::new();
    if crate::terminal_strips::strip_of(doc, c).is_none() {
        return (out, traced);
    }
    let mut nets: BTreeMap<NetKey, (&NetData, Vec<ConnectionPointId>)> = BTreeMap::new();
    for (t, _) in doc.connection_points_of(c) {
        if let Some((id, net)) = net_of(doc, t) {
            nets.entry(id).or_insert((net, Vec::new())).1.push(t);
        }
    }
    let mut by_potential: BTreeMap<String, Vec<NetKey>> = BTreeMap::new();
    for (id, (net, _)) in &nets {
        if net.potentials.len() < 2
            && let (Some(name), kind) = potential(doc, net)
            && kind != Some(PotentialKind::Earth)
            && !choice::carries_left_out(doc, net)
        {
            by_potential.entry(name).or_default().push(*id);
        }
    }
    for (name, ids) in by_potential.into_iter().filter(|(_, ids)| ids.len() > 1) {
        let mut groups: Vec<Group> = Vec::new();
        for id in &ids {
            if groups.iter().any(|g| g.reach.nets.contains(id)) {
                continue;
            }
            let reach = reach(doc, *id);
            traced.extend(reach.nets.iter().copied());
            let own = ids.iter().filter(|n| reach.nets.contains(n)).filter_map(|n| nets.get(n));
            let (mut points, mut fixed) = (Vec::new(), BTreeSet::new());
            for (net, ts) in own {
                points.extend(ts.iter().copied());
                fixed.extend(net.fixed.keys().cloned());
            }
            groups.push(Group { points, reach, fixed });
        }
        // A group that touches a fuse or breaker at all is on the supply's side of the loads.
        let fed: Vec<&Group> = groups.iter().filter(|g| g.reach.fed || g.reach.protection).collect();
        if fed.is_empty() {
            continue;
        }
        for g in groups.iter().filter(|g| !g.reach.fed && !g.reach.protection && g.reach.load && !g.reach.unknown) {
            // Numbers fixed by hand that differ: two circuits on purpose.
            if !g.fixed.is_empty() && fed.iter().all(|f| !f.fixed.is_empty() && f.fixed.is_disjoint(&g.fixed)) {
                continue;
            }
            out.extend(unlinked(doc, c, &name, g));
        }
    }
    (out, traced)
}

/// The row of group `g` of strip `c`: its terminals in the strip's order, at the first.
fn unlinked(doc: &Document, c: DeviceId, potential: &str, g: &Group) -> Option<Check> {
    let mut points: Vec<(String, ConnectionPointId)> =
        g.points.iter().map(|t| (crate::terminal_strips::terminal_blocks::connection_point_name(doc, *t), *t)).collect();
    points.sort_by(|a, b| crate::locations::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    // A terminal's sides are one terminal.
    points.dedup_by(|a, b| a.0 == b.0);
    let first = points.first()?.1;
    let said = if points.len() == 1 {
        Sentence::new("{strip}: {terminals} ({potential}) is not joined to the strip's other {potential} terminals; nothing feeds it")
    } else {
        Sentence::new("{strip}: {terminals} ({potential}) are not joined to the strip's other {potential} terminals; nothing feeds them")
    };
    let ids: Vec<About> = points.iter().map(|p| About::ConnectionPoint(p.1)).collect();
    let names: Vec<String> = points.into_iter().map(|p| p.0).collect();
    let said = said
        .with("strip", Fill::own(crate::devices::tags::tag_words(doc, c)))
        .with("terminals", Fill::names(ids, names.join(", ")))
        .with("potential", potential.to_string());
    let (page, at) = connection_point_place(doc, first);
    Some(Check { kind: Kind::StripNotJoined, page, at, object: Object::ConnectionPoint(first), said, fix: None })
}
