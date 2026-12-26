//! `scoot`: slide symbols and cables' marks along the wires they stand on.

use std::collections::BTreeSet;

use ecad_model::RepresentationId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::wires::scoot::{self, Stop};

/// Slides symbols (a device's, a terminal's, a continuation arrow's) and cables' marks along the wires they stand on, on the
/// 5 mm grid: the wires on both sides grow and shrink, and no connection, wire or number changes. They go together, and stop
/// before a corner, a junction, or the next symbol or cable's mark. Refused where the wires leave both up and sideways: use
/// `grab` there. A wire's number slides with `textplace` and `at`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScootParams {
    /// The symbols and cables' marks, by the IDs of their drawings on the active page.
    pub representations: Vec<RepresentationId>,
    /// How far along the wires, in the drawing's unit: to the right or up, or below 0 to the left or down.
    pub by: f64,
}

/// What `scoot` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ScootReply {
    /// Whether anything changed.
    pub changed: bool,
    /// How far they went, across and up.
    pub moved: [f64; 2],
    /// What stopped them short of the distance asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stop>,
}
impl Reply for ScootReply {}

/// `scoot`: slide along the wires.
pub enum Scoot {}
impl Request for Scoot {
    const ID: &'static str = "scoot";
    type Params = ScootParams;
    type Reply = ScootReply;
}

impl Generic for Scoot {
    const TITLE: &'static str = "Scoot";

    fn run(p: ScootParams, cx: &mut Cx<'_>) -> Result<Outcome<ScootReply>, CmdError> {
        let page = cx.page.ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        if !p.by.is_finite() {
            return Err(CmdError::refused("`by` is a distance."));
        }
        let moving: BTreeSet<RepresentationId> = p.representations.into_iter().collect();
        let reach = scoot::reach(cx.doc, page, &moving, cx.tolerance)?;
        let (by, stopped) = reach.go(p.by);
        let step = reach.step(by);
        let ops = if by == 0.0 { Vec::new() } else { scoot::ops(cx.doc, page, &moving, step) };
        let reply = ScootReply { changed: !ops.is_empty(), moved: [step.x, step.y], stopped };
        Ok(Outcome::edit_if_any("Scoot", ops, reply))
    }
}
