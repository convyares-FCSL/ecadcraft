//! The commands `connector` (Place ▸ Connector) and `pinlabel`,
//! and `place` for a connector half or pin (Find Symbol).
//!
//! Every write is one transaction, committed through [`Project::apply_edit`]; nothing here opens a
//! dialog. The interactive form of `connector` ([`crate::connectors::interact::connector`]) commits through
//! the typed command.
//!
//! `connector` and `pinlabel` are thin shims: their params are typed, the rules in
//! [`ecad_electrical::connectors::commands`] decide, and the shim commits the ops and answers with
//! [`ConnectorReply`] or [`PinlabelReply`]. `place`'s connector form is [`place_half`], part of `place`'s shim.
//!
//! [`Project::apply_edit`]: crate::project::Project::apply_edit

use ecad_electrical::commands::input::Said;
use ecad_electrical::defaults::connectors::{ConnectorPiece, ConnectorSide};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::parts::Half;
use ecad_model::objects::styles::ConnectorLayout;
use std::collections::BTreeSet;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::Request;
use ecad_electrical::connectors::commands::{self as rules, ConnectorInput, ConnectorReply, NamesInput, PinlabelInput, PinlabelReply};
use ecad_model::{ConnectionPointId, PageId, Placement, Pt, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{in_project, plain_style};
use ecad_electrical::commands::input::{Bounded, Point};
use ecad_electrical::connectors::{self as cn, Names};
use ecad_electrical::symbols::Starter;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Connector>(), Typed::of::<Connectortype>(), Typed::of::<Pinlabel>()];

/// The commands this module adds (registered in [`crate::commands::specs`]).
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Connector::ID, "Connector", crate::commands::input::typed::<Connector>)
            .interactive(crate::connectors::interact::connector)
            .noundo(),
        CommandSpec::new(Connectortype::ID, "Save Connector Type", crate::commands::input::typed::<Connectortype>).noundo(),
        CommandSpec::new(Pinlabel::ID, "Rename Pin", crate::commands::input::typed::<Pinlabel>).noundo(),
    ]
}

// ---------------------------------------------------------------- connector

/// Pin names: usual, numbers, letters, the names as text, or a list.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum NamesParam {
    /// The pin names in order.
    List(Vec<String>),
    /// `usual`, `numbers`, `letters`, or the names as text (`L,N,PE`).
    Word(String),
}

impl NamesParam {
    fn input(self) -> NamesInput {
        match self {
            NamesParam::List(v) => NamesInput::List(v),
            NamesParam::Word(w) => NamesInput::Word(w),
        }
    }
}

/// The pieces to buy with each half of a connector.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PiecesParam {
    /// Those of the socket half.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub socket: Vec<ConnectorPiece>,
    /// Those of the plug half.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plug: Vec<ConnectorPiece>,
}

impl PiecesParam {
    /// Each piece with its half.
    fn list(self) -> Vec<(Half, ConnectorPiece)> {
        self.socket.into_iter().map(|p| (Half::Socket, p)).chain(self.plug.into_iter().map(|p| (Half::Plug, p))).collect()
    }

    /// Those of `parts` of the halves `halves` draws; `None` for none.
    pub(crate) fn of(parts: &std::collections::BTreeSet<(Half, ConnectorPiece)>, halves: ConnectorSide) -> Option<PiecesParam> {
        let of = |half| parts.iter().filter(|(h, _)| *h == half).map(|(_, p)| *p).collect::<Vec<_>>();
        let out = PiecesParam {
            socket: if halves == ConnectorSide::Plug { Vec::new() } else { of(Half::Socket) },
            plug: if halves == ConnectorSide::Socket { Vec::new() } else { of(Half::Plug) },
        };
        (out != PiecesParam::default()).then_some(out)
    }
}

/// A connector: a row of whole halves, pins on the wires a line crosses (`line`) or on one wire (`wire`), or a
/// bulkhead. Absent fields take the registry's `connector.builder.*` answers. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConnectorParams {
    /// The connector to join: an id or a tag (absent: a new connector).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Socket, plug or both (also `s`, `p` or `b`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub halves: Option<Said<ConnectorSide>>,
    /// The connector type: a listed one by its word or name (`plain`, `m8`, `m12a`, `m23`, `heavy_duty`, `terminal_plug`, `iec_60309`,
    /// `dsub`, `rj45`; a word that is not listed is refused with the whole list), `custom:` and a name of your own, or a type saved in the project by its name
    /// (`connectortype`): the connector takes a copy of its pins, descriptions, parts and layout, and what you give here wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// The pin count, 1 to 64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<u64>,
    /// usual (the type's own names, else numbers), numbers, letters, or the pin names ["L", "N", "PE"].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<NamesParam>,
    /// What the pins carry, by pin name: {"3": "CAN H"}. Absent: what a saved type says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descriptions: Option<std::collections::BTreeMap<String, String>>,
    /// The pieces to buy with each half, added as lines under its Parts to give a part number:
    /// {"socket": ["hood", "crimp_contacts"], "plug": ["housing", "coding_pin", "dust_cap"]}.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<PiecesParam>,
    /// With a saved type: its pieces to leave out, by their number from 1.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub leave_out: BTreeSet<usize>,
    /// Row (whole halves) or pins (one pin on each wire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<ConnectorLayout>,
    /// Where a row (or a bulkhead) goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// 0, 90, 180 or 270; for pins on wires 0 or 180 (turned end for end).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Degrees>,
    /// The halves swapped, in a row or on each wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap: Option<bool>,
    /// Pins: the line across the wires, [[x, y], [x, y]].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Bounded<Point, 2, 2>>,
    /// Pins: the one wire a pin lands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// The first pin's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    /// The page (absent: the active one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// `connector`.
pub enum Connector {}
impl Request for Connector {
    const ID: &'static str = "connector";
    type Params = ConnectorParams;
    type Reply = ConnectorReply;
}

impl Command for Connector {
    fn run(params: ConnectorParams, s: &mut Session) -> Result<ConnectorReply, CmdError> {
        let degrees = params.rotation.unwrap_or_default();
        if ![0.0, 90.0, 180.0, 270.0].contains(&degrees.0) {
            return Err(CmdError::input("`rotation` is 0, 90, 180 or 270"));
        }
        let at = params.at.map(|p| p.0);
        let line = params.line.and_then(|l| match l.0.as_slice() {
            [a, b] => Some((a.0, b.0)),
            _ => None,
        });
        for p in at.iter().chain(line.iter().flat_map(|(a, b)| [a, b])) {
            if rules::out_of_range(*p) {
                return Err(CmdError::input(ecad_electrical::commands::input::OUT_OF_RANGE));
            }
        }
        let input = ConnectorInput {
            page: params.page,
            device: params.device,
            halves: params.halves.map(|h| h.0),
            family: params.family,
            pins: params.pins,
            names: params.names.map(NamesParam::input),
            descriptions: params.descriptions.map(|d| d.into_iter().collect()),
            parts: params.parts.map(PiecesParam::list).unwrap_or_default(),
            leave_out: params.leave_out,
            layout: params.layout,
            at,
            line,
            wire: params.wire,
            degrees,
            swap: params.swap.unwrap_or(false),
            pin: params.pin.map(|p| p.trim().to_string()),
        };
        let r = in_project(s, |p, pg, active| {
            let style = plain_style(p);
            let tol = p.tolerance;
            let done = rules::plan_connector(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, active, style, input, tol)?;
            // One transaction.
            p.apply_edit(pg, Connector::ID, &done.label, done.made.ops.clone())?;
            p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: None, device: done.made.component });
            p.defaults.connector = Default::default();
            let doc = p.ledger.document();
            let message = rules::echo(doc, &done);
            Ok(ConnectorReply::of(doc, &done.made, &message))
        })?;
        s.echo(r.message.clone());
        Ok(r)
    }
}

// ---------------------------------------------------------------- connectortype

/// Saves a connector as a type under a name, to pick again: a connector that is drawn (`device`), with the parts it is bought as,
/// or what `family`, `pins`, `names`, `descriptions`, `parts`, `leave_out` and `layout` say, each as `connector` takes it. A type is a
/// pattern: `connector {"family": "<name>"}` takes a copy, and saving it again changes no connector already drawn. `setstyle`
/// renames one and `deletestyle` deletes it (catalogue `connector`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConnectortypeParams {
    /// Its name: 1 to 64 characters, not a listed type's.
    pub name: String,
    /// Put it in the place of the saved type of that name (else a name in use is refused).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replace: bool,
    /// The connector to save, by its id or tag; give nothing else of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// The connector type: a listed one, `custom:` and a name of your own, or a saved one to start from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// The pin count, 1 to 64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<u64>,
    /// usual, numbers, letters, or the pin names ["L", "N", "PE"].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<NamesParam>,
    /// What the pins carry, by pin name: {"3": "CAN H"}.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descriptions: Option<std::collections::BTreeMap<String, String>>,
    /// The pieces to buy with each half: {"socket": ["hood"], "plug": ["dust_cap"]}.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<PiecesParam>,
    /// The pieces of the saved type it starts from to leave out, by their number from 1.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub leave_out: BTreeSet<usize>,
    /// Row (whole halves) or pins (one pin on each wire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<ConnectorLayout>,
}

/// `connectortype`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConnectortypeReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The type's id, which `connector`, `setstyle` and `deletestyle` take as well as its name.
    pub id: String,
    pub name: String,
}
impl ecad_electrical::commands::request::Reply for ConnectortypeReply {}

/// `connectortype`.
pub enum Connectortype {}
impl Request for Connectortype {
    const ID: &'static str = "connectortype";
    type Params = ConnectortypeParams;
    type Reply = ConnectortypeReply;
}

impl Command for Connectortype {
    fn run(params: ConnectortypeParams, s: &mut Session) -> Result<ConnectortypeReply, CmdError> {
        let built = ConnectortypeParams { name: String::new(), replace: false, device: None, ..params.clone() };
        if params.device.is_some() && built != ConnectortypeParams::default() {
            return Err(CmdError::input("Give `device`, or what the type is built from, not both."));
        }
        let build = ConnectorInput {
            family: params.family,
            pins: params.pins,
            names: params.names.map(NamesParam::input),
            descriptions: params.descriptions.map(|d| d.into_iter().collect()),
            parts: params.parts.map(PiecesParam::list).unwrap_or_default(),
            leave_out: params.leave_out,
            layout: params.layout,
            ..ConnectorInput::default()
        };
        let input = rules::TypeInput { name: params.name, replace: params.replace, device: params.device, build };
        let name = input.name.trim().to_string();
        let r = in_project(s, |p, pg, _| {
            let saved = rules::plan_connectortype(p.ledger.document(), &mut p.ids, &input)?;
            let changed = !saved.ops.is_empty();
            if changed {
                p.apply_edit(pg, Connectortype::ID, &saved.label, saved.ops)?;
            }
            Ok(ConnectortypeReply { changed, id: saved.id.text(), name })
        })?;
        s.echo(format!("Saved connector type {}.", r.name));
        Ok(r)
    }
}

// ---------------------------------------------------------------- place (Find Symbol)

/// `place {symbol: <connector half or pin>, at, rotation?, mirror?, device?, tag?, pin?}`:
/// a new connector, or joining the connector named by `device` (or `tag`); a pin takes
/// the next pin or `pin`, and on a wire it lands there. One transaction.
pub(crate) fn place_half(
    s: &mut Session, params: &crate::devices::commands::PlaceParams, starter: &'static Starter, at: Pt, degrees: Degrees, mirror: bool,
) -> Result<ecad_electrical::devices::commands::place::PlacedHalf, CmdError> {
    let tag = params.tag.clone();
    let device = params.device.clone();
    let pin = params.pin.as_deref().map(|p| p.trim().to_string());
    let side = starter.side().ok_or_else(|| CmdError::refused("That symbol is not a connector half."))?;
    let modes = params.modes()?;
    let placed = in_project(s, |p, pg, page| {
        let doc = p.ledger.document();
        let (device, new_tag) = ecad_electrical::devices::commands::place::connector_target(doc, side, device.as_deref(), tag.as_deref())?;
        let style = plain_style(p);
        let mut ops = Vec::new();
        let def = ecad_electrical::symbols::drawn::definition_for(doc, &mut p.ids, starter, &mut ops)?;
        let taken = BTreeSet::new();
        let pin_starter = cn::is_pin_starter(starter);
        let names: Vec<String> = match (device, pin_starter) {
            (Some(c), true) => vec![match &pin {
                Some(n) => {
                    cn::check_named_pin(doc, c, side, n, &taken)?;
                    n.clone()
                }
                None => cn::next_pin(doc, c, side, &taken)?,
            }],
            (None, true) => {
                let n = pin.clone().unwrap_or_else(|| "1".into());
                cn::check_name(&n)?;
                vec![n]
            }
            (Some(c), false) => {
                cn::check_whole_half(doc, c, side, &taken)?;
                rules::join_names(doc, c, cn::size_of(starter).unwrap_or(0))
            }
            (None, false) => cn::names_for(&Names::Numbers, cn::size_of(starter).unwrap_or(0))?,
        };
        let (c, tag_text, new) = match device {
            Some(c) => (c, ecad_electrical::devices::tags::tag_words(doc, c), false),
            None => {
                let new = cn::NewConnector { pins: cn::size_of(starter), ..Default::default() };
                let (c, t) = cn::create_ops(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, starter, def, new_tag, &new, &mut ops)?;
                (c, t, true)
            }
        };
        let landing = if pin_starter { ecad_electrical::wires::placing::landing_point(doc, page, at) } else { None };
        let origin = landing.map_or(at, |on| on.at);
        let rotation = landing.map_or_else(|| Radians::from(degrees), |on| rules::turned_along_wire(doc, &on, degrees));
        let placement = Placement { origin, rotation, mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        let (rep, _, shown) = cn::symbol_ops(doc, &mut p.ids, page, style, def, starter, c, &names, placement, &mut ops)?;
        let land = match landing {
            Some(on) => Some(cn::land_pin(doc, &mut p.ids, on, &shown, placement)?),
            None => None,
        };
        if let Some(l) = &land {
            ops.extend(l.ops.clone());
        }
        let label = if new { format!("Place connector {tag_text}") } else { format!("Add symbol to {tag_text}") };
        let across = crate::wires::in_line::join_across(p, page, params.join_in_line, &mut ops)?;
        // The place proposes; a half's conflict may answer Half.
        let proposed = crate::symbols::draw::plan_place(p, &ops, modes, c, page, origin, starter.side()).map_err(CmdError::from)?;
        ops.extend(proposed.ops.iter().cloned());
        p.apply_edit(pg, "place", &label, ops)?;
        p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: Some(starter.key), device: c });
        let doc = p.ledger.document();
        let names: Vec<String> = shown.iter().filter_map(|x| cn::pin_name(doc, x.connection_point)).collect();
        let message = format!(
            "Placed {}.",
            if names.len() > 2 {
                format!("{}…{}", names.first().cloned().unwrap_or_default(), names.last().cloned().unwrap_or_default())
            } else {
                names.join(" and ")
            }
        );
        let connection_points = shown
            .iter()
            .map(|x| ecad_electrical::devices::commands::place::HalfPoint {
                connection_point: x.connection_point,
                side: x.side,
                key: x.side.key(),
                label: x.name.clone(),
                pin: x.name.clone(),
                name: cn::pin_name(doc, x.connection_point).unwrap_or_else(|| format!("{tag_text}:{}", x.name)),
            })
            .collect();
        let split = land.iter().map(|l| ecad_electrical::devices::commands::place::Split { route: l.route, new: l.new }).collect();
        let proposed = crate::symbols::draw::finish_place(p, pg, c, !new, &proposed);
        Ok(ecad_electrical::devices::commands::place::PlacedHalf {
            device: c,
            tag: tag_text,
            joined: !new,
            representation: rep,
            definition: def,
            symbol: starter.key.to_string(),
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

// ---------------------------------------------------------------- pinlabel

/// Renames a connector pin on both halves in one transaction, or with `connection_point` and `to: "next"` moves
/// that one drawn pin to its half's next free pin.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PinlabelParams {
    /// The connector: an id or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// With `device`: the pin's current name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    /// One drawn pin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The new pin name, or "next".
    pub to: String,
}

/// `pinlabel`.
pub enum Pinlabel {}
impl Request for Pinlabel {
    const ID: &'static str = "pinlabel";
    type Params = PinlabelParams;
    type Reply = PinlabelReply;
}

impl Command for Pinlabel {
    fn run(params: PinlabelParams, s: &mut Session) -> Result<PinlabelReply, CmdError> {
        let input = PinlabelInput { device: params.device, pin: params.pin, connection_point: params.connection_point, to: params.to };
        let r = in_project(s, |p, pg, _| {
            Ok(match rules::plan_pinlabel(p.ledger.document(), input)? {
                rules::Pinlabel::Unchanged { component, to } => PinlabelReply { changed: false, device: component, from: None, to, message: None },
                rules::Pinlabel::Moved { component, from, to, ops, label, message } => {
                    p.apply_edit(pg, Pinlabel::ID, &label, ops)?;
                    PinlabelReply { changed: true, device: component, from: Some(from), to, message: Some(message) }
                }
                rules::Pinlabel::Renamed { component, tag, from, to, ops, label } => {
                    p.apply_edit(pg, Pinlabel::ID, &label, ops)?;
                    let message = rules::renamed_message(p.ledger.document(), component, &tag, &from, &to);
                    PinlabelReply { changed: true, device: component, from: Some(from), to, message: Some(message) }
                }
            })
        })?;
        if let Some(m) = &r.message {
            s.echo(m.clone());
        }
        Ok(r)
    }
}
