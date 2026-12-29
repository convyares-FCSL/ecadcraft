//! Load current: where a subject's load comes from ([`LoadSource`]).
//!
//! [`TypedLoads`] reads a subject's own `current_drawn` property; [`PowerLoads`] reads the current drawn
//! through its net from the load tree ([`NetLoads`]). [`Loads`] composes them so that a typed load
//! wins.
//!
//! # Semantics
//! The current through a net is, for each source whose walk crossed it, the current drawn of the
//! loads and branches past that net: those some way from the source's output leads to through it
//! ([`super::ways`]), whichever contacts are closed, with that source's diversity groups applied to just those
//! loads. Of a breaker of several poles, a net carries what is fed through its own poles. A net crossed by walks from two sources takes the larger. A net whose loads give no current
//! has none. A load that is reached past two sources side by side counts once in what feeds both.
//!
//! A wire carries what of its net's loads is past it, by the drawn wires ([`super::wire_loads`]); where its direction cannot
//! be known, all its net does, and that is said ([`Load::all_of`]). One beside another, by contacts in parallel, can carry a
//! part of what that carries: the most it can be is told apart ([`NetLoads::beside`]). A cable carries what its most loaded core does.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use super::paths::Paths;
use ecad_model::{DeviceId, Document, LocationId, NetKey, WireId};

use super::at_once::{self, AtOnce, Fed};
use super::budget::{self, CurrentFrom, Drawn, Options};
use super::gathered::Gathered;
use super::links::Links;
use super::load_tree::{self, LoadTree, SourceKey, SourceType};
use super::returns::{Returns, Touched};
use super::supply::{self, Given};
use super::ways::{Reached, Ways};
use super::wire_loads::{Carried, Directions, PastWires};
use crate::circuits::RatedSubject;

/// Where a load came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoadFrom {
    Typed,
    Power,
}

/// The most that can flow in a wire while contacts join two places of the net that feeds it.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Beside {
    pub amps: f64,
    /// Whether the current of every load in it is known; else it can be more.
    pub whole: bool,
}

/// A design current (Ib).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub amps: f64,
    pub from: LoadFrom,
    /// Whether it is all of it: a typed one is; Power's leaves out the loads whose current is not known.
    pub whole: bool,
    /// All the current of this net, as which way the wire is fed is not known: never less than its own.
    pub all_of: Option<NetKey>,
}

/// A source of design currents.
pub trait LoadSource {
    /// The design current of a rated subject, if known.
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load>;
}

/// The subject's own `current_drawn` property (A).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TypedLoads;

impl LoadSource for TypedLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        s.circuit(doc)?.load().map(|amps| Load { amps, from: LoadFrom::Typed, whole: true, all_of: None })
    }
}

impl Beside {
    fn or(self, other: Beside) -> Beside {
        Beside { amps: self.amps.max(other.amps), whole: self.whole && other.whole }
    }
}

/// What a net, or a wire of it, carries to the loads past it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Past {
    /// The current drawn (A).
    pub(super) amps: f64,
    /// That and the largest single start past it, or every start when all start at once.
    pub(super) inrush: f64,
    /// Of it, the current of the loads between two lines, by the two.
    pub(super) across: BTreeMap<[String; 2], f64>,
    /// A load past it has no known current, or is left out: the current here is not all of it.
    pub(super) partial: bool,
    /// Each different supply the loads past it are connected to (none: the potentials of one do not say).
    pub(super) supplies: Vec<Option<Given>>,
}

impl Past {
    /// The same net by the walk of another source, or by another of its wires: the larger current, and what either says of
    /// the loads.
    fn or(self, other: Past) -> Past {
        let (mut most, least) = if other.amps > self.amps { (other, self) } else { (self, other) };
        most.partial |= least.partial;
        least.supplies.into_iter().for_each(|g| add(&mut most.supplies, g));
        most
    }
}

/// What the load tree says of each net: the current drawn through it, whether that is all of it, and the supply its
/// loads are connected to; and what each device draws.
///
/// It is as large as the project, so it cannot be cloned: a change is followed in place.
#[derive(Debug, Default, PartialEq)]
pub struct NetLoads {
    past: BTreeMap<NetKey, Past>,
    /// Of each net of several wires, what each wire of it carries. A wire that is not there may carry all the net does.
    wires: BTreeMap<NetKey, BTreeMap<WireId, Past>>,
    /// The sources that feed each wire where the ways of several meet ([`super::at_once`]).
    at_once: AtOnce,
    /// The most each wire beside another can carry, when that is more than its own loads.
    beside: BTreeMap<WireId, Beside>,
    /// Of each panel wire that runs from one device to another with the other lines of its supply, those wires, itself among
    /// them: where single-phase loads are past them, what comes back in the neutral is told from all of them.
    together: BTreeMap<WireId, Arc<[WireId]>>,
    /// The sources that give a current and feed a load whose own is not known: Power says that of them.
    partial_sources: BTreeSet<SourceKey>,
    /// What each device that draws a current draws; the larger under two sources.
    drawn: BTreeMap<DeviceId, (f64, CurrentFrom)>,
    /// What each wire on the way back to a supply is the return of ([`super::returns`]).
    returns: Returns,
    /// The temperature inside each enclosure by Heat, by its location ([`crate::panel::heat::inside_by_location`]).
    inside: BTreeMap<LocationId, f64>,
}

/// The supply device `d`, a load or a power supply or transformer that is fed, is connected to: what the potentials its sides
/// reach give together, wherever they run. A load's sides are its points ([`crate::checks::miswired::sides_of_load`]), a
/// supply's its input points; any other device's are the nets it was reached on, by every source, and its returns. `None` for
/// a device nothing feeds.
fn connected(doc: &Paths<'_>, tree: &LoadTree, links: &Links, d: DeviceId) -> Option<Option<Given>> {
    let own = links.feeding(d).filter_map(|k| Some(&tree.sources.get(k)?.1));
    let above = links.incoming_feeding(d).filter_map(|e| tree.incoming.get(&e));
    let (mut on, mut fed): (BTreeSet<NetKey>, bool) = (BTreeSet::new(), false);
    for walk in own.chain(above) {
        let under = walk.branch_nets.range(SourceKey { device: d, output: None }..).take_while(|(k, _)| k.device == d);
        let supplies = under.filter(|(k, _)| tree.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through())).map(|(_, on)| on);
        for nets in walk.loads.get(&d).into_iter().chain(supplies) {
            on.extend(nets);
            fed = true;
        }
    }
    if !fed {
        return None;
    }
    let conn = doc.connectivity();
    let net_of = |t| conn.net_of(&ecad_model::Node::ConnectionPoint(t));
    // A power supply's outputs say nothing of its input.
    let inputs = || doc.connection_points_of(d).filter(|(_, p)| p.role != Some(ecad_model::PointRole::Output) && !p.protective_earth);
    let supplies = matches!(doc.devices().get(&d).map(|x| &x.device_type), Some(ecad_model::DeviceType::PowerSupply(_)));
    let sides = if supplies { inputs().map(|(t, _)| t).collect() } else { crate::checks::miswired::sides_of_load(doc, d) };
    if sides.is_empty() {
        on.extend(inputs().filter_map(|(t, _)| net_of(t)).filter(|n| supply::is_return(doc, *n)));
    } else {
        on = sides.into_iter().filter_map(net_of).collect();
    }
    Some(supply::of_load(doc, on))
}

/// The current in the most loaded line of a source.
pub(super) struct MostLoaded {
    pub(super) current_drawn: f64,
    /// The largest inrush of its lines, which may be another line's.
    pub(super) inrush: f64,
    /// The line, when another carries less and it can be told.
    pub(super) line: Option<String>,
}

/// What sources give through some of their nets.
type Known = BTreeMap<SourceKey, BTreeMap<BTreeSet<NetKey>, Past>>;

/// The walks of the load tree, read net by net. The sums it reads are those worked out so far: a source's own, and
/// those of the sources under it.
pub(super) struct Flows<'a> {
    pub(super) doc: &'a Paths<'a>,
    pub(super) tree: &'a LoadTree,
    pub(super) opts: Options,
    /// What each load is connected to; none when only currents are asked for.
    of: Option<&'a BTreeMap<DeviceId, Option<Given>>>,
    /// The ways of each walk read so far, and what is past each of its nets.
    read: BTreeMap<&'a SourceKey, (Ways<'a>, BTreeMap<NetKey, Reached<'a>>)>,
    /// What each source gives through some of its nets, worked out once.
    known: BTreeMap<(&'a SourceKey, BTreeSet<NetKey>), Past>,
    /// What was known already of sources that give what they did.
    kept: Option<&'a Known>,
    /// While one of `known` is worked out: what it reads of the sources under it that is not known yet.
    wanted: Option<Vec<(&'a SourceKey, BTreeSet<NetKey>)>>,
    /// See [`above_a_shared_load`].
    side_by_side: &'a BTreeSet<SourceKey>,
    /// Loads and sources put into a sum, or moved from one to another.
    pub(super) steps: usize,
}

/// The sources that current passes through with a load past them, or a power supply or transformer, that more than one source
/// feeds: a source above can reach it twice.
pub(super) fn above_a_shared_load(tree: &LoadTree) -> BTreeSet<SourceKey> {
    let passes = |k: &SourceKey| tree.sources.get(k).is_some_and(|(ty, _)| ty.passes_through());
    let mut feeds: BTreeMap<DeviceId, usize> = BTreeMap::new();
    let mut parents: BTreeMap<&SourceKey, Vec<&SourceKey>> = BTreeMap::new();
    // The incoming supply is one source, however many walks it has.
    let above = || tree.incoming.values();
    let mut fed_above: BTreeSet<&SourceKey> = above().flat_map(|w| &w.branches).collect();
    above().flat_map(|w| w.loads.keys()).collect::<BTreeSet<_>>().into_iter().for_each(|d| *feeds.entry(*d).or_default() += 1);
    fed_above.iter().filter(|k| !passes(k)).for_each(|k| *feeds.entry(k.device).or_default() += 1);
    fed_above.retain(|k| passes(k));
    for (key, (_, walk)) in tree.every_source() {
        walk.loads.keys().for_each(|d| *feeds.entry(*d).or_default() += 1);
        for k in &walk.branches {
            if passes(k) {
                parents.entry(k).or_default().push(key);
            } else {
                *feeds.entry(k.device).or_default() += 1;
            }
        }
    }
    let mut loads: BTreeSet<DeviceId> = feeds.into_iter().filter(|(_, n)| *n > 1).map(|(d, _)| d).collect();
    // All that is past a breaker of two sources is of both too.
    let mut left: Vec<&SourceKey> = parents.iter().filter(|(k, of)| of.len() + usize::from(fed_above.contains(*k)) > 1).map(|(k, _)| *k).collect();
    let mut seen: BTreeSet<&SourceKey> = BTreeSet::new();
    while let Some(k) = left.pop() {
        let Some((_, walk)) = tree.sources.get(k).filter(|_| seen.insert(k)) else { continue };
        loads.extend(walk.loads.keys());
        loads.extend(walk.branches.iter().filter(|b| !passes(b)).map(|b| b.device));
        left.extend(walk.branches.iter().filter(|b| passes(b)));
    }
    let mut above: BTreeSet<&SourceKey> = BTreeSet::new();
    let holds = |w: &load_tree::Walk| w.loads.keys().any(|d| loads.contains(d)) || w.branches.iter().any(|k| !passes(k) && loads.contains(&k.device));
    let mut left: Vec<&SourceKey> = tree.sources.iter().filter(|(k, (_, w))| passes(k) && holds(w)).map(|(k, _)| k).collect();
    while let Some(k) = left.pop() {
        if above.insert(k) {
            left.extend(parents.get(k).into_iter().flatten().filter(|p| passes(p)));
        }
    }
    above.into_iter().cloned().collect()
}

/// [`above_a_shared_load`], asked of one source after another.
pub(super) struct Shared<'a> {
    tree: &'a LoadTree,
    links: &'a Links,
    above: BTreeMap<&'a SourceKey, bool>,
    past_two: BTreeMap<&'a SourceKey, bool>,
}

impl<'a> Shared<'a> {
    pub(super) fn new(tree: &'a LoadTree, links: &'a Links) -> Self {
        Shared { tree, links, above: BTreeMap::new(), past_two: BTreeMap::new() }
    }

    fn passes(&self, k: &SourceKey) -> bool {
        self.tree.sources.get(k).is_some_and(|(ty, _)| ty.passes_through())
    }

    /// Whether current passes through source `key`, with a load past it that more than one source feeds.
    pub(super) fn is_above(&mut self, key: &SourceKey) -> bool {
        let Some((key, _)) = self.tree.sources.get_key_value(key).filter(|_| self.passes(key)) else { return false };
        let (mut left, mut seen, mut found) = (vec![key], BTreeSet::new(), false);
        while let Some(k) = left.pop().filter(|_| !found) {
            match self.above.get(k) {
                Some(known) => found = *known,
                None if seen.insert(k) => {
                    let Some((_, walk)) = self.tree.sources.get(k) else { continue };
                    let supplies = walk.branches.iter().filter(|b| !self.passes(b)).map(|b| b.device);
                    found = walk.loads.keys().copied().chain(supplies).collect::<Vec<_>>().into_iter().any(|d| self.is_shared(d));
                    left.extend(walk.branches.iter().filter(|b| self.passes(b)));
                }
                None => {}
            }
        }
        if found {
            self.above.insert(key, true);
        } else {
            self.above.extend(seen.into_iter().map(|k| (k, false)));
        }
        found
    }

    /// Whether more than one source feeds device `d`, or one that has two sources above it.
    fn is_shared(&mut self, d: DeviceId) -> bool {
        let of = |walk: &load_tree::Walk| {
            let under = walk.branches.range(SourceKey { device: d, output: None }..).take_while(|k| k.device == d);
            usize::from(walk.loads.contains_key(&d)) + under.filter(|k| !self.passes(k)).count()
        };
        let own: usize = self.links.feeding(d).filter_map(|k| self.tree.sources.get(k)).map(|(_, walk)| of(walk)).sum();
        // The incoming supply is one source, however many walks it has.
        let above: Vec<&load_tree::Walk> = self.links.incoming_feeding(d).filter_map(|e| self.tree.incoming.get(&e)).collect();
        let as_load = above.iter().any(|w| w.loads.contains_key(&d));
        let keys: BTreeSet<&SourceKey> = above.iter().flat_map(|w| &w.branches).filter(|k| k.device == d && !self.passes(k)).collect();
        if own + usize::from(as_load) + keys.len() > 1 {
            return true;
        }
        let feeding: Vec<&SourceKey> = self.links.feeding(d).filter(|k| self.tree.sources.get(*k).is_some_and(|(_, w)| of(w) > 0)).collect();
        feeding.into_iter().any(|k| self.is_past_two(k))
    }

    /// Whether two sources are above source `key`, which current passes through, or above one of those above it.
    fn is_past_two(&mut self, key: &'a SourceKey) -> bool {
        let (mut left, mut seen, mut found) = (vec![key], BTreeSet::new(), false);
        while let Some(k) = left.pop().filter(|_| !found) {
            if !self.passes(k) {
                continue;
            }
            match self.past_two.get(k) {
                Some(known) => found = *known,
                None if seen.insert(k) => {
                    found = self.links.parents(k).count() + usize::from(self.links.incoming_feeds(k)) > 1;
                    left.extend(self.links.parents(k));
                }
                None => {}
            }
        }
        if found {
            self.past_two.insert(key, true);
        } else {
            self.past_two.extend(seen.into_iter().map(|k| (k, false)));
        }
        found
    }
}

/// What the loads and the sources a walk reached draw, each in the order of the walk's own maps.
#[derive(Clone, Copy)]
pub(super) struct Feeds<'b> {
    loads: &'b [budget::LoadCurrent],
    branches: &'b [budget::BranchDraw],
    /// The source feeds itself past others.
    pub(super) looped: bool,
}

impl<'b> Feeds<'b> {
    pub(super) fn of(budget: &'b budget::Budget, key: &SourceKey) -> Option<Self> {
        budget.sources.get(key).map(|s| Feeds { loads: &s.loads, branches: &s.branches, looped: budget.in_a_loop(key) })
    }

    pub(super) fn load(self, d: DeviceId) -> Option<&'b budget::LoadCurrent> {
        self.loads.binary_search_by(|l| l.device.cmp(&d)).ok().and_then(|i| self.loads.get(i))
    }

    pub(super) fn branch(self, k: &SourceKey) -> Option<&'b budget::BranchDraw> {
        self.branches.binary_search_by(|d| d.key.cmp(k)).ok().and_then(|i| self.branches.get(i))
    }
}

impl<'a> Flows<'a> {
    /// The currents alone, what the loads are connected to left out.
    pub(super) fn new(doc: &'a Paths<'a>, tree: &'a LoadTree, opts: Options, side_by_side: &'a BTreeSet<SourceKey>) -> Self {
        Flows { doc, tree, opts, of: None, read: BTreeMap::new(), known: BTreeMap::new(), kept: None, wanted: None, side_by_side, steps: 0 }
    }

    /// Read source `key`'s walk net by net, once.
    fn read(&mut self, key: &'a SourceKey) -> Option<&(Ways<'a>, BTreeMap<NetKey, Reached<'a>>)> {
        if !self.read.contains_key(key) {
            let (_, walk) = self.tree.sources.get(key)?;
            let ways = Ways::of(walk);
            let nets = ways.nets();
            self.read.insert(key, (ways, nets));
        }
        self.read.get(key)
    }

    /// The most loaded line of source `key`: each of its poles or lines with the loads fed through
    /// it, as [`NetLoads`] gives them to the pole's net.
    pub(super) fn most_loaded(&mut self, budget: &budget::Budget, key: &'a SourceKey) -> Option<MostLoaded> {
        let (ty, walk) = self.tree.sources.get(key)?;
        let lines: Vec<(Option<NetKey>, Past)> =
            load_tree::lines(self.doc, key, *ty, walk).into_iter().map(|(n, nets)| (n, self.past(budget, key, nets))).collect();
        let inrush = lines.iter().map(|(_, p)| p.inrush).fold(0.0, f64::max);
        // The first of equals, so the lines' order decides.
        let (net, most) = lines.iter().reduce(|a, b| if b.1.amps > a.1.amps { b } else { a })?;
        let differ = lines.iter().any(|(_, p)| most.amps - p.amps > 1e-9);
        let line = net.filter(|_| differ).and_then(|n| supply::line_of(self.doc, n));
        Some(MostLoaded { current_drawn: most.amps, inrush, line })
    }

    /// All that source `key` feeds, whatever line it is on.
    pub(super) fn together(&mut self, budget: &budget::Budget, key: &'a SourceKey) -> Option<MostLoaded> {
        let (_, walk) = self.tree.sources.get(key)?;
        let all = Reached::all(walk);
        let past = self.sum(budget, key, &all);
        Some(MostLoaded { current_drawn: past.amps, inrush: past.inrush, line: None })
    }

    /// What source `key` gives through `nets` of its walk, each load once however many of them lead to it. A source
    /// under it that current passes through (a breaker) gives what its own poles on those nets do.
    ///
    /// What is under it is worked out first, from a list of what is left to do, so breakers in series can be any number. No
    /// source is under itself here: [`budget::Budget::loops`] has no draw.
    pub(super) fn past(&mut self, budget: &budget::Budget, key: &'a SourceKey, nets: BTreeSet<NetKey>) -> Past {
        let asked = (key, nets);
        if let Some(p) = self.known.get(&asked) {
            return p.clone();
        }
        if let Some(p) = self.kept.and_then(|kept| kept.get(key)?.get(&asked.1)) {
            return p.clone();
        }
        if let Some(wanted) = &mut self.wanted {
            wanted.push(asked);
            return Past::default();
        }
        let mut left = vec![asked.clone()];
        while let Some(next) = left.pop() {
            if self.known.contains_key(&next) {
                continue;
            }
            self.wanted = Some(Vec::new());
            let all = self.reached(next.0, &next.1);
            let out = self.sum(budget, next.0, &all);
            let wanted = self.wanted.take().unwrap_or_default();
            if wanted.is_empty() {
                self.known.insert(next, out);
            } else {
                // Added up again once it has all it reads.
                left.push(next);
                left.extend(wanted);
            }
        }
        self.known.get(&asked).cloned().unwrap_or_default()
    }

    /// What is past any of `nets` of source `key`'s walk.
    pub(super) fn reached(&mut self, key: &'a SourceKey, nets: &BTreeSet<NetKey>) -> Reached<'a> {
        let mut all = Reached::default();
        if let Some((_, per)) = self.read(key) {
            nets.iter().filter_map(|n| per.get(n)).for_each(|r| all.add(r));
        }
        all
    }

    /// What load, power supply or transformer `d` is connected to.
    pub(super) fn connected_to(&self, d: DeviceId) -> Option<Given> {
        self.of.and_then(|of| of.get(&d)).cloned().flatten()
    }

    /// Whether something past source `k`, that current passes through, is fed by another source too.
    pub(super) fn has_a_shared_load(&self, k: &SourceKey) -> bool {
        self.side_by_side.contains(k)
    }

    /// What source `key` gives to the loads and the sources under it of `reached`, each load once.
    fn sum(&mut self, budget: &budget::Budget, key: &SourceKey, reached: &Reached<'a>) -> Past {
        Feeds::of(budget, key).map_or_else(Past::default, |sums| self.sum_of(budget, sums, reached))
    }

    /// What `sums` gives to `reached`.
    fn sum_of(&mut self, budget: &budget::Budget, sums: Feeds<'_>, reached: &Reached<'a>) -> Past {
        let mut all = Gathered::default();
        all.add(self, budget, sums, reached);
        all.past(self, sums.looped)
    }

    /// What each wire of a net carries, by the walk whose loads and sources `sums` has.
    fn by_wire(&mut self, budget: &budget::Budget, sums: Feeds<'_>, carried: &Carried<'a>) -> BTreeMap<WireId, Past> {
        let past = match &carried.past {
            PastWires::Each(reached) => reached
                .iter()
                .map(|r| {
                    let mut p = self.sum_of(budget, sums, r);
                    p.partial |= r.elsewhere;
                    p
                })
                .collect(),
            PastWires::Nested { leaves, parts } => self.nested(budget, sums, leaves, parts),
        };
        carried.wires.iter().filter_map(|(w, i)| Some((*w, past.get(*i)?.clone()))).collect()
    }

    /// What `sums` gives to each of `parts` of `leaves`, any two of which are apart or one in the other: the sum of one goes
    /// on from those in it.
    fn nested(&mut self, budget: &budget::Budget, sums: Feeds<'_>, leaves: &[Reached<'a>], parts: &[Range<usize>]) -> Vec<Past> {
        /// A part that is being added up: its number, and the first leaf that is not in its sum yet.
        struct Open<'a, 'b> {
            part: usize,
            next: usize,
            sum: Gathered<'a, 'b>,
        }
        let end = |part: usize| parts.get(part).map_or(0, |p| p.end);
        let mut out = vec![Past::default(); parts.len()];
        // Each after those it is in.
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by_key(|i| parts.get(*i).map(|p| (p.start, Reverse(p.end))));
        let mut open: Vec<Open<'a, '_>> = Vec::new();
        for part in order.into_iter().map(Some).chain([None]) {
            let start = part.and_then(|i| parts.get(i)).map_or(usize::MAX, |p| p.start);
            while let Some(mut o) = open.pop() {
                let upto = end(o.part).min(start);
                for leaf in leaves.get(o.next..upto).unwrap_or_default() {
                    o.sum.add(self, budget, sums, leaf);
                }
                o.next = upto;
                if start < end(o.part) {
                    open.push(o);
                    break;
                }
                if let Some(x) = out.get_mut(o.part) {
                    *x = o.sum.past(self, sums.looped);
                    x.partial |= o.sum.elsewhere();
                }
                if let Some(above) = open.last_mut() {
                    above.next = o.next;
                    above.sum = std::mem::take(&mut above.sum).with(o.sum, self, budget);
                }
            }
            open.extend(part.map(|part| Open { part, next: start, sum: Gathered::default() }));
        }
        out
    }
}

pub(super) fn add(to: &mut Vec<Option<Given>>, g: Option<Given>) {
    if !to.contains(&g) {
        to.push(g);
    }
}

/// What device `d` draws, by the budget `b` of `tree`: under the source that gives it most, or on its own when no source is
/// known. `None` for one that draws nothing.
fn drawn_by(doc: &Paths<'_>, links: &Links, b: &budget::Budget, d: DeviceId) -> Option<(f64, CurrentFrom)> {
    let mut out: Option<(f64, &CurrentFrom)> = None;
    for sums in links.feeding(d).filter_map(|key| b.sources.get(key)) {
        let supplies = sums.branches_of(d).filter(|x| b.sources.get(&x.key).is_some_and(|s| !s.ty.passes_through()));
        for (amps, from) in sums.load_of(d).map(|l| (l.amps, &l.from)).into_iter().chain(supplies.map(|x| (x.amps, &x.from))) {
            if out.is_none_or(|(most, _)| amps > most) {
                out = Some((amps, from));
            }
        }
    }
    if let Some((amps, from)) = out {
        return Some((amps, from.clone()));
    }
    (doc.devices().contains_key(&d) && budget::draws(doc, d)).then(|| {
        let feeds = b.sources.get(&SourceKey { device: d, output: None });
        let feeds = feeds.filter(|s| matches!(s.ty, SourceType::PowerSupply | SourceType::Transformer)).map(|s| s.current_drawn);
        budget::current_alone(doc, d, feeds)
    })
}

/// The sums the currents are worked out from, kept with them ([`NetLoads::follow`]).
#[derive(Debug, Default)]
pub(super) struct Sums {
    /// What each source gives, before derating.
    pub(super) budget: budget::Budget,
    known: Known,
    /// What each load, power supply and transformer is connected to.
    of: BTreeMap<DeviceId, Option<Given>>,
    /// See [`above_a_shared_load`].
    pub(super) side_by_side: BTreeSet<SourceKey>,
}

impl Sums {
    /// Whether what each source gives, and what each load is connected to, is the same.
    pub(super) fn same(&self, other: &Sums) -> bool {
        // What was read of a source through some of its nets depends on what was asked.
        let agree = |(k, by): (&SourceKey, &BTreeMap<BTreeSet<NetKey>, Past>)| {
            other.known.get(k).is_none_or(|o| by.iter().all(|(nets, p)| o.get(nets).is_none_or(|q| p == q)))
        };
        self.budget == other.budget && self.of == other.of && self.side_by_side == other.side_by_side && self.known.iter().all(agree)
    }
}

/// What a change reaches of the currents. No source feeds itself past others.
#[derive(Debug, Default)]
pub(super) struct Reach {
    /// The devices that may draw another current, are fed on other nets or are connected to another supply; those made or taken away.
    pub(super) devices: BTreeSet<DeviceId>,
    /// The sources that are one of these or feed one, and all that feeds them.
    pub(super) sources: BTreeSet<SourceKey>,
    /// Every net those sources feed, and those of the incoming supply above them.
    pub(super) nets: BTreeSet<NetKey>,
    /// The wires drawn, taken away or changed.
    pub(super) wires: BTreeSet<WireId>,
    /// The nets with wires that run beside others, or are fed by several sources, by what is traced through a net that changed.
    pub(super) near: BTreeSet<NetKey>,
    /// What it reaches of the way back to the supplies.
    pub(super) back: Touched,
}

/// What an update made another of the currents.
#[derive(Debug, Default)]
pub(super) struct Changed {
    /// The nets of which something else is said, or of a wire on them.
    pub(super) nets: BTreeSet<NetKey>,
    /// The wires that are the return of something else, or that another current comes back by.
    pub(super) back: BTreeSet<WireId>,
    /// The devices that draw another current.
    pub(super) drawn: BTreeSet<DeviceId>,
    /// An enclosure has another temperature inside.
    pub(super) inside: bool,
}

impl Changed {
    pub(super) fn extend(&mut self, other: Changed) {
        self.nets.extend(other.nets);
        self.back.extend(other.back);
        self.drawn.extend(other.drawn);
        self.inside |= other.inside;
    }

    /// What `now` has other than `was`, both gone through: for what is worked out whole.
    pub(super) fn between(doc: &Document, now: &NetLoads, was: &NetLoads) -> Changed {
        Changed { nets: now.changed(doc, was), back: now.returns.changed(&was.returns), drawn: now.redrawn(was), inside: now.inside != was.inside }
    }
}

impl NetLoads {
    /// The currents of `tree` on `doc`, diversity applied.
    pub fn of(doc: &Document, tree: &LoadTree) -> NetLoads {
        NetLoads::counted(doc, tree).0
    }

    /// [`NetLoads::of`], with how many times a load or a source was put into a sum and a point of a net was looked at, for a test to hold against the size of
    /// the project.
    pub fn counted(doc: &Document, tree: &LoadTree) -> (NetLoads, usize) {
        NetLoads::default().work_out(doc, tree, &Links::of(tree), &mut Sums::default(), None)
    }

    /// [`NetLoads::of`], with the sums they are worked out from.
    pub(super) fn with_sums(doc: &Document, tree: &LoadTree, links: &Links) -> (NetLoads, Sums) {
        let mut sums = Sums::default();
        let (loads, _) = NetLoads::default().work_out(doc, tree, links, &mut sums, None);
        (loads, sums)
    }

    /// The currents of `tree` on `doc` after a change that reaches `reach`, these and `sums` being those before it, and what
    /// is another. The temperatures are left as they are.
    pub(super) fn follow(self, doc: &Document, tree: &LoadTree, links: &Links, sums: &mut Sums, reach: &Reach) -> (NetLoads, Changed) {
        let mut changed = Changed::default();
        let (loads, _) = self.work_out(doc, tree, links, sums, Some((reach, &mut changed)));
        (loads, changed)
    }

    /// The currents of `tree`, and `sums`: all of them, or what the reach names, the rest being as it is here; with that, what
    /// is another is told.
    fn work_out(self, doc: &Document, tree: &LoadTree, links: &Links, sums: &mut Sums, reach: Option<(&Reach, &mut Changed)>) -> (NetLoads, usize) {
        let (reach, mut changed) = reach.unzip();
        let doc = &Paths::new(doc);
        let conn = doc.connectivity();
        let opts = Options::of(doc);
        // What there was of all that is taken out here.
        let mut was = NetLoads::default();
        let NetLoads { mut past, mut wires, mut at_once, mut beside, together, mut partial_sources, mut drawn, returns, mut inside } = self;
        if reach.is_none() {
            sums.side_by_side = above_a_shared_load(tree);
        }
        let Sums { budget: b, known, of, side_by_side } = sums;
        let on = |n: &NetKey| reach.is_none_or(|r| r.nets.contains(n));
        match reach {
            None => of.extend(links.fed().filter_map(|d| Some((d, connected(doc, tree, links, d)?)))),
            Some(r) => {
                for d in &r.devices {
                    match connected(doc, tree, links, *d) {
                        Some(to) => drop(of.insert(*d, to)),
                        None => drop(of.remove(d)),
                    }
                }
                for k in &r.sources {
                    known.remove(k);
                }
                for n in &r.nets {
                    was.past.extend(past.remove_entry(n));
                    was.wires.extend(wires.remove_entry(n));
                    for w in conn.net(*n).into_iter().flat_map(|net| &net.wires) {
                        was.beside.extend(beside.remove_entry(w));
                    }
                }
                for w in &r.wires {
                    was.beside.extend(beside.remove_entry(w));
                }
            }
        }
        let mut flows = Flows::new(doc, tree, opts, side_by_side);
        flows.of = Some(of);
        flows.kept = Some(known);
        match reach {
            Some(r) => budget::sum_again(doc, tree, opts, b, &r.sources, &r.devices, &mut flows),
            None => *b = budget::budget_with(doc, tree, opts, &|_| None, &mut flows),
        }
        let b = &*b;
        // Of sources that feed each other some was read before all they feed was added up.
        if !b.loops.is_empty() {
            flows.known.clear();
        }
        let is_partial = |k: &SourceKey| b.sources.get(k).is_some_and(|s| s.partial && s.capacity.is_some());
        match reach {
            None => partial_sources = b.sources.keys().filter(|k| is_partial(k)).cloned().collect(),
            Some(r) => {
                for k in &r.sources {
                    if is_partial(k) {
                        partial_sources.insert(k.clone());
                    } else {
                        partial_sources.remove(k);
                    }
                }
            }
        }
        // The walks on those nets.
        let walk_of = |k| tree.sources.get_key_value(k).map(|(k, (_, walk))| (k, walk));
        let (sources, incoming): (Vec<(&SourceKey, &load_tree::Walk)>, Vec<&load_tree::Walk>) = match reach {
            None => (tree.sources.iter().map(|(k, (_, walk))| (k, walk)).collect(), tree.incoming.values().collect()),
            Some(r) => {
                let keys: BTreeSet<&SourceKey> = r.nets.iter().flat_map(|n| links.on(*n)).collect();
                let entries: BTreeSet<_> = r.nets.iter().flat_map(|n| links.incoming_on(*n)).collect();
                (keys.into_iter().filter_map(walk_of).collect(), entries.iter().filter_map(|e| tree.incoming.get(e)).collect())
            }
        };
        for (key, _) in &sources {
            let nets: Vec<(NetKey, bool)> =
                flows.read(key).map(|(_, per)| per.iter().filter(|(n, _)| on(n)).map(|(n, r)| (*n, r.elsewhere)).collect()).unwrap_or_default();
            for (n, elsewhere) in nets {
                let mut p = flows.past(b, key, BTreeSet::from([n]));
                p.partial |= elsewhere;
                let p = match past.remove(&n) {
                    Some(q) => q.or(p),
                    None => p,
                };
                past.insert(n, p);
            }
        }
        // Above the first protective devices the same, by the walks of the incoming supply.
        let above: Vec<_> = incoming
            .into_iter()
            .map(|walk| {
                let ways = Ways::of(walk);
                let branches: Vec<_> = walk.branches.iter().filter_map(|k| Some(budget::draw_of(doc, walk, k, b.sources.get(k)?))).collect();
                (walk, ways, budget::loads_on(doc, walk, &|_| None), branches)
            })
            .collect();
        for (_, ways, loads, branches) in &above {
            let sums = Feeds { loads, branches, looped: false };
            for (n, r) in ways.nets().into_iter().filter(|(n, _)| on(n)) {
                let mut p = flows.sum_of(b, sums, &r);
                p.partial |= r.elsewhere;
                let p = match past.remove(&n) {
                    Some(q) => q.or(p),
                    None => p,
                };
                past.insert(n, p);
            }
        }
        // One wire carries all its net does.
        let several = |n: &NetKey| doc.connectivity().net(*n).is_some_and(|net| net.wires.len() > 1);
        let mut directions = Directions::new(doc, tree, links);
        for (key, walk) in &sources {
            for n in walk.nets.iter().filter(|n| on(n)) {
                if several(n) && past.contains_key(n) && !wires.contains_key(n) {
                    let carried = flows.read(key).and_then(|(ways, _)| directions.carried(ways, walk, *n));
                    let mut by = carried.and_then(|c| Some(flows.by_wire(b, Feeds::of(b, key)?, &c)));
                    // Which of its wires the rest comes by is not known.
                    if walk.elsewhere.contains(n) {
                        by.iter_mut().flat_map(|by| by.values_mut()).for_each(|p| p.partial = true);
                    }
                    wires.insert(*n, by.unwrap_or_default());
                }
            }
        }
        for (walk, ways, loads, branches) in &above {
            for n in walk.nets.iter().filter(|n| on(n) && several(n)) {
                if !wires.contains_key(n) {
                    let mut by = directions.carried(ways, walk, *n).map(|c| flows.by_wire(b, Feeds { loads, branches, looped: false }, &c));
                    if walk.elsewhere.contains(n) {
                        by.iter_mut().flat_map(|by| by.values_mut()).for_each(|p| p.partial = true);
                    }
                    wires.insert(*n, by.unwrap_or_default());
                }
            }
        }
        // Every other device draws what it did.
        let again: BTreeSet<DeviceId> = match reach {
            None => doc.every_device().map(|(d, _)| d).chain(links.fed()).collect(),
            Some(r) => r.devices.iter().copied().chain(r.sources.iter().map(|k| k.device)).collect(),
        };
        for d in again {
            let now = drawn_by(doc, links, b, d);
            if let Some(changed) = changed.as_deref_mut().filter(|_| drawn.get(&d) != now.as_ref()) {
                changed.drawn.insert(d);
            }
            match now {
                Some(draws) => drop(drawn.insert(d, draws)),
                None => drop(drawn.remove(&d)),
            }
        }
        let draws = |d: DeviceId| drawn.get(&d).map_or(0.0, |(amps, _)| *amps);
        let (returns, touched) = match reach {
            None => {
                inside = crate::panel::heat::inside_by_location(doc, b);
                at_once = at_once::of(doc, tree, links, &mut directions, None);
                (Returns::of(doc, tree, links, &draws), None)
            }
            Some(r) => {
                let nets: BTreeSet<NetKey> = r.nets.union(&r.near).copied().collect();
                let mut touched = r.wires.clone();
                touched.extend(nets.iter().filter_map(|n| conn.net(*n)).flat_map(|net| &net.wires));
                for w in &touched {
                    was.at_once.extend(at_once.remove_entry(w));
                }
                at_once.extend(at_once::of(doc, tree, links, &mut directions, Some(&nets)));
                let (returns, back) = returns.follow(doc, tree, links, &draws, &r.back);
                if let Some(changed) = changed.as_deref_mut() {
                    changed.back = back;
                }
                (returns, Some(touched))
            }
        };
        let mut out = NetLoads { past, wires, at_once, beside, together, partial_sources, drawn, returns, inside };
        was.together = out.run_together(doc, touched.clone());
        let on_one = |w: &WireId| reach.is_none() || doc.connectivity().net_of_conductor(*w).is_some_and(|n| on(&n));
        for (key, walk) in &sources {
            for (wires, reached) in flows.read(key).map(|(ways, _)| directions.beside(ways, walk)).unwrap_or_default() {
                let p = flows.sum(b, key, &reached);
                out.can_carry(doc, wires.into_iter().filter(on_one), &p);
            }
        }
        for (walk, ways, loads, branches) in &above {
            for (wires, reached) in directions.beside(ways, walk) {
                let p = flows.sum_of(b, Feeds { loads, branches, looped: false }, &reached);
                out.can_carry(doc, wires.into_iter().filter(on_one), &p);
            }
        }
        if let (Some(changed), Some(r), Some(touched)) = (changed, reach, touched) {
            changed.nets = out.other_nets(doc, &was, &r.nets, touched);
        }
        let steps = flows.steps + doc.looked_at();
        let new: Vec<_> = std::mem::take(&mut flows.known).into_iter().map(|((k, nets), p)| (k.clone(), nets, p)).collect();
        for (k, nets, p) in new {
            known.entry(k).or_default().insert(nets, p);
        }
        (out, steps)
    }

    /// Find the panel wires that run together, one for each line of an AC supply of three lines or two, from one device to another
    /// ([`NetLoads::together`]), again: all of them, or those that run beside one of `touched`. Only those of which all is known, with a single-phase load past one of them.
    /// Those taken out for it.
    fn run_together(&mut self, doc: &Paths<'_>, touched: Option<BTreeSet<WireId>>) -> BTreeMap<WireId, Arc<[WireId]>> {
        let mut was = BTreeMap::new();
        let device = |t| doc.connection_points().get(&t).and_then(|x| x.device());
        let between = |x: &ecad_model::Wire| if let [Some(a), Some(b)] = x.ends.map(device) { Some([a.min(b), a.max(b)]) } else { None };
        let mut runs: BTreeMap<[DeviceId; 2], Vec<WireId>> = BTreeMap::new();
        if let Some(mut touched) = touched {
            for w in touched.clone() {
                for x in self.together.get(&w).cloned().iter().flat_map(|run| run.iter()) {
                    was.extend(self.together.remove_entry(x));
                    touched.insert(*x);
                }
            }
            for pair in touched.iter().filter_map(|w| between(doc.wires().get(w)?)) {
                // By the device with fewer points on it.
                let points = |d: DeviceId| doc.connection_points_of(d).map(|(t, _)| t);
                let [a, b] = pair;
                let from = if points(b).count() < points(a).count() { b } else { a };
                runs.entry(pair).or_insert_with(|| {
                    let wires: BTreeSet<WireId> = points(from).flat_map(|t| doc.ends_at(t)).map(|(w, _)| w).collect();
                    let beside = |w: &WireId| doc.wires().get(w).and_then(between) == Some(pair) && super::circuit::is_panel_wire(doc, *w);
                    wires.into_iter().filter(beside).collect()
                });
            }
        } else {
            self.together.clear();
            for (w, x) in doc.every_wire() {
                if let Some(pair) = between(x).filter(|_| super::circuit::is_panel_wire(doc, w)) {
                    runs.entry(pair).or_default().push(w);
                }
            }
        }
        let mut out = BTreeMap::new();
        for run in runs.into_values().filter(|run| run.len() > 1) {
            let on = run.iter().filter_map(|w| Some((*w, doc.connectivity().net_of_conductor(*w)?)));
            let on: Vec<(WireId, NetKey, &Past, bool)> =
                on.filter_map(|(w, n)| self.wire_past(n, w).map(|(p, all_of)| (w, n, p, all_of || p.partial))).collect();
            let single = |p: &Past| p.supplies.iter().flatten().any(|g| g.system == "ac1");
            if on.len() < 2 || on.iter().any(|(.., not_known)| *not_known) || !on.iter().any(|(_, _, p, _)| single(p)) {
                continue;
            }
            use ecad_model::connectivity::supply::Supply;
            let nets: Vec<NetKey> = on.iter().map(|(_, n, ..)| *n).collect();
            let lines = match supply::one_supply_of(doc, &nets) {
                Some(Supply::Ac3 { .. }) => 3,
                Some(Supply::Ac1 { line_to_line: Some(_), .. }) => 2,
                Some(Supply::Ac1 { .. } | Supply::Dc { .. }) | None => continue,
            };
            // Two of one line, and which of them goes with which is not known.
            let names: Option<BTreeSet<String>> = nets.iter().map(|n| supply::line_of(doc, *n)).collect();
            if on.len() == lines && names.is_some_and(|names| names.len() == lines) {
                let run: Arc<[WireId]> = on.iter().map(|(w, ..)| *w).collect();
                out.extend(run.iter().map(|w| (*w, run.clone())));
            }
        }
        self.together.extend(out);
        was
    }

    /// The nets of which something else is said than `was`, which has what there was of all that may be: what is past `nets`,
    /// and what is said of the wires `touched`, of those on `nets` and of those it names itself.
    fn other_nets(&self, doc: &Document, was: &NetLoads, nets: &BTreeSet<NetKey>, touched: BTreeSet<WireId>) -> BTreeSet<NetKey> {
        let conn = doc.connectivity();
        let net = |w: &WireId| conn.net_of_conductor(*w);
        let wires_of = |n: &NetKey| conn.net(*n).into_iter().flat_map(|x| x.wires.iter().copied());
        let mut out: BTreeSet<NetKey> =
            nets.iter().filter(|n| self.past.get(n) != was.past.get(n) || self.wires.get(n) != was.wires.get(n)).copied().collect();
        let mut wires = touched;
        wires.extend(nets.iter().flat_map(wires_of));
        wires.extend(was.beside.keys().chain(was.at_once.keys()));
        let other = |w: &&WireId| self.beside.get(w) != was.beside.get(w) || self.at_once.get(w) != was.at_once.get(w);
        out.extend(wires.iter().filter(other).filter_map(net));
        // A wire's volt drop reads the wires that run with it.
        let mut with: BTreeSet<WireId> = out.iter().flat_map(wires_of).collect();
        with = with.iter().filter_map(|w| self.together.get(w)).flat_map(|run| run.iter().copied()).collect();
        let runs = wires.iter().chain(was.together.keys());
        let beside: BTreeSet<&WireId> = runs.chain(wires.iter().filter_map(|w| self.together.get(w)).flat_map(|run| run.iter())).collect();
        with.extend(beside.into_iter().filter(|w| self.together.get(w) != was.together.get(w)));
        out.extend(with.iter().filter_map(net));
        out
    }

    /// The wires that carry the lines of the supply of `s`, a panel wire, together with it.
    pub(super) fn together(&self, s: RatedSubject) -> Option<&[WireId]> {
        if let RatedSubject::Wire(w) = s { self.together.get(&w).map(|run| &**run) } else { None }
    }

    /// The wires `on` can each carry up to `p`: kept of those whose own loads draw less.
    fn can_carry(&mut self, doc: &Document, on: impl IntoIterator<Item = WireId>, p: &Past) {
        let most = Beside { amps: p.amps, whole: !p.partial };
        for w in on {
            let own = self.wire(doc, w);
            if own.is_none_or(|own| most.amps > own.amps + 1e-9 || (own.whole && !most.whole)) {
                self.beside.entry(w).and_modify(|b| *b = b.or(most)).or_insert(most);
            }
        }
    }

    /// The most that can flow in `s` while contacts join two places of the net that feeds it, when that is more than what
    /// its own loads draw: they take a share, which is not known, of what the net's own wire between those places carries.
    pub fn beside(&self, doc: &Document, s: RatedSubject) -> Option<Beside> {
        let of = |w: WireId| self.beside.get(&w).copied();
        match s {
            RatedSubject::Wire(w) => of(w),
            RatedSubject::Cable(k) => doc.cables().get(&k)?.cores.iter().filter_map(|m| of(m.wire()?)).reduce(Beside::or),
        }
    }

    /// What wire `w` of net `n` carries, and whether that is all the net does as its own part is not known.
    fn wire_past(&self, n: NetKey, w: WireId) -> Option<(&Past, bool)> {
        let all = self.past.get(&n)?;
        Some(match self.wires.get(&n) {
            None => (all, false),
            Some(by) => by.get(&w).map_or((all, true), |own| (own, false)),
        })
    }

    /// What `s` carries on each net it is on: a wire's own, or that of a cable's most loaded core on the net; with whether
    /// that is all the net does.
    pub(super) fn through(&self, doc: &Document, s: RatedSubject) -> Vec<(NetKey, Past, bool)> {
        let conn = doc.connectivity();
        let wires: Vec<WireId> = match s {
            RatedSubject::Wire(w) => vec![w],
            RatedSubject::Cable(k) => doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect(),
        };
        let mut out: Vec<(NetKey, Past, bool)> = Vec::new();
        for w in wires {
            let Some(n) = conn.net_of_conductor(w) else { continue };
            let (own, all_of) = self.wire_past(n, w).map_or_else(|| (Past::default(), false), |(p, all)| (p.clone(), all));
            match out.iter_mut().find(|(m, ..)| *m == n) {
                Some((_, p, all)) => {
                    *all |= all_of;
                    *p = std::mem::take(p).or(own);
                }
                None => out.push((n, own, all_of)),
            }
        }
        out
    }

    /// The sources that feed wire `w` something past it, when it is on a net that several come to.
    pub(super) fn at_once(&self, w: WireId) -> Option<&[Fed]> {
        self.at_once.get(&w).map(|fed| &**fed)
    }

    /// The temperature inside each enclosure by Heat, by its location.
    pub(super) fn inside(&self) -> &BTreeMap<LocationId, f64> {
        &self.inside
    }

    /// The same currents with the temperatures `inside`.
    pub(super) fn with_temperatures(self, inside: BTreeMap<LocationId, f64>) -> NetLoads {
        NetLoads { inside, ..self }
    }

    /// What each wire on the way back to a supply is the return of.
    pub(super) fn returns(&self) -> &Returns {
        &self.returns
    }

    /// The current through wire `w`, also when it is none; nothing for a wire no source reaches.
    pub fn wire(&self, doc: &Document, w: WireId) -> Option<Load> {
        let n = doc.connectivity().net_of_conductor(w)?;
        let (p, all) = self.wire_past(n, w)?;
        Some(Load { amps: p.amps, from: LoadFrom::Power, whole: !p.partial, all_of: all.then_some(n) })
    }

    /// The sources whose row in Power's checks says that not all of their load is known.
    pub(crate) fn partial_sources(&self) -> impl Iterator<Item = &SourceKey> {
        self.partial_sources.iter()
    }

    /// Each different supply the loads past net `n` are connected to.
    pub(crate) fn supplies(&self, n: NetKey) -> &[Option<Given>] {
        self.past.get(&n).map_or(&[], |p| p.supplies.as_slice())
    }

    /// The current through net `n`.
    pub fn net(&self, n: NetKey) -> Option<f64> {
        self.past.get(&n).map(|p| p.amps).filter(|a| *a > 0.0)
    }

    /// The nets of which `self` and `other` say something different.
    fn changed(&self, doc: &Document, other: &NetLoads) -> BTreeSet<NetKey> {
        let nets: BTreeSet<NetKey> = self.past.keys().chain(other.past.keys()).copied().collect();
        let on = |w: &WireId| self.beside.get(w) != other.beside.get(w) || self.at_once.get(w) != other.at_once.get(w);
        let beside = |n: &NetKey| doc.connectivity().net(*n).is_some_and(|net| net.wires.iter().any(on));
        let mut out: BTreeSet<NetKey> =
            nets.into_iter().filter(|n| self.past.get(n) != other.past.get(n) || self.wires.get(n) != other.wires.get(n) || beside(n)).collect();
        // A wire's volt drop reads the wires that run with it.
        let net = |w: &WireId| doc.connectivity().net_of_conductor(*w);
        let with: Vec<NetKey> = (self.together.iter())
            .filter(|(w, run)| other.together.get(*w) != Some(*run) || run.iter().filter_map(net).any(|n| out.contains(&n)))
            .chain(other.together.iter().filter(|(w, _)| !self.together.contains_key(*w)))
            .filter_map(|(w, _)| net(w))
            .collect();
        out.extend(with);
        out
    }

    /// Whether device `c` is one that draws a current.
    pub(super) fn has_drawn(&self, c: DeviceId) -> bool {
        self.drawn.contains_key(&c)
    }

    /// What device `c` draws: its current drawn as Power has it, or why there is none.
    pub fn drawn_by(&self, doc: &Document, c: DeviceId) -> Drawn {
        self.drawn.get(&c).map_or(Drawn::NoLoad, |d| budget::drawn(doc, c, d.clone()))
    }

    /// The devices whose current `self` and `other` have different.
    fn redrawn(&self, other: &NetLoads) -> BTreeSet<DeviceId> {
        let all = self.drawn.keys().chain(other.drawn.keys());
        all.filter(|c| self.drawn.get(c) != other.drawn.get(c)).copied().collect()
    }

    /// The load of rated subject `s`: its most loaded net's. It is all of it when every load past it has a known current,
    /// and each of its line cores has one.
    fn of_subject(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        let through = self.through(doc, s);
        let whole = !through.iter().any(|(n, p, _)| p.partial || (p.amps <= 0.0 && supply::is_line(doc, *n)));
        let most = through.iter().filter(|(_, p, _)| p.amps > 0.0).reduce(|a, b| if b.1.amps > a.1.amps { b } else { a });
        most.map(|(n, p, all)| Load { amps: p.amps, from: LoadFrom::Power, whole, all_of: all.then_some(*n) })
    }
}

/// The current drawn through a subject, from the load tree (`from Power`).
#[derive(Debug, Clone, Default)]
pub(crate) struct PowerLoads(pub(crate) Arc<NetLoads>);

impl LoadSource for PowerLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        self.0.of_subject(doc, s)
    }
}

/// A typed load, else the current from Power.
#[derive(Debug, Clone, Default)]
pub(crate) struct Loads {
    pub(crate) power: PowerLoads,
}

impl LoadSource for Loads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        TypedLoads.load(doc, s).or_else(|| self.power.load(doc, s))
    }
}
