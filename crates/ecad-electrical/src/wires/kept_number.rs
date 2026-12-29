//! What an edit that joins numbered nets did to their numbers: the one the net keeps and the ones no wire carries any
//! more ([`ecad_model::connectivity::wiring`] chooses). Read from the edit's ops and the nets before and after.
//!
//! Excludes: choosing the number, and joins of nets with one number or none (nothing to say).

use std::collections::BTreeSet;

use ecad_model::connectivity::{Node, continuation_key};
use ecad_model::{DeviceType, Document, Op, Route, RouteEnd};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The number a joined net keeps, and the numbers it gave up.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct KeptNumber {
    /// The net's number now.
    pub number: String,
    /// The numbers dropped: no wire carries them any more.
    pub dropped: Vec<String>,
    /// The same in words.
    pub message: String,
}

/// The nets an edit reaches and the numbers they carry before it.
#[derive(Debug, Default)]
pub struct NumbersBefore {
    /// Each place the edit reaches, with its net's numbers.
    places: Vec<(Node, BTreeSet<String>)>,
}

impl NumbersBefore {
    /// The nets `ops` reach in `doc`, the document before them.
    pub fn of(doc: &Document, ops: &[Op]) -> NumbersBefore {
        let mut nodes = BTreeSet::new();
        let route = |r: &Route, nodes: &mut BTreeSet<Node>| {
            nodes.extend(r.ends.iter().filter_map(|e| match e {
                RouteEnd::Point(t) => Some(Node::ConnectionPoint(*t)),
                RouteEnd::On { route, .. } => Some(Node::Route(*route)),
                RouteEnd::Free => None,
            }));
        };
        let linked = |aid: &ecad_model::Aid| -> Vec<Node> {
            aid.continuation_link().into_iter().flat_map(|a| doc.connection_points_of(a)).map(|(t, _)| Node::ConnectionPoint(t)).collect()
        };
        for op in ops {
            match op {
                Op::AddRoute { route: r, .. } => route(r, &mut nodes),
                Op::ModifyRoute { id, after, .. } => {
                    nodes.insert(Node::Route(*id));
                    route(after, &mut nodes);
                }
                Op::RemoveRoute { route: r, .. } => route(r, &mut nodes),
                Op::CreateAid { aid, .. } => {
                    nodes.extend(continuation_key(aid).map(Node::Name));
                    nodes.extend(linked(aid));
                }
                Op::ModifyAid { id, after, .. } => {
                    nodes.extend(doc.connection_points_of(*id).map(|(t, _)| Node::ConnectionPoint(t)));
                    nodes.extend(continuation_key(after).map(Node::Name));
                    nodes.extend(linked(after));
                }
                // A jumper bar added or changed joins its terminal blocks.
                Op::ModifyDevice { id, before, after } => {
                    if let (DeviceType::TerminalStrip(a), DeviceType::TerminalStrip(b)) = (&before.device_type, &after.device_type)
                        && a.jumper_bars != b.jumper_bars
                    {
                        nodes.extend(doc.connection_points_of(*id).map(|(t, _)| Node::ConnectionPoint(t)));
                    }
                }
                _ => {}
            }
        }
        let conn = doc.connectivity();
        let numbers = |n: &Node| {
            let net = conn.net_of(n).and_then(|k| conn.net(k))?;
            let v: BTreeSet<String> = net.numbers.keys().cloned().collect();
            (!v.is_empty()).then_some(v)
        };
        NumbersBefore { places: nodes.into_iter().filter_map(|n| numbers(&n).map(|v| (n, v))).collect() }
    }

    /// What the edit did to them, in `doc` as it left it; `None` when no number was dropped for another.
    pub fn kept(&self, doc: &Document) -> Option<KeptNumber> {
        let conn = doc.connectivity();
        let mut kept: Option<String> = None;
        let mut dropped = BTreeSet::new();
        for (node, was) in &self.places {
            let Some(net) = conn.net_of(node).and_then(|k| conn.net(k)) else { continue };
            // The number of another net the edit reached: a number it was given anew is not a join.
            let Some(now) = net.numbers.keys().find(|n| self.places.iter().any(|(_, v)| v.contains(*n))) else { continue };
            let gone = was.iter().filter(|n| !net.numbers.contains_key(*n) && conn.nets_numbered(n).next().is_none());
            for n in gone {
                kept.get_or_insert_with(|| now.clone());
                dropped.insert(n.clone());
            }
        }
        let number = kept?;
        let dropped: Vec<String> = dropped.into_iter().collect();
        let verb = if dropped.len() == 1 { "is" } else { "are" };
        let message = format!("Joined: the net keeps wire number {number}; {} {verb} dropped.", dropped.join(", "));
        Some(KeptNumber { number, dropped, message })
    }
}
