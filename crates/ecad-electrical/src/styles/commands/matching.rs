//! `matchproperties`: how one wire, or one shape or text, looks and is made, given to others.
//!
//! # Semantics
//! - From a wire: its wire type, its own size and its own colours. Where the type is the one the other wire has anyway from
//!   its potential or the project, that wire gets none of its own. Its number, potential, length and rating stay its own.
//! - From a shape: its colour, line type and line thickness, and its fill when both can have one. From a text to a text also
//!   its height. Never what a text says or where anything is.

use std::collections::BTreeSet;

use ecad_model::{Document, Item, ItemId, ItemKind, Op, Primitive, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::pages::commands::shapes::{shape_of, takes_fill};
use crate::styles::wire::WireDraws;

/// Gives other wires the type, size and colours of one wire, or other shapes and texts the look of one. Give `wire` and
/// `wires`, or `shape` and `shapes`. A wire number, a tag and the words of a text are never copied. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MatchpropertiesParams {
    /// The wire to copy from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// The wires that get its wire type, size and colours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<WireId>,
    /// The shape or text to copy from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<ItemId>,
    /// The shapes and texts that get its look.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<ItemId>,
}

/// How many wires or shapes changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MatchpropertiesReply {
    pub changed: usize,
}
impl Reply for MatchpropertiesReply {}

/// `matchproperties`: the type, size and colours of a wire, or the look of a shape, given to others.
pub enum Matchproperties {}
impl Request for Matchproperties {
    const ID: &'static str = "matchproperties";
    type Params = MatchpropertiesParams;
    type Reply = MatchpropertiesReply;
}

fn wires(doc: &Document, from: WireId, to: &BTreeSet<WireId>) -> Result<Vec<Op>, CmdError> {
    let not_there = || CmdError::NotFound(ecad_model::Noun::Wire);
    let source = doc.wires().get(&from).ok_or_else(not_there)?;
    let draws = WireDraws::new(doc);
    let (given, _) = draws.wire_type(doc, from);
    let conn = doc.connectivity();
    let mut ops = Vec::new();
    for id in to.iter().filter(|id| **id != from) {
        let before = doc.wires().get(id).ok_or_else(not_there)?;
        let (anyway, _) = draws.wire_type_on(doc, conn.net_of_conductor(*id).and_then(|n| conn.net(n)));
        let after = ecad_model::Wire {
            wire_type: given.clone().filter(|t| Some(t) != anyway.as_ref()),
            size: source.size,
            colours: source.colours.clone(),
            ..before.clone()
        };
        if after != *before {
            ops.push(Op::ModifyWire { id: *id, before: before.clone(), after });
        }
    }
    Ok(ops)
}

fn shapes(doc: &Document, from: ItemId, to: &BTreeSet<ItemId>) -> Result<Vec<Op>, CmdError> {
    let not_one = || CmdError::refused("That is not a shape or a text drawn on a page.");
    let source = shape_of(doc, from).ok_or_else(not_one)?;
    let mut ops = Vec::new();
    for id in to.iter().filter(|id| **id != from) {
        let before = shape_of(doc, *id).ok_or_else(not_one)?;
        let layer = before.style.layer;
        let mut after = Item { style: ecad_model::Style { layer, ..source.style.clone() }, ..before.clone() };
        if takes_fill(source) && takes_fill(before) {
            after.fill = source.fill;
        }
        if let (ItemKind::Primitive(Primitive::Text { height: from, .. }), ItemKind::Primitive(Primitive::Text { height, .. })) =
            (&source.kind, &mut after.kind)
        {
            *height = *from;
        }
        if after != *before {
            ops.push(Op::ModifyItem { id: *id, before: before.clone(), after });
        }
    }
    Ok(ops)
}

impl Generic for Matchproperties {
    const TITLE: &'static str = "Match Properties";

    fn run(p: MatchpropertiesParams, cx: &mut Cx<'_>) -> Result<Outcome<MatchpropertiesReply>, CmdError> {
        let ops = match (p.wire, p.shape) {
            (Some(from), None) if p.shapes.is_empty() && !p.wires.is_empty() => wires(cx.doc, from, &p.wires.into_iter().collect())?,
            (None, Some(from)) if p.wires.is_empty() && !p.shapes.is_empty() => shapes(cx.doc, from, &p.shapes.into_iter().collect())?,
            _ => return Err(CmdError::input("Give `wire` and `wires`, or `shape` and `shapes`.")),
        };
        let reply = MatchpropertiesReply { changed: ops.len() };
        Ok(Outcome::edit_if_any("Match properties", ops, reply))
    }
}
