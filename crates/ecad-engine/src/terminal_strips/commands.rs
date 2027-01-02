//! The commands: a terminal block placed on a wire splits it (through `place`), and `bridge` (Draw
//! Bridge). Place Terminals (`terminalblocks`, one terminal block on each wire a fence line crosses)
//! and the reads `stripplan` and `cablecores` are generic commands
//! ([`ecad_electrical::terminal_strips::commands`]).
//!
//! Every write is one transaction, committed through [`crate::Project::apply_edit`]; the reads record
//! nothing.
//!
//! `bridge` is one definition ([`DrawBridge`]): its params read the JSON, the rules in
//! [`ecad_electrical::terminal_strips::commands::terminal_strips`] decide, and it commits the ops and answers with its
//! typed reply. The level form of `place` answers with `place`'s reply.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::symbols::drawn::definition_for;
use ecad_electrical::terminal_strips::commands::terminal_strips::{self as rules, Bridge};
use ecad_electrical::terminal_strips::commands::terminal_strips::{Fence, land_level, level_symbol, on_the_wire, plan_fence};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{ConnectionPointId, DeviceId, Op, PageId, Placement, Pt, RouteId, Style, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{in_project, plain_style};
use ecad_electrical::terminal_strips::connection_point_words;
use ecad_electrical::terminal_strips::terminal_blocks as tt;

/// The commands of this module with a typed input.
pub const TYPED: &[Typed] = &[Typed::of::<DrawBridge>()];

/// The commands this module adds.
pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("bridge", "Draw Bridge", crate::commands::input::typed::<DrawBridge>)
            .interactive(crate::terminal_strips::interact::terminal_blocks::bridge)
            .noundo(),
    ]
}

// ---------------------------------------------------------------- landing on a wire

// ---------------------------------------------------------------- Place Terminals

/// [`plan_fence`] on project `p`, with its own IDs and tag numbers (tools such as the bench, which
/// commit the plan themselves).
///
/// # Errors
/// As [`plan_fence`].
pub fn plan_fence_in(
    p: &mut crate::project::Project, page: PageId, style: Style, strip: Option<DeviceId>, pe: bool, from: Pt, to: Pt,
) -> Result<Fence, CmdError> {
    let tol = p.tolerance;
    plan_fence(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, style, strip, pe, from, to, tol)
}

/// `place {symbol: <level starter>, at, rotation?, mirror?, device?, tag?, position?}`:
/// a level symbol (or whole terminal, disconnect or fuse terminal) joins strip `device`
/// (or the strip tagged `tag`, or a new strip) at the next position of its type that lacks its
/// level, or at `position`; on a wire it lands there. One transaction.
pub(crate) fn place_level(
    s: &mut Session, params: &crate::devices::commands::PlaceParams, starter: &'static ecad_electrical::symbols::Starter, at: Pt, degrees: Degrees,
    mirror: bool,
) -> Result<ecad_electrical::devices::commands::place::PlacedLevel, CmdError> {
    let (ty, level) = tt::of_starter(starter.key).ok_or_else(|| CmdError::refused("That symbol is not a terminal level."))?;
    let tag = params.tag.clone();
    let position = params.position.clone().or_else(|| params.pin.clone());
    ecad_electrical::devices::commands::place::one_of(params.device.is_some(), tag.is_some(), "strip")?;
    let modes = params.modes()?;
    let placed = in_project(s, |p, pg, page| {
        let style = plain_style(p);
        let doc = p.ledger.document();
        let device = params.device_id(doc)?;
        let (strip, new_tag) = ecad_electrical::devices::commands::place::strip_target(doc, device, tag.as_deref())?;
        let mut ops = Vec::new();
        let def = definition_for(doc, &mut p.ids, starter, &mut ops)?;
        let mut chooser = tt::Chooser::new(doc, strip);
        let position = chooser.choose(doc, ty, level, position.as_deref())?;
        let (c, tag_text) = match strip {
            Some(c) => (c, ecad_electrical::devices::tags::tag_words(doc, c)),
            None => {
                let c: DeviceId = p.ids.fresh();
                let t = p.indexes.tag_high.given(&p.ledger, new_tag, &ecad_electrical::devices::prefix_for(doc, starter))?;
                ops.push(Op::CreateDevice {
                    id: c,
                    device: ecad_electrical::devices::with_given(
                        ecad_electrical::terminal_strips::terminal_blocks::new_block_device(starter, def),
                        &t,
                    )?,
                });
                (c, t.shown())
            }
        };
        let landing = ecad_electrical::wires::placing::landing_point(doc, page, at);
        let origin = landing.map_or(at, |on| on.at);
        let placement = Placement { origin, rotation: Radians::from(degrees), mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        let (placement, texts) = landing.map_or_else(|| (placement, Default::default()), |on| on_the_wire(doc, starter, &on, placement));
        let shown = level_symbol(doc, &mut p.ids, page, style, def, starter, c, &position, placement, texts, &mut ops)?;
        let land = match landing {
            Some(on) => Some(land_level(doc, &mut p.ids, on, &shown, placement)?),
            None => None,
        };
        if let Some(l) = &land {
            ops.extend(l.ops.clone());
        }
        let across = crate::wires::in_line::join_across(p, page, params.join_in_line, &mut ops)?;
        // The place proposes for the strip.
        let proposed = crate::symbols::draw::plan_place(p, &ops, modes, c, page, origin, None).map_err(CmdError::from)?;
        ops.extend(proposed.ops.iter().cloned());
        p.apply_edit(pg, "place", "Place terminal level", ops)?;
        p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: Some(starter.key), device: c });
        let doc = p.ledger.document();
        let first = shown.first().map(|(_, t, _)| *t);
        let name = first.map(|t| connection_point_words(doc, t)).unwrap_or_else(|| tag_text.clone());
        let what = match level {
            Some(n) if ty.multi() => format!("position {position}, level {}", tt::level_name(doc, c, ty, n)),
            _ => format!("position {position}, {}", ty.name.to_lowercase()),
        };
        let message = match (&land, ty.breaks) {
            (Some(l), true) => format!(
                "Placed {} {name} on wire {}: in {}, out {}.",
                ty.word,
                ecad_electrical::wires::words::route_wire_words(doc, l.route),
                ecad_electrical::wires::words::route_wire_words(doc, l.route),
                ecad_electrical::wires::words::route_wire_words(doc, l.new)
            ),
            (Some(l), false) => match first {
                Some(t) => ecad_electrical::connectors::land_words(doc, t, l),
                None => format!("Placed {name}."),
            },
            (None, _) => format!("Placed {name} ({what})."),
        };
        let connection_points = shown
            .iter()
            .map(|(k, t, _)| ecad_electrical::devices::commands::place::PlacedPoint {
                key: Some(k.clone()),
                label: Some(ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(doc, *t)),
                connection_point: *t,
            })
            .collect();
        let split = land.as_ref().map(|l| ecad_electrical::devices::commands::place::Split { route: l.route, new: l.new });
        let joined = strip.is_some();
        let proposed = crate::symbols::draw::finish_place(p, pg, c, joined, &proposed);
        Ok(ecad_electrical::devices::commands::place::PlacedLevel {
            device: c,
            symbol: starter.key.to_string(),
            tag: tag_text,
            position,
            joined,
            connection_points,
            split,
            message,
            joined_in_line: ecad_electrical::wires::cut_words::in_line(p.ledger.document(), &across),
            proposed,
        })
    })?;
    s.echo(placed.message.clone());
    Ok(placed)
}

// ---------------------------------------------------------------- Draw Bridge

/// A wire between two terminals; between terminals of one strip it is a bridge.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BridgeParams {
    /// The first terminal (a connection point).
    pub from: ConnectionPointId,
    /// The second terminal.
    pub to: ConnectionPointId,
}

/// `bridge`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BridgeReply {
    /// The wire between the two terminals.
    pub wire: Option<WireId>,
    /// The line drawn, when one was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<RouteId>,
    /// Whether the terminals are of one strip (a bridge, not a plain wire).
    pub bridge: bool,
    /// Whether a line was drawn (false: they were already joined).
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for BridgeReply {}

/// `bridge`: Draw Bridge.
pub enum DrawBridge {}
impl Request for DrawBridge {
    const ID: &'static str = "bridge";
    type Params = BridgeParams;
    type Reply = BridgeReply;
}

impl Command for DrawBridge {
    fn run(params: BridgeParams, s: &mut Session) -> Result<BridgeReply, CmdError> {
        let r = in_project(s, |p, pg, page| {
            let style = plain_style(p);
            match rules::plan_bridge(p.ledger.document(), &mut p.ids, page, style, params.from, params.to)? {
                Bridge::Already { conductor, same, message } => {
                    Ok(BridgeReply { wire: Some(conductor), route: None, bridge: same, changed: false, message })
                }
                Bridge::Drawn { ops, label, route, same, message } => {
                    p.apply_edit(pg, "bridge", &label, ops)?;
                    let conductor = ecad_electrical::wires::routes::wire_between(p.ledger.document(), params.from, params.to);
                    Ok(BridgeReply { wire: conductor, route: Some(route), bridge: same, changed: true, message })
                }
            }
        })?;
        s.echo(r.message.clone());
        Ok(r)
    }
}
