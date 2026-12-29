//! What the PLC tool puts down next: a slot, with which of its channels and which way up, or a node as its overview. A session default of the
//! project, so the tool card and what is typed at the prompt set the same thing, and the slot under the pointer follows it.

use ecad_electrical::CmdError;
use ecad_electrical::plc::channels::first_number;
use ecad_electrical::plc::commands::page::{self as rules, PageSlot, left_of};
use ecad_electrical::plc::node::{self, NodeRef, SlotType, slots_of};
use ecad_model::{DeviceId, Document, PageId};

use crate::plc::commands::place::Edge;

/// The answer that makes what [`Choice::make`] says. It is the card's, not one of the words the prompt offers: a running
/// tool commits its own edits, and nothing beside it may.
pub const MAKE: &str = "Make";

/// What is made on the card.
#[derive(Debug, Clone, PartialEq)]
pub enum Make {
    /// A node, started by a CPU or a bus coupler.
    Node(SlotType),
    /// The next slot of the node chosen, with these channels as typed (`32`, `4 DI, 2 DQ`); none: as many as is usual for
    /// its type.
    Slot(SlotType, Option<String>),
}

/// What a click puts down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Puts {
    /// The slot chosen, with its channels.
    #[default]
    Slot,
    /// The node chosen, as its overview.
    Node,
}

/// What goes down next.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    pub puts: Puts,
    pub node: Option<DeviceId>,
    pub slot: Option<DeviceId>,
    /// The channels to put down, first and last, by index; none: as many as a sheet takes.
    pub points: Option<(u32, u32)>,
    /// The edge the terminals stand on; none: as the project's settings say.
    pub edge: Option<Edge>,
    pub make: Option<Make>,
}

/// The slot that goes down next, with the choice worked out on a page.
#[derive(Debug, Clone)]
pub struct Next {
    pub slot: PageSlot,
    /// The channels, first and last, by index; none for a slot without channels to draw.
    pub points: Option<(u32, u32)>,
    pub edge: Edge,
    /// The number its first channel is shown with.
    pub first: u32,
}

impl Next {
    /// Its channels as shown, `1-16`.
    pub fn points_words(&self) -> Option<String> {
        self.points.map(|(a, b)| format!("{}-{}", a + self.first, b + self.first))
    }
}

impl Choice {
    /// Take `node`, and its first slot with something still to draw.
    pub fn take_node(&mut self, doc: &Document, node: Option<DeviceId>) {
        let slot = slots_of(doc, node).into_iter().find(|c| left_of(doc, *c).is_some());
        *self = Choice { puts: self.puts, node, slot, ..Choice::default() };
    }

    /// Take `slot`, whole and the way the project's settings say.
    pub fn take_slot(&mut self, doc: &Document, slot: DeviceId) {
        let node = match node::node_ref(doc, slot) {
            NodeRef::Node(n) => Some(n),
            _ => None,
        };
        *self = Choice { node, slot: Some(slot), ..Choice::default() };
    }

    /// Keep to what the project has now: a node or slot that is gone is forgotten, and without a node the one of the slot
    /// placed last, or else the only one or the first, is taken.
    pub(crate) fn follow(&mut self, doc: &Document, last: Option<DeviceId>) {
        self.slot = self.slot.filter(|c| doc.devices().contains_key(c));
        if self.node.is_some_and(|n| doc.devices().contains_key(&n)) || self.slot.is_some() {
            return;
        }
        let of_last = last.and_then(|c| match node::node_ref(doc, c) {
            NodeRef::Node(n) => Some(n),
            _ => None,
        });
        self.take_node(doc, of_last.or_else(|| node::nodes(doc).into_iter().next()));
    }

    /// The node that goes down as its overview; none while a slot does, or while the project has no such node.
    pub fn overview(&self, doc: &Document) -> Option<DeviceId> {
        self.node.filter(|n| self.puts == Puts::Node && doc.devices().contains_key(n))
    }

    /// The slot that goes down on `page` with this choice; none while a node does, and while no slot with something to draw is chosen.
    pub fn next(&self, doc: &Document, page: PageId) -> Option<Next> {
        if self.puts == Puts::Node {
            return None;
        }
        let slot = left_of(doc, self.slot?)?;
        let given = self.points.filter(|(a, b)| slot.missing.iter().any(|i| (*a..=*b).contains(i)));
        let points = given.or_else(|| rules::first_part(doc, page, &slot).ok().flatten());
        let edge = self.edge.filter(|_| slot.n > 0).unwrap_or_else(|| Edge::of(rules::stand_now(doc, &slot)));
        Some(Next { points, edge, first: first_number(doc, slot.slot), slot })
    }

    /// The channels a person typed, `1-16`, `1 to 16` or `all`, for the slot chosen.
    ///
    /// # Errors
    /// Not two of its channels, or none of them is left to place.
    pub fn read_points(&self, doc: &Document, text: &str) -> Result<(u32, u32), CmdError> {
        let slot = self.slot.and_then(|c| left_of(doc, c)).ok_or(CmdError::refused("Choose a slot with channels still to place."))?;
        if slot.n == 0 {
            return Err(CmdError::refused(format!("{} has no channels.", slot.tag)));
        }
        let (first, last) = (first_number(doc, slot.slot), slot.n - 1);
        let t = text.trim().to_ascii_lowercase();
        if t == "all" {
            return Ok((0, last));
        }
        let (a, b) = t.split_once('-').or_else(|| t.split_once("to")).or_else(|| t.split_once("..")).unwrap_or((&t, &t));
        let index = |x: &str| x.trim().parse::<u32>().ok().and_then(|n| n.checked_sub(first)).filter(|i| *i <= last);
        let (Some(a), Some(b)) = (index(a), index(b)) else {
            return Err(CmdError::refused(format!(
                "Type two channels of {}, {first} to {}, such as {first}-{}, or All.",
                slot.tag,
                first + last,
                first + last.min(15)
            )));
        };
        let range = (a.min(b), a.max(b));
        rules::part(doc, &slot, range).map(|_| range)
    }
}
