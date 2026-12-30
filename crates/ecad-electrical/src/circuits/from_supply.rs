//! Volt drop added up from the incoming supply to each point of the load tree.
//!
//! # Semantics
//! - Each wire's and cable's own volt drop ([`super::circuit`]) is added along the way from the supply, by the drawn wires, in
//!   percent. It starts again at 0 at the output of a power supply or transformer: that makes a voltage of its own.
//! - Inside a net the drop between two points is the same by every way, so the shortest that has all its figures is taken.
//!   Between nets the contacts can be open or closed, so of several ways the worst is.
//! - A cable's two-wire drop already counts there and back, so a cable passed again on the way back (out to a button and back)
//!   adds nothing. Passed once more, on to a load at its far end, it adds it again: that load's own way back is in it.
//! - A line that goes out in one cable and comes back in another to the place it left counts half of each, and of every
//!   cable between. Two points are at one place when they are on one device or their devices have the same location
//!   ([`Place`]); where neither says so, each cable counts in full.
//! - Above the first protective device the way is followed back to where the drawing ends. Where it can end at several places
//!   by different cables, the least is taken.
//! - Where the drawing ends at a device that something leads to ([`LoadTree::leads_to`]), no supply comes in: the way goes on.
//! - **At least**, with what is missing ([`Missing`]), whenever something on the way has no figure or rests on the known loads
//!   only, or the way itself is not known.
//! - A return or an earth has no figure: its drop is in its line's. For a load, the way back is counted as drawn where all of it
//!   has a figure ([`Dropped::with_own_back`]).
//!
//! Excludes: the drop of one wire or cable, and the check on a load ([`super::load_drop`]).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use super::paths::Paths;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, LocationId, NetKey, Node as On, WireId};

use super::RatedSubject;
use super::circuit::{NoDrop, Rating, RestsOn, fmt_percent};
use super::graph::Graph;
use super::links::Links;
use super::load_tree::{self, LoadTree, SourceKey, SourceType, To, Walk};
use super::trace::pair;
use super::wire_loads::{Directions, Node};

/// The most cables named as missing.
const MOST_NAMED: usize = 3;
/// The most steps taken through one ring of contacts to find its worst way.
const MOST_STEPS: usize = 512;
/// The most places a net is entered at that are each followed on.
const MOST_ENTRIES: usize = 16;
/// The most nets followed back above the first protective device.
const MOST_ABOVE: usize = 64;
/// The most cables a way is followed back over to find where it left from.
const MOST_BACK: usize = 64;

/// What a figure leaves out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Missing {
    /// Cables with no volt drop of their own (the first few).
    pub cables: BTreeSet<CableId>,
    /// The panel wires on the way that lack nothing but their length; of several ways, the most on one.
    pub no_length: usize,
    /// A wire that has none for another reason.
    pub wires: bool,
    /// Loads whose current is not known.
    pub loads: bool,
    /// Part of the way itself.
    pub way: bool,
}

impl Missing {
    fn any(&self) -> bool {
        self.no_length > 0 || self.wires || self.loads || self.way || !self.cables.is_empty()
    }

    /// With what `o`, another way there, leaves out.
    fn or(&mut self, o: &Missing) {
        let most = self.no_length.max(o.no_length);
        self.add(o);
        self.no_length = most;
    }

    /// With what `o`, the way before it, leaves out.
    fn add(&mut self, o: &Missing) {
        self.no_length += o.no_length;
        self.wires |= o.wires;
        self.loads |= o.loads;
        self.way |= o.way;
        o.cables.iter().for_each(|k| self.name(*k));
    }

    fn name(&mut self, k: CableId) {
        if self.cables.len() < MOST_NAMED {
            self.cables.insert(k);
        }
    }
}

/// The volt drop from the supply to a place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dropped {
    pub percent: f64,
    /// How many cables are counted in it.
    pub cables: usize,
    /// Nothing: the figure is all of it.
    pub missing: Missing,
    /// The wire or cable that adds the most to it, and how much, in percent.
    pub most: Option<(RatedSubject, f64)>,
    /// A drop in it is worked out at the rating of a protective device, for want of a load's current.
    pub at_rating: bool,
    /// The ways back counted in it, in percent: each as long as its own wire or cable and of its size.
    pub back: f64,
    /// What of [`Dropped::most`] is its way back.
    pub back_of_most: f64,
    /// The voltage the percent is of (V).
    pub of_volts: Option<f64>,
}

impl Dropped {
    /// With the way back as it is drawn, `back`: the volts lost in each of its wires, or in the cable it is a core of.
    pub(super) fn with_own_back(mut self, doc: &Document, back: &[(WireId, f64)]) -> Dropped {
        let Some(of) = self.of_volts.filter(|v| *v > 0.0) else { return self };
        let mut by: BTreeMap<RatedSubject, f64> = BTreeMap::new();
        if let Some((s, percent)) = self.most {
            by.insert(s, percent - self.back_of_most);
        }
        for (w, volts) in back {
            let s = doc.cables_of(*w).into_iter().next().map_or(RatedSubject::Wire(*w), RatedSubject::Cable);
            *by.entry(s).or_default() += 100.0 * volts / of;
        }
        self.percent += back.iter().map(|(_, volts)| 100.0 * volts / of).sum::<f64>() - self.back;
        self.most = by.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
        self
    }

    pub fn at_least(&self) -> bool {
        self.missing.any()
    }

    /// As shown: `2.1 %`, `at least 2.1 %`.
    pub fn shown(&self) -> String {
        let percent = fmt_percent(self.percent);
        if self.at_least() { format!("at least {percent} %") } else { format!("{percent} %") }
    }

    /// What it leaves out, in words.
    pub fn why(&self, doc: &Document) -> Vec<String> {
        let m = &self.missing;
        let mut out: Vec<String> = m.cables.iter().map(|k| format!("{} has no volt drop", RatedSubject::Cable(*k).words(doc))).collect();
        out.extend(match m.no_length {
            0 => None,
            1 => Some("1 panel wire has no length".to_string()),
            n => Some(format!("{n} panel wires have no length")),
        });
        out.extend(m.wires.then(|| "a wire on the way has no volt drop".to_string()));
        out.extend(m.loads.then(|| "only the known loads are counted".to_string()));
        out.extend(m.way.then(|| "part of the way is not known".to_string()));
        out
    }
}

/// The own volt drop of a wire or cable, as it adds up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Own {
    /// In percent; whether loads are missing from it, whether it is at a protective device's rating, and whether it counts the
    /// way back too.
    Drop {
        percent: f64,
        known_only: bool,
        at_rating: bool,
        there_and_back: bool,
        /// The voltage the percent is of (V).
        volts: f64,
    },
    /// A return or an earth.
    Back,
    /// None, for want of a length alone.
    NoLength,
    None,
}

impl Own {
    /// What rating `r` gives.
    pub fn of(r: Option<&Rating>) -> Own {
        match r.map(|r| &r.voltdrop) {
            Some(Ok(v)) => Own::Drop {
                percent: v.percent,
                known_only: v.rests_on == RestsOn::KnownLoads,
                at_rating: matches!(v.rests_on, RestsOn::Device(_)),
                there_and_back: v.there_and_back,
                volts: 100.0 * v.volts / v.percent,
            },
            Some(Err(why)) if why.iter().any(|w| matches!(w, NoDrop::Return | NoDrop::Earth)) => Own::Back,
            Some(Err(why)) if why.as_slice() == [NoDrop::Length] => Own::NoLength,
            _ => Own::None,
        }
    }
}

/// What a cable passed on the way adds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Part {
    /// Whether it has a figure.
    has: bool,
    percent: f64,
}

/// A way so far.
#[derive(Debug, Clone, Default, PartialEq)]
struct Way {
    /// How many of its wires and cables have no figure.
    gaps: u32,
    sum: Dropped,
    /// The cables it passed.
    cables: BTreeMap<CableId, Part>,
    /// The panel wire that adds the most.
    wire: Option<(WireId, f64)>,
    /// The ways back counted in the panel wires' figures, and that of `wire`.
    wires_back: f64,
    wire_back: f64,
    /// The cables it has gone out by and not come back, in order.
    out: Vec<Pass>,
}

/// Where a connection point is, as far as the project says.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    device: DeviceId,
    location: Option<LocationId>,
}

impl Place {
    fn of(doc: &Document, at: Node) -> Option<Place> {
        let Node::Point(t) = at else { return None };
        let device = doc.connection_points().get(&t)?.device()?;
        Some(Place { device, location: crate::locations::location_id(doc, device) })
    }

    fn same(self, o: Place) -> bool {
        self.device == o.device || (self.location.is_some() && self.location == o.location)
    }
}

/// Going once through a cable.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pass {
    cable: CableId,
    /// The way back in its figure, in percent: half of a two-wire figure, nothing of a three-phase one.
    back: f64,
    /// Where it leaves from and comes to, when it goes from one place to another.
    between: Option<[Place; 2]>,
}

impl Pass {
    /// Whether this pass comes to where `o` left from.
    fn returns_to_start_of(&self, o: &Pass) -> bool {
        matches!((self.between, o.between), (Some([_, to]), Some([from, _])) if to.same(from))
    }
}

impl Way {
    /// Of two ways that may each be the one: the larger figure, with all that either leaves out.
    fn worst(&mut self, o: &Way) {
        let mut missing = self.sum.missing.clone();
        missing.or(&o.sum.missing);
        if o.sum.percent > self.sum.percent {
            *self = o.clone();
        }
        self.sum.missing = missing;
    }

    fn on(mut self, by: &Way) -> Way {
        self.gaps += by.gaps;
        self.sum.percent += by.sum.percent;
        self.sum.missing.add(&by.sum.missing);
        self.sum.at_rating |= by.sum.at_rating;
        for (k, part) in &by.cables {
            let p = self.cables.entry(*k).or_default();
            p.has |= part.has;
            p.percent += part.percent;
        }
        by.wire.iter().for_each(|w| self.wire(*w, by.wire_back));
        self.wires_back += by.wires_back;
        self.sum.of_volts = self.sum.of_volts.or(by.sum.of_volts);
        by.out.iter().for_each(|p| self.pass(*p));
        self
    }

    fn wire(&mut self, w: (WireId, f64), back: f64) {
        if self.wire.is_none_or(|o| w.1 > o.1) {
            (self.wire, self.wire_back) = (Some(w), back);
        }
    }

    /// The ways back that are in the figure of cable `k`, or of all of them.
    fn back_in(&self, k: Option<CableId>) -> f64 {
        self.out.iter().filter(|p| k.is_none_or(|k| p.cable == k)).map(|p| p.back).sum()
    }

    /// The part that adds the most.
    fn most(&self) -> Option<(RatedSubject, f64)> {
        let cables = self.cables.iter().map(|(k, p)| (RatedSubject::Cable(*k), p.percent));
        let wire = self.wire.map(|(w, percent)| (RatedSubject::Wire(w), percent));
        cables.chain(wire).filter(|(_, percent)| *percent > 0.0).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Gone on by `p`, whose figure is in the sum: where it comes back, the ways back that are not there are taken off.
    fn pass(&mut self, p: Pass) {
        let first = self.out.len().saturating_sub(MOST_BACK);
        let find = |is: &dyn Fn(&Pass) -> bool| self.out.iter().skip(first).rposition(is).map(|i| first + i);
        let (back_by_place, back_by_cable) = (find(&|o| p.returns_to_start_of(o)), find(&|o| o.cable == p.cable));
        let mut not_there: Vec<Pass> = match (back_by_place, back_by_cable) {
            (Some(i), _) => self.out.drain(i..).collect(),
            (None, Some(i)) => vec![self.out.remove(i)],
            (None, None) => {
                self.out.push(p);
                return;
            }
        };
        not_there.push(p);
        self.sum.percent -= not_there.iter().map(|o| o.back).sum::<f64>();
        for o in not_there {
            self.cables.entry(o.cable).or_default().percent -= o.back;
        }
    }

    /// The same way gone the other way round.
    fn turned(mut self) -> Way {
        self.out.reverse();
        self.out.iter_mut().filter_map(|p| p.between.as_mut()).for_each(|b| b.reverse());
        self
    }

    fn not_known(mut self) -> Way {
        self.sum.missing.way = true;
        self
    }
}

/// A place a search is at, nearest first.
struct Next(Way, Node);

impl Ord for Next {
    fn cmp(&self, o: &Next) -> Ordering {
        o.0.gaps.cmp(&self.0.gaps).then(o.0.sum.percent.total_cmp(&self.0.sum.percent)).then(o.1.cmp(&self.1))
    }
}
impl PartialOrd for Next {
    fn partial_cmp(&self, o: &Next) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for Next {
    fn eq(&self, o: &Next) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Next {}

/// The joins between the places of a net, each with the wire it is.
type Joins = BTreeMap<Node, Vec<(Node, Option<WireId>)>>;

/// The volt drop from the supply to each point reached.
pub struct FromSupply {
    at: BTreeMap<ConnectionPointId, Way>,
    /// Joins gone over, for a test to hold against the size of the project.
    pub steps: usize,
}

impl FromSupply {
    /// To every point on the way to the nets `to`, with the own figure of each wire and cable from `own`.
    pub fn new(doc: &Document, tree: &LoadTree, to: &BTreeSet<NetKey>, own: &mut dyn FnMut(RatedSubject) -> Own) -> FromSupply {
        FromSupply::linked(doc, tree, &Links::of(tree), to, own)
    }

    /// [`FromSupply::new`], by `links` of `tree`.
    pub(super) fn linked(
        doc: &Document, tree: &LoadTree, links: &Links, to: &BTreeSet<NetKey>, own: &mut dyn FnMut(RatedSubject) -> Own,
    ) -> FromSupply {
        let doc = &Paths::new(doc);
        // The sources on the way, each after those that feed it.
        let mut order: Vec<&SourceKey> = Vec::new();
        let mut seen: BTreeSet<&SourceKey> = BTreeSet::new();
        for k in to.iter().flat_map(|n| links.on(*n)).collect::<BTreeSet<_>>() {
            let mut way = vec![(k, false)];
            while let Some((k, done)) = way.pop() {
                if done {
                    order.push(k);
                } else if seen.insert(k) {
                    way.push((k, true));
                    way.extend(links.parents(k).map(|p| (p, false)));
                }
            }
        }
        let known = Known { wires: BTreeMap::new(), cables: BTreeMap::new(), own };
        let mut s = Summing {
            doc,
            tree,
            directions: Directions::new(doc, tree, links),
            known,
            out: FromSupply { at: BTreeMap::new(), steps: 0 },
            above: BTreeMap::new(),
        };
        let mut done: BTreeSet<&SourceKey> = BTreeSet::new();
        for k in order {
            if let Some((ty, walk)) = tree.sources.get(k) {
                // Fed round in a circle: one that feeds it is not worked out yet.
                let circle = links.parents(k).any(|p| !done.contains(p));
                s.source(k, *ty, walk, circle);
            }
            done.insert(k);
        }
        s.out
    }

    /// To a wire's or cable's far end, its own drop counted.
    pub fn of(&self, doc: &Document, s: RatedSubject) -> Option<Dropped> {
        let wires: Vec<WireId> = match s {
            RatedSubject::Wire(w) => vec![w],
            RatedSubject::Cable(k) => doc.cables().get(&k)?.cores.iter().filter_map(|c| c.wire()).collect(),
        };
        self.worst(wires.iter().filter_map(|w| doc.wires().get(w)).flat_map(|w| w.ends))
    }

    /// To load `d`, at the worst of its points on the nets `on`; a relay's contacts are none of them.
    pub fn of_load(&self, doc: &Document, d: DeviceId, on: &BTreeSet<NetKey>) -> Option<Dropped> {
        let conn = doc.connectivity();
        let here = |t: &ConnectionPointId| conn.net_of(&On::ConnectionPoint(*t)).is_some_and(|n| on.contains(&n));
        self.worst(doc.connection_points_of(d).map(|(t, _)| t).filter(|t| here(t) && !super::load_tree::is_contact(doc, *t)))
    }

    fn worst(&self, points: impl IntoIterator<Item = ConnectionPointId>) -> Option<Dropped> {
        let mut found = points.into_iter().filter_map(|t| self.at.get(&t));
        let mut worst = found.next()?.clone();
        found.for_each(|w| worst.worst(w));
        worst.sum.cables = worst.cables.values().filter(|p| p.has).count();
        worst.sum.most = worst.most();
        worst.sum.back = worst.wires_back + worst.back_in(None);
        worst.sum.back_of_most = match worst.sum.most {
            Some((RatedSubject::Cable(k), _)) => worst.back_in(Some(k)),
            Some((RatedSubject::Wire(_), _)) => worst.wire_back,
            None => 0.0,
        };
        Some(worst.sum)
    }
}

/// The own figures asked for so far.
struct Known<'o> {
    wires: BTreeMap<WireId, (Option<CableId>, Own)>,
    cables: BTreeMap<CableId, Own>,
    own: &'o mut dyn FnMut(RatedSubject) -> Own,
}

impl Known<'_> {
    /// A wire's own figure, or its cable's with the cable.
    fn of(&mut self, doc: &Document, w: WireId) -> (Option<CableId>, Own) {
        if let Some(k) = self.wires.get(&w) {
            return *k;
        }
        let cable = doc.cables_of(w).into_iter().next();
        let own = match cable {
            Some(k) => match self.cables.get(&k) {
                Some(o) => *o,
                None => {
                    let o = (self.own)(RatedSubject::Cable(k));
                    self.cables.insert(k, o);
                    o
                }
            },
            None => (self.own)(RatedSubject::Wire(w)),
        };
        self.wires.insert(w, (cable, own));
        (cable, own)
    }

    /// `way` gone on over wire `w`, from its end `from` to its end `to`.
    fn over(&mut self, doc: &Document, way: &Way, w: WireId, [from, to]: [Node; 2]) -> Way {
        let mut way = way.clone();
        let (cable, own) = self.of(doc, w);
        match own {
            Own::Drop { percent, known_only, at_rating, there_and_back, volts } => {
                way.sum.percent += percent;
                way.sum.of_volts = way.sum.of_volts.or(Some(volts).filter(|v| v.is_finite()));
                way.sum.missing.loads |= known_only;
                way.sum.at_rating |= at_rating;
                match cable {
                    Some(k) => way.cables.entry(k).or_default().percent += percent,
                    None => {
                        let back = if there_and_back { percent / 2.0 } else { 0.0 };
                        way.wires_back += back;
                        way.wire((w, percent), back);
                    }
                }
            }
            Own::Back => {}
            Own::NoLength | Own::None => {
                way.gaps += 1;
                match cable {
                    Some(k) => way.sum.missing.name(k),
                    None if own == Own::NoLength => way.sum.missing.no_length += 1,
                    None => way.sum.missing.wires = true,
                }
            }
        }
        if let Some(cable) = cable {
            way.cables.entry(cable).or_default().has |= matches!(own, Own::Drop { .. } | Own::Back);
            let back = match own {
                Own::Drop { percent, there_and_back: true, .. } => percent / 2.0,
                _ => 0.0,
            };
            let between = Place::of(doc, from).zip(Place::of(doc, to)).filter(|(a, b)| !a.same(*b)).map(|(a, b)| [a, b]);
            way.pass(Pass { cable, back, between });
        }
        way
    }
}

/// Where a net can be entered, with the drop to there.
type Entries = BTreeMap<ConnectionPointId, Way>;

struct Summing<'a, 'o> {
    doc: &'a Paths<'a>,
    tree: &'a LoadTree,
    directions: Directions<'a>,
    known: Known<'o>,
    out: FromSupply,
    /// The drop above a first protective device, by the supply point it was asked for.
    above: BTreeMap<ConnectionPointId, Way>,
}

/// The joins of a ring of nets, or a single one: from each net, the point it leaves by and the net and point it comes to.
type Ring = BTreeMap<NetKey, Vec<(ConnectionPointId, NetKey, ConnectionPointId)>>;

/// Going through a ring: the nets passed, where each was entered, and the steps left.
struct Round {
    been: Vec<NetKey>,
    new: BTreeMap<NetKey, Entries>,
    left: usize,
}

/// The nets of one walk as they are gone through.
#[derive(Default)]
struct Inside {
    joins: BTreeMap<NetKey, Joins>,
    /// From a point of a net to every place of it.
    ways: BTreeMap<ConnectionPointId, BTreeMap<Node, Way>>,
}

impl Summing<'_, '_> {
    /// Go from the outputs of source `key` through the nets of its walk.
    fn source(&mut self, key: &SourceKey, ty: SourceType, walk: &Walk, circle: bool) {
        let conn = self.doc.connectivity();
        let outputs = load_tree::outputs(self.doc, key, ty);
        let supply = load_tree::supply_side(self.doc, key, ty);
        let mut start: BTreeMap<NetKey, Entries> = BTreeMap::new();
        for t in &outputs {
            if let Some(n) = conn.net_of(&On::ConnectionPoint(*t)) {
                let mut way = if ty.passes_through() { self.fed_at(&supply, *t) } else { Way::default() };
                way.sum.missing.way |= circle || walk.bounded;
                start.entry(n).or_default().insert(*t, way);
            }
        }
        let worst = start.values().flat_map(|e| e.values()).cloned().reduce(|mut a, b| {
            a.worst(&b);
            a
        });
        let Some(worst) = worst else { return };
        // Fed by a potential's name only: where it comes in is not known.
        let starts: Vec<NetKey> = walk.starts().collect();
        for n in &starts {
            if !start.contains_key(n)
                && let Some(t) = conn.net(*n).and_then(|net| net.connection_points.iter().next())
            {
                start.insert(*n, BTreeMap::from([(*t, worst.clone().not_known())]));
            }
        }
        let mut graph: Graph<NetKey> = Graph::default();
        walk.nets.iter().for_each(|n| {
            graph.place(*n);
        });
        let mut crossed: BTreeSet<(ConnectionPointId, ConnectionPointId)> = BTreeSet::new();
        let mut joins: Vec<(usize, [(NetKey, ConnectionPointId); 2])> = Vec::new();
        for (n, at) in &walk.at {
            for (t, to) in at {
                if let To::Net(m, x) = to
                    && walk.nets.contains(m)
                    && crossed.insert((*t.min(x), *t.max(x)))
                {
                    joins.push((graph.join(*n, *m), [(*n, *t), (*m, *x)]));
                }
            }
        }
        let mut inside = Inside::default();
        for s in &starts {
            let Some(place) = graph.get(*s) else { continue };
            let shut: BTreeSet<usize> = starts.iter().filter(|x| *x != s).chain(walk.fed_on.get(s)).filter_map(|n| graph.get(*n)).collect();
            let found = graph.search(place, &shut);
            let mut rings: BTreeMap<usize, Ring> = BTreeMap::new();
            for (join, [(n, t), (m, x)]) in &joins {
                if let Some(top) = found.top_of(*join) {
                    let ring = rings.entry(top).or_default();
                    ring.entry(*n).or_default().push((*t, *m, *x));
                    ring.entry(*m).or_default().push((*x, *n, *t));
                }
            }
            let mut entries: BTreeMap<NetKey, Entries> = BTreeMap::new();
            entries.insert(*s, start.get(s).cloned().unwrap_or_default());
            // A ring is numbered after the net it is entered at.
            for (top, ring) in &rings {
                let Some(from) = found.beyond(*top).and_then(|(at, _)| found.name(at)) else { continue };
                let into = entries.get(&from).cloned().unwrap_or_default();
                let mut on = Round { been: vec![from], new: BTreeMap::new(), left: MOST_STEPS };
                for (t, m, x) in ring.get(&from).into_iter().flatten() {
                    if let Some(way) = self.drop_at(&mut inside, walk, from, &into, *t) {
                        self.round(&mut inside, walk, ring, (*m, *x, way), &mut on);
                    }
                }
                for (n, mut e) in on.new {
                    if on.left == 0 {
                        e.values_mut().for_each(|w| w.sum.missing.way = true);
                    }
                    entries.insert(n, e);
                }
            }
            for (n, e) in entries {
                self.net(&mut inside, walk, n, &e);
            }
        }
    }

    /// Enter net `n` of a ring at point `x` and go on to its other nets, once each.
    fn round(&mut self, inside: &mut Inside, walk: &Walk, ring: &Ring, (n, x, way): (NetKey, ConnectionPointId, Way), on: &mut Round) {
        if on.left == 0 {
            return;
        }
        on.left -= 1;
        on.new.entry(n).or_default().entry(x).and_modify(|w| w.worst(&way)).or_insert_with(|| way.clone());
        on.been.push(n);
        let here = BTreeMap::from([(x, way)]);
        for (t, m, y) in ring.get(&n).into_iter().flatten().filter(|(t, ..)| *t != x) {
            if !on.been.contains(m)
                && let Some(way) = self.drop_at(inside, walk, n, &here, *t)
            {
                self.round(inside, walk, ring, (*m, *y, way), on);
            }
        }
        on.been.pop();
    }

    /// The drop to every point of net `n`, entered at `into`.
    fn net(&mut self, inside: &mut Inside, walk: &Walk, n: NetKey, into: &Entries) {
        let points = self.doc.connectivity().net(n).map(|net| net.connection_points.iter().copied().collect::<Vec<_>>()).unwrap_or_default();
        // A return has no figure of its own.
        if super::supply::is_return(self.doc, n) || self.goes_back(n) {
            return;
        }
        for t in points {
            if let Some(w) = self.drop_at(inside, walk, n, into, t) {
                self.out.at.entry(t).and_modify(|o| o.worst(&w)).or_insert(w);
            }
        }
    }

    fn goes_back(&mut self, n: NetKey) -> bool {
        let wires = self.doc.connectivity().net(n).map(|net| net.wires.iter().copied().collect::<Vec<_>>()).unwrap_or_default();
        wires.into_iter().any(|w| self.known.of(self.doc, w).1 == Own::Back)
    }

    /// The drop to point `t` of net `n`, entered at `into`: the worst of the ways in.
    fn drop_at(&mut self, inside: &mut Inside, walk: &Walk, n: NetKey, into: &Entries, t: ConnectionPointId) -> Option<Way> {
        let mut largest: Vec<(&ConnectionPointId, &Way)> = into.iter().collect();
        if largest.len() > MOST_ENTRIES {
            largest.sort_by(|a, b| b.1.sum.percent.total_cmp(&a.1.sum.percent));
        }
        let mut worst: Option<Way> = None;
        for (x, way) in largest.iter().take(MOST_ENTRIES) {
            if !inside.ways.contains_key(*x) {
                let joins = inside.joins.entry(n).or_insert_with(|| self.joins(n, walk.at.get(&n).map(Vec::as_slice).unwrap_or_default()));
                let from = self.search(joins, **x);
                inside.ways.insert(**x, from);
            }
            let by = inside.ways.get(*x)?.get(&Node::Point(t));
            // Joined in a way the wires do not show.
            let w = by.map_or_else(|| (*way).clone().not_known(), |by| (*way).clone().on(by));
            match &mut worst {
                Some(o) => o.worst(&w),
                None => worst = Some(w),
            }
        }
        worst.map(|w| if into.len() > MOST_ENTRIES { w.not_known() } else { w })
    }

    /// What joins the points of net `n`: its wires, and what joins them with none.
    fn joins(&mut self, n: NetKey, at: &[(ConnectionPointId, To)]) -> Joins {
        let mut out = Joins::new();
        let Some(net) = self.doc.connectivity().net(n) else { return out };
        let wires = net.wires.iter().filter_map(|w| self.doc.wires().get(w).map(|x| (Node::Point(x.ends[0]), Node::Point(x.ends[1]), Some(*w))));
        let mut all: Vec<_> = wires.collect();
        all.extend(self.directions.without_wire(net, at).into_iter().map(|(a, b)| (a, b, None)));
        for (a, b, w) in all {
            out.entry(a).or_default().push((b, w));
            out.entry(b).or_default().push((a, w));
        }
        out
    }

    /// The least drop from point `from` to every place `joins` lead to, those with a figure for all of it first.
    fn search(&mut self, joins: &Joins, from: ConnectionPointId) -> BTreeMap<Node, Way> {
        let mut out: BTreeMap<Node, Way> = BTreeMap::new();
        let mut left = BinaryHeap::from([Next(Way::default(), Node::Point(from))]);
        while let Some(Next(way, at)) = left.pop() {
            if out.contains_key(&at) {
                continue;
            }
            for (to, w) in joins.get(&at).into_iter().flatten().filter(|(to, _)| !out.contains_key(to)) {
                self.out.steps += 1;
                let on = w.map_or_else(|| way.clone(), |w| self.known.over(self.doc, &way, w, [at, *to]));
                left.push(Next(on, *to));
            }
            out.insert(at, way);
        }
        out
    }

    /// The drop to output `t` of a device current passes through: what it is at the supply side of its pole, of all the
    /// points `supply` when that is not told apart.
    fn fed_at(&mut self, supply: &[ConnectionPointId], t: ConnectionPointId) -> Way {
        let doc = self.doc;
        let label =
            |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|x| x.label.as_ref()).map(ToString::to_string).unwrap_or_default();
        let wired = |t: &ConnectionPointId| doc.connectivity().net_of(&On::ConnectionPoint(*t)).is_some();
        let other = pair(&label(t));
        let own = supply.iter().copied().find(|x| other.as_ref() == Some(&label(*x)));
        let supply = own.map_or_else(|| supply.to_vec(), |x| vec![x]);
        let mut worst: Option<Way> = None;
        for x in supply.into_iter().filter(wired) {
            let w = match self.out.at.get(&x) {
                Some(w) => w.clone(),
                None => self.above(x),
            };
            match &mut worst {
                Some(o) => o.worst(&w),
                None => worst = Some(w),
            }
        }
        worst.unwrap_or_default()
    }

    /// The drop above supply point `t`, which no source feeds: back to where the drawing ends.
    fn above(&mut self, t: ConnectionPointId) -> Way {
        if let Some(w) = self.above.get(&t) {
            return w.clone();
        }
        let conn = self.doc.connectivity();
        let mut joins = Joins::new();
        let mut nets: BTreeSet<NetKey> = conn.net_of(&On::ConnectionPoint(t)).into_iter().collect();
        let mut left: Vec<NetKey> = nets.iter().copied().collect();
        let mut ends: Vec<ConnectionPointId> = Vec::new();
        let mut whole = true;
        // Where something drawn leads no supply comes in: what feeds that is further up, and not known.
        let mut led_to = false;
        while let Some(n) = left.pop() {
            for (a, to) in self.joins(n, &[]) {
                joins.entry(a).or_default().extend(to);
            }
            for x in conn.net(n).into_iter().flat_map(|net| net.connection_points.iter().copied()).filter(|x| *x != t) {
                led_to |= self.tree.leads_to(self.doc, x);
                let cross = super::incoming::crossed_from(self.doc, x);
                let on = |x: ConnectionPointId| {
                    let wires = joins.get(&Node::Point(x)).into_iter().flatten().filter(|(_, w)| w.is_some());
                    if x == t { 0 } else { wires.count() }
                };
                if super::incoming::is_end(self.doc, n, x, &cross, &on) {
                    ends.push(x);
                }
                for y in cross {
                    let wired = |m: &NetKey| conn.net(*m).is_some_and(|net| !net.wires.is_empty());
                    let Some(m) = conn.net_of(&On::ConnectionPoint(y)).filter(wired) else { continue };
                    if !nets.contains(&m) {
                        if nets.len() >= MOST_ABOVE {
                            whole = false;
                            continue;
                        }
                        nets.insert(m);
                        left.push(m);
                    }
                    joins.entry(Node::Point(x)).or_default().push((Node::Point(y), None));
                }
            }
        }
        let from = self.search(&joins, t);
        let ways: Vec<&Way> = ends.iter().filter_map(|x| from.get(&Node::Point(*x))).collect();
        let same = ways.windows(2).all(|w| matches!(w, [a, b] if a.cables.keys().eq(b.cables.keys())));
        let least = ways.iter().min_by(|a, b| a.sum.percent.total_cmp(&b.sum.percent));
        let mut way = match least {
            // By the same cables: the worst of them.
            Some(first) if same => ways.iter().fold((*first).clone(), |mut a, b| {
                a.worst(b);
                a
            }),
            Some(least) => (*least).clone().not_known(),
            // Where the supply comes in is not drawn: by an arrow, somewhere along these wires.
            None => {
                let mut w = Way::default();
                w.sum.missing.way = joins.values().flatten().any(|(_, w)| w.is_some());
                w
            }
        };
        way.sum.missing.way |= !whole || led_to;
        // It was followed back from `t`: the current comes the other way.
        let way = way.turned();
        self.above.insert(t, way.clone());
        way
    }
}
