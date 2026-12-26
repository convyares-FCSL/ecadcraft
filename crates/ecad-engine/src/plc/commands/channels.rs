//! `plcchannels` and placing a channel cell: channels
//! on the page. The rules are [`ecad_electrical::plc::channels`].

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::plc::commands as rules;
use ecad_model::geometry::units::{Degrees, Radians};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use crate::commands::input::Command;
use crate::commands::{in_project, plain_style};
use ecad_electrical::commands::input::{Point, Said, TextOrNumber};
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::plc::channels::*;
use ecad_electrical::plc::node::{IoType, channel_count};
use ecad_electrical::symbols::Starter;
use ecad_model::{DeviceId, Placement, Pt};
use std::collections::BTreeSet;

/// Said when a channel beyond the slot's count moved the pins the layout gave its other channels.
const RENUMBERED: &str = " Its other channels' pins were renumbered for the longer slot; pins typed by hand stay.";

/// `place {symbol: <channel symbol>, at, rotation?, mirror?, device?, tag?, channel?}`:
/// joins slot `device` (or the slot tagged `tag`, or a new slot) as its next free channel or
/// the channel numbered `channel`; on a wire its first point lands there. One transaction.
pub(crate) fn place_channel(
    s: &mut Session, params: &crate::devices::commands::PlaceParams, starter: &'static Starter, at: Pt, degrees: Degrees, mirror: bool,
) -> Result<ecad_electrical::devices::commands::place::PlacedChannel, CmdError> {
    cell_type(starter).ok_or_else(|| CmdError::refused("That symbol is not a PLC channel."))?;
    let tag = params.tag.clone();
    let named = params.channel.as_ref().map(TextOrNumber::text).or_else(|| params.pin.clone());
    let named = named.map(|v| rules::channel_number(&v)).transpose()?;
    ecad_electrical::devices::commands::place::one_of(params.device.is_some(), tag.is_some(), "slot")?;
    let modes = params.modes()?;
    let placed = in_project(s, |p, pg, page| {
        let style = plain_style(p);
        let plain = style.clone();
        let doc = p.ledger.document();
        let device = params.device_id(doc)?;
        let (slot, new_tag) = ecad_electrical::devices::commands::place::slot_target(doc, device, tag.as_deref())?;
        let mut ops = Vec::new();
        let def = ecad_electrical::terminal_strips::commands::terminal_strips::definition_for(doc, &mut p.ids, starter, &mut ops)?;
        let (slot, slot_tag, new) = match slot {
            Some(c) => {
                let who = ecad_electrical::devices::tags::tag_words(doc, c);
                if params.channels.is_some() {
                    return Err(CmdError::refused(format!(
                        "`channels` sets a new slot's count; {who} has its own: change it with setprop channels."
                    )));
                }
                (c, who, false)
            }
            None => {
                let (c, t2) = new_slot_ops(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, starter, def, new_tag, &mut ops)?;
                let shape = ecad_electrical::plc::types::NewSlot {
                    channels: params.channels.map(|n| u16::try_from(n).unwrap_or(u16::MAX)).map(ecad_electrical::plc::types::ChannelsSaid::Count),
                    ..Default::default()
                };
                ecad_electrical::plc::types::shape_new_slot(doc, &mut ops, c, shape)?;
                (c, t2, true)
            }
        };
        let doc = p.ledger.document();
        let j = if new {
            // The new slot is made in `ops`: its count is the one it is made with.
            let n = ecad_electrical::plc::edit::current(doc, &ops, slot).and_then(|d| match d.device_type {
                ecad_model::DeviceType::PlcSlot(m) => Some(m.channel_count()),
                _ => None,
            });
            let n = n.unwrap_or(0);
            let roles = roles_of(starter);
            let index = match named {
                Some(x) => x.checked_sub(first_number(doc, slot)).ok_or(CmdError::refused("Channels start at 0."))?,
                None => 0,
            };
            let mut used = BTreeSet::new();
            let pins = pins_for(doc, None, n, index, &roles, &mut used);
            Join { index, pins: roles.into_iter().zip(pins).collect(), renumbered: Vec::new() }
        } else {
            join(doc, slot, starter, named, &BTreeSet::new(), &BTreeSet::new())?
        };
        let mut pl = Placement { origin: at, rotation: Radians::from(degrees), mirror, scale: 1.0 };
        // A cell placed near the line of its slot's cells joins it: [`snap_to_slot_line`].
        if !new {
            snap_to_slot_line(doc, slot, page, starter, &mut pl, params.rotation.is_none());
        }
        // On a wire: its first point lands there, the symbol shifted onto it.
        let landing = first_point(starter, &pl).and_then(|q| ecad_electrical::wires::placing::landing_point(doc, page, q).map(|on| (q, on)));
        if let Some((q, on)) = &landing {
            pl.origin = Pt::new(pl.origin.x + on.at.x - q.x, pl.origin.y + on.at.y - q.y);
        }
        let cell = plan_cell(&mut p.ids, page, style, def, starter, slot, &j, pl, &mut ops)?;
        let mut wire = None;
        if let (Some((_, on)), Some((_, t0, _, _))) = (landing, cell.connection_points.first()) {
            let land = ecad_electrical::connectors::plan_land(doc, &mut p.ids, on, *t0)?;
            wire = Some(land.route);
            ops.extend(land.ops);
        }
        // Its supply and shield stand after it, and the terminals it shares after those.
        if !new {
            rules::draw_beside(doc, &mut p.ids, page, &plain, slot, (j.index, starter, &pl), &mut ops)?;
        }
        // The place proposes for the slot.
        let proposed = crate::symbols::draw::plan_place(p, &ops, modes, slot, page, pl.origin, None).map_err(CmdError::from)?;
        ops.extend(proposed.ops.iter().cloned());
        p.apply_edit(pg, "place", "Place channel", ops)?;
        p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: Some(starter.key), device: slot });
        let doc = p.ledger.document();
        let first = first_number(doc, slot);
        let pins: Vec<String> = cell.connection_points.iter().map(|(_, _, pin, _)| pin.clone()).collect();
        let on = wire
            .and_then(|r| ecad_electrical::wires::routes::wire_of_route(doc, r))
            .map(|w| format!(" on wire {}", ecad_electrical::cables::slash::wire_name(doc, w)))
            .unwrap_or_default();
        let moved = if j.renumbered.is_empty() { "" } else { RENUMBERED };
        let message = format!("Placed {slot_tag} channel {} ({}){on}.{moved}", j.index + first, pins_words(&pins));
        let connection_points = cell
            .connection_points
            .iter()
            .map(|(r, t, pin, _)| ecad_electrical::devices::commands::place::ChannelPoint {
                role: *r,
                label: pin.clone(),
                key: key(j.index, *r),
                connection_point: *t,
            })
            .collect();
        let proposed = crate::symbols::draw::finish_place(p, pg, slot, !new, &proposed);
        Ok(ecad_electrical::devices::commands::place::PlacedChannel {
            device: slot,
            tag: slot_tag,
            joined: !new,
            channel: j.index + first,
            index: j.index,
            representation: cell.representation,
            item: cell.item,
            symbol: starter.key.to_string(),
            connection_points,
            message,
            proposed,
        })
    })?;
    s.echo(placed.message.clone());
    Ok(placed)
}

/// A cell or slot body placed near the line of its slot's cells on `page` goes onto that line, so the slot keeps one
/// frame; with no rotation given (`turn`) it also stands as that line's pieces do.
pub(crate) fn snap_to_slot_line(
    doc: &ecad_model::Document, slot: DeviceId, page: ecad_model::PageId, starter: &Starter, pl: &mut Placement, turn: bool,
) {
    use ecad_electrical::plc::draw::Stand;
    let runs = ecad_electrical::plc::draw::runs_of_slot(doc, slot, page);
    let tries: Vec<Stand> = if turn { vec![Stand::of(pl), Stand::BOTTOM] } else { vec![Stand::of(pl)] };
    let mut best: Option<(f64, Stand, f64, Pt)> = None;
    for stand in tries {
        let trial = Placement { rotation: stand.rotation, mirror: stand.mirror, ..*pl };
        let Some(q) = first_point(starter, &trial) else { continue };
        let dir = if (Degrees::from(stand.rotation).0.rem_euclid(360.0) - 180.0).abs() < 0.5 { 1.0 } else { -1.0 };
        for r in runs.iter().filter(|r| r.dir == dir && r.top.is_finite() && (r.top - q.y).abs() <= SNAP_TO_LINE) {
            let d = (r.top - q.y).abs();
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, stand, r.top, q));
            }
        }
    }
    if let Some((_, stand, y, q)) = best {
        (pl.rotation, pl.mirror) = (stand.rotation, stand.mirror);
        pl.origin.y += y - q.y;
    }
}

/// Draws PLC channel cells, in one transaction: one cell on each wire the line from `from` to `to` crosses, in
/// order (at most 256; a cell with several points spans its own wires when they are spaced as its points; turned
/// over where the wires run down), or with `{slot, rest: true, at?, pitch?}` every channel not drawn yet as cells in a
/// row, without wires.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcchannelsParams {
    /// The slot: an ID or a tag (absent: a new slot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// A new slot's type (default DI; `DO` reads as DQ).
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "io_type_code")]
    pub plc_type: Option<Said<IoType>>,
    /// What a new slot's channels carry, of its type, by its word or its exact name (`pt100`, `4..20 mA`), or `custom:`
    /// and a name of your own (default: the type's first signal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
    /// The first channel number, as shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<TextOrNumber>,
    /// The point role landed on each wire (e.g. C/Q).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
    /// One end of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Point>,
    /// The other end of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Point>,
    /// Every channel not drawn yet, as cells in a row (no wires).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<bool>,
    /// With `rest`: the first cell's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// With `rest`: from one cell's centre to the next (absent: as the slot's last two cells on the line, else
    /// the cell's own width).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
}

/// A new slot's type written as its code, which reads back as the same type.
fn io_type_code<S: Serializer>(ty: &Option<Said<IoType>>, s: S) -> Result<S::Ok, S::Error> {
    match ty {
        Some(t) => s.serialize_str(t.0.0.code()),
        None => s.serialize_none(),
    }
}

/// `plcchannels`' answer: the slot and the channels drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcchannelsReply {
    /// The slot.
    pub slot: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The channels drawn, by number as shown.
    pub channels: Vec<u32>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcchannelsReply {}

/// `plcchannels`: draw channel cells.
pub enum Plcchannels {}
impl Request for Plcchannels {
    const ID: &'static str = "plcchannels";
    type Params = PlcchannelsParams;
    type Reply = PlcchannelsReply;
}

impl Command for Plcchannels {
    fn run(params: PlcchannelsParams, s: &mut Session) -> Result<PlcchannelsReply, CmdError> {
        let rest = params.rest.unwrap_or(false);
        let first = params.first.map(|t| rules::channel_number(&t.text())).transpose()?;
        let bad = |q: Pt| !(q.x.abs() <= ecad_electrical::commands::input::MAX_COORD && q.y.abs() <= ecad_electrical::commands::input::MAX_COORD);
        let reply = in_project(s, |p, pg, page| {
            let style = plain_style(p);
            let doc = p.ledger.document();
            let slot = match &params.slot {
                Some(t) => Some(rules::channel_slot(doc, t)?),
                None => None,
            };
            let plan = if rest {
                let (c, t) = slot.ok_or(CmdError::input("`slot` is required with `rest`."))?;
                let at = match params.at {
                    Some(q) if bad(q.0) => return Err(CmdError::input("`at` must be a point [x, y] on the sheet")),
                    other => other.map(|q| q.0),
                };
                rules::plan_rest(doc, &mut p.ids, page, style, c, t, rules::RestAt { at, pitch: params.pitch })?
            } else {
                let from = params.from.ok_or(CmdError::input("`from` [x,y] is required"))?.0;
                let to = params.to.ok_or(CmdError::input("`to` [x,y] is required"))?.0;
                if bad(from) || bad(to) {
                    return Err(CmdError::refused(ecad_electrical::commands::input::OUT_OF_RANGE));
                }
                if from.near(to, p.tolerance) {
                    return Err(CmdError::input("`from` and `to` must differ"));
                }
                if slot.is_some() && params.signal.is_some() {
                    return Err(CmdError::refused("`signal` is a new slot's; plcchannel sets what a channel of this one carries."));
                }
                let input = rules::FenceInput {
                    ty: params.plc_type.map(|t| t.0.0),
                    signal: params.signal.clone(),
                    first,
                    point: params.point.clone(),
                    from,
                    to,
                };
                let tol = p.tolerance;
                rules::plan_channels(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, style, slot, &input, tol)?
            };
            let (c, tag, first) = (plan.slot, plan.tag.clone(), plan.first);
            let channels: Vec<u32> = plan.placed.iter().map(|i| i + first).collect();
            if rest {
                p.apply_edit(pg, "plcchannels", "Draw remaining channels", plan.ops)?;
                let message = format!("Drew {tag} {} ({} spare).", channels_words(first, &plan.placed), plan.placed.len());
                return Ok(PlcchannelsReply { slot: c, tag, channels, message });
            }
            p.apply_edit(pg, "plcchannels", "Place channels", plan.ops)?;
            p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: Some(plan.starter), device: c });
            let wires = if plan.wires == 1 { "1 wire".to_string() } else { format!("{} wires", plan.wires) };
            let mut first_pins: Vec<String> = plan.pins.clone();
            first_pins.sort_by_key(|x| x.parse::<u64>().unwrap_or(u64::MAX));
            let message = format!("Placed {tag} {} on {wires} ({}).", channels_words(first, &plan.placed), pins_words(&first_pins));
            let doc = p.ledger.document();
            let count = channel_count(doc, c);
            let over = plan.placed.iter().filter(|i| **i >= count).count();
            let message = if plan.renumbered { message + RENUMBERED } else { message };
            let message = if over > 0 { format!("{message} {over} beyond its {count} channels: raise its count in Properties.") } else { message };
            Ok(PlcchannelsReply { slot: c, tag, channels, message })
        })?;
        s.echo(reply.message.clone());
        Ok(reply)
    }
}
