//! `pointnotused`: mark a connection point of a device not used, or take the mark off. A marked point is not listed as
//! unconnected, and a small cross is drawn on it.
//!
//! # Semantics
//! - The mark counts while nothing is on the point. A wire drawn there is a wire as any other: the cross goes, and comes
//!   back when the wire is taken off.
//! - A terminal shows one point on several sides; the mark is on all of them and one cross is drawn.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{ConnectionPoint, Document, Form, Op, PageId, Pt, RepresentationId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::point_wires::points_named;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::references::devices::table::{Part, Shape};

pub use crate::devices::points::{stands_open, wired};

/// Marks a connection point nothing will be wired to: Checks no longer lists it as not connected, and the page shows a
/// small cross on it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PointnotusedParams {
    /// The device, by tag or ID (`-K01`).
    pub device: String,
    /// The connection point, by its label (`14`, `+`).
    pub point: String,
    /// `true` (when left out) marks it, `false` takes the mark off.
    #[serde(default = "yes")]
    pub not_used: bool,
}

fn yes() -> bool {
    true
}

/// What `pointnotused` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PointnotusedReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The point as people write it (`-K01:14`).
    pub point: String,
    /// Whether it is marked now.
    pub not_used: bool,
}
impl Reply for PointnotusedReply {}

/// `pointnotused`: mark a connection point not used.
pub enum Pointnotused {}
impl Request for Pointnotused {
    const ID: &'static str = "pointnotused";
    type Params = PointnotusedParams;
    type Reply = PointnotusedReply;
}

impl Generic for Pointnotused {
    const TITLE: &'static str = "Point Not Used";

    fn run(p: PointnotusedParams, cx: &mut Cx<'_>) -> Result<Outcome<PointnotusedReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let ts = points_named(cx.doc, c, &p.point)?;
        let shown = format!("{}:{}", crate::devices::tags::tag_words(cx.doc, c), p.point.trim());
        if p.not_used && ts.iter().any(|t| wired(cx.doc, *t)) {
            return Err(CmdError::refused(format!("{shown} has a wire on it, so it is used.")));
        }
        let ops: Vec<Op> = ts
            .iter()
            .filter_map(|t| Some((*t, cx.doc.connection_points().get(t).filter(|x| x.not_used != p.not_used)?)))
            .map(|(id, x)| Op::ModifyConnectionPoint { id, before: x.clone(), after: ConnectionPoint { not_used: p.not_used, ..x.clone() } })
            .collect();
        let label = if p.not_used { format!("Mark {shown} not used") } else { format!("Take the not used mark off {shown}") };
        let reply = PointnotusedReply { changed: !ops.is_empty(), point: shown, not_used: p.not_used };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}

/// The first index of a cross's lines among its symbol's derived parts (clear of its reference parts and level marks).
pub const CROSS_INDEX: u32 = 1 << 21;
/// Half the width of the cross, in millimetres.
const HALF: f64 = 1.0;

/// The crosses on `page`: one on each connection point marked not used that nothing is on, derived on every draw.
pub fn crosses_on_page(doc: &Document, page: PageId) -> Vec<Part> {
    let marks = |r: &ecad_model::Representation| match r.subject {
        Subject::Device(c) => matches!(r.form, Form::Symbol | Form::Drawn) && doc.connection_points_of(c).any(|(_, x)| x.not_used),
        _ => false,
    };
    let reps: BTreeSet<RepresentationId> = doc.representations_on(page).filter(|(_, r)| marks(r)).map(|(id, _)| id).collect();
    if reps.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    // Each symbol's points are counted from its first index, so a point's lines keep theirs whatever else is marked.
    let mut next: BTreeMap<RepresentationId, u32> = BTreeMap::new();
    for (t, rep, at) in connection_point_positions(doc, page).into_iter().filter(|(_, rep, _)| reps.contains(rep)) {
        let index = next.entry(rep).or_insert(CROSS_INDEX);
        let first = *index;
        *index += 2;
        if !doc.connection_points().get(&t).is_some_and(|x| x.not_used) || !stands_open(doc, t) {
            continue;
        }
        for (index, up) in [(first, HALF), (first + 1, -HALF)] {
            let (a, b) = (Pt { x: at.x - HALF, y: at.y - up }, Pt { x: at.x + HALF, y: at.y + up });
            if a.is_finite() && b.is_finite() {
                out.push(Part { rep, index, shape: Shape::Line(a, b), aci: None, row: None, bar: false, place: false });
            }
        }
    }
    out
}
