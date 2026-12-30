//! The mains, and what is fed by the name of its potential.
//!
//! # Semantics
//! - **The mains** are the line potentials with a supply typed that no device feeds. Those that follow the project's incoming
//!   supply make one, with the returns that follow it; three phases stand 120° apart in the order of the potentials table, and
//!   the two lines of a split phase as far apart as their two voltages say. A line with a supply of its own makes one, with
//!   the other lines of the same AC supply. A potential that no wire carries is left out.
//! - The voltages of a three-phase supply are worked out from the one typed between its lines, so that they agree: 400 V
//!   between two of them, and 231 V to the neutral.
//! - **The return** of a line with its own supply is a neutral or a PEN for AC and a DC 0 V for DC before any other. One belongs to the line
//!   when the two are typed as fed by the same, one that a drawn supply makes belongs to that supply, and one that follows the incoming
//!   supply to that. Of those that nothing is said of it is the first that there is: with the same supply typed, with none, with another.
//! - **Where nothing says which return belongs to which** of several supplies, all are taken for one, and that is told ([`Doubt`]). It is told
//!   too when a line has none left but that of another supply.
//! - **DC + and DC −** have the sign of their kind, whichever was typed. With no return drawn the two are the two sides of one supply.
//! - **A net that carries a return or an earth and something else** is both: there the two are joined.
//! - **A potential drawn again** on a net of its own is fed from where it is made, as the load tree has it
//!   ([`ecad_electrical::circuits::load_tree`], "Through a potential"): from the mains; else from the device the potential is typed as fed
//!   by; else from its one net that something feeds, a supply's before a breaker's. Of several it is not known which: it stays apart.
//! - **A net that a breaker, a contact or anything else that opens leads to** from another net of its potential is never
//!   joined by the name: it is fed through that. Whether a contact is closed changes nothing here.
//! - **A device nothing is known of** ([`super::super::gaps`]) can lead from any of its points to any other, so it opens like the rest: a
//!   net behind it is not fed by the name of the one before it. Only an arrow with the name of the potential draws that again there.
//! - **A net with a voltage of its own on it,** as the channels of a safety relay and the signal of a sensor have, is never fed by a name,
//!   nor is what a contact leads to from there.
//! - The nets of a return are one conductor whoever feeds them, and those of all earths are one. A neutral, a DC 0 V and a PEN bring the current
//!   back. An earth does where it is joined to one of them: by a wire, or for AC by the neutral and earth bond that the project has marked.
//! - **DC −** is a line like the others, with its voltage below that of the return. A contact leads from no positive line to a negative one.
//! - **A control or a safety potential** is a line that is fed from where it comes: from a supply, or through what leads to it. It is never a
//!   mains, whatever supply is typed for it and wherever it ends, and never gets the one assumed for a trial. With nothing that feeds it, it is told.
//! - **A signal** feeds nothing: its nets are read as nets with no potential, and none is joined to another by its name.
//! - **A line with a supply typed is no mains when something drawn leads to it** ([`Potentials::led_to`]): a contact, a breaker, an output
//!   of a PLC or a device nothing is known of, from a line that a supply makes, from the incoming supply, or from another line of its own. It
//!   then has what comes through that, as `24V_SAFE` behind a safety relay has. A contact does not say which of its sides is fed; what is taken
//!   for it is in [`leads`](super::leads). So two supplies that each come through a contact to one line both feed it, each from its own side.
//!   What makes DC of AC can be a device nothing is known of; none makes AC of DC. Of two AC lines on such a device, as the phases of a drive,
//!   one with a way in of its own is not behind the other.
//! - **Where that could be otherwise it is told** ([`Supposed`]): a line with a way in of its own that a contact could lead to as well, whichever
//!   of the two it was taken for. The device it is typed as fed by settles it ([`PotentialDef::fed_by`]): one that makes a voltage; one whose
//!   contact leads to it; or the terminals or the plug it comes in at from outside, which make it a supply of its own.
//! - A potential comes into a net at one point ([`Potentials::entry`]), so that a wire that is cut takes away what is past it.
//! - **A mains named only behind its main switch** or a breaker comes in ahead of that, where the drawing begins
//!   ([`Potentials::front`]). What is ahead has no name of its own. Of a switch, which has no supply side stored, ahead is what is
//!   drawn first. The potential drawn again elsewhere is then fed from behind the switch.
//! - **A line that nothing feeds** has no supply typed, and nothing that makes one leads to it. It is told, and nothing is assumed.
//!   One that another of these leads to, through a breaker, is dead because of that one and is not told beside it.
//! - **A supply assumed for a trial** ([`super::Assumed`]) is that of the potentials that follow the incoming supply, whatever is
//!   typed for them. When none of these is a line that is drawn, it is that of the lines that nothing feeds, all together in the order
//!   of the table, with the returns that no supply of the drawing makes.

mod fed_side;
mod led;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::source::supply_output;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, net_potential};
use ecad_model::objects::devices::Protection;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, PointRole, PotentialId};

use super::super::gaps::{gaps, own_voltage_at};
use super::super::model::{Circuit, Device, Kind, Mains, MainsLine, Moves, Part, Point, Unknown, Volts};
use super::super::solve::drawing;
use super::leads::{Arrival, Drawn, Lead, Leads};
use super::{Doubt, Is, Joins, Place, Source, Supposed, TakenFor};
use ecad_electrical::circuits::{incoming, trace};
use fed_side::{FedSides, Pole};
use led::LedTo;

/// What the potentials of a drawing are in its circuit.
pub(super) struct Found {
    pub(super) by_potential: BTreeMap<PotentialId, Point>,
    /// The lines that are drawn and that nothing feeds, in the order of the table.
    pub(super) unfed: Vec<PotentialId>,
    /// The lines that could be fed otherwise than they were taken for, in the order of the table.
    pub(super) supposed: Vec<Supposed>,
    /// What is not known of the ways back of those that come in.
    pub(super) doubts: Vec<Doubt>,
}

/// The mains put into `circuit`, a point for each of their potentials after `points`, and the joins of what is fed by name.
/// `inside` are the pairs of points that a device joins inside it, from the one that is fed.
pub(super) fn read(
    source: &Source<'_>, circuit: &mut Circuit, inside: &[[Point; 2]], assumed: Option<Supply>, points: &mut Vec<Is>, joins: &mut Joins,
) -> Found {
    let mut p = Potentials::of(source, circuit, inside);
    p.assume(assumed);
    let mut by_potential: BTreeMap<PotentialId, Point> = BTreeMap::new();
    let (mains, doubts) = p.mains();
    for lines in mains {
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
    let supposed = p.supposed(&by_potential);
    Found { by_potential, unfed, supposed, doubts }
}

struct Potentials<'s, 'd> {
    source: &'s Source<'d>,
    /// Where the drawing first has something come into each net ([`Potentials::comes_in_at`]).
    ways_in: BTreeMap<NetKey, (Place, ConnectionPointId)>,
    /// The nets of each potential but the signals, by their first connection point.
    nets: BTreeMap<PotentialId, Vec<NetKey>>,
    /// The nets with an output of a power supply or a transformer on them.
    made: BTreeSet<NetKey>,
    /// The outputs of what makes a voltage, whatever the drawing stores it as.
    outputs: BTreeSet<ConnectionPointId>,
    /// The potential of each net; none for a signal.
    potential_on: BTreeMap<NetKey, PotentialId>,
    /// Which side of each breaker and switch is fed.
    sides: FedSides,
    /// Where what opens leads to from each net; of a breaker's pole from the side that is fed only.
    leads: Leads,
    /// The nets at the other side of the main poles of the switches and breakers on each net; of a breaker from the side that is not fed only.
    ahead: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// Of those pairs, behind and ahead, the ones of a device with a supply side.
    sided: BTreeSet<(NetKey, NetKey)>,
    /// The nets on each device nothing is known of, or a part of one, but for returns and earths.
    unknown: Vec<BTreeSet<NetKey>>,
    unknown_parts: Vec<Part>,
    /// Its points.
    unknown_points: BTreeMap<ConnectionPointId, usize>,
    /// The nets with a voltage of their own that no name feeds, with what contacts lead to from there.
    apart: BTreeSet<NetKey>,
    /// The lines that something drawn leads to, and the nets where it does.
    led: BTreeSet<PotentialId>,
    led_at: BTreeSet<NetKey>,
    /// Those with a way in of their own that a contact could lead to.
    unsure: BTreeMap<PotentialId, Supposed>,
    /// The supply a person assumes for a trial, and the lines it stands for when none follows the incoming supply.
    assumed: Option<Supply>,
    assumed_for: BTreeSet<PotentialId>,
}

/// Whether potential `p` is a line, by its kind or because nothing is said of it.
fn is_line(p: &PotentialDef) -> bool {
    p.may_feed()
}

/// Whether potential `p` is a line that can come in from outside: a control and a safety potential are fed from where they come.
fn can_come_in(p: &PotentialDef) -> bool {
    match p.kind {
        Some(PotentialKind::Phase | PotentialKind::DcPlus | PotentialKind::DcMinus) | None => true,
        Some(PotentialKind::Control | PotentialKind::Safety) => false,
        Some(PotentialKind::Neutral | PotentialKind::Dc0V | PotentialKind::Earth | PotentialKind::Pen | PotentialKind::Signal) => false,
    }
}

/// Whether potential `p` is a positive DC line or a negative one; none where that is not said.
fn is_plus(p: &PotentialDef) -> Option<bool> {
    match (p.kind, p.supply) {
        (Some(PotentialKind::DcPlus), _) => Some(true),
        (Some(PotentialKind::DcMinus), _) => Some(false),
        (_, Some(Supply::Dc { nominal })) if nominal.0 != 0.0 => Some(nominal.0 > 0.0),
        (_, Some(Supply::Dc { .. })) => None,
        (_, Some(Supply::Ac1 { .. } | Supply::Ac3 { .. }) | None) => None,
    }
}

/// Whether potential `p` is said to be a line, and not one that nothing is said of.
pub(super) fn is_said_line(p: &PotentialDef) -> bool {
    p.kind.is_some_and(PotentialKind::feeds)
}

/// Whether potential `p` is said to be the negative side of a DC supply.
pub(super) fn is_said_minus(p: &PotentialDef) -> bool {
    p.kind == Some(PotentialKind::DcMinus)
}

fn is_dc(s: Supply) -> bool {
    matches!(s, Supply::Dc { .. })
}

/// What potential `p`, line `n` of supply `s`, has against the return. The kind of a DC line says its sign, whichever was typed.
fn volts(p: &PotentialDef, s: Supply, n: usize) -> Volts {
    let turned = |size: f64, by: f64| Volts { ac: [size * by.cos(), size * by.sin()], dc: 0.0 };
    match s {
        Supply::Ac3 { line_to_line, .. } => turned(line_to_line.0 / 3f64.sqrt(), (n % 3) as f64 * std::f64::consts::TAU / 3.0),
        Supply::Ac1 { line_to_neutral, line_to_line, .. } => {
            let apart = line_to_line.map_or(0.0, |l| 2.0 * (l.0 / (2.0 * line_to_neutral.0)).clamp(0.0, 1.0).asin());
            turned(line_to_neutral.0, (n % 2) as f64 * apart)
        }
        Supply::Dc { nominal } => {
            let dc = match p.kind {
                Some(PotentialKind::DcPlus) => nominal.0.abs(),
                Some(PotentialKind::DcMinus) => -nominal.0.abs(),
                Some(
                    PotentialKind::Phase
                    | PotentialKind::Neutral
                    | PotentialKind::Dc0V
                    | PotentialKind::Earth
                    | PotentialKind::Pen
                    | PotentialKind::Control
                    | PotentialKind::Signal
                    | PotentialKind::Safety,
                )
                | None => nominal.0,
            };
            Volts { ac: [0.0, 0.0], dc }
        }
    }
}

/// The potentials that net `n` carries: by its wires, and by the arrows that come to it. More than one where they are joined.
pub(super) fn carried(doc: &Document, n: Option<NetKey>) -> Vec<&PotentialDef> {
    let Some(net) = n.and_then(|n| doc.connectivity().net(n)) else { return Vec::new() };
    let wiring = &doc.settings().wiring;
    let ids: BTreeSet<PotentialId> =
        net.potentials.keys().copied().chain(net.names.iter().filter_map(|name| Some(wiring.potential(name)?.id))).collect();
    wiring.potentials.iter().filter(|p| ids.contains(&p.id)).collect()
}

/// What a line or a way back is known to belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Incoming,
    /// The supply that is drawn, or what it is typed as fed by.
    Device(DeviceId),
}

/// How the ways back of a supply were found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ties {
    /// The drawing or the table says it.
    Known,
    /// Nothing says whose they are.
    Free,
    /// They belong to another supply.
    Anothers,
}

/// A supply that comes in.
struct Incoming<'p> {
    supply: Supply,
    owner: Option<Owner>,
    returns: Vec<PotentialId>,
    ties: Ties,
    lines: Vec<&'p PotentialDef>,
}

/// Whether way back `p` is one for DC where `s` is DC, or for AC where it is AC: by the supply typed for it, else by its kind.
fn is_alike(p: &PotentialDef, s: Supply) -> bool {
    p.supply.map_or(p.kind == Some(PotentialKind::Dc0V), is_dc) == is_dc(s)
}

/// Those of the ways back `all` that suit the supply `s` best: with the same typed, else with none, else with another.
fn first_of(s: Supply, all: &[&PotentialDef]) -> Vec<PotentialId> {
    let those = |is: &dyn Fn(&PotentialDef) -> bool| all.iter().filter(|p| is(p)).map(|p| p.id).collect::<Vec<_>>();
    let tiers = [
        those(&|p| p.supply == Some(s)),
        those(&|p| p.supply.is_none() && is_alike(p, s)),
        those(&|p| p.supply.is_some() && is_alike(p, s)),
        those(&|p| p.supply.is_none()),
    ];
    tiers.into_iter().find(|t| !t.is_empty()).unwrap_or_default()
}

impl<'s, 'd> Potentials<'s, 'd> {
    fn of(source: &'s Source<'d>, circuit: &Circuit, inside: &[[Point; 2]]) -> Potentials<'s, 'd> {
        let doc = &source.doc;
        let conn = doc.connectivity();
        // A net's key changes from one build to the next: they are taken by their points.
        let mut all: Vec<_> = conn.nets().filter_map(|(n, net)| Some((*net.connection_points.first()?, n, net))).collect();
        all.sort_unstable_by_key(|(first, ..)| *first);
        let mut nets: BTreeMap<PotentialId, Vec<NetKey>> = BTreeMap::new();
        let mut potential_on: BTreeMap<NetKey, PotentialId> = BTreeMap::new();
        for (_, n, net) in &all {
            let is_signal = |id| doc.settings().wiring.by_id(id).is_some_and(|p| p.kind == Some(PotentialKind::Signal));
            if let Some(id) = net_potential(doc, net).id.filter(|id| !is_signal(*id)) {
                nets.entry(id).or_default().push(*n);
                potential_on.insert(*n, id);
                // Where a way back or an earth is joined to something else the net is both.
                let own_feeds = doc.settings().wiring.by_id(id).is_some_and(is_line);
                let others = carried(doc, Some(*n)).into_iter().filter(|p| p.id != id && !is_signal(p.id) && !(own_feeds && is_line(p)));
                others.for_each(|p| nets.entry(p.id).or_default().push(*n));
            }
        }
        let net_of = |t: ConnectionPointId| conn.net_of_connection_point(t);
        let ids: Vec<ConnectionPointId> = doc.connection_points().keys().copied().collect();
        let mut outputs: BTreeSet<ConnectionPointId> = ids.iter().copied().filter(|t| supply_output(doc, *t).is_some()).collect();
        for d in &circuit.devices {
            if let Some(Kind::Supply(s)) = &d.kind {
                outputs.extend(s.output.iter().filter_map(|p| ids.get(*p)));
            }
            if let Some(Kind::Drive(x)) = &d.kind {
                outputs.extend(x.output.iter().filter_map(|p| ids.get(*p)));
            }
        }
        let made: BTreeSet<NetKey> = outputs.iter().filter_map(|t| net_of(*t)).collect();

        let net_at = |p: Point| ids.get(p).and_then(|t| net_of(*t));
        let mut makes_dc: BTreeMap<NetKey, bool> = BTreeMap::new();
        for d in &circuit.devices {
            if let Some(Kind::Supply(s)) = &d.kind {
                makes_dc.extend(s.output.iter().filter_map(|p| Some((net_at(*p)?, s.output_dc))));
            }
            if let Some(Kind::Drive(x)) = &d.kind {
                makes_dc.extend(x.output.iter().filter_map(|p| Some((net_at(*p)?, false))));
            }
        }
        let gaps = gaps(circuit);
        let gap_points: Vec<Vec<ConnectionPointId>> = gaps.iter().map(|gap| gap.all().filter_map(|p| ids.get(p).copied()).collect()).collect();
        let mut out = Potentials {
            source,
            ways_in: BTreeMap::new(),
            nets,
            made,
            outputs,
            potential_on,
            sides: FedSides::default(),
            leads: Leads::default(),
            ahead: BTreeMap::new(),
            sided: BTreeSet::new(),
            unknown: Vec::new(),
            unknown_parts: gaps.iter().map(|gap| gap.part).collect(),
            unknown_points: BTreeMap::new(),
            apart: BTreeSet::new(),
            led: BTreeSet::new(),
            led_at: BTreeSet::new(),
            unsure: BTreeMap::new(),
            assumed: None,
            assumed_for: BTreeSet::new(),
        };
        let through_unknown = out.lead_through(&gap_points);
        out.ways_in = all.iter().filter_map(|(_, n, _)| Some((*n, out.first_way_in(*n)?))).collect();
        let (poles, contacts) = poles_and_contacts(source, circuit, &ids);
        let loads: BTreeSet<NetKey> = circuit.devices.iter().flat_map(draws_at).filter_map(net_at).collect();
        out.sides = out.fed_sides(&poles, &contacts, &loads);

        let mut leads = Leads::default();
        for [from, to] in inside {
            leads.add_one(net_at(*from), net_at(*to), None, true);
        }
        let mut ahead: BTreeMap<NetKey, BTreeSet<NetKey>> = BTreeMap::new();
        let mut sided = BTreeSet::new();
        for (i, d) in circuit.devices.iter().enumerate() {
            let part = Part(i);
            // An output of a PLC or a sensor gives what it is fed.
            let gives = matches!(d.kind, Some(Kind::Card(_) | Kind::FedSensor(_)));
            let (has_sides, isolates) = (has_sides(doc, d), isolates(d));
            for (way, w) in d.ways.iter().enumerate() {
                // Whatever its terminals are called, it runs from the side that is fed.
                let [a, b] = if out.sides.turned.contains(&(part, way)) { [w.ends[1], w.ends[0]] } else { w.ends }.map(net_at);
                let one_way = gives || has_sides && w.power && w.moves == Moves::WithDevice;
                let is_over = d.ways.iter().any(|x| x.ends[0] == w.ends[0] && x.moves == w.moves && x.closed_at_rest != w.closed_at_rest);
                let known = one_way || isolates && w.power;
                leads.add([a, b], &Drawn { part, way, at_rest: w.closed_at_rest, moves: w.moves, is_over, known, one_way });
                if let (Some(a), Some(b)) = (a, b)
                    && a != b
                    && w.power
                    && isolates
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
                    trace::contact_points(doc, t).into_iter().for_each(|x| leads.add_one(net_of(t), net_of(x), Some(part), false));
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
        for (a, b, part) in through_unknown {
            leads.add_one(Some(a), Some(b), part, false);
        }
        (out.leads, out.ahead, out.sided) = (leads, ahead, sided);
        // What is only fed from where it comes has no way in where it ends.
        let ends = |n: NetKey| out.on(n).is_some_and(|p| is_line(p) && !can_come_in(p)) && !out.is_drawn_again(n);
        let ways_in = all.iter().map(|(_, n, _)| *n).filter(|n| out.made.contains(n) || out.comes_in_at(*n).is_some() && !ends(*n)).collect();
        out.leads.done(ways_in);
        out.keep_apart(own, gives);
        LedTo { lines: out.led, at: out.led_at, unsure: out.unsure } = out.led_to(&makes_dc);
        out
    }

    /// The potential of net `n`.
    fn on(&self, n: NetKey) -> Option<&PotentialDef> {
        self.source.doc.settings().wiring.by_id(*self.potential_on.get(&n)?)
    }

    /// Whether an arrow with the name of its potential comes to net `n`: it is drawn again there.
    fn is_drawn_again(&self, n: NetKey) -> bool {
        let doc = &self.source.doc;
        let (Some(net), Some(own)) = (doc.connectivity().net(n), self.on(n)) else { return false };
        net.names.iter().any(|name| doc.settings().wiring.potential(name).is_some_and(|p| p.id == own.id))
    }

    /// Takes in the devices nothing is known of, each by its points. Each leads from its nets to the others of the same potential, and by nets
    /// with none: those pairs, with what they go through.
    fn lead_through(&mut self, gaps: &[Vec<ConnectionPointId>]) -> Vec<(NetKey, NetKey, Option<Part>)> {
        for (i, points) in gaps.iter().enumerate() {
            self.unknown_points.extend(points.iter().map(|t| (*t, i)));
            let nets: BTreeSet<NetKey> = points.iter().filter_map(|t| self.source.doc.connectivity().net_of_connection_point(*t)).collect();
            self.unknown.push(nets);
        }
        let mut pairs: Vec<(NetKey, NetKey, Option<Part>)> = Vec::new();
        for (nets, part) in self.unknown.iter().zip(&self.unknown_parts) {
            for (a, b) in nets.iter().flat_map(|a| nets.iter().map(move |b| (*a, *b))).filter(|(a, b)| a != b) {
                let leads = match (self.on(a), self.on(b)) {
                    (Some(p), Some(q)) => p.id == q.id && !(self.is_drawn_again(b) || (!is_line(q) && self.first_way_in(b).is_some())),
                    (Some(p), None) | (None, Some(p)) => is_line(p) && !self.is_drawn_again(b),
                    (None, None) => true,
                };
                pairs.extend(leads.then_some((a, b, Some(*part))));
            }
        }
        let mut unknown = std::mem::take(&mut self.unknown);
        unknown.iter_mut().for_each(|nets| nets.retain(|n| self.on(*n).is_none_or(is_line)));
        self.unknown = unknown;
        pairs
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
            for m in self.leads.beside(n) {
                if !apart.contains(&m) && !self.leads.has_way_in(m) && !self.is_fed_at(m) {
                    apart.insert(m);
                    open.push(m);
                }
            }
        }
        self.apart = apart;
    }

    /// Whether potential `p` is typed as fed by the terminals or the plug it comes in at: on its own net, or ahead of the switch it is named behind.
    fn comes_in_by(&self, p: &PotentialDef) -> bool {
        let Some(c) = self.way_in_of(p) else { return false };
        let doc = &self.source.doc;
        let front = |n: &NetKey| self.front(*n).and_then(|t| doc.connection_points().get(&t)?.device());
        self.nets_of(p).iter().any(|n| self.is_on(c, *n) || front(n) == Some(c))
    }

    /// Whether something that is known to have a supply side is fed at net `n`: a breaker, a power supply, or electronics.
    fn is_fed_at(&self, n: NetKey) -> bool {
        let net = self.source.doc.connectivity().net(n);
        net.is_some_and(|net| net.connection_points.iter().any(|t| self.role(*t) == Some(PointRole::Supply)))
    }

    /// What point `t` is to its device. Of a breaker that is fed from its load side the two are changed over.
    fn role(&self, t: ConnectionPointId) -> Option<PointRole> {
        let role = self.source.doc.point_role(t);
        if !self.sides.turned_points.contains(&t) {
            return role;
        }
        role.map(|role| match role {
            PointRole::Supply => PointRole::Output,
            PointRole::Output => PointRole::Supply,
        })
    }

    /// Whether what a breaker or a fuse protects is wired to its point `t`.
    fn is_load_side(&self, t: ConnectionPointId) -> bool {
        self.source.doc.load_side(t) != self.sides.turned_points.contains(&t)
    }

    /// Those of `nets` that a name can feed: not one with a voltage of its own.
    fn can_be_fed(&self, nets: &[NetKey]) -> Vec<NetKey> {
        nets.iter().copied().filter(|n| !self.apart.contains(n)).collect()
    }

    /// Take `supply` for the incoming one, for this reading only.
    fn assume(&mut self, supply: Option<Supply>) {
        if supply.is_some() && !self.table().iter().any(|p| can_come_in(p) && p.follows_incoming && !self.nets_of(p).is_empty()) {
            let mains = self.mains().0.into_iter().flatten().map(|(potential, _)| (potential, 0)).collect();
            let mut unfed = self.join(&mains, &mut Joins::default());
            unfed.retain(|id| self.table().iter().any(|p| p.id == *id && can_come_in(p)));
            self.assumed_for = unfed.into_iter().collect();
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
        let own = || match self.fed_by(p) {
            Some(_) => self.comes_in_by(p) && !is_made(),
            None => p.follows_incoming || !is_made(),
        };
        can_come_in(p) && self.supply_of(p).is_some() && (self.assumed_for.contains(&p.id) || own())
    }

    /// What potential `p` is known to belong to.
    fn owner(&self, p: &PotentialDef) -> Option<Owner> {
        if p.follows_incoming {
            return Some(Owner::Incoming);
        }
        let doc = &self.source.doc;
        let made = || {
            let nets = self.nets_of(p).iter().filter(|n| self.made.contains(n)).filter_map(|n| doc.connectivity().net(*n));
            let outputs = nets.flat_map(|net| &net.connection_points).filter(|t| self.outputs.contains(t));
            outputs.filter_map(|t| doc.connection_points().get(t)?.device()).min()
        };
        self.fed_by(p).or_else(made).map(Owner::Device)
    }

    /// The conductors of each mains, and what is not known of their ways back.
    fn mains(&self) -> (Vec<Vec<(PotentialId, Volts)>>, Vec<Doubt>) {
        let drawn = |p: &&PotentialDef| !self.nets_of(p).is_empty();
        let mut out: Vec<Incoming<'_>> = Vec::new();
        let lines = || self.table().iter().filter(|p| self.comes_in(p));
        if let Some(supply) = lines().find(|p| self.follows(p)).and_then(|p| self.supply_of(p)) {
            let mut returns: Vec<PotentialId> =
                self.table().iter().filter(|p| p.follows_incoming && p.goes_back()).filter(drawn).map(|p| p.id).collect();
            if returns.is_empty() && !self.assumed_for.is_empty() {
                let is_free = |p: &&PotentialDef| p.goes_back() && drawn(p) && !self.nets_of(p).iter().any(|n| self.made.contains(n));
                returns = first_of(supply, &self.table().iter().filter(is_free).collect::<Vec<_>>());
            }
            let lines = lines().filter(|p| self.follows(p)).collect();
            out.push(Incoming { supply, owner: Some(Owner::Incoming), returns, ties: Ties::Known, lines });
        }
        for p in lines().filter(|p| !self.follows(p)) {
            // A phase that is not drawn still has its place beside the others.
            let Some(supply) = p.supply.filter(|s| drawn(&p) || !is_dc(*s)) else { continue };
            let owner = self.owner(p);
            let (returns, ties) = self.returns_of(supply, owner);
            let is_same = |x: &Incoming<'_>| {
                let is_one_supply = match (x.supply, supply) {
                    // Plus and minus with no 0 V drawn between them are the two sides of one.
                    (Supply::Dc { nominal: a }, Supply::Dc { nominal: b }) => {
                        returns.is_empty() && a.0.abs() == b.0.abs() && is_plus(p).is_some_and(|own| x.lines.iter().all(|l| is_plus(l) == Some(!own)))
                    }
                    (own, other) => own == other,
                };
                is_one_supply && x.returns == returns && x.owner == owner && x.lines.iter().all(|p| !self.follows(p))
            };
            match out.iter_mut().find(|x| is_same(x)) {
                Some(x) => x.lines.push(p),
                None => out.push(Incoming { supply, owner, returns, ties, lines: vec![p] }),
            }
        }
        let doubts = self.doubt_returns(&mut out);
        let conductors = |Incoming { supply, returns, mut lines, .. }: Incoming<'_>| {
            // A table with more lines than the supply has phases (`L` beside `L1` to `L3`): those that are drawn count.
            if lines.len() > 3 {
                lines.retain(drawn);
            }
            let lines = lines.into_iter().enumerate().filter(|(_, p)| drawn(p)).map(|(n, p)| (p.id, volts(p, supply, n)));
            let lines: Vec<_> = lines.collect();
            (!lines.is_empty()).then(|| lines.into_iter().chain(returns.into_iter().map(|r| (r, Volts::default()))).collect())
        };
        (out.into_iter().filter_map(conductors).collect(), doubts)
    }

    /// The ways back that are drawn.
    fn ways_back(&self) -> impl Iterator<Item = &PotentialDef> {
        self.table().iter().filter(|p| p.goes_back() && !self.nets_of(p).is_empty())
    }

    /// The ways back of a line with the supply `s` of its own that belongs to `owner`.
    fn returns_of(&self, s: Supply, owner: Option<Owner>) -> (Vec<PotentialId>, Ties) {
        let of = |is_its: &dyn Fn(&PotentialDef) -> bool| first_of(s, &self.ways_back().filter(|p| is_alike(p, s) && is_its(p)).collect::<Vec<_>>());
        let own = if owner.is_some() { of(&|p| self.owner(p) == owner) } else { Vec::new() };
        if !own.is_empty() {
            return (own, Ties::Known);
        }
        let free = of(&|p| self.owner(p).is_none());
        if !free.is_empty() {
            return (free, Ties::Free);
        }
        let anothers = of(&|_| true);
        if !anothers.is_empty() {
            return (anothers, Ties::Anothers);
        }
        (first_of(s, &self.ways_back().filter(|p| p.supply.is_none()).collect::<Vec<_>>()), Ties::Free)
    }

    /// What is not known of the ways back of `all`. Several supplies that could each have any of some ways back get all of these.
    fn doubt_returns(&self, all: &mut [Incoming<'_>]) -> Vec<Doubt> {
        let drawn = |x: &Incoming<'_>| x.lines.iter().find(|p| !self.nets_of(p).is_empty()).map(|p| p.id);
        let shared: Vec<Vec<PotentialId>> = all
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let meets =
                    |other: &Incoming<'_>| other.ties == Ties::Free && drawn(other).is_some() && other.returns.iter().any(|r| x.returns.contains(r));
                if x.ties != Ties::Free || !all.iter().enumerate().any(|(j, other)| i != j && meets(other)) {
                    return Vec::new();
                }
                let could = self.ways_back().filter(|p| is_alike(p, x.supply) && self.owner(p).is_none());
                could.filter(|p| p.supply.is_none_or(|own| own == x.supply)).map(|p| p.id).collect()
            })
            .collect();
        let mut out = Vec::new();
        for (x, could) in all.iter_mut().zip(shared) {
            let Some(line) = drawn(x) else { continue };
            if could.len() > 1 {
                x.returns.clone_from(&could);
                out.push(Doubt::SeveralReturns { line, returns: could });
            } else if x.ties == Ties::Anothers {
                out.push(Doubt::AnothersReturn { line, returns: x.returns.clone() });
            }
        }
        out
    }

    /// The nets that what opens leads to from the nets `from`, with them.
    fn past(&self, from: impl IntoIterator<Item = NetKey>) -> BTreeSet<NetKey> {
        let mut out: BTreeSet<NetKey> = from.into_iter().collect();
        out.extend(self.leads.walk(out.iter().copied(), |lead| self.leads.goes_on(lead), |_| Vec::new()).into_keys());
        out
    }

    /// Those of `nets` that nothing that opens leads to from another of them. Of some that lead to each other, as the two sides of
    /// a main switch do, the one a supply makes, else one that something comes in at, else the one drawn first.
    fn heads(&self, nets: &[NetKey]) -> Vec<NetKey> {
        let mut nets = nets.to_vec();
        // One that only a device nothing is known of leads to is behind the one that something else comes in at.
        let is_behind = |n: NetKey| {
            let points = self.source.doc.connectivity().net(n).map(|net| &net.connection_points);
            points.is_some_and(|points| points.iter().any(|t| self.is_led_through(n, *t))) && self.comes_in_at(n).is_none()
        };
        let first: BTreeMap<NetKey, (bool, bool, Place)> =
            nets.iter().map(|n| (*n, (!self.made.contains(n), is_behind(*n), self.place(*n)))).collect();
        nets.sort_by_key(|n| (first.get(n).map(|(made, behind, _)| (*made, *behind)), !self.leads.has_way_in(*n), first.get(n)));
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
        heads.sort_by_key(|n| first.get(n));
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
        let only_led = |n: &NetKey| self.on(*n).is_some_and(|p| !can_come_in(p));
        let mut fed = self.past(self.made.iter().chain(self.led_at.iter().filter(|n| only_led(n))).copied());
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
        self.join_earth(joins);
        // A potential fed by name can feed what makes the next one.
        let mut draw = |from: NetKey, heads: &[NetKey], fed: &BTreeSet<NetKey>| {
            // Where its name is drawn again it is this one, whatever else a contact could bring there.
            let to: Vec<NetKey> = heads.iter().copied().filter(|n| *n != from && (!fed.contains(n) || self.is_drawn_again(*n))).collect();
            if let Some(a) = entry(from) {
                to.iter().filter_map(|n| entry(*n)).for_each(|b| joins.join(a, b));
            }
            to
        };
        loop {
            let before = loose.len();
            loose.retain(|(p, heads)| {
                // A control or a safety potential waits for what feeds it.
                let Some(from) = self.maker(p, heads, &fed).filter(|n| can_come_in(p) || fed.contains(n)) else { return true };
                let to = draw(from, heads, &fed);
                fed.extend(self.past(to));
                false
            });
            if loose.len() == before {
                break;
            }
        }
        // Those that nothing feeds are one conductor all the same.
        for (p, heads) in &loose {
            if let Some(from) = self.maker(p, heads, &fed) {
                draw(from, heads, &fed);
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

    /// Joins every earth to the others, and to the neutral where the project says that the two are bonded.
    fn join_earth(&self, joins: &mut Joins) {
        let doc = &self.source.doc;
        let first = |p: &PotentialDef| self.heads(self.nets_of(p)).first().and_then(|n| self.source.at(self.entry(*n)?));
        let is_earth = |p: &&PotentialDef| p.kind == Some(PotentialKind::Earth);
        joins.chain(self.table().iter().filter(is_earth).filter_map(first));
        let is_neutral = |p: &&PotentialDef| matches!(p.kind, Some(PotentialKind::Neutral | PotentialKind::Pen));
        let Some(bond) = doc.settings().wiring.bond(doc) else { return };
        let there = carried(doc, doc.connectivity().net_of_connection_point(bond));
        if !there.iter().all(|p| is_neutral(p) || is_earth(p)) {
            return;
        }
        // Marked on the neutral it is the bond of that one, else that of the incoming supply.
        let own = there.iter().copied().find(is_neutral);
        let neutral = own.or_else(|| self.ways_back().filter(is_neutral).find(|p| p.follows_incoming)).and_then(first);
        let earth = self.table().iter().filter(is_earth).find_map(first);
        joins.chain(neutral.into_iter().chain(self.source.at(bond)).chain(earth));
    }

    /// The net potential `p` is made on, `heads` being its nets that no other leads to; none while it is not known.
    fn maker(&self, p: &PotentialDef, heads: &[NetKey], fed: &BTreeSet<NetKey>) -> Option<NetKey> {
        let one = |nets: Vec<NetKey>| if let [n] = nets.as_slice() { Some(*n) } else { None };
        if let Some(c) = self.fed_by(p) {
            let doc = &self.source.doc;
            let outputs =
                doc.connection_points_of(c).map(|(t, _)| t).filter(|t| self.role(*t) == Some(PointRole::Output) || self.outputs.contains(t));
            let on: BTreeSet<NetKey> = outputs.filter_map(|t| doc.connectivity().net_of_connection_point(t)).collect();
            // Of several outputs, the one on the potential itself.
            let own: Vec<NetKey> = on.iter().copied().filter(|n| self.nets_of(p).contains(n)).collect();
            if on.is_empty() {
                // A contact: the net of the potential that it leads to.
                let on: BTreeSet<NetKey> = doc.connection_points_of(c).filter_map(|(t, _)| doc.connectivity().net_of_connection_point(t)).collect();
                return one(heads.iter().copied().filter(|n| on.contains(n)).collect());
            }
            return one(own).or_else(|| one(on.into_iter().collect()));
        }
        let of = |known: &BTreeSet<NetKey>| one(heads.iter().copied().filter(|n| known.contains(n)).collect());
        of(fed).or_else(|| of(&self.made)).or_else(|| of(&self.led_at))
    }

    /// What the lines were taken for where it could be otherwise. `mains`: the potentials that come in.
    fn supposed(&self, mains: &BTreeMap<PotentialId, Point>) -> Vec<Supposed> {
        let mut out = Vec::new();
        for p in self.table().iter().filter(|p| is_line(p)) {
            out.extend(self.unsure.get(&p.id).filter(|_| p.supply.is_some()));
            let nets = self.can_be_fed(self.nets_of(p));
            let is_there = mains.contains_key(&p.id) || nets.iter().any(|n| self.made.contains(n));
            if is_there || self.led.contains(&p.id) {
                out.extend(self.sides.told.iter().filter(|s| s.line == p.id));
            }
            if !is_there || nets.len() < 2 {
                continue;
            }
            // Its name drawn again behind a contact it feeds itself.
            let heads = self.heads(&nets);
            let behind = self.leads.walk(heads.iter().copied(), |lead| self.leads.goes_on(lead), |_| Vec::new());
            let again = nets.iter().filter(|n| self.is_drawn_again(**n)).filter_map(|n| Some((*n, *behind.get(n)?)));
            let unsure = again.filter(|(_, how)| !how.known).filter_map(|(n, how)| Some((n, how.by?)));
            out.extend(unsure.map(|(n, by)| Supposed { line: p.id, taken: TakenFor::BehindItself, by, at: self.entry(n) }));
        }
        out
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
        let feeds = |t: &&ConnectionPointId| self.outputs.contains(*t) || self.is_load_side(**t);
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
        self.ways_in.get(&n).copied()
    }

    /// [`Potentials::comes_in_at`], worked out.
    fn first_way_in(&self, n: NetKey) -> Option<(Place, ConnectionPointId)> {
        let doc = &self.source.doc;
        let net = doc.connectivity().net(n)?;
        let ends = self.ends(n);
        let place = |t: ConnectionPointId| self.source.drawn_at(t).map(|(place, ..)| place);
        let comes_in = net.connection_points.iter().filter_map(|t| match doc.connection_points().get(t).and_then(|x| x.device()) {
            Some(_) => ends.contains(t).then(|| Some((place(*t)?, *t))).flatten(),
            None => Some((place(*t)?, self.source.beside(*t)?)),
        });
        comes_in.min()
    }

    /// The terminals, the plugs and the devices that the drawing ends at on net `n`.
    fn ends(&self, n: NetKey) -> BTreeSet<ConnectionPointId> {
        let doc = &self.source.doc;
        let Some(net) = doc.connectivity().net(n) else { return BTreeSet::new() };
        let device = |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|x| x.device());
        let mut wires_on: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        let wires = net.wires.iter().filter_map(|w| doc.wires().get(w));
        wires.flat_map(|w| w.ends).for_each(|t| *wires_on.entry(t).or_default() += 1);
        let on = |t: ConnectionPointId| wires_on.get(&t).copied().unwrap_or_default();
        let ends_there = |t: &ConnectionPointId| {
            let t = *t;
            let kind = device(t).and_then(|c| doc.devices().get(&c)).map(|d| &d.device_type);
            matches!(kind, Some(DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::General))
                && on(t) == 1
                && !self.is_led_through(n, t)
                && incoming::is_end(doc, n, t, &incoming::crossed_from(doc, t), &on)
        };
        net.connection_points.iter().copied().filter(ends_there).collect()
    }
}

/// Whether the poles of protective device `c` have no supply side: an RCD, an overload relay.
fn passes_both_ways(doc: &Document, c: DeviceId) -> bool {
    use ecad_electrical::devices::traits::Protects;
    matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(p)) if !p.overcurrent())
}

/// Whether device `d` is one that takes a part of the drawing away as a whole: a breaker, a fuse, an RCD, an overload relay, a disconnect.
fn isolates(d: &Device) -> bool {
    matches!(d.kind, Some(Kind::Breaker(_) | Kind::Disconnect))
}

/// Whether the poles of `d` have a supply side and a load side stored. An RCD and an overload relay have no such sides.
fn has_sides(doc: &Document, d: &Device) -> bool {
    matches!(d.kind, Some(Kind::Breaker(_))) && !passes_both_ways(doc, d.id)
}

/// The points where device `d` draws a current of its own.
fn draws_at(d: &Device) -> Vec<Point> {
    let fed: &[Point] = match &d.kind {
        Some(Kind::Supply(supply)) => &supply.input,
        Some(Kind::Drive(drive)) => &drive.input,
        Some(
            Kind::Passthrough
            | Kind::Disconnect
            | Kind::Breaker(_)
            | Kind::Hand(_)
            | Kind::Sensor
            | Kind::FedSensor(_)
            | Kind::Transmitter(_)
            | Kind::Coil(_)
            | Kind::Impulse(_)
            | Kind::Latching(_)
            | Kind::Timer(_)
            | Kind::SafetyRelay(_)
            | Kind::Card(_)
            | Kind::Load(_)
            | Kind::Release(_),
        )
        | None => &[],
    };
    drawing(d).into_iter().flat_map(|(_, ends)| ends).flatten().chain(fed.iter().copied()).collect()
}

/// The main poles of the breakers and switches of `circuit`, and the nets at the two ends of its other ways. `ids` are its first points.
fn poles_and_contacts(source: &Source<'_>, circuit: &Circuit, ids: &[ConnectionPointId]) -> (Vec<Pole>, Vec<[NetKey; 2]>) {
    let doc = &source.doc;
    let net_of = |t: ConnectionPointId| doc.connectivity().net_of_connection_point(t);
    let (mut poles, mut contacts) = (Vec::new(), Vec::new());
    for (i, d) in circuit.devices.iter().enumerate() {
        let is_from_one = matches!(
            doc.devices().get(&d.id).map(|d| &d.device_type),
            Some(DeviceType::Protection(Protection::FuseBank(_) | Protection::ElectronicProtector(_)))
        );
        // What comes out of electronics is not led on to by its contact.
        let gives = matches!(d.kind, None | Some(Kind::Card(_) | Kind::FedSensor(_)));
        for (way, w) in d.ways.iter().enumerate() {
            let [Some(a), Some(b)] = w.ends.map(|p| ids.get(p).copied()) else { continue };
            let [Some(on_a), Some(on_b)] = [a, b].map(net_of) else { continue };
            let nets = [on_a, on_b];
            if w.power && isolates(d) {
                let has_sides = has_sides(doc, d);
                poles.push(Pole { part: Part(i), way, device: d.id, points: [a, b], nets, has_sides, shares_feed: is_from_one });
            } else if !gives {
                contacts.push(nets);
            }
        }
    }
    (poles, contacts)
}
