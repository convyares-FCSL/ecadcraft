//! `pointheading`: a heading over a group of a device's connection points (`Encoder` over five pins), or none.
//!
//! # Semantics
//! - The heading is on the points themselves, so every symbol of the device shows it over those of them it draws, and it
//!   goes where they go.
//! - It is drawn inside the body, past the points' labels: a line that spans the group and the words beside it, read upwards
//!   on a left or right side. Points of one heading with another point between them are two groups, as are those on two sides.
//! - A terminal shows one point on several sides; they have one heading.

use std::collections::BTreeSet;

use ecad_model::{ConnectionPoint, Op, PinHeading};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::point_wires::points_named;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

pub use crate::devices::point_headings::headings_on_page;

/// Puts a heading over a group of a device's connection points, such as "Encoder" over five pins, drawn with a line that
/// spans them on every symbol that shows them; or takes it off.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PointheadingParams {
    /// The device, by tag or ID (`-U1`).
    pub device: String,
    /// The connection points, by their labels (`["1", "2", "3"]`).
    pub points: Vec<String>,
    /// The heading, one line of at most 40 characters; left out, null or empty takes it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
}

/// What `pointheading` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PointheadingReply {
    /// How many connection points it changed.
    pub changed: usize,
    /// The heading they have now.
    pub heading: Option<String>,
}
impl Reply for PointheadingReply {}

/// `pointheading`: a heading over a group of connection points.
pub enum Pointheading {}
impl Request for Pointheading {
    const ID: &'static str = "pointheading";
    type Params = PointheadingParams;
    type Reply = PointheadingReply;
}

impl Generic for Pointheading {
    const TITLE: &'static str = "Point Heading";

    fn run(p: PointheadingParams, cx: &mut Cx<'_>) -> Result<Outcome<PointheadingReply>, CmdError> {
        let c = crate::devices::tags::device_named(cx.doc, &p.device)?;
        let words = p.heading.as_deref().map(str::trim).filter(|w| !w.is_empty());
        let heading = words
            .map(PinHeading::new)
            .transpose()
            .map_err(|_| CmdError::input(format!("A heading is one line of at most {} characters.", ecad_model::MAX_PIN_HEADING)))?;
        let mut ts = BTreeSet::new();
        for point in &p.points {
            ts.extend(points_named(cx.doc, c, point)?);
        }
        let ops: Vec<Op> = ts
            .iter()
            .filter_map(|t| Some((*t, cx.doc.connection_points().get(t).filter(|x| x.heading != heading)?)))
            .map(|(id, x)| Op::ModifyConnectionPoint { id, before: x.clone(), after: ConnectionPoint { heading: heading.clone(), ..x.clone() } })
            .collect();
        let tag = crate::devices::tags::tag_words(cx.doc, c);
        let label = match &heading {
            Some(h) => format!("Heading {h} over connection points of {tag}"),
            None => format!("Take a heading off connection points of {tag}"),
        };
        let reply = PointheadingReply { changed: ops.len(), heading: heading.map(|h| h.to_string()) };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
