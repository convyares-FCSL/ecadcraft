//! Nets, kept up to date with every op.
//!
//! A **net** is a connected set of connection points (terminals), conductors and continuation
//! name groups, joined only by stored references (geometry is never consulted):
//! 1. a conductor end attached to a terminal;
//! 2. a continuation (a component with `kind = continuation` and a `name`) joins its terminals to
//!    every other continuation with the same name key ([`name_key`]): the name group is a node;
//!    Two continuations linked with each other join their terminals too ([`Document::linked_arrow`]);
//! 3. a definition's bridges ([`crate::Definition::bridges`]) join a component's terminals whose
//!    keys are in one group;
//! 4. a terminal strip's jumper bars ([`crate::connectivity::jumper_bars`]) join its terminals
//!    whose labels the link names;
//! 5. a route joins the connection points its ends land on and the routes it
//!    lands on (a T): the route is a node.
//!
//! Nothing else joins: crossings and loose ends lying on another route are separate nets.
//!
//! # Semantics
//! - [`Connectivity`] is derived: never serialised, never compared by the document's `==`.
//!   [`Connectivity::build`] computes it from scratch; [`crate::Op::apply`] keeps it current.
//! - **Joins** (an end attached, a node added, a continuation named into a group, a bridge
//!   embedded) union two nets at once: the smaller net's members are relabelled into the larger.
//! - **Cuts** (an end detached, a node removed, a continuation renamed out of a group, a bridge
//!   removed) only mark the net *suspect*, with the nodes on either side of each cut (its
//!   *frontier*). Once per transaction ([`Connectivity::settle`], run by the ledger after a
//!   transaction's ops, by [`crate::Op::apply`] after a single op) a search runs from each frontier
//!   node of a suspect net, one step at a time, the smallest search first; searches that meet join.
//!   When at most one search is still running, every finished search is a part that fell off: it
//!   becomes a new net, and the net keeps its identity for the rest. So a cut costs about twice the
//!   smaller part when the net splits and the net's size when it does not; never the project.
//! - Every op not listed in the update map of [`Connectivity`] changes nothing here.
//! - Per net, the counted wire numbers, fixed numbers and potentials of its conductors are kept
//!   ([`NetData`]), and project-wide, which nets carry each number ([`Connectivity::nets_numbered`])
//!   and the highest sequence used per number prefix ([`Connectivity::next_in`]).
//! - Net keys ([`NetKey`]) are not stable across a rebuild: compare nets by their members. A
//!   wire stores its net's stable [`crate::naming::id::NetId`].
//! - A transaction taken back (a trial, a refused edit) leaves every net under the key it had
//!   ([`Connectivity::hold`]), so what is kept by net still holds.
//!
//! This module reads the document and its indexes; it holds no I/O.

pub mod derive;
pub mod earthing;
pub mod jumper_bars;
pub mod line_runs;
pub mod number_pattern;
pub mod one_short;
pub mod potential_names;
pub mod source;
pub mod supply;
pub mod wire_order;
pub mod wire_run;
mod wire_shape;
mod wire_walk;
pub mod wiring;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use crate::document::op::Op;
use crate::geometry::point::PointKey;
use crate::naming::id::{ConnectionPointId, RouteId, WireId};
use crate::{Document, Wire};

/// Wire property: the wire number its net carries.
pub const WIRE_NUMBER: &str = "wire_number";
/// Wire property: `yes` when the wire number was fixed by hand.
pub const WIRE_NUMBER_FIXED: &str = "wire_number_fixed";
/// Wire property: the potential (`24V`, `L1`…) the conductor carries.
pub const POTENTIAL: &str = "potential";

/// The key two continuation names are compared by: trimmed, upper case.
pub fn name_key(name: &str) -> String {
    name.trim().to_uppercase()
}

/// The name key of a drawing aid, when it is a named continuation.
pub fn continuation_key(aid: &crate::objects::aid::Aid) -> Option<String> {
    let k = name_key(aid.continuation_name()?.as_str());
    (!k.is_empty()).then_some(k)
}

/// Whether an edit of a continuation from `before` to `after` changes what it joins: its name key or its link.
pub(crate) fn joins_differ(before: &crate::objects::aid::Aid, after: &crate::objects::aid::Aid) -> bool {
    continuation_key(before) != continuation_key(after) || before.continuation_link() != after.continuation_link()
}

/// A wire number split into its prefix and trailing sequence number (`24V-07` → `("24V-", 7)`,
/// `24V-105.03` → `("24V-105.", 3)`); `None` without trailing digits, or past `u64`.
pub fn split_number(number: &str) -> Option<(&str, u64)> {
    let digits = number.bytes().rev().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let at = number.len().checked_sub(digits)?;
    let (prefix, n) = (number.get(..at)?, number.get(at..)?);
    Some((prefix, n.parse().ok()?))
}

/// A node of the connectivity graph.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Node {
    ConnectionPoint(ConnectionPointId),
    Wire(WireId),
    /// A continuation name group, by [`name_key`].
    Name(String),
    /// A route.
    Route(RouteId),
}

/// A net's key in one [`Connectivity`] (not stable across rebuilds; the stored, stable id is
/// [`crate::naming::id::NetId`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetKey(pub u64);

/// What one conductor contributes to its net's counted values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Contribution {
    number: Option<String>,
    fixed: bool,
    potential: Option<crate::naming::id::PotentialId>,
}

impl Contribution {
    pub(crate) fn of(wire: &Wire) -> Self {
        Self { number: wire.number_text().map(str::to_string), fixed: wire.number_fixed(), potential: wire.potential }
    }
}

/// One net: its members and the counted values its conductors carry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetData {
    pub connection_points: BTreeSet<ConnectionPointId>,
    pub wires: BTreeSet<WireId>,
    /// Continuation name keys joined into it.
    pub names: BTreeSet<String>,
    /// Routes drawing it.
    pub routes: BTreeSet<RouteId>,
    /// Wire number → how many of its conductors carry it.
    pub numbers: BTreeMap<String, u32>,
    /// Fixed wire number → how many of its conductors carry it fixed.
    pub fixed: BTreeMap<String, u32>,
    /// Potential (a row of the table) → how many of its conductors carry it.
    pub potentials: BTreeMap<crate::naming::id::PotentialId, u32>,
}

impl NetData {
    /// The net of `members`, with what its wires carry.
    fn of<'a>(doc: &Document, members: impl Iterator<Item = &'a Node>) -> Self {
        let mut net = NetData::default();
        for node in members {
            match node {
                Node::ConnectionPoint(t) => {
                    net.connection_points.insert(*t);
                }
                Node::Wire(c) => {
                    net.wires.insert(*c);
                    if let Some(w) = doc.wires.get(c) {
                        net.count(&Contribution::of(w), true);
                    }
                }
                Node::Name(k) => {
                    net.names.insert(k.clone());
                }
                Node::Route(r) => {
                    net.routes.insert(*r);
                }
            }
        }
        net
    }

    /// Add (`up`) or take away one wire's values.
    fn count(&mut self, con: &Contribution, up: bool) {
        let step = if up { count_up } else { count_down };
        if let Some(n) = &con.number {
            step(&mut self.numbers, n);
            if con.fixed {
                step(&mut self.fixed, n);
            }
        }
        if let Some(p) = con.potential {
            let n = self.potentials.entry(p).or_insert(0);
            *n = if up { n.saturating_add(1) } else { n.saturating_sub(1) };
            if *n == 0 {
                self.potentials.remove(&p);
            }
        }
    }

    fn len(&self) -> usize {
        self.connection_points.len() + self.wires.len() + self.names.len() + self.routes.len()
    }

    fn nodes(&self) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::with_capacity(self.len());
        out.extend(self.connection_points.iter().map(|t| Node::ConnectionPoint(*t)));
        out.extend(self.wires.iter().map(|c| Node::Wire(*c)));
        out.extend(self.names.iter().map(|n| Node::Name(n.clone())));
        out.extend(self.routes.iter().map(|r| Node::Route(*r)));
        out
    }

    /// The members, sorted, as a comparable value.
    fn members(&self) -> (Vec<ConnectionPointId>, Vec<WireId>, Vec<String>, Vec<RouteId>) {
        (
            self.connection_points.iter().copied().collect(),
            self.wires.iter().copied().collect(),
            self.names.iter().cloned().collect(),
            self.routes.iter().copied().collect(),
        )
    }

    /// The conductor with the lowest ID (nets are ordered by it).
    pub fn first_conductor(&self) -> Option<WireId> {
        self.wires.first().copied()
    }
}

/// `map[key] += 1`.
fn count_up(map: &mut BTreeMap<String, u32>, key: &str) {
    let n = map.entry(key.to_string()).or_insert(0);
    *n = n.saturating_add(1);
}

/// `map[key] -= 1`, removing it at zero.
fn count_down(map: &mut BTreeMap<String, u32>, key: &str) {
    if let Some(n) = map.get_mut(key) {
        *n = n.saturating_sub(1);
        if *n == 0 {
            map.remove(key);
        }
    }
}

/// Fewer nodes than this are not worth a thread of their own.
const SIDE_BY_SIDE: usize = 256;

/// The nets of a document, kept incrementally (see the module docs).
///
/// Its `Debug` form is canonical (the nets as sorted members with their counts, the sequence
/// index), so two kept states holding the same nets print alike whatever their net IDs.
#[derive(Clone, Default)]
pub struct Connectivity {
    node_net: HashMap<Node, NetKey>,
    nets: HashMap<NetKey, NetData>,
    next: u64,
    /// Wire number → nets carrying it → how many of their conductors carry it.
    by_number: BTreeMap<String, BTreeMap<NetKey, u32>>,
    /// Number prefix ([`split_number`]) → sequence → how many conductors carry it.
    seqs: BTreeMap<String, BTreeMap<u64, u32>>,
    /// Nets a cut may have split, with the nodes on either side of each cut, to be searched by
    /// [`Connectivity::settle`].
    suspect: BTreeMap<NetKey, Vec<Node>>,
    /// While a transaction may still be taken back ([`Connectivity::hold`]): the net each node it moved was in before.
    held: Option<HashMap<Node, Option<NetKey>>>,
    /// What of each earthed net is the return's and what the earth's.
    sides: earthing::Kept,
}

impl std::fmt::Debug for Connectivity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut nets: Vec<_> = self.nets.values().map(|n| (n.members(), n.numbers.clone(), n.fixed.clone(), n.potentials.clone())).collect();
        nets.sort();
        f.debug_struct("Connectivity").field("nets", &nets).field("seqs", &self.seqs).field("unsettled", &self.suspect.len()).finish()
    }
}

/// Whether `node` exists in `doc`.
fn present(doc: &Document, node: &Node) -> bool {
    match node {
        Node::ConnectionPoint(t) => doc.connection_points.contains_key(t),
        Node::Wire(c) => doc.wires.contains_key(c),
        Node::Name(k) => doc.index.continuations.contains_key(k),
        Node::Route(r) => doc.routes.contains_key(r),
    }
}

/// The name group a point's owner joins it to, if it is a named continuation.
fn name_of_connection_point(doc: &Document, t: ConnectionPointId) -> Option<String> {
    let a = doc.connection_points.get(&t)?.owner.aid()?;
    continuation_key(doc.aids.get(&a)?)
}

/// The terminals bridged to `t` inside its device, whichever of the two the bridge is read from.
///
/// - Points of the component's own definition are joined as that definition bridges them, over the
///   whole device.
/// - A level terminal (key `.n`) or a connector pin (key `.s` or `.p`) is joined to points of the
///   same component with the **same label** (one position) by the definitions of the symbols that
///   show either of them: a connector half's definition bridges `.s` with `.p`, so pin `n` of the
///   socket half joins pin `n` of the plug half, and only that. One of the two may be on no page,
///   or shown by a symbol that bridges nothing.
pub fn bridged(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(term) = doc.connection_points.get(&t) else { return Vec::new() };
    let Some(key) = term.key.as_ref() else { return Vec::new() };
    let own = key.as_def().is_some();
    let mut out: BTreeSet<ConnectionPointId> = BTreeSet::new();
    // By the component's own definition: at least one of the two is a point of it.
    let def = term.device().and_then(|d| doc.devices.get(&d)).and_then(|c| c.definition).and_then(|d| doc.definitions.get(&d));
    let keys: BTreeSet<&PointKey> = def.into_iter().flat_map(|d| d.bridged_with(key)).filter(|k| own || k.as_def().is_some()).collect();
    if !keys.is_empty() {
        out.extend(doc.connection_points_of(term.owner).filter(|(_, x)| x.key.as_ref().is_some_and(|k| keys.contains(k))).map(|(id, _)| id));
    }
    // By the symbols showing `t`.
    let keys = if own { BTreeSet::new() } else { shown_bridges(doc, t, key) };
    if keys.iter().any(|k| k.as_def().is_some()) {
        let there = |x: &crate::ConnectionPoint| x.label == term.label && x.key.as_ref().is_some_and(|k| keys.contains(k));
        out.extend(doc.connection_points_of(term.owner).filter(|(_, x)| there(x)).map(|(id, _)| id));
    }
    // By those, or by the symbols showing the other.
    for x in crate::document::index::referrers(&doc.index.position_points, &(term.owner, term.label.clone())) {
        if let Some(k) = doc.connection_points.get(&x).and_then(|p| p.key.as_ref())
            && (keys.contains(k) || shown_bridges(doc, x, k).contains(key))
        {
            out.insert(x);
        }
    }
    out.remove(&t);
    out.into_iter().collect()
}

/// The keys the symbols showing point `t` (key `key`) bridge to it.
fn shown_bridges<'a>(doc: &'a Document, t: ConnectionPointId, key: &'a PointKey) -> BTreeSet<&'a PointKey> {
    doc.representations_showing(t).filter_map(|(_, r)| doc.rep_definition(r)).flat_map(|d| d.bridged_with(key)).collect()
}

/// About how many edges `node` has, read from the indexes without listing them.
fn degree(doc: &Document, node: &Node) -> usize {
    match node {
        Node::ConnectionPoint(t) => {
            let ends = doc.index.connection_point_ends.get(t).map_or(0, BTreeMap::len);
            ends.saturating_add(doc.index.connection_point_routes.get(t).map_or(0, BTreeMap::len)).saturating_add(2)
        }
        Node::Wire(_) => 2,
        Node::Name(k) => doc.index.continuations.get(k).map_or(0, BTreeMap::len),
        Node::Route(r) => doc.index.route_tees.get(r).map_or(0, BTreeMap::len).saturating_add(2),
    }
}

/// The present nodes joined to `node` by one edge.
fn neighbors(doc: &Document, node: &Node) -> Vec<Node> {
    let mut out = neighbors_base(doc, node);
    if let Node::ConnectionPoint(t) = node {
        out.extend(crate::connectivity::jumper_bars::linked(doc, *t).into_iter().map(Node::ConnectionPoint));
    }
    out
}

/// [`neighbors`] without the links: what [`Connectivity::build`] adds link edges to
/// from one pass per component.
fn neighbors_base(doc: &Document, node: &Node) -> Vec<Node> {
    let mut out = Vec::new();
    match node {
        Node::ConnectionPoint(t) => {
            for (c, _) in doc.ends_at(*t) {
                if doc.wires.contains_key(&c) {
                    out.push(Node::Wire(c));
                }
            }
            if let Some(k) = name_of_connection_point(doc, *t) {
                out.push(Node::Name(k));
            }
            let linked = doc.connection_points.get(t).and_then(|p| p.owner.aid()).and_then(|a| doc.linked_arrow(a));
            out.extend(linked.into_iter().flat_map(|a| doc.connection_points_of(a)).map(|(t, _)| Node::ConnectionPoint(t)));
            out.extend(crate::document::index::referrers(&doc.index.connection_point_routes, t).map(Node::Route));
            out.extend(bridged(doc, *t).into_iter().map(Node::ConnectionPoint));
        }
        Node::Wire(c) => {
            if let Some(cond) = doc.wires.get(c) {
                for t in &cond.ends {
                    if doc.connection_points.contains_key(t) {
                        out.push(Node::ConnectionPoint(*t));
                    }
                }
            }
        }
        Node::Name(k) => {
            for aid in doc.continuations_named(k) {
                out.extend(doc.connection_points_of(aid).map(|(t, _)| Node::ConnectionPoint(t)));
            }
        }
        Node::Route(r) => {
            if let Some(route) = doc.routes.get(r) {
                for e in route.ends {
                    match e {
                        crate::objects::route::RouteEnd::Point(t) if doc.connection_points.contains_key(&t) => out.push(Node::ConnectionPoint(t)),
                        crate::objects::route::RouteEnd::On { route: o, .. } if doc.routes.contains_key(&o) => out.push(Node::Route(o)),
                        crate::objects::route::RouteEnd::Point(_)
                        | crate::objects::route::RouteEnd::On { .. }
                        | crate::objects::route::RouteEnd::Free => {}
                    }
                }
            }
            out.extend(crate::document::index::referrers(&doc.index.route_tees, r).map(Node::Route));
        }
    }
    out
}

impl Connectivity {
    /// The nets of `doc`, computed from scratch: every node, walked once.
    pub fn build(doc: &Document) -> Self {
        use rayon::prelude::*;
        // In their own order, so that a node's place is found by a binary search.
        let nodes: Vec<Node> = doc
            .connection_points
            .keys()
            .map(|t| Node::ConnectionPoint(*t))
            .chain(doc.wires.keys().map(|k| Node::Wire(*k)))
            .chain(doc.index.continuations.keys().map(|k| Node::Name(k.clone())))
            .chain(doc.routes.keys().map(|r| Node::Route(*r)))
            .collect();
        // Link edges, worked out once per component with links (a chain per link).
        let mut link_edges: HashMap<ConnectionPointId, Vec<ConnectionPointId>> = HashMap::new();
        for (id, comp) in &doc.devices {
            for members in crate::connectivity::jumper_bars::joined(doc, *id, comp) {
                for w in members.windows(2) {
                    if let (Some(a), Some(b)) = (w.first(), w.get(1)) {
                        link_edges.entry(*a).or_default().push(*b);
                        link_edges.entry(*b).or_default().push(*a);
                    }
                }
            }
        }
        // What each node is joined to is most of the work, and reads the document alone: side by side.
        let place = |n: &Node| nodes.binary_search(n).ok();
        let joined: Vec<Vec<usize>> = nodes
            .par_iter()
            .with_min_len(SIDE_BY_SIDE)
            .map(|n| {
                let mut next = neighbors_base(doc, n);
                if let Node::ConnectionPoint(t) = n {
                    next.extend(link_edges.get(t).into_iter().flatten().map(|x| Node::ConnectionPoint(*x)));
                }
                next.iter().filter_map(place).collect()
            })
            .collect();
        // The walk: every node once.
        let mut seen = vec![false; nodes.len()];
        let mut parts: Vec<Vec<usize>> = Vec::new();
        for start in 0..nodes.len() {
            let mut part = Vec::new();
            let mut stack = vec![start];
            while let Some(n) = stack.pop() {
                let Some(s) = seen.get_mut(n).filter(|s| !**s) else { continue };
                *s = true;
                part.push(n);
                stack.extend(joined.get(n).into_iter().flatten().filter(|m| seen.get(**m) == Some(&false)));
            }
            if !part.is_empty() {
                parts.push(part);
            }
        }
        let data: Vec<NetData> =
            parts.par_iter().with_min_len(SIDE_BY_SIDE).map(|part| NetData::of(doc, part.iter().filter_map(|n| nodes.get(*n)))).collect();
        let mut c = Connectivity::default();
        for net in data {
            let id = c.fresh();
            for (number, n) in &net.numbers {
                c.by_number.entry(number.clone()).or_default().insert(id, *n);
                if let Some((prefix, seq)) = split_number(number) {
                    let v = c.seqs.entry(prefix.to_string()).or_default().entry(seq).or_insert(0);
                    *v = v.saturating_add(*n);
                }
            }
            c.nets.insert(id, net);
        }
        c.node_net.reserve(nodes.len());
        for (part, id) in parts.iter().zip((1..).map(NetKey)) {
            c.node_net.extend(part.iter().filter_map(|n| nodes.get(*n)).map(|n| (n.clone(), id)));
        }
        c
    }

    /// Whether `op` changes anything the nets are built from ([`Connectivity::build`]): the connection points, wires,
    /// routes, aids, devices, definitions and symbols, but for a device's texts and place, which join nothing.
    pub(crate) fn reads(op: &Op) -> bool {
        use crate::ObjectRef;
        match op {
            Op::ModifyDevice { before, after, .. } => !before.only_text_differs(after) && !before.only_place_differs(after),
            Op::SetProperty { object: ObjectRef::Project | ObjectRef::Standard | ObjectRef::Page(_) | ObjectRef::Cable(_), .. }
            | Op::AddPage { .. }
            | Op::RemovePage { .. }
            | Op::ModifyPage { .. }
            | Op::AddLayer { .. }
            | Op::RemoveLayer { .. }
            | Op::CreateLoosePart { .. }
            | Op::DeleteLoosePart { .. }
            | Op::ModifyLoosePart { .. }
            | Op::CreateEnclosure { .. }
            | Op::DeleteEnclosure { .. }
            | Op::ModifyEnclosure { .. }
            | Op::CreatePanelItem { .. }
            | Op::DeletePanelItem { .. }
            | Op::ModifyPanelItem { .. }
            | Op::CreateUnderlay { .. }
            | Op::DeleteUnderlay { .. }
            | Op::ModifyUnderlay { .. }
            | Op::CreateImage { .. }
            | Op::CreateAttachment { .. }
            | Op::DeleteImage { .. }
            | Op::DeleteAttachment { .. }
            | Op::ModifyImage { .. }
            | Op::ModifyAttachment { .. }
            | Op::CreatePlacedImage { .. }
            | Op::DeletePlacedImage { .. }
            | Op::ModifyPlacedImage { .. }
            | Op::CreateCable { .. }
            | Op::DeleteCable { .. }
            | Op::ModifyCable { .. }
            | Op::AddDeviceLink { .. }
            | Op::RemoveDeviceLink { .. }
            | Op::SetProjectSettings { .. }
            | Op::NameVersion { .. }
            | Op::UnnameVersion { .. }
            | Op::AddFolder { .. }
            | Op::RemoveFolder { .. }
            | Op::ModifyFolder { .. }
            | Op::AddDesignation(_)
            | Op::RemoveDesignation(_)
            | Op::ModifyDesignation { .. }
            | Op::ModifyProject { .. }
            | Op::SetStyle { .. }
            | Op::SetLibrary { .. }
            | Op::SetStandard { .. }
            | Op::SetFieldRule { .. }
            | Op::SetCheckSwitch { .. }
            | Op::SetBomOrder { .. }
            | Op::SetBomGroup { .. }
            | Op::SetBomPlace { .. }
            | Op::CreateReport { .. }
            | Op::DeleteReport { .. }
            | Op::ModifyReport { .. }
            | Op::CreateOutputSet { .. }
            | Op::DeleteOutputSet { .. }
            | Op::ModifyOutputSet { .. }
            | Op::SetOutputPage { .. }
            | Op::SetIgnore { .. } => false,
            Op::SetProperty { object: ObjectRef::Device(_) | ObjectRef::Wire(_), .. }
            | Op::AddItem { .. }
            | Op::ModifyItem { .. }
            | Op::RemoveItem { .. }
            | Op::CreateDevice { .. }
            | Op::DeleteDevice { .. }
            | Op::SetDeviceDefinition { .. }
            | Op::AddConnectionPoint { .. }
            | Op::RemoveConnectionPoint { .. }
            | Op::ModifyConnectionPoint { .. }
            | Op::LinkRepresentation { .. }
            | Op::ModifyRepresentation { .. }
            | Op::UnlinkRepresentation { .. }
            | Op::CreateWire { .. }
            | Op::DeleteWire { .. }
            | Op::ModifyWire { .. }
            | Op::AddRoute { .. }
            | Op::RemoveRoute { .. }
            | Op::ModifyRoute { .. }
            | Op::CreateAid { .. }
            | Op::DeleteAid { .. }
            | Op::ModifyAid { .. }
            | Op::EmbedDefinition { .. }
            | Op::RemoveDefinition { .. } => true,
        }
    }

    /// From here to [`Connectivity::release`] or [`Connectivity::take_back`], note the net each node moves from.
    pub(crate) fn hold(&mut self) {
        self.held = Some(HashMap::new());
    }

    /// The transaction stays: its nets keep the keys it gave them.
    pub(crate) fn release(&mut self) {
        self.held = None;
    }

    /// The transaction's ops were reverted and the nets settled: each net takes back the key it had when they were held.
    /// The cost follows the nets the transaction moved nodes of.
    pub(crate) fn take_back(&mut self) {
        self.sides.forget();
        let Some(held) = self.held.take() else { return };
        let mut renamed: BTreeMap<NetKey, NetKey> = BTreeMap::new();
        for (node, was) in held {
            if let (Some(was), Some(now)) = (was, self.node_net.get(&node).copied())
                && was != now
            {
                renamed.insert(now, was);
            }
        }
        // All out before any goes back: the key one gives up may be another's.
        let mut nets = Vec::new();
        for (now, was) in renamed {
            let Some(net) = self.nets.remove(&now) else { continue };
            let counts: Vec<(String, u32)> = net.numbers.keys().filter_map(|n| Some((n.clone(), self.by_number.get_mut(n)?.remove(&now)?))).collect();
            nets.push((was, net, counts));
        }
        for (was, net, counts) in nets {
            for (number, count) in counts {
                self.by_number.entry(number).or_default().insert(was, count);
            }
            self.node_net.extend(net.nodes().into_iter().map(|n| (n, was)));
            self.nets.insert(was, net);
        }
    }

    /// Note the net `node` is in before it moves, the first time it does.
    fn moves(&mut self, node: &Node) {
        if let Some(held) = &mut self.held
            && !held.contains_key(node)
        {
            held.insert(node.clone(), self.node_net.get(node).copied());
        }
    }

    fn fresh(&mut self) -> NetKey {
        self.next = self.next.saturating_add(1);
        NetKey(self.next)
    }

    /// Put `node` (not in any net) into net `id` with its contributions.
    fn attach(&mut self, doc: &Document, node: Node, id: NetKey) {
        let contribution = match &node {
            Node::Wire(c) => doc.wires.get(c).map(Contribution::of),
            _ => None,
        };
        if let Some(net) = self.nets.get_mut(&id) {
            match &node {
                Node::ConnectionPoint(t) => {
                    net.connection_points.insert(*t);
                }
                Node::Wire(c) => {
                    net.wires.insert(*c);
                }
                Node::Name(k) => {
                    net.names.insert(k.clone());
                }
                Node::Route(r) => {
                    net.routes.insert(*r);
                }
            }
        }
        if let Some(con) = contribution {
            self.contribute(id, &con, true);
            self.count_seq(&con, true);
        }
        self.moves(&node);
        self.node_net.insert(node, id);
    }

    /// Add (`up`) or remove one conductor's values to net `id`'s counts and the number index.
    fn contribute(&mut self, id: NetKey, con: &Contribution, up: bool) {
        let Some(net) = self.nets.get_mut(&id) else { return };
        net.count(con, up);
        if let Some(n) = &con.number {
            let slot = self.by_number.entry(n.clone()).or_default();
            if up {
                let v = slot.entry(id).or_insert(0);
                *v = v.saturating_add(1);
            } else if let Some(v) = slot.get_mut(&id) {
                *v = v.saturating_sub(1);
                if *v == 0 {
                    slot.remove(&id);
                }
            }
            if slot.is_empty() {
                self.by_number.remove(n);
            }
        }
    }

    /// Add or remove a conductor's number from the project-wide sequence index.
    fn count_seq(&mut self, con: &Contribution, up: bool) {
        let Some((prefix, n)) = con.number.as_deref().and_then(split_number) else { return };
        let slot = self.seqs.entry(prefix.to_string()).or_default();
        if up {
            let v = slot.entry(n).or_insert(0);
            *v = v.saturating_add(1);
        } else if let Some(v) = slot.get_mut(&n) {
            *v = v.saturating_sub(1);
            if *v == 0 {
                slot.remove(&n);
            }
        }
        if slot.is_empty() {
            self.seqs.remove(prefix);
        }
    }

    /// Move `node` from its net to net `to` (both exist).
    fn relabel(&mut self, doc: &Document, node: &Node, to: NetKey) {
        let Some(from) = self.node_net.get(node).copied() else { return };
        if from == to {
            return;
        }
        if let Some(net) = self.nets.get_mut(&from) {
            match node {
                Node::ConnectionPoint(t) => {
                    net.connection_points.remove(t);
                }
                Node::Wire(c) => {
                    net.wires.remove(c);
                }
                Node::Name(k) => {
                    net.names.remove(k);
                }
                Node::Route(r) => {
                    net.routes.remove(r);
                }
            }
        }
        if let Node::Wire(c) = node
            && let Some(x) = doc.wires.get(c)
        {
            let con = Contribution::of(x);
            self.contribute(from, &con, false);
            self.contribute(to, &con, true);
        }
        if let Some(net) = self.nets.get_mut(&to) {
            match node {
                Node::ConnectionPoint(t) => {
                    net.connection_points.insert(*t);
                }
                Node::Wire(c) => {
                    net.wires.insert(*c);
                }
                Node::Name(k) => {
                    net.names.insert(k.clone());
                }
                Node::Route(r) => {
                    net.routes.insert(*r);
                }
            }
        }
        self.moves(node);
        self.node_net.insert(node.clone(), to);
    }

    /// Join the nets of `a` and `b` (both present): the smaller is relabelled into the larger.
    fn union(&mut self, doc: &Document, a: &Node, b: &Node) {
        let (Some(x), Some(y)) = (self.node_net.get(a).copied(), self.node_net.get(b).copied()) else { return };
        if x == y {
            return;
        }
        let (lx, ly) = (self.nets.get(&x).map_or(0, NetData::len), self.nets.get(&y).map_or(0, NetData::len));
        let (small, large) = if lx < ly { (x, y) } else { (y, x) };
        let moving = self.nets.get(&small).map(NetData::nodes).unwrap_or_default();
        for n in &moving {
            self.relabel(doc, n, large);
        }
        self.nets.remove(&small);
        if let Some(frontier) = self.suspect.remove(&small) {
            self.suspect.entry(large).or_default().extend(frontier);
        }
    }

    /// Make sure a present `node` has a net, joined to every present neighbour.
    fn ensure(&mut self, doc: &Document, node: Node) {
        if !present(doc, &node) {
            return;
        }
        let mut work = vec![node];
        while let Some(n) = work.pop() {
            if !self.node_net.contains_key(&n) {
                let id = self.fresh();
                self.nets.insert(id, NetData::default());
                self.attach(doc, n.clone(), id);
            }
            for m in neighbors(doc, &n) {
                if self.node_net.contains_key(&m) {
                    self.union(doc, &n, &m);
                } else {
                    // A present neighbour without a net (an op order a transaction may take):
                    // it gets one and is joined in turn.
                    work.push(m);
                }
            }
        }
    }

    /// Mark the net of `node` as possibly split, `node` being on one side of a cut.
    fn cut(&mut self, node: &Node) {
        if let Some(id) = self.node_net.get(node) {
            self.suspect.entry(*id).or_default().push(node.clone());
        }
    }

    /// Take `node` out of its net (it no longer exists; `doc` still shows it); the rest of the net
    /// is suspect, with the node's neighbours as the frontier.
    fn remove(&mut self, doc: &Document, wire: Option<&Wire>, node: &Node) {
        let Some(id) = self.node_net.get(node).copied() else { return };
        let around: Vec<Node> = neighbors(doc, node).into_iter().filter(|m| m != node && self.node_net.get(m) == Some(&id)).collect();
        self.moves(node);
        self.node_net.remove(node);
        if let Some(w) = wire {
            let con = Contribution::of(w);
            self.contribute(id, &con, false);
            self.count_seq(&con, false);
        }
        let empty = match self.nets.get_mut(&id) {
            Some(net) => {
                match node {
                    Node::ConnectionPoint(t) => {
                        net.connection_points.remove(t);
                    }
                    Node::Wire(c) => {
                        net.wires.remove(c);
                    }
                    Node::Name(k) => {
                        net.names.remove(k);
                    }
                    Node::Route(r) => {
                        net.routes.remove(r);
                    }
                }
                net.len() == 0
            }
            None => false,
        };
        if empty {
            self.nets.remove(&id);
            self.suspect.remove(&id);
        } else {
            self.suspect.entry(id).or_default().extend(around);
        }
    }

    /// The level and side points symbol representation `r` joins to others inside the device: the ones it shows, when
    /// its definition (as `doc` has it) has bridges.
    fn bridged_shown(doc: &Document, r: &crate::Representation) -> Vec<ConnectionPointId> {
        if doc.rep_definition(r).is_none_or(|d| d.bridges.is_empty()) {
            return Vec::new();
        }
        let of_level = |t: &ConnectionPointId| doc.connection_points.get(t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.as_def().is_none());
        r.connection_points.keys().filter(|t| of_level(t)).copied().collect()
    }

    /// The points whose joins inside a device `op` may change, as `doc` has them: asked on the document before the op
    /// (what it may cut) and on the one after (what it may join). A join inside a device is read from the device's
    /// record, the symbols showing the point, their items and the items' definitions, so every op on one of those is
    /// here, whatever order a transaction takes them in.
    fn inside_points(doc: &Document, op: &Op) -> BTreeSet<ConnectionPointId> {
        let mut out = BTreeSet::new();
        let shown = |out: &mut BTreeSet<_>, r: &crate::Representation| out.extend(Self::bridged_shown(doc, r));
        let of_device = |out: &mut BTreeSet<_>, d: crate::naming::id::DeviceId| out.extend(doc.connection_points_of(d).map(|(t, _)| t));
        // Moved or relabelled, a symbol joins what it joined.
        let definition = |i: &crate::Item| match &i.kind {
            crate::ItemKind::Symbol(s) => Some(s.definition),
            crate::ItemKind::Primitive(_) => None,
        };
        match op {
            Op::ModifyRepresentation { before, after, .. }
                if before.items == after.items && before.connection_points.keys().eq(after.connection_points.keys()) => {}
            Op::ModifyItem { before, after, .. } if definition(before) == definition(after) => {}
            Op::CreateDevice { id, .. } | Op::DeleteDevice { id, .. } | Op::SetDeviceDefinition { id, .. } => of_device(&mut out, *id),
            Op::ModifyDevice { id, before, after } if before.definition != after.definition => of_device(&mut out, *id),
            Op::LinkRepresentation { id, .. } | Op::ModifyRepresentation { id, .. } | Op::UnlinkRepresentation { id, .. } => {
                if let Some(r) = doc.representations.get(id) {
                    shown(&mut out, r);
                }
            }
            Op::AddItem { id, .. } | Op::ModifyItem { id, .. } | Op::RemoveItem { id, .. } => {
                for r in crate::document::index::referrers(&doc.index.item_reps, id).filter_map(|r| doc.representations.get(&r)) {
                    shown(&mut out, r);
                }
            }
            Op::EmbedDefinition { id, definition } | Op::RemoveDefinition { id, definition } if !definition.bridges.is_empty() => {
                for d in doc.components_using(*id) {
                    of_device(&mut out, d);
                }
                for item in crate::document::index::referrers(&doc.index.definition_items, id) {
                    for r in crate::document::index::referrers(&doc.index.item_reps, &item).filter_map(|r| doc.representations.get(&r)) {
                        shown(&mut out, r);
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// The terminals of `component` (present ones).
    fn connection_points_of(doc: &Document, owner: impl Into<crate::ConnectionPointOwner>) -> Vec<Node> {
        doc.connection_points_of(owner).map(|(t, _)| Node::ConnectionPoint(t)).collect()
    }

    /// Before `op` is applied to `doc`: what it is about to cut.
    ///
    /// # Update map
    /// | Op | Here |
    /// | --- | --- |
    /// | `CreateWire` / `DeleteWire` | node added and joined to its ends / node removed, its net suspect |
    /// | `AddRoute` / `RemoveRoute` | node added and joined to the points and routes it lands on and the routes landing on it / node removed, its net suspect |
    /// | `ModifyRoute` | its ends changed: the route and its old neighbours cut (net suspect), then joined to the new |
    /// | `AddConnectionPoint` / `RemoveConnectionPoint` | node added and joined (ends, name group, bridges) / removed |
    /// | `CreateAid` / `DeleteAid` of a continuation | its name group added / its points cut from it |
    /// | `ModifyAid` changing a continuation's name key or link | cut from the old name group and other end, joined to the new |
    /// | `SetProperty` conductor `wire_number`, `wire_number_fixed`, `potential` | the net's counts and the number index |
    /// | `EmbedDefinition` / `RemoveDefinition` with bridges | the terminals of the components using it, and the level terminals its placed symbols show, joined / cut |
    /// | `CreateDevice` / `DeleteDevice`, `SetDeviceDefinition`, `ModifyDevice` changing the definition | its terminals cut, then joined under the new definition |
    /// | `ModifyDevice` of a strip whose jumper bars changed | the terminals of each old jumper bar cut, of each new one joined |
    /// | `LinkRepresentation` / `ModifyRepresentation` / `UnlinkRepresentation`, `AddItem` / `ModifyItem` / `RemoveItem` of a symbol whose definition has bridges | the level terminals it shows cut as it was, joined as it is |
    /// | every other op | nothing |
    pub(crate) fn before_op(&mut self, doc: &Document, op: &Op) {
        self.sides.forget();
        for t in Self::inside_points(doc, op) {
            self.cut_around(doc, &Node::ConnectionPoint(t));
        }
        match op {
            Op::DeleteWire { id, .. } => {
                let wire = doc.wires.get(id).cloned();
                self.remove(doc, wire.as_ref(), &Node::Wire(*id));
            }
            Op::RemoveConnectionPoint { id, .. } => self.remove(doc, None, &Node::ConnectionPoint(*id)),
            // A route removed, or redrawn so that its ends land elsewhere.
            Op::RemoveRoute { id, .. } => self.remove(doc, None, &Node::Route(*id)),
            Op::ModifyRoute { id, before, after } if before.ends != after.ends => {
                let node = Node::Route(*id);
                self.cut(&node);
                for m in neighbors(doc, &node) {
                    self.cut(&m);
                }
            }
            Op::DeleteAid { id, .. } => {
                for t in Self::connection_points_of(doc, *id) {
                    self.cut_around(doc, &t);
                }
            }
            Op::ModifyAid { id, before, after } if joins_differ(before, after) => {
                for t in Self::connection_points_of(doc, *id) {
                    self.cut_around(doc, &t);
                }
            }
            Op::ModifyWire { id, .. } => {
                if let (Some(net), Some(c)) = (self.node_net.get(&Node::Wire(*id)).copied(), doc.wires.get(id)) {
                    let con = Contribution::of(c);
                    self.contribute(net, &con, false);
                    self.count_seq(&con, false);
                }
            }
            // The terminals a link joined are on the sides of a cut.
            Op::ModifyDevice { id, before, after } => {
                let gone = crate::connectivity::jumper_bars::changed(before, after);
                for t in crate::connectivity::jumper_bars::connection_points_named(doc, *id, gone) {
                    self.cut(&Node::ConnectionPoint(t));
                }
            }
            _ => {}
        }
    }

    /// `node` and its name group and bridged points are on the sides of a cut.
    fn cut_around(&mut self, doc: &Document, node: &Node) {
        self.cut(node);
        for m in neighbors(doc, node) {
            if !matches!(m, Node::Wire(_)) {
                self.cut(&m);
            }
        }
    }

    /// After `op` was applied to `doc`: what it joined. See [`Connectivity::before_op`].
    pub(crate) fn after_op(&mut self, doc: &Document, op: &Op) {
        self.sides.forget();
        for t in Self::inside_points(doc, op) {
            self.ensure(doc, Node::ConnectionPoint(t));
        }
        match op {
            Op::CreateWire { id, .. } => self.ensure(doc, Node::Wire(*id)),
            Op::AddConnectionPoint { id, .. } => self.ensure(doc, Node::ConnectionPoint(*id)),
            Op::AddRoute { id, .. } | Op::ModifyRoute { id, .. } => self.ensure(doc, Node::Route(*id)),
            Op::CreateAid { id, aid } | Op::DeleteAid { id, aid } => {
                self.name_groups(doc, continuation_key(aid));
                if matches!(op, Op::CreateAid { .. }) {
                    for t in Self::connection_points_of(doc, *id) {
                        self.ensure(doc, t);
                    }
                }
            }
            Op::ModifyAid { id, before, after } if joins_differ(before, after) => {
                // The old group may be gone, the new one may be new.
                self.name_groups(doc, continuation_key(before));
                self.name_groups(doc, continuation_key(after));
                for t in Self::connection_points_of(doc, *id) {
                    self.ensure(doc, t);
                }
            }
            Op::ModifyWire { id, .. } => {
                if let (Some(net), Some(c)) = (self.node_net.get(&Node::Wire(*id)).copied(), doc.wires.get(id)) {
                    let con = Contribution::of(c);
                    self.contribute(net, &con, true);
                    self.count_seq(&con, true);
                }
            }
            Op::ModifyDevice { id, before, after } => {
                let made = crate::connectivity::jumper_bars::changed(after, before);
                for t in crate::connectivity::jumper_bars::connection_points_named(doc, *id, made) {
                    self.ensure(doc, Node::ConnectionPoint(t));
                }
            }
            _ => {}
        }
    }

    /// Bring the name group `key` in line with the name index: a group with no continuation left
    /// is removed (its net suspect), a new one is added and joined.
    fn name_groups(&mut self, doc: &Document, key: Option<String>) {
        let Some(k) = key else { return };
        let node = Node::Name(k);
        if present(doc, &node) {
            self.ensure(doc, node);
        } else {
            self.remove(doc, None, &node);
        }
    }

    /// Split every suspect net that fell apart (see the module docs). Cost: about twice the parts
    /// that fell off; a net that did not split costs at most its size.
    pub fn settle(&mut self, doc: &Document) {
        self.sides.forget();
        let suspects = std::mem::take(&mut self.suspect);
        for (id, frontier) in suspects {
            if !self.nets.contains_key(&id) {
                continue;
            }
            let mut seen = BTreeSet::new();
            let frontier: Vec<Node> = frontier.into_iter().filter(|n| self.node_net.get(n) == Some(&id) && seen.insert(n.clone())).collect();
            if frontier.len() < 2 {
                continue;
            }
            if !self.split_from(doc, id, frontier) {
                self.walk_all(doc, id);
            }
        }
    }

    /// The interleaved searches of [`Connectivity::settle`] in net `id` from `frontier` (two or
    /// more of its nodes). Returns `false` when they could not decide (never expected), so the
    /// caller walks the whole net.
    fn split_from(&mut self, doc: &Document, id: NetKey, frontier: Vec<Node>) -> bool {
        let k = frontier.len();
        let mut parent: Vec<usize> = (0..k).collect();
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            let mut guard = 0usize;
            while let Some(&p) = parent.get(x) {
                if p == x || guard > parent.len() {
                    break;
                }
                x = p;
                guard += 1;
            }
            x
        }
        let mut owner: HashMap<Node, usize> = HashMap::new();
        let mut queues: Vec<VecDeque<Node>> = vec![VecDeque::new(); k];
        let mut members: Vec<Vec<Node>> = vec![Vec::new(); k];
        let mut done = vec![false; k];
        for (i, n) in frontier.into_iter().enumerate() {
            owner.insert(n.clone(), i);
            if let (Some(q), Some(m)) = (queues.get_mut(i), members.get_mut(i)) {
                q.push_back(n.clone());
                m.push(n);
            }
        }
        loop {
            // The running searches; the one with the least done and the cheapest next node takes the
            // next step, so a part of one wire runs out before a hub of many is opened.
            let running: Vec<usize> = (0..k).filter(|i| parent.get(*i) == Some(i) && !done.get(*i).copied().unwrap_or(true)).collect();
            if running.len() <= 1 {
                break;
            }
            let cost = |i: usize| {
                let next = queues.get(i).and_then(VecDeque::front).map_or(0, |n| degree(doc, n));
                members.get(i).map_or(0, Vec::len).saturating_add(next)
            };
            let Some(r) = running.iter().copied().min_by_key(|i| cost(*i)) else { break };
            let Some(n) = queues.get_mut(r).and_then(VecDeque::pop_front) else {
                if let Some(d) = done.get_mut(r) {
                    *d = true;
                }
                continue;
            };
            for m in neighbors(doc, &n) {
                if self.node_net.get(&m) != Some(&id) {
                    continue;
                }
                let me = find(&mut parent, r);
                match owner.get(&m).copied() {
                    None => {
                        owner.insert(m.clone(), me);
                        if let (Some(q), Some(v)) = (queues.get_mut(me), members.get_mut(me)) {
                            q.push_back(m.clone());
                            v.push(m);
                        }
                    }
                    Some(j) => {
                        let other = find(&mut parent, j);
                        if other == me {
                            continue;
                        }
                        // They met: one part. The smaller search moves into the larger.
                        let (small, large) =
                            if members.get(me).map_or(0, Vec::len) < members.get(other).map_or(0, Vec::len) { (me, other) } else { (other, me) };
                        let q = queues.get_mut(small).map(std::mem::take).unwrap_or_default();
                        let v = members.get_mut(small).map(std::mem::take).unwrap_or_default();
                        if let (Some(lq), Some(lv)) = (queues.get_mut(large), members.get_mut(large)) {
                            lq.extend(q);
                            lv.extend(v);
                        }
                        if let Some(p) = parent.get_mut(small) {
                            *p = large;
                        }
                        let d = done.get(small).copied().unwrap_or(false) && done.get(large).copied().unwrap_or(false);
                        if let Some(x) = done.get_mut(large) {
                            *x = d;
                        }
                    }
                }
            }
        }
        let roots: Vec<usize> = (0..k).filter(|i| parent.get(*i) == Some(i)).collect();
        let running: Vec<usize> = roots.iter().copied().filter(|i| !done.get(*i).copied().unwrap_or(true)).collect();
        // The part that keeps the net: the one still running (it holds every node not searched);
        // when every search finished, the largest.
        let keep = match running.as_slice() {
            [one] => *one,
            [] => {
                let searched: usize = roots.iter().map(|i| members.get(*i).map_or(0, Vec::len)).sum();
                if searched != self.nets.get(&id).map_or(0, NetData::len) {
                    return false;
                }
                match roots.iter().copied().max_by_key(|i| members.get(*i).map_or(0, Vec::len)) {
                    Some(r) => r,
                    None => return true,
                }
            }
            _ => return false,
        };
        for r in roots {
            if r == keep {
                continue;
            }
            let part = members.get_mut(r).map(std::mem::take).unwrap_or_default();
            let new = self.fresh();
            self.nets.insert(new, NetData::default());
            for n in &part {
                self.relabel(doc, n, new);
            }
        }
        true
    }

    /// Walk the whole of net `id` and split it into its parts (the fallback of
    /// [`Connectivity::settle`]).
    fn walk_all(&mut self, doc: &Document, id: NetKey) {
        {
            let Some(net) = self.nets.get(&id) else { return };
            let members = net.nodes();
            let mut seen: BTreeSet<Node> = BTreeSet::new();
            let mut parts: Vec<Vec<Node>> = Vec::new();
            for start in members {
                if seen.contains(&start) {
                    continue;
                }
                let mut part = Vec::new();
                let mut stack = vec![start.clone()];
                seen.insert(start);
                while let Some(n) = stack.pop() {
                    for m in neighbors(doc, &n) {
                        // Only this net's members: a neighbour elsewhere would be a missed join.
                        if self.node_net.get(&m) == Some(&id) && seen.insert(m.clone()) {
                            stack.push(m);
                        }
                    }
                    part.push(n);
                }
                parts.push(part);
            }
            if parts.len() < 2 {
                return;
            }
            // The largest part keeps the identity (ties: the first found).
            let keep = parts.iter().enumerate().max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.cmp(&a.0)));
            let keep = keep.map_or(0, |(i, _)| i);
            for (i, part) in parts.into_iter().enumerate() {
                if i == keep {
                    continue;
                }
                let new = self.fresh();
                self.nets.insert(new, NetData::default());
                for n in &part {
                    self.relabel(doc, n, new);
                }
            }
        }
    }

    /// After `op` failed its preconditions (nothing in the document changed): undo what
    /// [`Connectivity::before_op`] did.
    pub(crate) fn repair(&mut self, doc: &Document, op: &Op) {
        match op {
            Op::DeleteWire { id, .. } => self.ensure(doc, Node::Wire(*id)),
            Op::RemoveConnectionPoint { id, .. } => self.ensure(doc, Node::ConnectionPoint(*id)),
            Op::RemoveRoute { id, .. } => self.ensure(doc, Node::Route(*id)),
            _ => self.after_op(doc, op),
        }
    }

    /// Whether every cut has been settled.
    pub fn is_settled(&self) -> bool {
        self.suspect.is_empty()
    }

    /// The net of `node`.
    pub fn net_of(&self, node: &Node) -> Option<NetKey> {
        self.node_net.get(node).copied()
    }

    /// The net of conductor `c`.
    pub fn net_of_conductor(&self, c: WireId) -> Option<NetKey> {
        self.net_of(&Node::Wire(c))
    }

    /// The net of terminal `t`.
    pub fn net_of_connection_point(&self, t: ConnectionPointId) -> Option<NetKey> {
        self.net_of(&Node::ConnectionPoint(t))
    }

    /// Net `id`'s members and counts.
    pub fn net(&self, id: NetKey) -> Option<&NetData> {
        self.nets.get(&id)
    }

    /// Every net, in no particular order.
    pub fn nets(&self) -> impl Iterator<Item = (NetKey, &NetData)> {
        self.nets.iter().map(|(k, v)| (*k, v))
    }

    /// How many nets there are.
    pub fn len(&self) -> usize {
        self.nets.len()
    }

    /// Whether there are no nets.
    pub fn is_empty(&self) -> bool {
        self.nets.is_empty()
    }

    /// The nets whose conductors carry wire number `number`, with how many of them carry it.
    pub fn nets_numbered(&self, number: &str) -> impl Iterator<Item = (NetKey, u32)> + '_ {
        self.by_number.get(number).into_iter().flat_map(|m| m.iter().map(|(k, v)| (*k, *v)))
    }

    /// Every wire number in use, in order, with the nets carrying it.
    pub fn numbers(&self) -> impl Iterator<Item = (&str, &BTreeMap<NetKey, u32>)> {
        self.by_number.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The next free sequence number after prefix `prefix`: the highest used plus one (gaps are
    /// never filled).
    pub fn next_in(&self, prefix: &str) -> u64 {
        self.seqs.get(prefix).and_then(|m| m.keys().next_back()).map_or(1, |n| n.saturating_add(1))
    }

    /// The nets as comparable sets of members, sorted.
    fn partition(&self) -> Vec<(Vec<ConnectionPointId>, Vec<WireId>, Vec<String>, Vec<RouteId>)> {
        let mut out: Vec<_> = self.nets.values().map(NetData::members).collect();
        out.sort();
        out
    }

    /// Whether this holds what `other` (a fresh build) does: [`Connectivity::differs_from`] without the words, in one
    /// walk that pairs the nets off, for every merge and opening.
    pub(crate) fn agrees_with(&self, other: &Connectivity) -> bool {
        if !self.suspect.is_empty() || self.node_net.len() != other.node_net.len() || self.nets.len() != other.nets.len() {
            return false;
        }
        // As many nets on both sides and each of ours in one of theirs: the pairs are one to one.
        let mut pairs: HashMap<NetKey, NetKey> = HashMap::with_capacity(self.nets.len());
        for (node, ours) in &self.node_net {
            let Some(theirs) = other.node_net.get(node) else { return false };
            if pairs.insert(*ours, *theirs).is_some_and(|t| t != *theirs) {
                return false;
            }
        }
        let same_nets = pairs.iter().all(|(a, b)| matches!((self.nets.get(a), other.nets.get(b)), (Some(x), Some(y)) if x == y));
        let same_numbers =
            self.by_number.len() == other.by_number.len()
                && self.by_number.iter().zip(&other.by_number).all(|((k, a), (l, b))| {
                    k == l && a.len() == b.len() && a.iter().all(|(net, n)| pairs.get(net).is_some_and(|t| b.get(t) == Some(n)))
                });
        pairs.len() == self.nets.len() && same_nets && same_numbers && self.seqs == other.seqs
    }

    /// Where this differs from `other` (a fresh build), in words; `None` when the nets, their
    /// counts and the indexes are the same.
    pub fn differs_from(&self, other: &Connectivity) -> Option<String> {
        if !self.suspect.is_empty() {
            return Some(format!("{} nets are not settled", self.suspect.len()));
        }
        if self.partition() != other.partition() {
            return Some("the nets have different members".into());
        }
        let counts = |c: &Connectivity| {
            let mut v: Vec<_> = c.nets.values().map(|n| (n.members(), n.numbers.clone(), n.fixed.clone(), n.potentials.clone())).collect();
            v.sort();
            v
        };
        if counts(self) != counts(other) {
            return Some("the nets' counted numbers or potentials differ".into());
        }
        let numbers = |c: &Connectivity| {
            c.by_number
                .iter()
                .map(|(k, m)| {
                    let mut v: Vec<_> = m.iter().filter_map(|(n, x)| c.nets.get(n).map(|d| (d.members(), *x))).collect();
                    v.sort();
                    (k.clone(), v)
                })
                .collect::<Vec<_>>()
        };
        if numbers(self) != numbers(other) {
            return Some("the number index differs".into());
        }
        if self.seqs != other.seqs {
            return Some("the sequence index differs".into());
        }
        for (node, id) in &self.node_net {
            let listed = self.nets.get(id).is_some_and(|n| match node {
                Node::ConnectionPoint(t) => n.connection_points.contains(t),
                Node::Wire(c) => n.wires.contains(c),
                Node::Name(k) => n.names.contains(k),
                Node::Route(r) => n.routes.contains(r),
            });
            if !listed {
                return Some(format!("{node:?} is labelled with a net that does not list it"));
            }
        }
        if self.node_net.len() != other.node_net.len() {
            return Some("a different number of nodes".into());
        }
        None
    }
}
