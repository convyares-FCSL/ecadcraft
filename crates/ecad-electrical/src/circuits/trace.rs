//! Which device protects a rated subject.
//!
//! # Semantics
//! - **By hand:** a subject's `protected_by` (`-Q01`, or `-F01:3` for a fuse of a bank, a channel of an electronic circuit protector or a strip's
//!   fuse position) wins ([`named`]).
//! - **Traced** ([`trace_nets`]): from the subject's net (a cable: each core's net), breadth-first
//!   through the connectivity graph. A net reaching a protective device's **load-side** pin
//!   ([`Document::load_side`]) stops there: that device protects it. A line-side pin stops that branch. A
//!   pass-through device is crossed from pin to paired pin: strip positions (the other terminals
//!   of the same level), connector pins (the same pin on the other half), contacts by IEC 60947 pin
//!   pairs (1–2, 3–4, 13–14, 21–22, `L1`–`T1`, …), a change-over between its common and either way out (11 and 12, 11
//!   and 14) but never from one way out to the other, a protective device's auxiliary contact among them, and RCDs, overload relays and hand-worked switches (a main
//!   isolator) by pole. Any other device stops.
//! - **A power supply** protects by its own output current what its + feeds with no protective device between: a net
//!   reaching the + of its output stops there too, and a protective device found at that depth comes before it. Its -
//!   does not: what comes back to it is fed through a device on the + side.
//! - **A transformer** is found in the same way by its secondary, but for a net on a return or earth potential. It limits
//!   nothing: what comes from it is sized for its whole secondary current ([`super::upstream`]).
//! - **A supply on no page** ([`Found::supply`]) is found when no device is, on a net of a line potential fed by the
//!   incoming supply, or by one of its own, whose **Protected at** is typed.
//! - Bounded: at most [`MAX_TRACE_NETS`] nets per subject; each net once (cycles end).
//! - Devices found at the same depth are all returned; the caller uses the largest In.
//!
//! A strip's fuse position protects only what reaches its out point (`.no`); its in point
//! (the supply side) and a one-point drawing stop the trace there.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{ConnectionPointId, DeviceId, Document, NetKey, Node, Subject};

use super::upstream::Upstream;
use crate::circuits::RatedSubject;
use ecad_model::objects::devices::{Phases, PowerSupply, Protection, ProtectionKind};
use ecad_model::objects::wire::FuseOf;

/// Most nets one subject's trace visits.
pub(crate) const MAX_TRACE_NETS: usize = 64;

/// How a device was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum How {
    Named,
    Traced,
}

impl How {
    pub fn word(self) -> &'static str {
        match self {
            How::Named => "named",
            How::Traced => "traced",
        }
    }
}

/// A trace's result: the devices at the first depth that has any (with the fuse of a bank or
/// a strip position), the nets it crossed, and whether it stopped at its bound.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub devices: Vec<(DeviceId, Option<String>)>,
    pub path: BTreeSet<NetKey>,
    pub bounded: bool,
    /// The supply on no page that feeds it with no device between, when what that is protected at is typed; of several the
    /// one protected at most.
    pub supply: Option<Upstream>,
}

/// What the supply `from`, on no page, is protected at (A); 0 when that is not typed.
pub(super) fn protected_at(doc: &Document, from: Upstream) -> f64 {
    match from {
        Upstream::Incoming => crate::wires::incoming::protected_at(doc).0.map_or(0.0, |a| a.0),
        Upstream::Potential(id) => {
            let p = doc.settings().wiring.potentials.iter().find(|p| p.id == id);
            p.and_then(|p| p.protected_at).map_or(0.0, |a| a.0)
        }
        Upstream::Device(_) | Upstream::PowerSupply(_) | Upstream::Transformer(_) => 0.0,
    }
}

/// The supply on no page that feeds one of `nets`, and what it is protected at: of several the largest.
pub(super) fn supply_of(doc: &Document, nets: impl IntoIterator<Item = NetKey>) -> Option<(Upstream, f64)> {
    let conn = doc.connectivity();
    let of = |n: NetKey| {
        let id = ecad_model::connectivity::wiring::net_potential(doc, conn.net(n)?).id?;
        let p = doc.settings().wiring.potentials.iter().find(|p| p.id == id)?;
        let (from, amps) = crate::wires::incoming::protected(doc, p)?;
        (!super::load_tree::not_walked(doc, n)).then_some((from, amps.0))
    };
    nets.into_iter().filter_map(of).max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Device `c` when it is an overcurrent protective device.
pub(super) fn overcurrent(doc: &Document, c: DeviceId) -> Option<&Protection> {
    use crate::devices::traits::Protects;
    let ecad_model::DeviceType::Protection(p) = &doc.devices().get(&c)?.device_type else { return None };
    p.overcurrent().then_some(p)
}

/// Whether device `c` is an overcurrent protective device: its typed kind, never
/// its symbols.
pub fn is_protective_component(doc: &Document, c: DeviceId) -> bool {
    use crate::devices::traits::DeviceKind;
    doc.devices().get(&c).and_then(|d| d.device_type.as_protects()).is_some_and(|p| p.overcurrent())
}

/// Whether device `c` is a power supply (a transformer is none): it protects a wire by its output current.
pub(crate) fn is_power_supply(doc: &Document, c: DeviceId) -> bool {
    matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(ecad_model::DeviceType::PowerSupply(PowerSupply::Psu(_))))
}

/// The power supply whose output's + is `t`, or the transformer whose secondary `t` is on, `line` telling whether the net
/// there is one that goes out to loads.
fn supply_output(doc: &Document, t: ConnectionPointId, line: impl FnOnce() -> bool) -> Option<DeviceId> {
    let (c, supply) = ecad_model::connectivity::source::supply_output(doc, t)?;
    let gives = match supply {
        PowerSupply::Psu(_) => doc.connection_points().get(&t)?.polarity == Some(ecad_model::Polarity::Plus),
        PowerSupply::Transformer(_) => line(),
    };
    gives.then_some(c)
}

/// The phases transformer `c` counts as with none typed: one with no more than two secondary points, else not known.
fn phases_of(doc: &Document, c: DeviceId) -> Option<Phases> {
    let secondary = doc.connection_points_of(c).filter(|(_, x)| x.role == Some(ecad_model::PointRole::Output) && !x.protective_earth);
    (secondary.count() <= 2).then_some(Phases::Single)
}

/// The paired pin of a contact or RCD pole (IEC 60947): 1–2, 3–4, 5–6, 7–8 and their two-digit
/// forms (13–14, 21–22, …), `L1`–`T1`, `N1`–`N2`.
pub fn pair(label: &str) -> Option<String> {
    let t = label.trim();
    if let Ok(n) = t.parse::<u32>() {
        let unit = n % 10;
        let other = match unit {
            1 | 3 | 5 | 7 => n + 1,
            2 | 4 | 6 | 8 => n - 1,
            _ => return None,
        };
        return (n < 100).then(|| other.to_string());
    }
    let up = t.to_ascii_uppercase();
    for (a, b) in [("L", "T"), ("T", "L")] {
        if let Some(d) = up.strip_prefix(a).filter(|d| d.len() == 1 && ecad_model::naming::words::is_digits(d)) {
            return Some(format!("{b}{d}"));
        }
    }
    match up.as_str() {
        "N1" => Some("N2".into()),
        "N2" => Some("N1".into()),
        _ => None,
    }
}

/// The points on the other side of the pole of protective device `c` at point `t`: its pair's ([`pair`]). Points with no
/// pair there are taken in the order of their labels, the first on the line side with the first on the load side,
/// when there are as many on each. None for an auxiliary contact.
pub(crate) fn across_pole(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(side) = doc.point_role(t) else { return Vec::new() };
    let mut sides: [Vec<(ConnectionPointId, String)>; 2] = Default::default();
    for (id, x) in doc.connection_points_of(c) {
        if let Some(r) = doc.point_role(id) {
            sides[usize::from(r != side)].push((id, x.label.as_ref().map(ToString::to_string).unwrap_or_default()));
        }
    }
    let [mut own, mut other] = sides;
    let label = own.iter().find(|(id, _)| *id == t).map(|(_, l)| l.clone()).unwrap_or_default();
    let labels = |v: &[(ConnectionPointId, String)]| v.iter().map(|(_, l)| l.clone()).collect::<BTreeSet<_>>();
    let (here, there) = (labels(&own), labels(&other));
    if let Some(to) = pair(&label).filter(|to| there.contains(to)) {
        return other.into_iter().filter(|(_, l)| *l == to).map(|(id, _)| id).collect();
    }
    for (v, facing) in [(&mut own, &there), (&mut other, &here)] {
        v.retain(|(_, l)| pair(l).is_none_or(|to| !facing.contains(&to)));
        v.sort_by_cached_key(|(_, l)| crate::locations::natural_key(l));
        v.dedup_by(|a, b| a.1 == b.1);
    }
    let at = own.iter().position(|(_, l)| *l == label).filter(|_| own.len() == other.len());
    at.and_then(|i| other.get(i)).map(|(id, _)| *id).into_iter().collect()
}

/// The points of its device that the contact or pole at point `t` leads to: its pair's ([`pair`]), and of a change-over
/// (`11`, `12` and `14`, with no `13` there) the common for either way out and both ways out for the common. A protective
/// device's pole and its auxiliary contact never lead to each other, whatever their numbers.
pub(crate) fn contact_points(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some((x, c)) = doc.connection_points().get(&t).and_then(|x| Some((x, x.device()?))) else { return Vec::new() };
    let label = x.label.as_deref().unwrap_or_default();
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(ecad_model::DeviceType::Protection(_)));
    let side = protects && doc.point_role(t).is_some();
    let alike = |y: ConnectionPointId| !protects || doc.point_role(y).is_some() == side;
    let labelled =
        |l: &str| doc.connection_points_of(c).filter(|(id, y)| y.label.as_deref() == Some(l) && alike(*id)).map(|(id, _)| id).collect::<Vec<_>>();
    let mut to = pair(label).map(|other| labelled(&other)).unwrap_or_default();
    if let Ok(n) = label.trim().parse::<u32>()
        && (!protects || n > 10)
        && n < 100
    {
        match n % 10 {
            1 | 5 if labelled(&(n + 2).to_string()).is_empty() => to.extend(labelled(&(n + 3).to_string())),
            4 | 8 if to.is_empty() => to.extend(labelled(&(n - 3).to_string())),
            _ => {}
        }
    }
    to
}

/// Whether device `c` is crossed by pin pairs (its stored parts and its type,
/// never its starters): a device with a contact (contacts, change-overs, power contacts), a
/// solid-state relay with its output, an RCD, an overload relay and a switch worked by hand (a switch-disconnector).
pub(crate) fn crossed(doc: &Document, c: DeviceId) -> bool {
    use ecad_model::objects::devices::Operator;
    use ecad_model::{DeviceType, PartRole, Role};
    let has = |p: PartRole| doc.representations_of(Subject::Device(c)).any(|(_, r)| r.role == Role::Part(p));
    match doc.devices().get(&c).map(|d| &d.device_type) {
        Some(DeviceType::Protection(p)) if matches!(p.kind(), ProtectionKind::Rcd | ProtectionKind::Overload) => true,
        Some(DeviceType::Switching(s)) if s.operator == Operator::Manual => true,
        Some(DeviceType::Switching(s)) if matches!(s.operator, Operator::SolidState(_)) && has(PartRole::Pole) => true,
        _ => has(PartRole::Contact),
    }
}

/// What reaching terminal `t` means.
pub(crate) enum Step {
    /// A protective device's load side (with a bank's fuse, a protector's channel or a strip's position).
    Found(DeviceId, Option<String>),
    /// Cross to these terminals.
    Cross(Vec<ConnectionPointId>),
    Stop,
}

/// What a trace does at terminal `t`.
pub(crate) fn step(doc: &Document, t: ConnectionPointId) -> Step {
    let Some(term) = doc.connection_points().get(&t) else { return Step::Stop };
    let Some(c) = term.device() else { return Step::Stop };
    let label = term.label.as_ref().map(ToString::to_string).unwrap_or_default();
    // A strip: the other terminals of this position and level; a fuse position protects.
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        for p in crate::terminal_strips::terminal_blocks::positions(doc, c) {
            if let Some(ts) = p.levels.values().find(|ts| ts.contains(&t)) {
                // A fuse position protects only what is on its out point (`.no`); its
                // in point (supply side) or an old one-point drawing stops the trace, so a supply-side
                // wire is never passed against it.
                if p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse {
                    if crate::terminal_strips::terminal_blocks::level_of(doc, t).1 >= 2 {
                        return Step::Found(c, Some(p.label.clone()));
                    }
                    return Step::Stop;
                }
                return Step::Cross(ts.iter().copied().filter(|x| *x != t).collect());
            }
        }
        return Step::Stop;
    }
    // A connector: the same pin on the other half.
    if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        let (Some(side), Some(name)) = (crate::connectors::side_of(doc, t), crate::connectors::pin_name(doc, t)) else { return Step::Stop };
        let d = crate::connectors::drawn(doc, c);
        let other = d.side(side.other()).and_then(|m| m.get(&name)).cloned().unwrap_or_default();
        return Step::Cross(other);
    }
    if let Some(p) = overcurrent(doc, c) {
        if doc.load_side(t) {
            let fuse = p.kind().by_output().then(|| label.clone());
            return Step::Found(c, fuse);
        }
        let contact = if doc.point_role(t).is_none() { contact_points(doc, t) } else { Vec::new() };
        return if contact.is_empty() { Step::Stop } else { Step::Cross(contact) };
    }
    if crossed(doc, c) && pair(&label).is_some() {
        return Step::Cross(contact_points(doc, t));
    }
    Step::Stop
}

/// Trace from `start` nets.
pub(crate) fn trace_nets(doc: &Document, start: impl IntoIterator<Item = NetKey>) -> Found {
    let conn = doc.connectivity();
    let mut found = Found::default();
    let mut level: Vec<NetKey> = Vec::new();
    // Not from one way out of a change-over to the other: only one of them is closed.
    let mut came_by: BTreeSet<ConnectionPointId> = BTreeSet::new();
    for n in start {
        if found.path.insert(n) {
            level.push(n);
        }
    }
    while !level.is_empty() {
        let mut next = Vec::new();
        let mut here: Vec<(DeviceId, Option<String>)> = Vec::new();
        let mut supplies: Vec<(DeviceId, Option<String>)> = Vec::new();
        for n in &level {
            let Some(net) = conn.net(*n) else { continue };
            for t in net.connection_points.iter().filter(|t| !came_by.contains(t)).copied().collect::<Vec<_>>() {
                if let Some(c) = supply_output(doc, t, || !super::load_tree::not_walked(doc, *n)) {
                    if !supplies.contains(&(c, None)) {
                        supplies.push((c, None));
                    }
                    continue;
                }
                match step(doc, t) {
                    Step::Found(c, fuse) => {
                        if !here.contains(&(c, fuse.clone())) {
                            here.push((c, fuse));
                        }
                    }
                    Step::Cross(ts) => {
                        for x in ts {
                            if let Some(m) = conn.net_of(&Node::ConnectionPoint(x))
                                && !found.path.contains(&m)
                            {
                                if found.path.len() >= MAX_TRACE_NETS {
                                    found.bounded = true;
                                    continue;
                                }
                                found.path.insert(m);
                                came_by.insert(x);
                                next.push(m);
                            }
                        }
                    }
                    Step::Stop => {}
                }
            }
        }
        if here.is_empty() {
            here = supplies;
        }
        if !here.is_empty() {
            found.devices = here;
            found.bounded = false;
            return found;
        }
        if found.bounded {
            return found;
        }
        level = next;
    }
    found.supply = supply_of(doc, found.path.iter().copied()).map(|(from, _)| from);
    found
}

/// The traces of one document state, each net's worked out once: a trace goes through every point of its net, and the
/// wires of a net all have the same one.
#[derive(Debug)]
pub(crate) struct Traces {
    nets: BTreeMap<NetKey, Found>,
    /// The nets each net's supply is read through.
    passed: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// The nets the potentials that feed each net are read through: none is asked for while no potential has a minimum size.
    feeding: BTreeMap<NetKey, BTreeSet<NetKey>>,
    minimums: bool,
}

impl Traces {
    pub(crate) fn new(doc: &Document) -> Traces {
        let minimums = crate::wires::minimum::Minimums::new(doc).any();
        Traces { nets: BTreeMap::new(), passed: BTreeMap::new(), feeding: BTreeMap::new(), minimums }
    }

    /// Trace a subject: a wire from its net; a cable from each core's net, the union of what each
    /// core finds.
    pub(crate) fn of(&mut self, doc: &Document, s: RatedSubject) -> Found {
        let conn = doc.connectivity();
        match s {
            RatedSubject::Wire(c) => {
                let Some(n) = conn.net_of_conductor(c) else { return Found::default() };
                let mut found = self.net(doc, n).clone();
                // Its size may be the minimum of the potential that feeds it, beyond its protective device.
                if self.minimums {
                    found.path.extend(self.feeding.entry(n).or_insert_with(|| super::supply::feeding(doc, n).1).iter());
                }
                found
            }
            RatedSubject::Cable(k) => {
                let mut all = Found::default();
                let mut supplies: Vec<Upstream> = Vec::new();
                let Some(cable) = doc.cables().get(&k) else { return all };
                for n in cable.cores.iter().filter_map(|m| conn.net_of_conductor(m.wire()?)) {
                    let f = self.net(doc, n);
                    all.bounded |= f.bounded;
                    all.path.extend(&f.path);
                    supplies.extend(f.supply);
                    for d in &f.devices {
                        if !all.devices.contains(d) {
                            all.devices.push(d.clone());
                        }
                    }
                }
                if !all.devices.is_empty() {
                    all.bounded = false;
                }
                all.supply = supplies.into_iter().max_by(|a, b| protected_at(doc, *a).total_cmp(&protected_at(doc, *b)));
                // Its supply is read beyond its protective device.
                for n in super::supply::nets_of(doc, s) {
                    all.path.extend(self.passed.entry(n).or_insert_with(|| super::supply::passed(doc, n)).iter());
                }
                all
            }
        }
    }

    fn net(&mut self, doc: &Document, n: NetKey) -> &Found {
        self.nets.entry(n).or_insert_with(|| trace_nets(doc, [n]))
    }

    /// Whether `device` is upstream of net `n`: found by its trace, or for one named by hand any but a return and an earth.
    pub(super) fn comes_from(&mut self, doc: &Document, n: NetKey, device: &super::protection::Device) -> bool {
        match device.how {
            How::Named => !super::load_tree::not_walked(doc, n),
            How::Traced => {
                let f = self.net(doc, n);
                let found = f.devices.iter().any(|(c, fuse)| Some(*c) == device.of.device() && *fuse == device.fuse);
                found || f.supply == Some(device.of)
            }
        }
    }

    /// How many nets were traced from.
    pub(crate) fn walked(&self) -> usize {
        self.nets.len()
    }
}

/// The device a `protected_by` value names: `-Q01`, or `-F01:3` (a fuse of a bank, a strip's fuse
/// position).
pub fn named(doc: &Document, text: &str) -> Option<(DeviceId, Option<String>)> {
    let t: String = text.trim().chars().take(64).collect();
    let (tag, fuse) = match t.rsplit_once(':') {
        Some((a, b)) if !b.is_empty() => (a.to_string(), Some(b.to_string())),
        _ => (t.clone(), None),
    };
    let c = crate::devices::tags::device_named(doc, &tag).ok()?;
    if let Some(f) = &fuse {
        let has = matches!(FuseOf::named(doc.devices().get(&c)?, f), Some(FuseOf::Terminal(_)))
            || doc.connection_points_of(c).any(|(_, x)| x.label.as_deref() == Some(f.as_str()))
                && doc.devices().get(&c).is_some_and(|d| matches!(&d.device_type, ecad_model::DeviceType::Protection(p) if p.kind().by_output()));
        if !has {
            return None;
        }
    }
    Some((c, fuse))
}

/// The device `text` names (`-Q01`, `-F01:3`, `-X01:F2`) as stored: the device and which of its fuses. None when it names
/// nothing.
pub fn protected_by(doc: &Document, text: &str) -> Option<ecad_model::objects::wire::ProtectedBy> {
    let (device, fuse) = named(doc, text)?;
    let fuse = match fuse {
        None => None,
        Some(f) => Some(FuseOf::named(doc.devices().get(&device)?, &f)?),
    };
    Some(ecad_model::objects::wire::ProtectedBy { device, fuse })
}

/// How many wires and cables name one of the devices `cs` as their protection: the ones deleting them clears.
pub(crate) fn protected_count(doc: &Document, cs: &std::collections::BTreeSet<DeviceId>) -> (usize, usize) {
    let names = |p: Option<ecad_model::objects::wire::ProtectedBy>| p.is_some_and(|p| cs.contains(&p.device));
    (doc.wires().values().filter(|w| names(w.protected_by)).count(), doc.cables().values().filter(|k| names(k.protected_by)).count())
}

/// What deleting the devices `cs` says of the `protected_by`s it clears (`protected_by cleared on 2
/// wires and 1 cable`); `None` when none name it.
pub(crate) fn cleared_words(doc: &Document, cs: &std::collections::BTreeSet<DeviceId>) -> Option<String> {
    if cs.is_empty() {
        return None;
    }
    let (w, k) = protected_count(doc, cs);
    let n = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let parts: Vec<String> = [(w, "wire"), (k, "cable")].into_iter().filter(|(c, _)| *c > 0).map(|(c, one)| n(c, one)).collect();
    (!parts.is_empty()).then(|| format!("protected_by cleared on {}", parts.join(" and ")))
}

/// The rating of a device (or its fuse) as shown: its typed rating, else its note
/// A strip's fuse position: its typed fuse rating.
pub(crate) fn rating_text(doc: &Document, c: DeviceId, fuse: Option<&str>) -> String {
    let key = fuse
        .map_or_else(|| ecad_model::objects::devices::RATING_KEY.to_string(), |f| format!("{}{f}", ecad_model::objects::devices::RATING_OF_PREFIX));
    doc.devices().get(&c).and_then(|d| d.value(&key)).map(|v| v.chars().take(64).collect()).unwrap_or_default()
}

/// In of a device (or its fuse): a protective device's or a strip's fuse position's typed rated
/// current, a power supply's output current, a transformer's secondary current (checks read only the typed fields).
pub(crate) fn amps_of(doc: &Document, c: DeviceId, fuse: Option<&str>) -> Option<f64> {
    let d = doc.devices().get(&c)?;
    match &d.device_type {
        ecad_model::DeviceType::Protection(p) => {
            let output = match fuse {
                Some(f) => Some(f.parse::<u8>().ok()?),
                None => None,
            };
            p.rated_current(output).map(|a| a.0)
        }
        ecad_model::DeviceType::TerminalStrip(s) => s.fuse(fuse?)?.rated_current.map(|a| a.0),
        ecad_model::DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(p)) => p.output_current.map(|a| a.0),
        ecad_model::DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Transformer(t)) => {
            t.secondary_current(phases_of(doc, c)).map(|a| a.0)
        }
        _ => None,
    }
}

/// A device in words: `-Q01`, `-F01:3`.
pub(crate) fn device_words(doc: &Document, c: DeviceId, fuse: Option<&str>) -> String {
    let tag = crate::devices::tags::tag_words(doc, c);
    match fuse {
        Some(f) => format!("{tag}:{f}"),
        None => tag,
    }
}
