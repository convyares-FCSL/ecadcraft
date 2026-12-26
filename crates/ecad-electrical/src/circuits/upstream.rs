//! The current a conductor is sized for, by what is upstream of it: the whole rating of the device or source there, less
//! where a DC power supply feeds protective devices only, and where conductors share it in parallel.
//!
//! # Semantics
//! - **Upstream** ([`Upstream`]) is the protective device the trace found; with none between, the power supply or the
//!   transformer on the page, or what the incoming supply is protected at. Where several feed the conductor at once
//!   ([`super::at_once`]) their currents count together.
//! - **The one exception** ([`SupplyWalk`]): a panel wire on the + of a DC power supply is sized for the In added up of the
//!   protective devices it feeds, never more than the supply's output current, when all of these hold: all that is past it,
//!   through terminal blocks and branches, is the line side of protective devices with a known In; and every place on its
//!   way, from the supply to those devices, is at the supply's own location. A supply with no location has no exception, as
//!   it is not known what is inside. A contact, a plug or anything else past the wire ends it.
//! - Each pole fed counts its In. A fuse bank counts the fuses of all its outputs that have one, an electronic circuit
//!   protector what its channels are set to, at their + only; an output with a wire and no rated current is not known.
//! - Wires in a ring feed all that hangs on the ring.
//! - **In parallel** ([`Parallel`]): conductors that run between the same two places share the current, by their
//!   resistance when the size and length of every one is known, else equally, and that is said. A place is a connection
//!   point with those joined to it inside its device: the clamps of one terminal, the + outputs of one supply. Terminals
//!   that a jumper bar joins are two places.
//!
//! One walk a supply, and one look at the wires of each place asked for, whatever number of wires are sized.
//!
//! Excludes: finding the device upstream ([`super::trace`]) and what a conductor can carry ([`super::circuit`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, Polarity, PotentialId, WireId};

use super::circuit::is_panel_wire;
use super::graph::Graph;
use super::kept::Touch;
use super::protection::Device;
pub use super::returns::Most;
use super::trace::{self, How};
use super::{Circuit as _, RatedSubject};
use crate::locations::location_id;
use crate::styles::wire::WireDraws;

/// What a conductor is sized for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upstream {
    /// A protective device (or one named by hand).
    Device(DeviceId),
    /// A power supply, which limits its own current.
    PowerSupply(DeviceId),
    /// A transformer, which limits nothing.
    Transformer(DeviceId),
    /// The project's incoming supply, by what it is protected at.
    Incoming,
    /// The supply of a potential's own, by what it is protected at.
    Potential(PotentialId),
}

impl Upstream {
    pub fn device(self) -> Option<DeviceId> {
        match self {
            Upstream::Device(c) | Upstream::PowerSupply(c) | Upstream::Transformer(c) => Some(c),
            Upstream::Incoming | Upstream::Potential(_) => None,
        }
    }

    /// Whether it is a drawn device that limits the current: a load is checked against its rating, and its rating may stand for a load.
    pub fn protects(self) -> bool {
        matches!(self, Upstream::Device(_) | Upstream::PowerSupply(_))
    }

    /// What device `c` is upstream.
    pub(super) fn of(doc: &Document, c: DeviceId) -> Upstream {
        use ecad_model::objects::devices::PowerSupply;
        match doc.devices().get(&c).map(|d| &d.device_type) {
            Some(DeviceType::PowerSupply(PowerSupply::Psu(_))) => Upstream::PowerSupply(c),
            Some(DeviceType::PowerSupply(PowerSupply::Transformer(_))) => Upstream::Transformer(c),
            _ => Upstream::Device(c),
        }
    }
}

/// The project's incoming supply in a row.
pub const INCOMING: &str = "the incoming supply";

/// The most protective devices a row names.
const NAMED: usize = 6;

/// The protective devices a wire from a power supply feeds, all it feeds.
#[derive(Debug, Clone, PartialEq)]
pub struct Breakers {
    /// Their In added up (A).
    pub amps: f64,
    /// The first of them, each once, with its tag, and whether there are more.
    pub first: Vec<(DeviceId, String)>,
    pub more: bool,
    /// Which of the supply's they are.
    range: (usize, usize),
}

impl Breakers {
    /// `-F01, -F02`, with `…` after the first few.
    pub fn words(&self) -> String {
        named(&self.first, self.more)
    }
}

/// A conductor's part of a current it shares with others in parallel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    /// How many share it, itself among them.
    pub among: usize,
    /// Its part, above 0 and below 1.
    pub part: f64,
    /// A size or a length is not known: taken as equal parts.
    pub taken_as_equal: bool,
}

/// The current a conductor is sized for.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    pub amps: f64,
    /// The current before it is shared.
    pub whole: f64,
    /// It is what these are rated together, not the power supply's output current.
    pub breakers: Option<Breakers>,
    /// It is a part of it.
    pub share: Option<Share>,
    /// It is the return of these circuits, and they say how much.
    pub back: Option<ReturnOf>,
}

/// The circuits a conductor is the return of, as a row names them.
#[derive(Debug, Clone, PartialEq)]
pub struct ReturnOf {
    /// The first of them, each once, with its tag, and whether there are more.
    pub first: Vec<(DeviceId, String)>,
    pub more: bool,
    pub most: Most,
    pub one_line: bool,
}

impl ReturnOf {
    /// `-F01, -F02`, with `…` after the first few.
    pub fn words(&self) -> String {
        named(&self.first, self.more)
    }

    pub fn alone(&self) -> bool {
        self.first.len() == 1 && !self.more
    }
}

fn named(first: &[(DeviceId, String)], more: bool) -> String {
    let mut s = first.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(", ");
    if more {
        s.push_str(", \u{2026}");
    }
    s
}

/// The current subject `s` is sized for with `device` upstream; none when that has no known current.
pub(super) fn limit(doc: &Document, ctx: &mut super::circuit::Context, s: RatedSubject, device: &Device) -> Option<Limit> {
    let rated = device.amps?;
    let breakers = match (device.of, s) {
        (Upstream::PowerSupply(c), RatedSubject::Wire(w)) if device.how == How::Traced && is_panel_wire(doc, w) => {
            ctx.walks.of(doc, c, &mut ctx.strips).breakers(doc, w).filter(|b| b.amps < rated)
        }
        _ => None,
    };
    let share = match s {
        RatedSubject::Wire(w) => ctx.parallel.share(doc, &ctx.draws, &mut ctx.strips, w),
        RatedSubject::Cable(k) => {
            // The core with the largest part, of those that come from it.
            let cores: Vec<WireId> = doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect();
            let mut most: Option<Option<Share>> = None;
            for w in cores {
                let Some(n) = doc.connectivity().net_of_conductor(w) else { continue };
                if !ctx.traces.comes_from(doc, n, device) {
                    continue;
                }
                let share = ctx.parallel.share(doc, &ctx.draws, &mut ctx.strips, w);
                let part = |s: Option<Share>| s.map_or(1.0, |s| s.part);
                if most.is_none_or(|m| part(share) > part(m)) {
                    most = Some(share);
                }
            }
            most.flatten()
        }
    };
    let whole = breakers.as_ref().map_or(rated, |b| b.amps);
    Some(Limit { amps: share.map_or(whole, |s| exact(whole * s.part)), whole, breakers, share, back: None })
}

/// The current subject `s` is sized for as the return of the circuits that come back by it ([`super::returns`]); of a cable's
/// cores the largest.
pub(super) fn limit_back(doc: &Document, ctx: &mut super::circuit::Context, s: RatedSubject) -> Option<Limit> {
    let wires: Vec<WireId> = match s {
        RatedSubject::Wire(w) => vec![w],
        RatedSubject::Cable(k) => doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect(),
    };
    let power = ctx.power();
    let mut most: Option<Limit> = None;
    for w in wires {
        let Some(b) = power.returns().wire(w) else { continue };
        let share = ctx.parallel.share(doc, &ctx.draws, &mut ctx.strips, w);
        let amps = share.map_or(b.amps, |s| exact(b.amps * s.part));
        if most.as_ref().is_none_or(|m| amps > m.amps) {
            let back = ReturnOf { first: b.named(doc), more: b.more, most: b.most, one_line: b.one_line };
            most = Some(Limit { amps, whole: b.amps, breakers: None, share, back: Some(back) });
        }
    }
    most
}

/// The terminal strips asked for, read once each.
#[derive(Debug, Default)]
pub(super) struct Strips(BTreeMap<DeviceId, Strip>);

/// A strip's points by its terminals and its jumper bars.
#[derive(Debug, Default)]
pub(super) struct Strip {
    /// The clamps joined at each point: those of its terminal's level.
    pub(super) levels: BTreeMap<ConnectionPointId, Arc<[ConnectionPointId]>>,
    /// The points of its fuse terminals: the position, and whether it is the side the fuse protects.
    fuses: BTreeMap<ConnectionPointId, (String, bool)>,
    bars: Vec<Vec<ConnectionPointId>>,
    /// The bars at each point.
    pub(super) on: BTreeMap<ConnectionPointId, Vec<usize>>,
}

impl Strips {
    /// Strip `c`; none for any other device.
    pub(super) fn of(&mut self, doc: &Document, c: DeviceId) -> Option<&Strip> {
        let d = doc.devices().get(&c).filter(|d| matches!(d.device_type, DeviceType::TerminalStrip(_)))?;
        Some(self.0.entry(c).or_insert_with(|| {
            use crate::terminal_strips::terminal_blocks::{level_of, positions};
            let mut s = Strip::default();
            for p in positions(doc, c) {
                let fuse = p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse;
                for points in p.levels.into_values() {
                    if fuse {
                        s.fuses.extend(points.into_iter().map(|t| (t, (p.label.clone(), level_of(doc, t).1 >= 2))));
                        continue;
                    }
                    let points: Arc<[ConnectionPointId]> = points.into();
                    s.levels.extend(points.iter().map(|t| (*t, points.clone())));
                }
            }
            s.bars = ecad_model::connectivity::jumper_bars::joined(doc, c, d);
            for (i, points) in s.bars.iter().enumerate() {
                points.iter().for_each(|t| s.on.entry(*t).or_default().push(i));
            }
            s
        }))
    }
}

/// The outputs of power supply `c` of one polarity.
fn outputs(doc: &Document, c: DeviceId, of: Polarity) -> impl Iterator<Item = ConnectionPointId> + '_ {
    doc.connection_points_of(c).filter(move |(_, x)| x.role == Some(ecad_model::PointRole::Output) && x.polarity == Some(of)).map(|(t, _)| t)
}

/// The + outputs of power supply `c`.
fn plus_outputs(doc: &Document, c: DeviceId) -> impl Iterator<Item = ConnectionPointId> + '_ {
    outputs(doc, c, Polarity::Plus)
}

/// A place of a supply's walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Supply,
    Point(ConnectionPointId),
    /// The clamps of one terminal, by the first.
    Level(ConnectionPointId),
    /// Points joined inside a device, by the first.
    Inside(ConnectionPointId),
    Bar(DeviceId, usize),
}

/// What a wire that ends at a point feeds there.
enum Feeds {
    /// Nothing itself: the way goes on, or ends.
    Nothing,
    /// The line side of a protective device, with its In; of a fuse terminal, its position.
    Breaker(f64, Option<String>),
    /// Anything else, or a protective device with no known In.
    Other,
}

/// What the wires on the + of one DC power supply feed, through terminal blocks and branches.
#[derive(Debug, Default)]
pub(crate) struct SupplyWalk {
    nets: BTreeSet<NetKey>,
    devices: BTreeSet<DeviceId>,
    /// The poles of protective devices fed, as the walk found them.
    breakers: Vec<(DeviceId, Option<String>)>,
    /// The In added up of the poles before each, and of all.
    amps: Vec<f64>,
    /// The wires that feed nothing but protective devices, all within the supply's location, and which ones.
    wires: BTreeMap<WireId, (usize, usize)>,
}

impl SupplyWalk {
    fn new(doc: &Document, supply: DeviceId, strips: &mut Strips) -> SupplyWalk {
        let conn = doc.connectivity();
        let home = location_id(doc, supply);
        let mut walk =
            SupplyWalk { devices: std::iter::once(supply).chain(doc.belongs_to(supply)).collect(), amps: vec![0.0], ..SupplyWalk::default() };
        let mut g: Graph<Place> = Graph::default();
        let start = g.place(Place::Supply);
        let mut left: Vec<ConnectionPointId> = plus_outputs(doc, supply).collect();
        for t in &left {
            g.join(Place::Supply, Place::Point(*t));
        }
        let mut seen: BTreeSet<ConnectionPointId> = left.iter().copied().collect();
        let mut wires: BTreeMap<WireId, usize> = BTreeMap::new();
        let mut bars: BTreeSet<(DeviceId, usize)> = BTreeSet::new();
        let mut feeds: BTreeMap<ConnectionPointId, Feeds> = BTreeMap::new();
        while let Some(t) = left.pop() {
            walk.nets.extend(conn.net_of(&Node::ConnectionPoint(t)));
            let mut next: Vec<ConnectionPointId> = Vec::new();
            for (w, _) in doc.ends_at(t) {
                let Some([a, b]) = doc.wires().get(&w).map(|x| x.ends) else { continue };
                wires.entry(w).or_insert_with(|| g.join(Place::Point(a), Place::Point(b)));
                next.extend([a, b]);
            }
            let inside = ecad_model::connectivity::bridged(doc, t);
            if let Some(first) = inside.iter().min() {
                g.join(Place::Point(t), Place::Inside(*first.min(&t)));
                next.extend(inside);
            }
            let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { continue };
            if walk.devices.insert(c) {
                // Its location may be that of the device it is part of.
                walk.devices.extend(doc.belongs_to(c));
            }
            if let Some(strip) = strips.of(doc, c) {
                if let Some(level) = strip.levels.get(&t)
                    && let Some(first) = level.iter().min()
                {
                    g.join(Place::Point(t), Place::Level(*first));
                    next.extend(level.iter().copied());
                }
                for i in strip.on.get(&t).into_iter().flatten() {
                    g.join(Place::Point(t), Place::Bar(c, *i));
                    if bars.insert((c, *i)) {
                        next.extend(strip.bars.get(*i).into_iter().flatten().copied());
                    }
                }
            }
            feeds.insert(t, fed_at(doc, supply, c, t, strips));
            left.extend(next.into_iter().filter(|x| seen.insert(*x)));
        }
        // A point the wires and joins do not lead to is joined in a way that is not known here.
        let of_device = |t: &ConnectionPointId| doc.connection_points().get(t).is_some_and(|x| x.device().is_some());
        let mut points = walk.nets.iter().filter_map(|n| conn.net(*n)).flat_map(|net| &net.connection_points);
        if home.is_none() || points.any(|t| of_device(t) && !seen.contains(t)) {
            return walk;
        }
        let found = g.search(start, &BTreeSet::new());
        let places: Vec<Place> = found.names_in(&(0..usize::MAX)).collect();
        let outside = |p: &Place| {
            let Place::Point(t) = p else { return false };
            doc.connection_points().get(t).and_then(|x| location_id(doc, x.device()?)) != home
        };
        let out: Vec<bool> = places.iter().map(outside).collect();
        // The rings with a place outside, by the first place of each; then the places whose way from the supply has one.
        let rings: BTreeSet<usize> = out.iter().enumerate().filter(|(_, out)| **out).filter_map(|(i, _)| found.top(i)).collect();
        let mut left_home: Vec<bool> = Vec::with_capacity(out.len());
        // The places before each that end the exception, and the poles fed there.
        let mut bad = vec![0usize];
        let mut fed = vec![0usize];
        for (i, p) in places.iter().enumerate() {
            let here = out.get(i).copied().unwrap_or_default();
            let ring = found.top(i);
            let above = ring.and_then(|top| found.beyond(top)).and_then(|(from, _)| left_home.get(from).copied()).unwrap_or_default();
            left_home.push(here || above || ring.is_some_and(|top| rings.contains(&top)));
            let mut ends = here;
            if let Place::Point(t) = p {
                match feeds.remove(t) {
                    Some(Feeds::Breaker(amps, fuse)) => {
                        if let Some(c) = doc.connection_points().get(t).and_then(|x| x.device()) {
                            walk.breakers.push((c, fuse));
                            walk.amps.push(walk.amps.last().copied().unwrap_or_default() + amps);
                        }
                    }
                    Some(Feeds::Other) => ends = true,
                    Some(Feeds::Nothing) | None => {}
                }
            }
            bad.push(bad.last().copied().unwrap_or_default() + usize::from(ends));
            fed.push(walk.breakers.len());
        }
        for (w, join) in wires {
            let Some(over) = found.over(join) else { continue };
            let upto = |counts: &[usize], at: usize| counts.get(at).copied().unwrap_or_default();
            let (from, to) = (over.past.start, over.past.end);
            let range = (upto(&fed, from), upto(&fed, to));
            if upto(&bad, from) == upto(&bad, to) && range.0 < range.1 && !left_home.get(over.from).copied().unwrap_or(true) {
                walk.wires.insert(w, range);
            }
        }
        walk
    }

    /// The protective devices wire `w` feeds, when it feeds nothing else and the exception holds.
    fn breakers(&self, doc: &Document, w: WireId) -> Option<Breakers> {
        let range = *self.wires.get(&w)?;
        let mut named: Vec<&(DeviceId, Option<String>)> = Vec::new();
        let mut more = false;
        for x in self.breakers.get(range.0..range.1)? {
            if named.contains(&x) {
                continue;
            }
            if named.len() == NAMED {
                more = true;
                break;
            }
            named.push(x);
        }
        let mut first: Vec<_> = named.into_iter().map(|(c, fuse)| (*c, trace::device_words(doc, *c, fuse.as_deref()))).collect();
        first.sort_by(|a, b| crate::locations::natural_cmp(&a.1, &b.1));
        Some(Breakers { amps: self.between(range.0, range.1), first, more, range })
    }

    /// The In added up of the poles from number `from` to before `to`.
    fn between(&self, from: usize, to: usize) -> f64 {
        let upto = |i: usize| self.amps.get(i).copied().unwrap_or_default();
        exact(upto(to) - upto(from))
    }

    /// The In added up of the protective devices any of `parts` names, each pole once.
    pub(super) fn together<'a>(&self, parts: impl Iterator<Item = &'a Breakers>) -> f64 {
        let mut ranges: Vec<(usize, usize)> = parts.map(|b| b.range).collect();
        ranges.sort_unstable();
        let (mut amps, mut done) = (0.0, 0);
        for (from, to) in ranges {
            if to > done {
                amps += self.between(from.max(done), to);
                done = to;
            }
        }
        amps
    }
}

/// A worked-out current to a microampere: what is left of adding and dividing must not make a conductor that just carries
/// it fail.
pub(super) fn exact(amps: f64) -> f64 {
    (amps * 1e6).round() / 1e6
}

/// What a wire from the + of `supply` feeds at point `t` of device `c`.
fn fed_at(doc: &Document, supply: DeviceId, c: DeviceId, t: ConnectionPointId, strips: &mut Strips) -> Feeds {
    let known = |amps: Option<f64>, fuse: Option<&String>| amps.map_or(Feeds::Other, |a| Feeds::Breaker(a, fuse.cloned()));
    if c == supply {
        return if plus_outputs(doc, c).any(|x| x == t) { Feeds::Nothing } else { Feeds::Other };
    }
    if let Some(strip) = strips.of(doc, c) {
        return match strip.fuses.get(&t) {
            Some((position, false)) => known(trace::amps_of(doc, c, Some(position)), Some(position)),
            Some((_, true)) => Feeds::Other,
            None => Feeds::Nothing,
        };
    }
    match trace::overcurrent(doc, c) {
        Some(_) if doc.point_role(t) != Some(ecad_model::PointRole::Supply) => Feeds::Other,
        Some(p) if p.kind().by_output() => {
            let mut amps = 0.0;
            for (out, x) in doc.connection_points_of(c) {
                if !doc.load_side(out) {
                    continue;
                }
                let label = x.label.as_deref().unwrap_or_default();
                match trace::amps_of(doc, c, Some(label)) {
                    Some(a) => amps += a,
                    None if !doc.ends_at(out).is_empty() => return Feeds::Other,
                    None => {}
                }
            }
            known(Some(amps).filter(|a| *a > 0.0), None)
        }
        Some(_) => known(trace::amps_of(doc, c, None), None),
        None => Feeds::Other,
    }
}

/// Take supply `c` from what goes through `key`.
fn forget<K: Ord>(of: &mut BTreeMap<K, BTreeSet<DeviceId>>, key: &K, c: &DeviceId) {
    if let Some(x) = of.get_mut(key) {
        x.remove(c);
        if x.is_empty() {
            of.remove(key);
        }
    }
}

/// The walks of the power supplies asked for, and what each goes through.
#[derive(Debug, Clone, Default)]
pub(super) struct Walks {
    of: BTreeMap<DeviceId, Arc<SupplyWalk>>,
    nets: BTreeMap<NetKey, BTreeSet<DeviceId>>,
    devices: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
}

impl Walks {
    /// The walk of `supply`, made when it is not there.
    fn of(&mut self, doc: &Document, supply: DeviceId, strips: &mut Strips) -> Arc<SupplyWalk> {
        if let Some(w) = self.of.get(&supply) {
            return w.clone();
        }
        let walk = Arc::new(SupplyWalk::new(doc, supply, strips));
        walk.nets.iter().for_each(|n| {
            self.nets.entry(*n).or_default().insert(supply);
        });
        walk.devices.iter().for_each(|c| {
            self.devices.entry(*c).or_default().insert(supply);
        });
        self.of.insert(supply, walk.clone());
        walk
    }

    pub(super) fn get(&self, supply: DeviceId) -> Option<&SupplyWalk> {
        self.of.get(&supply).map(Arc::as_ref)
    }

    /// The supplies walked.
    pub(super) fn supplies(&self) -> impl Iterator<Item = DeviceId> + '_ {
        self.of.keys().copied()
    }

    /// Drop the walks that go through what `touch` reaches; the supplies they are of.
    pub(super) fn drop_reached(&mut self, doc: &Document, touch: &Touch) -> BTreeSet<DeviceId> {
        // A wire drawn to a point with none before is on a net no walk has met.
        let wires = touch.retrace.iter().filter_map(|s| match s {
            RatedSubject::Wire(w) => doc.wires().get(w),
            RatedSubject::Cable(_) => None,
        });
        let landed: BTreeSet<DeviceId> = wires.flat_map(|w| w.ends).filter_map(|t| doc.connection_points().get(&t)?.device()).collect();
        let by_net = touch.nets.iter().filter_map(|n| self.nets.get(n));
        let by_device = touch.devices.iter().chain(&touch.moved).chain(&landed).filter_map(|c| self.devices.get(c));
        let gone: BTreeSet<DeviceId> = by_net.chain(by_device).flatten().copied().collect();
        for c in &gone {
            let Some(walk) = self.of.remove(c) else { continue };
            walk.nets.iter().for_each(|n| forget(&mut self.nets, n, c));
            walk.devices.iter().for_each(|d| forget(&mut self.devices, d, c));
        }
        gone
    }
}

/// The conductors that run side by side between two places, found once for each place asked for.
#[derive(Debug, Default)]
pub(super) struct Parallel {
    /// Each point's place: the first of the points joined to it inside its device, itself among them.
    place: BTreeMap<ConnectionPointId, ConnectionPointId>,
    members: BTreeMap<ConnectionPointId, Vec<ConnectionPointId>>,
    /// The wires at a place, by the place each goes to.
    at: BTreeMap<ConnectionPointId, BTreeMap<ConnectionPointId, Vec<WireId>>>,
    shares: BTreeMap<WireId, Option<Share>>,
}

impl Parallel {
    fn place_of(&mut self, doc: &Document, strips: &mut Strips, t: ConnectionPointId) -> ConnectionPointId {
        if let Some(p) = self.place.get(&t) {
            return *p;
        }
        let mut all: BTreeSet<ConnectionPointId> = BTreeSet::from([t]);
        if let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) {
            if let Some(strip) = strips.of(doc, c) {
                all.extend(strip.levels.get(&t).into_iter().flat_map(|l| l.iter().copied()));
            } else if trace::is_power_supply(doc, c) {
                all.extend(
                    [Polarity::Plus, Polarity::Minus].into_iter().filter(|p| outputs(doc, c, *p).any(|x| x == t)).flat_map(|p| outputs(doc, c, p)),
                );
            }
        }
        for x in all.clone() {
            all.extend(ecad_model::connectivity::bridged(doc, x));
        }
        let first = all.first().copied().unwrap_or(t);
        self.place.extend(all.iter().map(|x| (*x, first)));
        self.members.insert(first, all.into_iter().collect());
        first
    }

    /// The conductors between the same two places as `w`, itself among them; it alone when there is no other.
    pub(super) fn beside(&mut self, doc: &Document, strips: &mut Strips, w: WireId) -> Vec<WireId> {
        let Some([a, b]) = doc.wires().get(&w).map(|x| x.ends) else { return Vec::new() };
        let (a, b) = (self.place_of(doc, strips, a), self.place_of(doc, strips, b));
        let (from, to) = (a.min(b), a.max(b));
        if from == to {
            return vec![w];
        }
        if !self.at.contains_key(&from) {
            let mut by: BTreeMap<ConnectionPointId, Vec<WireId>> = BTreeMap::new();
            for t in self.members.get(&from).cloned().unwrap_or_default() {
                for (x, _) in doc.ends_at(t) {
                    let Some(ends) = doc.wires().get(&x).map(|x| x.ends) else { continue };
                    let ends = ends.map(|t| self.place_of(doc, strips, t));
                    if let Some(other) = ends.into_iter().find(|p| *p != from) {
                        by.entry(other).or_default().push(x);
                    }
                }
            }
            self.at.insert(from, by);
        }
        self.at.get(&from).and_then(|by| by.get(&to)).cloned().unwrap_or_else(|| vec![w])
    }

    /// The part wire or core `w` has of what it shares with those beside it; none when it is alone.
    fn share(&mut self, doc: &Document, draws: &WireDraws, strips: &mut Strips, w: WireId) -> Option<Share> {
        if let Some(s) = self.shares.get(&w) {
            return *s;
        }
        let all = self.beside(doc, strips, w);
        if all.len() < 2 {
            self.shares.insert(w, None);
            return None;
        }
        let known: Option<Vec<f64>> = all.iter().map(|x| conductance(doc, draws, *x)).collect();
        let sum: f64 = known.iter().flatten().sum();
        for (i, x) in all.iter().enumerate() {
            let part = known.as_ref().and_then(|k| k.get(i)).map_or(1.0 / all.len() as f64, |g| g / sum);
            self.shares.insert(*x, Some(Share { among: all.len(), part, taken_as_equal: known.is_none() }));
        }
        self.shares.get(&w).copied().flatten()
    }
}

/// The size of wire or core `w` over its length, which its conductance goes by; none when either is not known.
fn conductance(doc: &Document, draws: &WireDraws, w: WireId) -> Option<f64> {
    use crate::devices::ratings::parse::cross_section;
    use crate::styles::cable;
    let own = draws.draw(doc, w).cross_section.as_ref().and_then(|(t, _)| cross_section(t));
    let (size, metres) = match doc.cables_of(w).first() {
        None => (own, doc.wires().get(&w)?.length()),
        Some(k) => {
            let of_type = || {
                let r = ecad_model::registry::styles::field_of(doc, &cable::CATALOGUE, &cable::of(doc, *k)?, "size", None)?;
                cross_section(&r.text())
            };
            let k = doc.cables().get(k)?;
            (own.or_else(of_type).or_else(|| cable::notation_size(doc, k)), k.length())
        }
    };
    Some(size.filter(|x| *x > 0.0)? / metres.filter(|x| *x > 0.0)?)
}
