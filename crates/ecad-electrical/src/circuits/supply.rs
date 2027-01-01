//! The supply a volt drop and the loaded conductors use, by one rule for a wire and a cable: what the potentials it is on give, and on a
//! three-phase supply that they do not settle, what its loads are connected to. A cable's own `rating.voltage` and
//! `rating.system`, typed together, win. Never a default.
//!
//! # Semantics
//! - The potentials are those of the wire's net or of the cores' nets, read in the potentials table. A line
//!   potential is one whose kind is line, or one with no kind and a supply typed. A line potential with no supply
//!   typed leaves the supply unknown.
//! - When every line potential has the same supply: three or more of a three-phase
//!   supply give `ac3` at its line-to-line voltage; one of a three-phase supply with a return core
//!   (a neutral) gives `ac1` at its line-to-neutral voltage, and none when that voltage is not
//!   typed (no volt drop then); one line of a single-phase supply gives `ac1` at its voltage, a DC supply `dc`
//!   at its voltage. Every voltage is one that is typed; none is worked out from another.
//! - One line of a three-phase supply with no neutral core, two lines, or a switched line with no potential of its own do
//!   not say what feeds the loads. The loads past them do ([`super::load::NetLoads::supplies`]), by what each side of a
//!   load reaches, traced back to a named potential ([`of_load`]): a line and the neutral, wherever the neutral runs,
//!   single-phase at the line-to-neutral voltage; three lines, three-phase at the line-to-line voltage; two lines,
//!   single-phase at the line-to-line voltage, that of a single-phase supply (split phase) too, when it is typed.
//!   Loads that differ, or that do not say, give nothing; but a cable with loads at both voltages of one split-phase supply
//!   is on that supply, line by line ([`super::worst_line`]).
//! - Three switched lines traced back to three lines of a three-phase supply are three-phase, whatever is on each. What
//!   each line of such a cable drops is [`super::worst_line`]'s.
//! - Line potentials on different supplies give nothing and are reported (`rating-supply-mixed`).
//! - Only a voltage or only a system typed on a cable stands with the other one from its cores when the cores agree
//!   with what is typed; else the other one is missing.
//!
//! Excludes: the volt drop itself ([`super::circuit`]) and the potentials' own checks
//! ([`super::power_checks`]).

use std::collections::BTreeSet;

use super::paths::Paths;
use ecad_model::Word as _;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, net_potential};
use ecad_model::geometry::units::Volts;
use ecad_model::objects::styles::cable::CableVoltage;
use ecad_model::objects::wire::{CableInputs, SupplySystem};
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, NetData, NetKey, Node, PotentialId};

use super::circuit::NoDrop;
use super::load::NetLoads;
use crate::circuits::RatedSubject;

/// Where a volt drop's supply came from.
#[derive(Debug, Clone, PartialEq)]
pub enum SupplyFrom {
    /// The cable's own voltage and system.
    SetHere,
    /// Its cores' potentials: `L1–L3`, `24V`.
    Potentials(String),
}

impl SupplyFrom {
    /// `set here`, `from L1–L3`.
    pub fn words(&self) -> String {
        match self {
            SupplyFrom::SetHere => "set here".into(),
            SupplyFrom::Potentials(n) => format!("from {n}"),
        }
    }
}

/// A supply as potentials give it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Given {
    /// Its voltage as typed, or which one is not typed: none is worked out from another.
    pub(crate) volts: Result<f64, NoDrop>,
    /// Its system word.
    pub(crate) system: &'static str,
    /// The potentials' names (`L1–L3`).
    pub(crate) names: String,
    /// The two lines a load is connected between, in the potentials table's order.
    pub(crate) between: Option<[String; 2]>,
}

impl Given {
    fn new(volts: Result<f64, NoDrop>, system: &'static str, names: String) -> Given {
        Given { volts, system, names, between: None }
    }
}

/// What a cable's cores' potentials say about its supply.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cores {
    /// The supply they give.
    pub(crate) given: Option<Given>,
    /// The line potentials and their supplies when they differ, in the table's order.
    pub(crate) mixed: Vec<(String, Supply)>,
    /// The one supply of its lines, as typed.
    pub(crate) supply: Option<Supply>,
}

/// The nets of cable `k`'s cores.
fn core_nets(doc: &Document, k: CableId) -> Vec<NetKey> {
    let conn = doc.connectivity();
    let wires = doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire()));
    wires.filter_map(|c| conn.net_of_conductor(c)).collect()
}

/// The nets of rated subject `s`: a wire's, or each core's.
pub(crate) fn nets_of(doc: &Document, s: RatedSubject) -> Vec<NetKey> {
    match s {
        RatedSubject::Wire(c) => doc.connectivity().net_of_conductor(c).into_iter().collect(),
        RatedSubject::Cable(k) => core_nets(doc, k),
    }
}

/// The row of net `n`'s potential in the potentials table; the outer `None`: no potential.
fn row_of(doc: &Document, n: NetKey) -> Option<Option<&PotentialDef>> {
    let name = doc.connectivity().net(n).and_then(|net| net_potential(doc, net).name)?;
    Some(doc.settings().wiring.potential(&name))
}

/// Whether net `n` has a potential of its own.
pub(crate) fn is_named(doc: &Document, n: NetKey) -> bool {
    row_of(doc, n).is_some()
}

/// Whether net `n` is on a potential that feeds, with its supply typed or not.
pub(crate) fn is_line(doc: &Document, n: NetKey) -> bool {
    row_of(doc, n).flatten().is_some_and(|p| match p.kind {
        Some(k) => k.feeds(),
        None => p.supply.is_some(),
    })
}

/// The supply subject `s`'s volt drop uses, or why there is none; `cores` is what its nets' potentials give
/// ([`of_nets`]), `inp` what is typed on a cable (nothing for a wire), `loads` what the loads past them are connected to.
pub(crate) fn for_drop(
    doc: &Paths<'_>, s: RatedSubject, inp: &CableInputs, cores: &Cores, loads: &NetLoads,
) -> Result<(f64, &'static str, SupplyFrom), NoDrop> {
    let given = || {
        let Given { volts, system, names, .. } = potentials_give(doc, s, cores, loads)?;
        volts.map(|v| (v, system, SupplyFrom::Potentials(names)))
    };
    match (inp.voltage.map(|v| v.0), inp.system.map(|s| s.word())) {
        (Some(v), Some(system)) => Ok((v, system, SupplyFrom::SetHere)),
        (None, None) => given(),
        (Some(v), None) => given().ok().filter(|g| (g.0 - v).abs() < 1e-9).ok_or(NoDrop::Phases),
        (None, Some(system)) => given().ok().filter(|g| g.1 == system).ok_or(NoDrop::Voltage),
    }
}

/// How many conductors of subject `s` are loaded: by its own system, else by its supply as its volt drop finds it (three
/// on three-phase, two on single-phase and DC). A return or an earth alone goes by the supply typed on it, and an earth
/// with none by the project's incoming supply. Else why it is not known.
pub(crate) fn loaded(doc: &Paths<'_>, s: RatedSubject, inp: &CableInputs, cores: &Cores, loads: &NetLoads) -> Result<u8, NoDrop> {
    if let Some(system) = inp.system {
        return Ok(system.loaded());
    }
    let nets = nets_of(doc, s);
    match potentials_give(doc, s, cores, loads) {
        Ok(Given { system, .. }) => Ok(if system == SupplySystem::Ac3.word() { 3 } else { 2 }),
        Err(why @ (NoDrop::Return | NoDrop::Earth)) => {
            let typed = nets.iter().find_map(|n| row_of(doc, *n).flatten()?.supply);
            let incoming = || (why == NoDrop::Earth).then(|| crate::wires::incoming::chosen(doc).0).flatten();
            let typed = typed.or_else(incoming).ok_or(NoDrop::Supply)?;
            Ok(if matches!(typed, Supply::Ac3 { .. }) { 3 } else { 2 })
        }
        Err(why) => Err(why),
    }
}

/// What the potentials of `s` give, and where they do not settle the phases, the loads past them. A cable that feeds loads
/// at both voltages of one split-phase supply is on that supply, at its line-to-neutral voltage: its lines are told apart
/// ([`super::worst_line`]).
fn potentials_give(doc: &Paths<'_>, s: RatedSubject, cores: &Cores, loads: &NetLoads) -> Result<Given, NoDrop> {
    let nets = &nets_of(doc, s);
    if !cores.mixed.is_empty() {
        return Err(NoDrop::Mixed);
    }
    let mut lines: Vec<NetKey> = nets.iter().copied().filter(|n| is_line(doc, *n)).collect();
    if lines.is_empty() {
        // A switched line carries no potential of its own: its loads say what they are connected to.
        lines = nets.iter().copied().filter(|n| row_of(doc, *n).is_none() && !is_return(doc, *n) && !loads.supplies(*n).is_empty()).collect();
    }
    if lines.is_empty() {
        // A return with no name of its own is known by what it lands on.
        let back = nets.iter().any(|n| is_return(doc, *n));
        let rows: Vec<_> = nets.iter().filter(|n| row_of(doc, **n).is_some() || !is_return(doc, **n)).map(|n| row_of(doc, *n)).collect();
        let named = rows.iter().any(|r| r.is_some_and(|p| p.is_none_or(|p| matches!(p.kind, None | Some(PotentialKind::Custom)))));
        return Err(if named {
            NoDrop::Supply
        } else if rows.is_empty() && !back || rows.iter().any(Option::is_none) {
            NoDrop::Potential
        } else if back {
            NoDrop::Return
        } else {
            NoDrop::Earth
        });
    }
    if lines.iter().flat_map(|n| fed_from(doc, *n)).any(|n| row_of(doc, n).flatten().is_some_and(|p| p.supply.is_none())) {
        return Err(NoDrop::Supply);
    }
    // A wire that runs with the other lines of its supply is told apart from them, whatever is past each
    // ([`super::worst_line`]).
    if let Some(run) = loads.together(s) {
        let nets = run.iter().filter_map(|w| doc.connectivity().net_of_conductor(*w));
        let on = Lines::of(doc, nets.flat_map(|n| fed_from(doc, n)));
        let cores = on.cores();
        match cores.supply {
            Some(Supply::Ac1 { line_to_neutral, .. }) => {
                return Ok(Given::new(Ok(line_to_neutral.0), SupplySystem::Ac1.word(), on.first_to_last()));
            }
            _ => {
                if let Some(g) = cores.given {
                    return Ok(g);
                }
            }
        }
    }
    // One line of a single-phase supply with no neutral core may still feed a load between two such lines.
    let lone = matches!(cores.supply, Some(Supply::Ac1 { .. })) && !nets.iter().any(|n| is_return(doc, *n));
    // On split phase it says nothing by itself: the load may be at either voltage.
    let split = matches!(cores.supply, Some(Supply::Ac1 { line_to_line: Some(_), .. }));
    if let Some(g) = &cores.given
        && !(lone && split)
        && !(lone && lines.iter().all(|n| !loads.supplies(*n).is_empty()))
    {
        return Ok(g.clone());
    }
    // Three switched lines, traced back to the three they come from, are three-phase whatever is on each.
    let traced = Lines::of(doc, nets.iter().filter(|n| row_of(doc, **n).is_none()).flat_map(|n| fed_from(doc, *n))).cores();
    if let Some(g) = traced.given.filter(|g| g.system == SupplySystem::Ac3.word()) {
        return Ok(g);
    }
    let mut found: Vec<&Given> = Vec::new();
    for n in &lines {
        match loads.supplies(*n) {
            [] => return Err(NoDrop::Phases),
            all => all.iter().try_for_each(|g| g.as_ref().map(|g| found.push(g)).ok_or(NoDrop::Phases))?,
        }
    }
    let (first, rest) = found.split_first().ok_or(NoDrop::Phases)?;
    if rest.iter().any(|g| (g.volts, g.system) != (first.volts, first.system)) {
        let on = Lines::of(doc, lines.iter().flat_map(|n| fed_from(doc, *n)));
        let Some(Supply::Ac1 { line_to_neutral, line_to_line: Some(line_to_line), .. }) = on.cores().supply else { return Err(NoDrop::Phases) };
        let of_it = |g: &&Given| g.system == "ac1" && g.volts == Ok(if g.between.is_some() { line_to_line.0 } else { line_to_neutral.0 });
        if !matches!(s, RatedSubject::Cable(_)) || !found.iter().all(of_it) {
            return Err(NoDrop::Phases);
        }
        return Ok(Given::new(Ok(line_to_neutral.0), "ac1", on.first_to_last()));
    }
    let names: BTreeSet<&str> = found.iter().map(|g| g.names.as_str()).collect();
    Ok(Given::new(first.volts, first.system, names.into_iter().collect::<Vec<_>>().join(", ")))
}

/// The line net `n` is on, its own or the one it is traced back to; none when it comes from none or from several.
pub(crate) fn line_of(doc: &Paths<'_>, n: NetKey) -> Option<String> {
    match Lines::of(doc, fed_from(doc, n)).lines.as_slice() {
        [(name, _)] => Some(name.clone()),
        _ => None,
    }
}

/// The one supply the lines among `nets` are on, their own or the one they are traced back to.
pub(crate) fn one_supply_of(doc: &Paths<'_>, nets: &[NetKey]) -> Option<Supply> {
    Lines::of(doc, nets.iter().flat_map(|n| fed_from(doc, *n))).cores().supply
}

/// Whether net `n` is on a return potential (`N`, `0V`), or with none lands on the common of a PLC slot's channels, which is
/// their return.
pub(crate) fn is_return(doc: &Document, n: NetKey) -> bool {
    match row_of(doc, n) {
        Some(p) => p.is_some_and(PotentialDef::goes_back),
        None => doc.connectivity().net(n).is_some_and(|net| net.connection_points.iter().any(|t| crate::plc::terminals::return_of(doc, *t))),
    }
}

/// Whether net `net` carries a potential that is left out, by its wires or its arrows.
pub(crate) fn carries_left_out(doc: &Document, net: &NetData) -> bool {
    let w = &doc.settings().wiring;
    let out = |p: Option<&PotentialDef>| p.is_some_and(|p| !p.checked);
    net.potentials.keys().any(|p| out(w.by_id(*p))) || net.names.iter().any(|n| out(w.potential(n)))
}

/// The named nets a side of a load on net `n` gets its potential from: itself, else the nearest traced back through
/// terminals, plugs, contacts, fuses and breakers; none when the trace comes to none.
fn fed_from(doc: &Paths<'_>, n: NetKey) -> Vec<NetKey> {
    trace_back(doc, n, Ways::Nearest, &mut |_| (), &mut BTreeSet::new())
}

/// Whether the device connection point `t` is on may give a supply of its own: a transformer, a power supply, a drive, or a
/// device the drawing does not say the inside of.
fn may_supply(doc: &Document, t: ConnectionPointId) -> bool {
    use ecad_model::DeviceType;
    let d = doc.connection_points().get(&t).and_then(ecad_model::ConnectionPoint::device).and_then(|c| doc.devices().get(&c));
    matches!(d.map(|d| &d.device_type), Some(DeviceType::PowerSupply(_) | DeviceType::PlcSlot(_) | DeviceType::General))
}

/// The way back from a net to what feeds it.
#[derive(Debug, Default)]
pub(crate) struct WayBack {
    /// The nearest named nets, by every way.
    pub(crate) named: BTreeSet<NetKey>,
    /// Every net read.
    pub(crate) passed: BTreeSet<NetKey>,
    /// A way comes to the output of something that gives a supply of its own ([`may_supply`]): the named nets are not what
    /// feeds it, or not always.
    pub(crate) made: bool,
}

/// Every way back from the nets `nets` to the named ones.
pub(crate) fn ways_back(doc: &Paths<'_>, nets: impl IntoIterator<Item = NetKey>) -> WayBack {
    let mut back = WayBack::default();
    let mut made = false;
    // A point where a device takes its supply, or its earth, gives none.
    let gives = |t: ConnectionPointId| {
        doc.connection_points().get(&t).is_some_and(|x| !x.protective_earth)
            && doc.point_role(t) != Some(ecad_model::PointRole::Supply)
            && may_supply(doc, t)
    };
    for n in nets {
        back.named.extend(trace_back(doc, n, Ways::Every, &mut |t| made |= gives(t), &mut back.passed));
    }
    back.made = made;
    back
}

/// Whether connection point `t` is a contact's.
fn contact(doc: &Document, t: ConnectionPointId) -> bool {
    let of = |c: DeviceId| {
        doc.devices()
            .get(&c)
            .is_some_and(|d| !matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_) | ecad_model::DeviceType::Connector(_)))
    };
    doc.connection_points().get(&t).and_then(ecad_model::ConnectionPoint::device).is_some_and(of)
}

/// How far a trace back goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ways {
    /// To the nearest named nets, by one way in of a change-over.
    Nearest,
    /// By every way to the first named net on it.
    Every,
}

/// [`fed_from`], telling `stopped` each point of a device the trace does not go through and adding the nets it reads to `passed`.
fn trace_back(doc: &Paths<'_>, n: NetKey, ways: Ways, stopped: &mut dyn FnMut(ConnectionPointId), passed: &mut BTreeSet<NetKey>) -> Vec<NetKey> {
    use super::trace::MAX_TRACE_NETS;
    let conn = doc.connectivity();
    let mut seen = BTreeSet::from([n]);
    let mut level = vec![n];
    let mut found = Vec::new();
    // Not from one way out of a change-over to the other.
    let mut came_by: BTreeSet<ConnectionPointId> = BTreeSet::new();
    while !level.is_empty() && seen.len() <= MAX_TRACE_NETS {
        passed.extend(&level);
        let (named, unnamed): (Vec<NetKey>, Vec<NetKey>) = level.iter().partition(|n| row_of(doc, **n).is_some());
        found.extend(named);
        if ways == Ways::Nearest && !found.is_empty() {
            return found;
        }
        level = unnamed;
        let mut next = Vec::new();
        for n in &level {
            let leads = doc.leads(*n);
            leads.stop.iter().filter(|t| !came_by.contains(t)).for_each(|t| stopped(*t));
            let over = leads.cross.iter().map(|(t, to)| {
                if ways == Ways::Nearest && contact(doc, *t) {
                    // Of a change-over's two ways out one feeds it at a time: the first that is wired tells its potential.
                    let wired = |x: &ConnectionPointId| {
                        conn.net_of(&Node::ConnectionPoint(*x)).and_then(|m| conn.net(m)).is_some_and(|net| !net.wires.is_empty())
                    };
                    let label = |x: &ConnectionPointId| doc.connection_points().get(x).and_then(|x| x.label.clone());
                    let first = to.iter().find(|x| wired(x)).and_then(label);
                    return (*t, to.iter().copied().filter(|x| label(x) == first).collect());
                }
                (*t, to.clone())
            });
            // A fuse or breaker is reached on its load side.
            let through = leads.found.iter().map(|(t, c, output)| (*t, super::load_tree::fed_at(doc, *t, *c, output.clone())));
            for (t, across) in over.chain(through) {
                if came_by.contains(&t) {
                    continue;
                }
                for x in across {
                    if let Some(m) = conn.net_of(&Node::ConnectionPoint(x)).filter(|m| seen.insert(*m)) {
                        came_by.insert(x);
                        next.push(m);
                    }
                }
                // Too far to be told, whatever else is found.
                if ways == Ways::Nearest && seen.len() > MAX_TRACE_NETS {
                    return found;
                }
            }
        }
        level = next;
    }
    found
}

/// What a load connected to `nets`, one for each of its sides, is supplied with: [`of_nets`] of where they come from,
/// and between two lines of one supply, single-phase at its line-to-line voltage. None when it cannot be told.
pub(crate) fn of_load(doc: &Paths<'_>, nets: impl IntoIterator<Item = NetKey>) -> Option<Given> {
    let mut from: BTreeSet<NetKey> = BTreeSet::new();
    let mut lost = false;
    for n in nets {
        let named = fed_from(doc, n);
        // A side with nothing wired to it is no side; one that comes from an unknown place may be the third line.
        lost |= named.is_empty() && doc.connectivity().net(n).is_some_and(|net| !net.wires.is_empty());
        from.extend(named);
    }
    let on = Lines::of(doc, from);
    on.cores().given.or_else(|| match on.lines.as_slice() {
        [(a, supply), (b, other)] if !lost && !on.neutral && supply == other => {
            let volts = match supply {
                Supply::Ac3 { line_to_line, .. } => Ok(line_to_line.0),
                Supply::Ac1 { line_to_line, .. } => line_to_line.map(|v| v.0).ok_or(NoDrop::LineVoltage),
                Supply::Dc { .. } => return None,
            };
            Some(Given { between: Some([a.clone(), b.clone()]), ..Given::new(volts, "ac1", format!("{a}\u{2013}{b}")) })
        }
        _ => None,
    })
}

/// The voltage between the two lines device `c` is connected to, or that it is not typed; none for a device that is not
/// connected to two lines and nothing else.
pub(crate) fn between_lines(doc: &Paths<'_>, c: DeviceId) -> Option<Result<f64, NoDrop>> {
    let conn = doc.connectivity();
    let on = |t: ConnectionPointId| conn.net_of(&Node::ConnectionPoint(t));
    let mut nets: BTreeSet<NetKey> = crate::checks::miswired::sides_of_load(doc, c).into_iter().filter_map(on).collect();
    if nets.is_empty() {
        let own = doc.connection_points_of(c).filter(|(_, p)| p.role != Some(ecad_model::PointRole::Output) && !p.protective_earth);
        nets = own.filter_map(|(t, _)| on(t)).collect();
    }
    of_load(doc, nets).filter(|g| g.between.is_some()).map(|g| g.volts)
}

/// What gives a cable more voltage than it is made for.
#[derive(Debug, Clone, PartialEq)]
pub enum Fed {
    /// The voltage typed on the cable.
    SetHere(f64),
    /// These line potentials, of one supply.
    Potentials(Vec<String>, Supply),
}

/// The first supply cable `k` is on that is above `rated`: the voltage `typed` on the cable, else the supply of each
/// line potential its cores are on or are traced back to, in the table's order. A potential left out of the checks, or
/// with no supply typed, says nothing. A direct voltage is compared as the voltage between conductors.
pub(crate) fn above(doc: &Paths<'_>, k: CableId, rated: CableVoltage, typed: Option<Volts>) -> Option<Fed> {
    if let Some(v) = typed {
        return (!rated.covers(v, None)).then_some(Fed::SetHere(v.0));
    }
    let on = Lines::of(doc, core_nets(doc, k).into_iter().flat_map(|n| fed_from(doc, n)));
    let checked = |name: &str| doc.settings().wiring.potential(name).is_none_or(|p| p.checked);
    let covers = |s: &Supply| match *s {
        Supply::Ac3 { line_to_line, line_to_neutral, .. } => rated.covers(line_to_line, line_to_neutral),
        Supply::Ac1 { line_to_neutral, line_to_line, .. } => rated.covers(line_to_line.unwrap_or(line_to_neutral), Some(line_to_neutral)),
        Supply::Dc { nominal } => rated.covers(ecad_model::geometry::units::Volts(nominal.0.abs()), None),
    };
    let (_, over) = on.lines.iter().find(|(name, s)| checked(name) && !covers(s))?;
    let names = on.lines.iter().filter(|(name, s)| s == over && checked(name)).map(|(name, _)| name.clone()).collect();
    Some(Fed::Potentials(names, *over))
}

/// The nets passed on the way back from `n` to the named ones ([`fed_from`]): what a cable's supply is read from.
pub(crate) fn passed(doc: &Paths<'_>, n: NetKey) -> BTreeSet<NetKey> {
    let mut seen = BTreeSet::new();
    trace_back(doc, n, Ways::Nearest, &mut |_| (), &mut seen);
    seen
}

/// The potentials that feed net `n`: its own, else those of every way back from it, and the nets passed to find them.
pub(crate) fn feeding(doc: &Paths<'_>, n: NetKey) -> (BTreeSet<PotentialId>, BTreeSet<NetKey>) {
    let mut seen = BTreeSet::new();
    let named = trace_back(doc, n, Ways::Every, &mut |_| (), &mut seen);
    (named.into_iter().flat_map(|n| potentials_on(doc, n)).collect(), seen)
}

/// Every potential on net `n` itself: more than one where a wire joins two.
pub(crate) fn potentials_on(doc: &Document, n: NetKey) -> BTreeSet<PotentialId> {
    let net = doc.connectivity().net(n).into_iter();
    net.flat_map(|net| net.potentials.keys().copied().chain(net_potential(doc, net).id)).collect()
}

/// Whether the volt drop of subject `s` is checked: no line it is on, or is traced back to, is left out of the checks.
pub(crate) fn is_checked(doc: &Paths<'_>, s: RatedSubject) -> bool {
    are_checked(doc, nets_of(doc, s))
}

/// Whether no line of `nets`, or that they are traced back to, is left out of the checks.
pub(crate) fn are_checked(doc: &Paths<'_>, nets: impl IntoIterator<Item = NetKey>) -> bool {
    doc.settings().wiring.potentials.iter().all(|p| p.checked)
        || !nets.into_iter().flat_map(|n| fed_from(doc, n)).any(|n| is_line(doc, n) && row_of(doc, n).flatten().is_some_and(|p| !p.checked))
}

/// The line potentials with a supply typed among some nets, in the table's order, and whether a return is among them.
struct Lines {
    lines: Vec<(String, Supply)>,
    neutral: bool,
}

impl Lines {
    fn of(doc: &Document, nets: impl IntoIterator<Item = NetKey>) -> Lines {
        let conn = doc.connectivity();
        let mut names: Vec<String> = Vec::new();
        for n in nets {
            let Some(net) = conn.net(n) else { continue };
            if let Some(n) = net_potential(doc, net).name
                && !names.iter().any(|x| x.eq_ignore_ascii_case(&n))
            {
                names.push(n);
            }
        }
        let table = &doc.settings().wiring.potentials;
        let rows: Vec<_> = table.iter().filter(|p| names.iter().any(|n| n.eq_ignore_ascii_case(p.name.as_str()))).collect();
        let neutral = rows.iter().any(|p| p.goes_back());
        let lines = rows
            .iter()
            .filter(|p| match p.kind {
                Some(k) => k.feeds(),
                None => p.supply.is_some(),
            })
            .filter_map(|p| p.supply.map(|s| (p.name.to_string(), s)))
            .collect();
        Lines { lines, neutral }
    }

    /// Their names, `L1–L3`.
    fn first_to_last(&self) -> String {
        let names = [self.lines.first(), self.lines.get(1..).and_then(<[_]>::last)].into_iter().flatten().map(|(name, _)| name.as_str());
        names.collect::<Vec<_>>().join("\u{2013}")
    }

    /// What they give together.
    fn cores(&self) -> Cores {
        let Lines { lines, neutral } = self;
        if lines.iter().any(|l| Some(l.1) != lines.first().map(|f| f.1)) {
            return Cores { given: None, mixed: lines.clone(), supply: None };
        }
        let (Some((first, s)), Some((last, _))) = (lines.first(), lines.last()) else { return Cores::default() };
        let words = if lines.len() == 1 { first.clone() } else { format!("{first}\u{2013}{last}") };
        let n = lines.len();
        let given = match *s {
            Supply::Ac3 { line_to_line, .. } if n >= 3 => Some(Given::new(Ok(line_to_line.0), "ac3", words)),
            Supply::Ac3 { line_to_neutral, .. } if n == 1 && *neutral => {
                Some(Given::new(line_to_neutral.map(|v| v.0).ok_or(NoDrop::NeutralVoltage), "ac1", words))
            }
            Supply::Ac3 { .. } => None,
            // Two such lines feed loads to the neutral, or between them (split phase): the loads say which.
            Supply::Ac1 { line_to_neutral, .. } if n == 1 => Some(Given::new(Ok(line_to_neutral.0), "ac1", words)),
            Supply::Ac1 { .. } => None,
            Supply::Dc { nominal } => Some(Given::new(Ok(nominal.0.abs()), "dc", words)),
        };
        Cores { given, mixed: Vec::new(), supply: Some(*s) }
    }
}

/// What the potentials of `nets` give together.
pub(crate) fn of_nets(doc: &Document, nets: impl IntoIterator<Item = NetKey>) -> Cores {
    Lines::of(doc, nets).cores()
}

/// The mixed potentials in words: `L1 (400/230 V 3~), 24V (24 V DC)`.
pub(crate) fn mixed_words(mixed: &[(String, Supply)]) -> String {
    mixed.iter().map(|(n, s)| format!("{n} ({s})")).collect::<Vec<String>>().join(", ")
}

/// A supply in words from its voltage and system word: `400 V 3~`, `230 V 1~`, `24 V DC`.
pub fn supply_words(volts: f64, system: &str) -> String {
    let v = crate::devices::ratings::dataset::fmt_num(volts);
    match system {
        "ac3" => format!("{v} V 3~"),
        "dc" => format!("{v} V DC"),
        _ => format!("{v} V 1~"),
    }
}
