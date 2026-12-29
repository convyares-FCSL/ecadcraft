//! The mains, and what is fed by the name of its potential.
//!
//! # Semantics
//! - **The mains** are the line potentials with a supply typed that no device feeds. Those that follow the project's incoming
//!   supply make one, with the returns that follow it; three phases stand 120° apart in the order of the potentials table, and
//!   the two lines of a split phase as far apart as their two voltages say. A line with a supply of its own makes one, with
//!   the other lines of the same AC supply. A potential that no wire carries is left out.
//! - The voltages of a three-phase supply are worked out from the one typed between its lines, so that they agree: 400 V
//!   between two of them, and 231 V to the neutral.
//! - **The return** of a line with its own supply is, the first that there is: one with the same supply typed, one typed as AC
//!   or DC alike, one with no supply typed: a neutral for AC and a DC return for DC before any
//!   other. The table does not say which belongs to which, so it can be several, all at 0 V.
//! - **A potential drawn again** on a net of its own is fed from where it is made, as the load tree has it
//!   ([`crate::circuits::load_tree`], "Through a potential"): from the mains; else from the device the potential is typed as fed
//!   by; else from its one net that something feeds, a supply's before a breaker's. Of several it is not known which: it stays apart.
//! - **A net that a breaker, a contact or anything else that opens leads to** from another net of its potential is never
//!   joined by the name: it is fed through that. Whether a contact is closed changes nothing here.
//! - **A device nothing is known of** ([`super::super::gaps`]) can lead from any of its points to any other, so it opens like the rest: a
//!   net behind it is not fed by the name of the one before it. Only an arrow with the name of the potential draws that again there.
//! - **A net with a voltage of its own on it,** as the channels of a safety relay and the signal of a sensor have, is never fed by a name,
//!   nor is what a contact leads to from there.
//! - The nets of a return, or of an earth, are one conductor whoever feeds them.
//! - **A line with a supply typed is no mains when something drawn leads to it** ([`Potentials::led_to`]): a contact, a breaker, an output
//!   of a PLC or a device nothing is known of, from a net that a supply makes, from the incoming supply, or from a line of its own. It then
//!   has what comes through that, as `24V_SAFE` behind a safety relay has. A contact does not say which of its sides is fed: a supply that
//!   makes one of them, or the incoming one, does, and else the side drawn first leads to the other. What makes DC of AC can be a device
//!   nothing is known of; none makes AC of DC. Of two AC lines on such a device, as the phases of a drive, one with a way in of its own is
//!   not behind the other.
//! - A potential comes into a net at one point ([`Potentials::entry`]), so that a wire that is cut takes away what is past it.
//! - **A mains named only behind its main switch** or a breaker comes in ahead of that, where the drawing begins
//!   ([`Potentials::front`]). What is ahead has no name of its own. Of a switch, which has no supply side, ahead is what is
//!   drawn first. The potential drawn again elsewhere is then fed from behind the switch.
//! - **A line that nothing feeds** has no supply typed, and nothing that makes one leads to it. It is told, and nothing is assumed.
//!   One that another of these leads to, through a breaker, is dead because of that one and is not told beside it.
//! - **A supply assumed for a trial** ([`super::Assumed`]) is that of the potentials that follow the incoming supply, whatever is
//!   typed for them. When none of these is a line that is drawn, it is that of the lines that nothing feeds, all together in the order
//!   of the table, with the returns that no supply of the drawing makes.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::source::supply_output;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, net_potential};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, NetKey, PointRole, PotentialId};

use super::super::gaps::{gaps, own_voltage_at};
use super::super::model::{Circuit, Kind, Mains, MainsLine, Moves, Point, Unknown, Volts};
use super::{Is, Joins, Place, Source};
use crate::circuits::{incoming, trace};

/// What the potentials of a drawing are in its circuit.
pub(super) struct Found {
    pub(super) by_potential: BTreeMap<PotentialId, Point>,
    /// The lines that are drawn and that nothing feeds, in the order of the table.
    pub(super) unfed: Vec<PotentialId>,
}

/// The mains put into `circuit`, a point for each of their potentials after `points`, and the joins of what is fed by name.
/// `inside` are the pairs of points that a device joins inside it, from the one that is fed.
pub(super) fn read(
    source: &Source<'_>, circuit: &mut Circuit, inside: &[[Point; 2]], assumed: Option<Supply>, points: &mut Vec<Is>, joins: &mut Joins,
) -> Found {
    let mut p = Potentials::of(source, circuit, inside);
    p.assume(assumed);
    let mut by_potential: BTreeMap<PotentialId, Point> = BTreeMap::new();
    for lines in p.mains() {
        let lines = lines.into_iter().map(|(potential, volts)| {
            let point = *by_potential.entry(potential).or_insert_with(|| {
                points.push(Is::Potential(potential));
                points.len() - 1
            });
            MainsLine { potential, point, volts }
        });
        let lines = lines.collect();
        circuit.mains.push(Mains { lines });
    }
    let unfed = p.join(&by_potential, joins);
    Found { by_potential, unfed }
}

struct Potentials<'s, 'd> {
    source: &'s Source<'d>,
    /// The nets of each potential, by their first connection point.
    nets: BTreeMap<PotentialId, Vec<NetKey>>,
    /// The nets with an output of a power supply or a transformer on them.
    made: BTreeSet<NetKey>,
    /// The outputs of what makes a voltage, whatever the drawing stores it as.
    outputs: BTreeSet<ConnectionPointId>,
    /// Where what opens leads to from each net; of a breaker's pole from its supply side only.
    across: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// The nets at the other side of the main poles of the switches and breakers on each net; of a breaker from its load side only.
    ahead: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// Of those pairs, behind and ahead, the ones of a device with a supply side.
    sided: BTreeSet<(NetKey, NetKey)>,
    /// The nets on each device nothing is known of, or a part of one, but for returns and earths.
    unknown: Vec<BTreeSet<NetKey>>,
    /// Its points.
    unknown_points: BTreeMap<ConnectionPointId, usize>,
    /// The nets with a voltage of their own that no name feeds, with what contacts lead to from there.
    apart: BTreeSet<NetKey>,
    /// The lines that something drawn leads to, and the nets where it does.
    led: BTreeSet<PotentialId>,
    led_at: BTreeSet<NetKey>,
    /// The supply a person assumes for a trial, and the lines it stands for when none follows the incoming supply.
    assumed: Option<Supply>,
    assumed_for: BTreeSet<PotentialId>,
}

/// Whether potential `p` brings the current back. A PEN is an earth and the neutral too, and follows the incoming supply.
fn is_return(p: &PotentialDef) -> bool {
    match p.kind {
        Some(PotentialKind::Neutral | PotentialKind::Return) => true,
        Some(PotentialKind::Earth) => p.follows_incoming,
        Some(PotentialKind::Line) | None => false,
    }
}

fn is_line(p: &PotentialDef) -> bool {
    matches!(p.kind, Some(PotentialKind::Line) | None)
}

/// Whether potential `p` is said to be a line, and not one that nothing is said of.
pub(super) fn is_said_line(p: &PotentialDef) -> bool {
    p.kind == Some(PotentialKind::Line)
}

/// Whether potential `p` is said to bring the current back, and is no earth.
pub(super) fn is_said_return(p: &PotentialDef) -> bool {
    p.kind.is_some_and(PotentialKind::goes_back)
}

fn is_dc(s: Supply) -> bool {
    matches!(s, Supply::Dc { .. })
}

/// What line `n` of supply `s` has against the return.
fn volts(s: Supply, n: usize) -> Volts {
    let turned = |size: f64, by: f64| Volts { ac: [size * by.cos(), size * by.sin()], dc: 0.0 };
    match s {
        Supply::Ac3 { line_to_line, .. } => turned(line_to_line.0 / 3f64.sqrt(), (n % 3) as f64 * std::f64::consts::TAU / 3.0),
        Supply::Ac1 { line_to_neutral, line_to_line, .. } => {
            let apart = line_to_line.map_or(0.0, |l| 2.0 * (l.0 / (2.0 * line_to_neutral.0)).clamp(0.0, 1.0).asin());
            turned(line_to_neutral.0, (n % 2) as f64 * apart)
        }
        Supply::Dc { nominal } => Volts { ac: [0.0, 0.0], dc: nominal.0 },
    }
}

impl<'s, 'd> Potentials<'s, 'd> {
    fn of(source: &'s Source<'d>, circuit: &Circuit, inside: &[[Point; 2]]) -> Potentials<'s, 'd> {
        let doc = &source.doc;
        let conn = doc.connectivity();
        // A net's key changes from one build to the next: they are taken by their points.
        let mut all: Vec<_> = conn.nets().filter_map(|(n, net)| Some((*net.connection_points.first()?, n, net))).collect();
        all.sort_unstable_by_key(|(first, ..)| *first);
        let mut nets: BTreeMap<PotentialId, Vec<NetKey>> = BTreeMap::new();
        for (_, n, net) in &all {
            if let Some(id) = net_potential(doc, net).id {
                nets.entry(id).or_default().push(*n);
            }
        }
        let net_of = |t: ConnectionPointId| conn.net_of_connection_point(t);
        let ids: Vec<ConnectionPointId> = doc.connection_points().keys().copied().collect();
        let mut outputs: BTreeSet<ConnectionPointId> = ids.iter().copied().filter(|t| supply_output(doc, *t).is_some()).collect();
        for d in &circuit.devices {
            if let Some(Kind::Supply(s)) = &d.kind {
                outputs.extend(s.output.iter().filter_map(|p| ids.get(*p)));
            }
        }
        let made: BTreeSet<NetKey> = outputs.iter().filter_map(|t| net_of(*t)).collect();

        let net_at = |p: Point| ids.get(p).and_then(|t| net_of(*t));
        let mut makes_dc: BTreeMap<NetKey, bool> = BTreeMap::new();
        for d in &circuit.devices {
            if let Some(Kind::Supply(s)) = &d.kind {
                makes_dc.extend(s.output.iter().filter_map(|p| Some((net_at(*p)?, s.output_dc))));
            }
        }
        let mut across: BTreeMap<NetKey, BTreeSet<NetKey>> = BTreeMap::new();
        let mut cross = |a: Option<NetKey>, b: Option<NetKey>| {
            if let (Some(a), Some(b)) = (a, b)
                && a != b
            {
                across.entry(a).or_default().insert(b);
            }
        };
        for [from, to] in inside {
            cross(net_at(*from), net_at(*to));
        }
        let mut ahead: BTreeMap<NetKey, BTreeSet<NetKey>> = BTreeMap::new();
        let mut sided = BTreeSet::new();
        for d in &circuit.devices {
            // An output of a PLC or a sensor gives what it is fed.
            let gives = matches!(d.kind, Some(Kind::Card(_) | Kind::FedSensor(_)));
            // A breaker's pole runs from its supply side to its load side; an RCD and an overload relay have no such sides.
            let breaker = matches!(d.kind, Some(Kind::Breaker(_)));
            let has_sides = breaker && !passes_both_ways(doc, d.id);
            for w in &d.ways {
                let [a, b] = w.ends.map(net_at);
                cross(a, b);
                if !(gives || has_sides && w.power && w.moves == Moves::WithDevice) {
                    cross(b, a);
                }
                if let (Some(a), Some(b)) = (a, b)
                    && a != b
                    && w.power
                    && (breaker || d.kind == Some(Kind::Disconnect))
                {
                    ahead.entry(b).or_default().insert(a);
                    if has_sides {
                        sided.insert((b, a));
                    } else {
                        ahead.entry(a).or_default().insert(b);
                    }
                }
            }
            // A contact that is not known opens too: it is found as the load tree finds it.
            if d.unknown.contains(&Unknown::Contact) && !gives {
                for (t, _) in doc.connection_points_of(d.id) {
                    trace::contact_points(doc, t).into_iter().for_each(|x| cross(net_of(t), net_of(x)));
                }
            }
        }
        let (relays, others): (Vec<_>, Vec<_>) = circuit.devices.iter().partition(|d| matches!(d.kind, Some(Kind::SafetyRelay(_))));
        let own: BTreeSet<NetKey> = relays.into_iter().flat_map(own_voltage_at).filter_map(net_at).collect();
        // What comes out of electronics whose supply is not known has a voltage of its own too.
        let given_out = circuit.devices.iter().enumerate().filter(|(_, d)| matches!(d.kind, Some(Kind::Card(_) | Kind::FedSensor(_))));
        let electronics: BTreeSet<usize> = given_out.map(|(i, _)| i).collect();
        let gives = circuit.not_known.iter().filter(|(_, part)| electronics.contains(&part.0)).filter_map(|(p, _)| net_at(*p));
        let gives = gives.chain(others.into_iter().flat_map(own_voltage_at).filter_map(net_at)).collect();
        let gaps: Vec<Vec<ConnectionPointId>> = gaps(circuit).iter().map(|gap| gap.all().filter_map(|p| ids.get(p).copied()).collect()).collect();
        let mut out = Potentials {
            source,
            nets,
            made,
            outputs,
            across,
            ahead,
            sided,
            unknown: Vec::new(),
            unknown_points: BTreeMap::new(),
            apart: BTreeSet::new(),
            led: BTreeSet::new(),
            led_at: BTreeSet::new(),
            assumed: None,
            assumed_for: BTreeSet::new(),
        };
        out.lead_through(&gaps);
        out.keep_apart(own, gives);
        (out.led, out.led_at) = out.led_to(&makes_dc);
        out
    }

    /// The potential of net `n`.
    fn on(&self, n: NetKey) -> Option<&PotentialDef> {
        let doc = &self.source.doc;
        let id = net_potential(doc, doc.connectivity().net(n)?).id?;
        doc.settings().wiring.by_id(id)
    }

    /// Whether an arrow with the name of its potential comes to net `n`: it is drawn again there.
    fn is_drawn_again(&self, n: NetKey) -> bool {
        let doc = &self.source.doc;
        let (Some(net), Some(own)) = (doc.connectivity().net(n), self.on(n)) else { return false };
        net.names.iter().any(|name| doc.settings().wiring.potential(name).is_some_and(|p| p.id == own.id))
    }

    /// Has the devices nothing is known of, each by its points, lead from each net to the others of the same potential, and by nets with none.
    fn lead_through(&mut self, gaps: &[Vec<ConnectionPointId>]) {
        for (i, points) in gaps.iter().enumerate() {
            self.unknown_points.extend(points.iter().map(|t| (*t, i)));
            let nets: BTreeSet<NetKey> = points.iter().filter_map(|t| self.source.doc.connectivity().net_of_connection_point(*t)).collect();
            self.unknown.push(nets);
        }
        let mut pairs: Vec<(NetKey, NetKey)> = Vec::new();
        for nets in &self.unknown {
            for (a, b) in nets.iter().flat_map(|a| nets.iter().map(move |b| (*a, *b))).filter(|(a, b)| a != b) {
                let leads = match (self.on(a), self.on(b)) {
                    (Some(p), Some(q)) => p.id == q.id && !(self.is_drawn_again(b) || (!is_line(q) && self.comes_in_at(b).is_some())),
                    (Some(p), None) | (None, Some(p)) => is_line(p) && !self.is_drawn_again(b),
                    (None, None) => true,
                };
                pairs.extend(leads.then_some((a, b)));
            }
        }
        for (a, b) in pairs {
            self.across.entry(a).or_default().insert(b);
        }
        for nets in &mut self.unknown {
            let wiring = &self.source.doc;
            nets.retain(|n| {
                let net = wiring.connectivity().net(*n);
                let id = net.and_then(|net| net_potential(wiring, net).id);
                id.and_then(|id| wiring.settings().wiring.by_id(id)).is_none_or(is_line)
            });
        }
    }

    /// Whether point `t` of net `n` is of a device nothing is known of that has another net of the same potential, or of none: it can lead
    /// here from there, so nothing comes in at it.
    fn is_led_through(&self, n: NetKey, t: ConnectionPointId) -> bool {
        let id = |n: NetKey| self.on(n).map(|p| p.id);
        let nets = self.unknown_points.get(&t).and_then(|i| self.unknown.get(*i));
        nets.is_some_and(|nets| nets.iter().any(|m| *m != n && (id(*m).is_none() || id(*m) == id(n))))
    }

    /// Has no name feed the nets `own`, where a safety relay has a voltage of its own, nor those that other electronics give one (`gives`)
    /// and that nothing else comes in at; with what contacts lead to from there, up to where something else comes in or is fed.
    fn keep_apart(&mut self, own: BTreeSet<NetKey>, gives: Vec<NetKey>) {
        let mut open: Vec<NetKey> = own.into_iter().filter(|n| !self.made.contains(n) && !self.is_drawn_again(*n)).collect();
        open.extend(gives.into_iter().filter(|n| !self.made.contains(n) && self.comes_in_at(*n).is_none()));
        let mut apart: BTreeSet<NetKey> = open.iter().copied().collect();
        while let Some(n) = open.pop() {
            for m in self.across.get(&n).into_iter().flatten() {
                if !apart.contains(m) && !self.made.contains(m) && self.comes_in_at(*m).is_none() && !self.is_fed_at(*m) {
                    apart.insert(*m);
                    open.push(*m);
                }
            }
        }
        self.apart = apart;
    }

    /// Whether something that is known to have a supply side is fed at net `n`: a breaker, a power supply, or electronics.
    fn is_fed_at(&self, n: NetKey) -> bool {
        let doc = &self.source.doc;
        let net = doc.connectivity().net(n);
        net.is_some_and(|net| net.connection_points.iter().any(|t| doc.point_role(*t) == Some(PointRole::Supply)))
    }

    /// The lines that something drawn leads to, and the nets of them where it does. `makes_dc`: whether a supply makes DC on a net.
    fn led_to(&self, makes_dc: &BTreeMap<NetKey, bool>) -> (BTreeSet<PotentialId>, BTreeSet<NetKey>) {
        let mut places: BTreeMap<NetKey, Place> = BTreeMap::new();
        let mut reached: BTreeSet<NetKey> = BTreeSet::new();
        for n in &self.made {
            let typed = self.on(*n).and_then(|p| p.supply).map(is_dc);
            if self.on(*n).is_none_or(is_line) {
                reached.extend(self.led_from(*n, makes_dc.get(n).copied().or(typed), true, &mut places));
            }
        }
        for p in self.table().iter().filter(|p| is_line(p) && p.follows_incoming) {
            for n in self.nets_of(p) {
                reached.extend(self.led_from(*n, p.supply.map(is_dc), true, &mut places));
            }
        }
        let is_own = |p: &&PotentialDef| {
            is_line(p) && !p.follows_incoming && self.fed_by(p).is_none() && !self.nets_of(p).iter().any(|n| self.made.contains(n))
        };
        let (mut led, mut led_at) = (BTreeSet::new(), BTreeSet::new());
        let mut own: Vec<(Place, &PotentialDef, Vec<NetKey>)> = Vec::new();
        for p in self.table().iter().filter(is_own) {
            let nets = self.can_be_fed(self.nets_of(p));
            if nets.is_empty() && !self.nets_of(p).is_empty() {
                // It has the voltage of some electronics alone.
                led.insert(p.id);
            }
            let heads = self.heads(&nets);
            let first = heads.iter().map(|n| self.place_of(*n, &mut places)).min();
            own.extend(first.map(|place| (place, p, heads)));
        }
        own.sort_by_key(|(place, ..)| *place);
        for (_, p, heads) in own {
            let at: Vec<NetKey> = heads.iter().copied().filter(|n| reached.contains(n)).collect();
            if at.is_empty() {
                for n in self.nets_of(p) {
                    reached.extend(self.led_from(*n, p.supply.map(is_dc), false, &mut places));
                }
            } else {
                led.insert(p.id);
                led_at.extend(at);
            }
        }
        (led, led_at)
    }

    fn place_of(&self, n: NetKey, places: &mut BTreeMap<NetKey, Place>) -> Place {
        *places.entry(n).or_insert_with(|| self.place(n))
    }

    /// The nets that what is drawn leads to from net `from`, without it. It has DC or AC, when that is known. `is_fed`: that a supply feeds
    /// it is certain, so a contact leads on whichever side of it is drawn first.
    fn led_from(&self, from: NetKey, dc: Option<bool>, is_fed: bool, places: &mut BTreeMap<NetKey, Place>) -> BTreeSet<NetKey> {
        let none = BTreeSet::new();
        let mut out = BTreeSet::new();
        let mut open = vec![from];
        while let Some(a) = open.pop() {
            let mut next: Vec<NetKey> = Vec::new();
            for b in self.across.get(&a).unwrap_or(&none) {
                let both_ways = self.across.get(b).is_some_and(|back| back.contains(&a));
                let on = self.on(*b);
                let other_sort = on.and_then(|p| p.supply).zip(dc).is_some_and(|(s, dc)| is_dc(s) != dc);
                if on.is_none_or(is_line) && !other_sort && (is_fed || !both_ways || self.place_of(a, places) <= self.place_of(*b, places)) {
                    next.push(*b);
                }
            }
            for b in self.unknown.iter().filter(|nets| nets.contains(&a)).flatten().filter(|b| **b != a) {
                let to_dc = self.on(*b).and_then(|p| p.supply).map(is_dc);
                let can_be = match (dc, to_dc) {
                    (Some(true), Some(false)) => false,
                    (_, Some(true)) => !self.is_drawn_again(*b) || dc != Some(true),
                    (_, Some(false) | None) => self.comes_in_at(*b).is_none(),
                };
                if can_be && (is_fed || self.place_of(a, places) <= self.place_of(*b, places)) {
                    next.push(*b);
                }
            }
            open.extend(next.into_iter().filter(|b| *b != from && out.insert(*b)));
        }
        out
    }

    /// Those of `nets` that a name can feed: not one with a voltage of its own.
    fn can_be_fed(&self, nets: &[NetKey]) -> Vec<NetKey> {
        nets.iter().copied().filter(|n| !self.apart.contains(n)).collect()
    }

    /// Take `supply` for the incoming one, for this reading only.
    fn assume(&mut self, supply: Option<Supply>) {
        if supply.is_some() && !self.table().iter().any(|p| is_line(p) && p.follows_incoming && !self.nets_of(p).is_empty()) {
            let mains = self.mains().into_iter().flatten().map(|(potential, _)| (potential, 0)).collect();
            self.assumed_for = self.join(&mains, &mut Joins::default()).into_iter().collect();
        }
        self.assumed = supply;
    }

    /// The supply of potential `p`: typed, or assumed.
    fn supply_of(&self, p: &PotentialDef) -> Option<Supply> {
        self.assumed.filter(|_| self.follows(p)).or(p.supply)
    }

    /// Whether potential `p` is of the incoming supply.
    fn follows(&self, p: &PotentialDef) -> bool {
        p.follows_incoming || self.assumed_for.contains(&p.id)
    }

    fn table(&self) -> &[PotentialDef] {
        &self.source.doc.settings().wiring.potentials
    }

    fn nets_of(&self, p: &PotentialDef) -> &[NetKey] {
        self.nets.get(&p.id).map(Vec::as_slice).unwrap_or_default()
    }

    /// The device potential `p` is typed as fed by, when there is one.
    fn fed_by(&self, p: &PotentialDef) -> Option<DeviceId> {
        p.fed_by.filter(|c| self.source.doc.devices().contains_key(c))
    }

    /// Whether potential `p` comes in from outside: from the incoming supply, or its own when no device makes it.
    fn comes_in(&self, p: &PotentialDef) -> bool {
        let is_made = || self.led.contains(&p.id) || self.nets_of(p).iter().any(|n| self.made.contains(n));
        let own = || self.fed_by(p).is_none() && (p.follows_incoming || !is_made());
        self.supply_of(p).is_some() && (self.assumed_for.contains(&p.id) || own())
    }

    /// The conductors of each mains.
    fn mains(&self) -> Vec<Vec<(PotentialId, Volts)>> {
        let drawn = |p: &&PotentialDef| !self.nets_of(p).is_empty();
        let mut out: Vec<(Supply, Vec<PotentialId>, Vec<&PotentialDef>)> = Vec::new();
        let lines = || self.table().iter().filter(|p| is_line(p) && self.comes_in(p));
        if let Some(supply) = lines().find(|p| self.follows(p)).and_then(|p| self.supply_of(p)) {
            let mut returns: Vec<PotentialId> =
                self.table().iter().filter(|p| p.follows_incoming && is_return(p)).filter(drawn).map(|p| p.id).collect();
            if returns.is_empty() && !self.assumed_for.is_empty() {
                returns = self.returns_of(supply, |p| !self.nets_of(p).iter().any(|n| self.made.contains(n)));
            }
            out.push((supply, returns, lines().filter(|p| self.follows(p)).collect()));
        }
        for p in lines().filter(|p| !self.follows(p)) {
            let Some(supply) = p.supply else { continue };
            let returns = self.returns_of(supply, |_| true);
            match out.iter_mut().find(|(s, r, l)| *s == supply && *r == returns && !is_dc(supply) && l.iter().all(|p| !self.follows(p))) {
                Some((_, _, lines)) => lines.push(p),
                None => out.push((supply, returns, vec![p])),
            }
        }
        let conductors = |(supply, returns, mut lines): (Supply, Vec<PotentialId>, Vec<&PotentialDef>)| {
            // A table with more lines than the supply has phases (`L` beside `L1` to `L3`): those that are drawn count.
            if lines.len() > 3 {
                lines.retain(drawn);
            }
            let lines = lines.into_iter().enumerate().filter(|(_, p)| drawn(p)).map(|(n, p)| (p.id, volts(supply, n)));
            let lines: Vec<_> = lines.collect();
            (!lines.is_empty()).then(|| lines.into_iter().chain(returns.into_iter().map(|r| (r, Volts::default()))).collect())
        };
        out.into_iter().filter_map(conductors).collect()
    }

    /// The returns of a line with the supply `s` of its own, of those that `may` be.
    fn returns_of(&self, s: Supply, may: impl Fn(&PotentialDef) -> bool) -> Vec<PotentialId> {
        let returns = || self.table().iter().filter(|p| is_return(p) && !self.nets_of(p).is_empty() && may(p));
        let own = if is_dc(s) { PotentialKind::Return } else { PotentialKind::Neutral };
        let first_of = |tiers: [Vec<PotentialId>; 4]| tiers.into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        first_of([
            returns().filter(|p| p.supply == Some(s)).map(|p| p.id).collect(),
            returns().filter(|p| p.supply.is_some_and(|x| is_dc(x) == is_dc(s))).map(|p| p.id).collect(),
            returns().filter(|p| p.supply.is_none() && p.kind == Some(own)).map(|p| p.id).collect(),
            returns().filter(|p| p.supply.is_none()).map(|p| p.id).collect(),
        ])
    }

    /// The nets that what opens leads to from the nets `from`, with them.
    fn past(&self, from: impl IntoIterator<Item = NetKey>) -> BTreeSet<NetKey> {
        let mut out = BTreeSet::new();
        let mut open: Vec<NetKey> = from.into_iter().collect();
        while let Some(n) = open.pop() {
            if out.insert(n) {
                open.extend(self.across.get(&n).into_iter().flatten());
            }
        }
        out
    }

    /// Those of `nets` that nothing that opens leads to from another of them. Of some that lead to each other, as the two sides of
    /// a main switch do, the one a supply makes, else the one drawn first.
    fn heads(&self, nets: &[NetKey]) -> Vec<NetKey> {
        let mut nets = nets.to_vec();
        // One that only a device nothing is known of leads to is behind the one that something else comes in at.
        let is_behind = |n: NetKey| {
            let points = self.source.doc.connectivity().net(n).map(|net| &net.connection_points);
            points.is_some_and(|points| points.iter().any(|t| self.is_led_through(n, *t))) && self.comes_in_at(n).is_none()
        };
        nets.sort_by_cached_key(|n| (!self.made.contains(n), is_behind(*n), self.place(*n)));
        let mut heads: Vec<NetKey> = Vec::new();
        let mut covered: BTreeSet<NetKey> = BTreeSet::new();
        for n in &nets {
            if covered.contains(n) {
                continue;
            }
            let past = self.past([*n]);
            heads.retain(|h| !past.contains(h));
            heads.push(*n);
            covered.extend(past);
        }
        heads
    }

    /// Where a potential comes into net `n` on the drawing ([`Potentials::entry`]).
    fn place(&self, n: NetKey) -> Place {
        self.entry(n).and_then(|t| self.source.drawn_at(t)).map_or((usize::MAX, 0, 0), |(place, ..)| place)
    }

    /// Where the mains that is named on net `n` comes in ahead of the switches and breakers that `n` is behind. None when nothing
    /// is drawn there for it to come in at, when that has a name or a supply of its own, and when it could be several places.
    fn front(&self, n: NetKey) -> Option<ConnectionPointId> {
        let doc = &self.source.doc;
        let nameless = |m: &NetKey| {
            let net = doc.connectivity().net(*m);
            !self.made.contains(m) && net.is_some_and(|net| net_potential(doc, net).name.is_none())
        };
        if self.made.contains(&n) {
            return None;
        }
        let behind = self.place(n);
        let mut found: BTreeMap<NetKey, ConnectionPointId> = BTreeMap::new();
        let mut came_from: BTreeMap<NetKey, NetKey> = BTreeMap::new();
        // Each net with whether every device on the way says itself which of its sides is ahead.
        let mut open = vec![(n, true)];
        while let Some((at, known)) = open.pop() {
            if at != n
                && let Some((place, t)) = self.comes_in_at(at)
                && (known || place < behind)
            {
                found.insert(at, t);
            }
            for m in self.ahead.get(&at).into_iter().flatten().filter(|m| **m != n && nameless(m)) {
                if let std::collections::btree_map::Entry::Vacant(e) = came_from.entry(*m) {
                    e.insert(at);
                    open.push((*m, known && self.sided.contains(&(at, *m))));
                }
            }
        }
        // Between two switches it does not come in: only ahead of them all.
        for start in found.keys().copied().collect::<Vec<_>>() {
            let mut at = start;
            while let Some(m) = came_from.get(&at) {
                found.remove(m);
                at = *m;
            }
        }
        let mut found = found.into_values();
        found.next().filter(|_| found.next().is_none())
    }

    /// Join each net fed by the name of its potential to where that is made. The lines that nothing feeds.
    fn join(&self, mains: &BTreeMap<PotentialId, Point>, joins: &mut Joins) -> Vec<PotentialId> {
        let entry = |n: NetKey| self.source.at(self.entry(n)?);
        // What something feeds: the mains, a supply, or what these lead to.
        let mut fed = self.past(self.made.iter().copied());
        let mut loose: Vec<(&PotentialDef, Vec<NetKey>)> = Vec::new();
        for p in self.table() {
            let heads = self.heads(&self.can_be_fed(self.nets_of(p)));
            let point = mains.get(&p.id).copied();
            if let (Some(point), Some(first)) = (point, heads.first().copied())
                && self.front(first).is_some()
            {
                // The others are the same potential drawn again: fed from behind the switch, but for one with a way in of its own.
                for n in &heads {
                    match self.front(*n).and_then(|t| self.source.at(t)) {
                        Some(front) => joins.join(point, front),
                        None => joins.chain(entry(first).into_iter().chain(entry(*n))),
                    }
                }
                fed.extend(self.past(heads));
                continue;
            }
            if !is_line(p) {
                joins.chain(point.into_iter().chain(heads.into_iter().filter_map(entry)));
                continue;
            }
            match point {
                Some(point) => {
                    // A net a supply makes has its voltage from there.
                    let heads: Vec<NetKey> = heads.into_iter().filter(|n| !self.made.contains(n)).collect();
                    heads.iter().filter_map(|n| entry(*n)).for_each(|e| joins.join(point, e));
                    fed.extend(self.past(heads));
                }
                None if heads.len() > 1 || self.fed_by(p).is_some() => loose.push((p, heads)),
                None => {}
            }
        }
        // A potential fed by name can feed what makes the next one.
        loop {
            let before = loose.len();
            loose.retain(|(p, heads)| {
                let Some(from) = self.maker(p, heads, &fed) else { return true };
                let to: Vec<NetKey> = heads.iter().copied().filter(|n| *n != from && !fed.contains(n)).collect();
                if let Some(a) = entry(from) {
                    to.iter().filter_map(|n| entry(*n)).for_each(|b| joins.join(a, b));
                }
                fed.extend(self.past(to));
                false
            });
            if loose.len() == before {
                break;
            }
        }
        let is_unfed = |p: &&PotentialDef| {
            let nets = self.nets_of(p);
            is_line(p) && !mains.contains_key(&p.id) && !nets.is_empty() && !nets.iter().any(|n| fed.contains(n))
        };
        // One that another of them leads to is dead because of that one. One behind what nothing is known of is told with that.
        let mut roots: Vec<&PotentialDef> = Vec::new();
        let mut covered: BTreeSet<NetKey> = BTreeSet::new();
        for p in self.table().iter().filter(is_unfed).filter(|p| !self.is_behind_unknown(p)) {
            let nets = self.nets_of(p);
            if nets.iter().any(|n| covered.contains(n)) {
                continue;
            }
            let past = self.past(nets.iter().copied());
            roots.retain(|q| !self.nets_of(q).iter().any(|n| past.contains(n)));
            roots.push(p);
            covered.extend(past);
        }
        roots.into_iter().map(|p| p.id).collect()
    }

    /// The net potential `p` is made on, `heads` being its nets that no other leads to; none while it is not known.
    fn maker(&self, p: &PotentialDef, heads: &[NetKey], fed: &BTreeSet<NetKey>) -> Option<NetKey> {
        let one = |nets: Vec<NetKey>| if let [n] = nets.as_slice() { Some(*n) } else { None };
        if let Some(c) = self.fed_by(p) {
            let doc = &self.source.doc;
            let outputs =
                doc.connection_points_of(c).map(|(t, _)| t).filter(|t| doc.point_role(*t) == Some(PointRole::Output) || self.outputs.contains(t));
            let on: BTreeSet<NetKey> = outputs.filter_map(|t| doc.connectivity().net_of_connection_point(t)).collect();
            // Of several outputs, the one on the potential itself.
            let own: Vec<NetKey> = on.iter().copied().filter(|n| self.nets_of(p).contains(n)).collect();
            return one(own).or_else(|| one(on.into_iter().collect()));
        }
        let of = |known: &BTreeSet<NetKey>| one(heads.iter().copied().filter(|n| known.contains(n)).collect());
        of(fed).or_else(|| of(&self.made)).or_else(|| of(&self.led_at))
    }

    /// Whether line `p` has what comes through a device nothing is known of, or a voltage of its own.
    fn is_behind_unknown(&self, p: &PotentialDef) -> bool {
        let at = |n: &NetKey| self.led_at.contains(n) && self.unknown.iter().any(|nets| nets.contains(n));
        self.led.contains(&p.id) && self.nets_of(p).iter().any(|n| self.apart.contains(n) || at(n))
    }

    /// Where a potential comes into net `n`: at what feeds it there; else where the drawing first has it come in, by an arrow or
    /// at a terminal, a plug or a device the drawing ends at; else where the net's wires start.
    fn entry(&self, n: NetKey) -> Option<ConnectionPointId> {
        let doc = &self.source.doc;
        let net = doc.connectivity().net(n)?;
        let feeds = |t: &&ConnectionPointId| self.outputs.contains(*t) || doc.load_side(**t);
        if let Some(t) = net.connection_points.iter().find(feeds) {
            return Some(*t);
        }
        let first = self.comes_in_at(n).map(|(_, t)| t);
        let start = || net.wires.iter().filter_map(|w| doc.wires().get(w)).min_by_key(|w| (w.net, w.net_order)).map(|w| w.ends[0]);
        let has_device = |t: &&ConnectionPointId| doc.connection_points().get(*t).is_some_and(|x| x.device().is_some());
        let any = || net.connection_points.iter().find(has_device).or(net.connection_points.first()).copied();
        first.or_else(start).or_else(any)
    }

    /// Where the drawing first has something come into net `n`: by an arrow, or at a terminal, a plug or a device it ends at.
    fn comes_in_at(&self, n: NetKey) -> Option<(Place, ConnectionPointId)> {
        let doc = &self.source.doc;
        let net = doc.connectivity().net(n)?;
        let device = |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|x| x.device());
        let mut wires_on: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        let wires = net.wires.iter().filter_map(|w| doc.wires().get(w));
        wires.flat_map(|w| w.ends).for_each(|t| *wires_on.entry(t).or_default() += 1);
        let on = |t: ConnectionPointId| wires_on.get(&t).copied().unwrap_or_default();
        let ends_there = |t: ConnectionPointId| {
            let kind = device(t).and_then(|c| doc.devices().get(&c)).map(|d| &d.device_type);
            matches!(kind, Some(DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::General))
                && on(t) == 1
                && !self.is_led_through(n, t)
                && incoming::is_end(doc, n, t, &incoming::crossed_from(doc, t), &on)
        };
        let place = |t: ConnectionPointId| self.source.drawn_at(t).map(|(place, ..)| place);
        let comes_in = net.connection_points.iter().filter_map(|t| match device(*t) {
            Some(_) => ends_there(*t).then(|| Some((place(*t)?, *t))).flatten(),
            None => Some((place(*t)?, self.source.beside(*t)?)),
        });
        comes_in.min()
    }
}

/// Whether the poles of protective device `c` have no supply side: an RCD, an overload relay.
fn passes_both_ways(doc: &ecad_model::Document, c: DeviceId) -> bool {
    use crate::devices::traits::Protects;
    matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(p)) if !p.overcurrent())
}
