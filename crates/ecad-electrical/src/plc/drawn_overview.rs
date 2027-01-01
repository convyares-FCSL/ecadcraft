//! A PLC node's overview on a drawn page: its slots side by side, each with its type, its tag and the page it is drawn on.
//!
//! # Semantics
//! - It is a drawing aid ([`ecad_model::Aid::Overview`]) naming the node, drawn as one point with role
//!   [`ecad_model::Role::NodeOverview`]: the top left corner of the first slot; the heading is above it. The tiles are those of the PLC nodes page
//!   ([`super::overview`]), read from the node each time the page is drawn, so nothing of a slot is stored with it.
//! - It connects no wire and is no symbol of the node: nothing counts it, numbers it or refers to it.
//! - It goes with its node. Where a node goes without it, as in a merge, it says `?`.
//! - Update map ([`pages_touched`]): what reaches a node or one of its slots redraws the pages of that node's overview; what
//!   moves addresses, those of the nodes of the same CPU too.
//!
//! Excludes: how the tiles are drawn, which is the engine's.

use std::collections::BTreeSet;

use ecad_model::connectivity::{NetKey, name_key};
use ecad_model::document::effect::Effect;
use ecad_model::objects::aid::NodeOverview;
use ecad_model::{
    Aid, AidId, Device, DeviceId, DeviceType, Document, Form, IdAllocator, Item, ItemId, ItemKind, Node, ObjectRef, Op, PageId, Primitive, Pt,
    Representation, RepresentationId, Role, Style, Subject,
};

use super::node::{self, NodeRef};

/// Said for an edit of a part of an overview by itself.
pub const DERIVED: &str = "The overview is drawn from its node: change the node or its slots in PLC, or move the whole overview.";

/// A node's overview on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnOverview {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub node: DeviceId,
    /// The top left corner of its first slot.
    pub at: Pt,
}

/// The node aid `a` shows, when it is a node's overview.
pub fn node_shown(doc: &Document, a: AidId) -> Option<DeviceId> {
    doc.aids().get(&a)?.as_overview()
}

/// The overview representation `r` (`rid`) stands for, if it is one.
pub fn of_rep(doc: &Document, rid: RepresentationId, r: &Representation) -> Option<DrawnOverview> {
    let Subject::Aid(aid) = r.subject else { return None };
    let node = node_shown(doc, aid)?;
    let item = *r.items.first()?;
    match doc.items().get(&item)?.kind {
        ItemKind::Primitive(Primitive::Point { at }) if at.is_finite() => Some(DrawnOverview { aid, rep: rid, item, node, at }),
        _ => None,
    }
}

/// Whether representation `rid` is a node's overview.
pub fn is_overview(doc: &Document, rid: RepresentationId) -> bool {
    doc.representations().get(&rid).is_some_and(|r| r.role == Role::NodeOverview)
}

/// The overviews on `page`.
pub fn on_page(doc: &Document, page: PageId) -> impl Iterator<Item = DrawnOverview> + '_ {
    doc.representations_on(page).filter_map(|(rid, r)| of_rep(doc, rid, r))
}

/// The pages node `node`'s overview is on, in book order.
pub fn pages_of(doc: &Document, node: DeviceId) -> Vec<PageId> {
    let on: BTreeSet<PageId> =
        doc.overviews_of(node).into_iter().flat_map(|a| doc.representations_of(Subject::Aid(a))).map(|(_, r)| r.page).collect();
    if on.is_empty() {
        return Vec::new();
    }
    doc.page_order().iter().filter(|p| on.contains(p)).copied().collect()
}

/// How many tiles stand side by side in an overview on `page`: as many as on a PLC nodes page of its size, wherever on the
/// page it is put.
pub fn tiles_across(doc: &Document, page: PageId) -> usize {
    let (left, _, right, _) = super::sheets::page_area(doc, page);
    super::sheets::tiles_per_row(&super::sheets::Tiles::of(doc), right - left)
}

/// A new overview, and the ops that make it.
pub(crate) struct Planned {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub ops: Vec<Op>,
}

/// The ops that put node `node`'s overview on `page` with the top left corner of its first slot at `at`.
pub(crate) fn plan(ids: &mut IdAllocator, page: PageId, style: Style, node: DeviceId, at: Pt) -> Planned {
    let (aid, rep, item): (AidId, RepresentationId, ItemId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let drawn = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Aid(aid),
        page,
        form: Form::Drawn,
        role: Role::NodeOverview,
        items: vec![item],
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    };
    let ops = vec![
        Op::CreateAid { id: aid, aid: Aid::Overview(NodeOverview { node }) },
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at })) },
        Op::LinkRepresentation { id: rep, rep: drawn },
    ];
    Planned { aid, rep, item, ops }
}

/// The ops that take node `node`'s overviews off their pages, but those the edit takes off already (`gone`).
pub(crate) fn remove_ops(doc: &Document, node: DeviceId, gone: &BTreeSet<RepresentationId>) -> Vec<Op> {
    let mut ops = Vec::new();
    for a in doc.overviews_of(node) {
        let reps: Vec<_> = doc.representations_of(Subject::Aid(a)).collect();
        if reps.iter().any(|(rid, _)| gone.contains(rid)) {
            continue;
        }
        for (rid, r) in reps {
            ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
            ops.extend(r.items.iter().filter_map(|i| Some(Op::RemoveItem { id: *i, item: doc.items().get(i)?.clone() })));
        }
        ops.extend(doc.aids().get(&a).map(|aid| Op::DeleteAid { id: a, aid: aid.clone() }));
    }
    ops
}

/// The ops that make the overviews of node `from` those of `into`, which it becomes.
pub(crate) fn repoint_ops(doc: &Document, from: DeviceId, into: DeviceId) -> Vec<Op> {
    let after = Aid::Overview(NodeOverview { node: into });
    let of = doc.overviews_of(from).into_iter();
    of.filter_map(|a| Some(Op::ModifyAid { id: a, before: doc.aids().get(&a)?.clone(), after: after.clone() })).collect()
}

/// The node `c` is, or is a slot of.
fn node_of(doc: &Document, c: DeviceId) -> Option<DeviceId> {
    match node::node_ref(doc, c) {
        NodeRef::Node(n) => Some(n),
        NodeRef::Missing(_) | NodeRef::None => super::edit::node_of(doc, c).map(|_| c),
    }
}

/// The pages whose overviews `effect` changes, read in `doc`. `nets` holds the nets already gone through for this edit.
pub(crate) fn pages_touched(doc: &Document, effect: &Effect<'_>, nets: &mut BTreeSet<NetKey>) -> Vec<PageId> {
    if doc.nodes_with_overview().next().is_none() {
        return Vec::new();
    }
    let mut nodes: BTreeSet<DeviceId> = BTreeSet::new();
    // The nodes whose slots' addresses may move.
    let mut moved: BTreeSet<DeviceId> = BTreeSet::new();
    let of_rep = |r: &Representation| if let Subject::Device(c) = r.subject { node_of(doc, c) } else { None };
    let mut on_net = |n: Node, nodes: &mut BTreeSet<DeviceId>| {
        let conn = doc.connectivity();
        let Some(id) = conn.net_of(&n).filter(|id| nets.insert(*id)) else { return };
        let points = conn.net(id).into_iter().flat_map(|n| &n.connection_points);
        nodes.extend(points.filter_map(|t| doc.connection_points().get(t)?.device()).filter_map(|c| node_of(doc, c)));
    };
    match effect {
        Effect::Device { id, before, after } => {
            let named = |d: &Device| match &d.device_type {
                DeviceType::PlcSlot(m) => m.node,
                DeviceType::PlcNode(_) => Some(*id),
                _ => None,
            };
            nodes.extend(before.iter().chain(after.iter()).filter_map(|d| named(d)));
            let place = |d: &Option<&Device>| d.and_then(super::address_place);
            if place(before).is_none() || place(before) != place(after) {
                moved.extend(&nodes);
            }
        }
        Effect::DeviceDefinition { id, .. } | Effect::Prop { object: ObjectRef::Device(id), .. } => nodes.extend(node_of(doc, *id)),
        Effect::ConnectionPoint { before, after, .. } => {
            nodes.extend(before.iter().chain(after.iter()).filter_map(|t| t.device()).filter_map(|c| node_of(doc, c)));
        }
        Effect::Rep { before, after, .. } => nodes.extend(before.iter().chain(after.iter()).filter_map(|r| of_rep(r))),
        Effect::Item { id, .. } => nodes.extend(doc.representation_of_item(*id).and_then(|(_, r)| of_rep(r))),
        // The page's number and its zones are in the place each slot says.
        Effect::Page { id, .. } | Effect::Prop { object: ObjectRef::Page(id), .. } => {
            nodes.extend(doc.representations_on(*id).filter_map(|(_, r)| of_rep(r)));
        }
        // A channel is used once its net reaches another point.
        Effect::Wire { before, after, .. } => {
            for t in before.iter().chain(after.iter()).flat_map(|w| w.ends) {
                on_net(Node::ConnectionPoint(t), &mut nodes);
            }
        }
        Effect::Aid { id, before, after } => {
            doc.connection_points_of(*id).for_each(|(t, _)| on_net(Node::ConnectionPoint(t), &mut nodes));
            for name in before.iter().chain(after.iter()).filter_map(|a| a.continuation_name()) {
                on_net(Node::Name(name_key(name.as_str())), &mut nodes);
            }
        }
        // What a whole page or every page is drawn again for reaches the overviews on it with the rest.
        Effect::Prop { .. }
        | Effect::Layer { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => {}
    }
    if !moved.is_empty() {
        let cpus: BTreeSet<DeviceId> = moved.iter().map(|n| node::cpu_of(doc, *n)).collect();
        nodes.extend(doc.nodes_with_overview().filter(|n| cpus.contains(&node::cpu_of(doc, *n))));
    }
    nodes.into_iter().flat_map(|n| pages_of(doc, n)).collect()
}
