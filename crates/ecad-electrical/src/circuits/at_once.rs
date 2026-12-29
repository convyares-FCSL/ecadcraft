//! What feeds a conductor at once: the protective devices and supplies whose current can run in it together.
//!
//! # Semantics
//! - Where the ways of two sources of the load tree meet, what follows can carry what both let through. A source is
//!   **fed through** a wire when something it feeds is past the wire, seen from its own outputs: a load, another source, or
//!   anything the drawing does not follow. The lead of one breaker up to the place they meet has nothing of the other's past
//!   it, so it stays that breaker's alone.
//! - A source that another one of them feeds is left out: a breaker with a contact round it adds nothing to the one above it.
//! - Which contacts are closed is not known: ways that are never closed together count as if they were. Only devices whose
//!   line sides are on different potentials are told apart ([`Fed::on`]), as those can't be joined.
//! - A wire not listed is on a net of one source, or has nothing past it.
//!
//! One search of each source that shares a net with another, over the nets of its own walk.
//!
//! Excludes: what the devices are rated and what that makes of the wire ([`super::protection`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::paths::Paths;
use ecad_model::connectivity::wiring;
use ecad_model::{ConnectionPointId, DeviceType, NetKey, Node as On, PotentialId, WireId};

use super::graph::Graph;
use super::links::Links;
use super::load_tree::{self, LoadTree, SourceKey, To, Walk};
use super::trace::{self, Step};
use super::wire_loads::{Directions, Node};

/// One of the sources that feed a wire.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Fed {
    pub(super) by: SourceKey,
    /// The potentials the line side of a protective device is on; none when they have no name, and for a supply.
    pub(super) on: BTreeSet<PotentialId>,
}

/// The sources that feed each wire of a net that more than one of them comes to.
pub(super) type AtOnce = BTreeMap<WireId, Arc<[Fed]>>;

/// Of each wire where the ways of several sources of `tree` meet, those that feed it: of every net, or of the nets `on` alone.
pub(super) fn of(doc: &Paths<'_>, tree: &LoadTree, links: &Links, directions: &mut Directions<'_>, on: Option<&BTreeSet<NetKey>>) -> AtOnce {
    let several = |n: &NetKey| links.count_on(*n) > 1;
    let shared: BTreeSet<NetKey> = match on {
        Some(on) => on.iter().copied().filter(several).collect(),
        None => links.nets().filter(several).collect(),
    };
    let sources: BTreeSet<&SourceKey> = shared.iter().flat_map(|n| links.on(*n)).collect();
    let mut by: BTreeMap<WireId, Vec<&SourceKey>> = BTreeMap::new();
    for key in sources {
        if let Some((_, walk)) = tree.sources.get(key) {
            for w in fed_through(doc, key, walk, &shared, directions) {
                by.entry(w).or_default().push(key);
            }
        }
    }
    // Most wires past one meeting place have the same ones.
    let mut known: BTreeMap<Vec<&SourceKey>, Arc<[Fed]>> = BTreeMap::new();
    let mut under: BTreeMap<&SourceKey, BTreeSet<&SourceKey>> = BTreeMap::new();
    let mut on: BTreeMap<&SourceKey, BTreeSet<PotentialId>> = BTreeMap::new();
    let mut out = AtOnce::new();
    for (w, keys) in by {
        let fed = known.entry(keys).or_insert_with_key(|keys| {
            for k in keys {
                under.entry(k).or_insert_with(|| fed_by(tree, k));
                on.entry(k).or_insert_with(|| line_side(doc, tree, k));
            }
            let below: BTreeSet<&SourceKey> = keys.iter().filter_map(|k| under.get(k)).flatten().copied().collect();
            let mut first: Vec<&SourceKey> = keys.iter().copied().filter(|k| !below.contains(k)).collect();
            // They feed each other.
            if first.is_empty() {
                first.clone_from(keys);
            }
            first.into_iter().map(|k| Fed { by: k.clone(), on: on.get(k).cloned().unwrap_or_default() }).collect()
        });
        out.insert(w, fed.clone());
    }
    out
}

/// The wires on the nets `shared` that source `key` feeds something through, by its walk.
fn fed_through(doc: &Paths<'_>, key: &SourceKey, walk: &Walk, shared: &BTreeSet<NetKey>, directions: &mut Directions<'_>) -> Vec<WireId> {
    let conn = doc.connectivity();
    let mut g: Graph<Node> = Graph::default();
    let start = g.place(Node::Output);
    let mut wires: Vec<(WireId, usize)> = Vec::new();
    let mut fed: BTreeSet<ConnectionPointId> = BTreeSet::new();
    for n in &walk.nets {
        let Some(net) = conn.net(*n) else { continue };
        let at = walk.at.get(n).map(Vec::as_slice).unwrap_or_default();
        for w in &net.wires {
            let Some([a, b]) = doc.wires().get(w).map(|x| x.ends) else { continue };
            let join = g.join(Node::Point(a), Node::Point(b));
            if shared.contains(n) {
                wires.push((*w, join));
            }
        }
        for (a, b) in directions.without_wire(net, at) {
            g.join(a, b);
        }
        for (t, to) in at {
            match to {
                To::Output => {
                    g.join(Node::Output, Node::Point(*t));
                }
                To::Net(_, x) => {
                    g.join(Node::Point(*t), Node::Point(*x));
                }
                To::Load(_) | To::Source(_) | To::LeftOut => {
                    fed.insert(*t);
                }
                To::Point(_) => {}
            }
        }
        fed.extend(net.connection_points.iter().filter(|t| walk.ends.contains_key(t) && not_followed(doc, key, **t)));
    }
    let found = g.search(start, &BTreeSet::new());
    // How many of what is fed come before each place.
    let mut before = vec![0usize];
    for p in found.names_in(&(0..usize::MAX)) {
        let here = matches!(p, Node::Point(t) if fed.contains(&t));
        before.push(before.last().copied().unwrap_or_default() + usize::from(here));
    }
    let upto = |i: usize| before.get(i).copied().unwrap_or_default();
    // One the search did not come to is joined in a way that is not known here, so it counts.
    let feeds = |join: usize| found.over(join).is_none_or(|o| upto(o.past.end) > upto(o.past.start));
    wires.into_iter().filter(|(_, join)| feeds(*join)).map(|(w, _)| w).collect()
}

/// Whether point `t`, where a walk of source `key` ends, may lead on to something: not the output of another source, nor a
/// terminal with nothing drawn past it.
fn not_followed(doc: &Paths<'_>, key: &SourceKey, t: ConnectionPointId) -> bool {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()).filter(|c| *c != key.device) else { return false };
    if ecad_model::connectivity::source::supply_output(doc, t).is_some() {
        return false;
    }
    match trace::step(doc, t) {
        Step::Found(..) => false,
        Step::Stop => true,
        Step::Cross(to) => to.is_empty() && !matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::TerminalStrip(_))),
    }
}

/// The sources that `key` feeds, by others or not, itself left out.
fn fed_by<'a>(tree: &'a LoadTree, key: &'a SourceKey) -> BTreeSet<&'a SourceKey> {
    let branches = |k: &SourceKey| tree.sources.get(k).into_iter().flat_map(|(_, w)| &w.branches);
    let mut left: Vec<&SourceKey> = branches(key).collect();
    let mut out = BTreeSet::new();
    while let Some(k) = left.pop() {
        if k != key && out.insert(k) {
            left.extend(branches(k));
        }
    }
    out
}

/// The potentials named on the line side of source `key`, when it is a protective device.
fn line_side(doc: &Paths<'_>, tree: &LoadTree, key: &SourceKey) -> BTreeSet<PotentialId> {
    let Some((ty, _)) = tree.sources.get(key).filter(|(ty, _)| ty.passes_through()) else { return BTreeSet::new() };
    let conn = doc.connectivity();
    let nets = load_tree::supply_side(doc, key, *ty).into_iter().filter_map(|t| conn.net(conn.net_of(&On::ConnectionPoint(t))?));
    nets.filter_map(|net| wiring::net_potential(doc, net).id).collect()
}
