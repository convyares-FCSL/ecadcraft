//! The commands `place` (every form), and [`Convertcomponent`] and [`AddConnectionPoint`], which make
//! a device from plain drawing. `symbols`, `devices`, `deviceprops`, `devicedelete`, `ecaddelete` and
//! `tagsettings` are generic commands ([`ecad_electrical::devices::commands::devices`]).
//!
//! The interactive forms ([`crate::devices::interact`]) commit through exactly these. In [`Place`],
//! the rules in [`ecad_electrical::devices::commands::place`] say which device a symbol joins, each
//! form's planner builds the ops, and the form commits and answers its part of
//! [`PlaceReply`].

use ecad_model::geometry::units::{Degrees, Radians};
use std::collections::BTreeMap;

use ecad_canvas::Session;
use ecad_canvas::doc::Handle;
use ecad_electrical::CmdError;
use ecad_electrical::devices::commands::devices as device_rules;
use ecad_electrical::devices::commands::place as rules;
use ecad_electrical::devices::commands::place::{PlaceReply, PlacedDefinition, PlacedPoint, PlacedSymbol, Split};
use ecad_electrical::symbols::proposals::Mode;
use ecad_model::{
    Color, ConnectionPoint, ConnectionPointId, DefinitionId, Device, DeviceId, Form, Item, ItemId, ItemKind, Op, Placement, Representation,
    RepresentationId, Style, Subject, SymbolInstance,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::cables::views;
use crate::commands::input::{Command, Typed};
use crate::commands::{MAX_HANDLES, in_project, plain_style};
use crate::project::{Mapped, Project};
use ecad_electrical::commands::input::{Bounded, Point, TextOrNumber, nullable};
use ecad_electrical::commands::run::{Reply, Request};

fn style(p: &Project) -> Style {
    Style { layer: p.default_layer, color: Color::ByLayer, linetype: ecad_model::text!(ecad_model::LinetypeName, "ByLayer"), lineweight: -1 }
}

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Place>(), Typed::of::<Convertcomponent>(), Typed::of::<AddConnectionPoint>()];

/// Places a starter symbol (`symbol`, see `symbols`) as a new device or as another symbol of one (`device`; `tag`
/// names a new device or adds to the device that has it); also a continuation, a terminal level, a
/// connector half or pin, a PLC channel or slot, or a project symbol. Without `symbol`, `device` and `tag`, it
/// places `definition`. `function` and `location` say what happens to the proposals.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceParams {
    /// Where the symbol goes, [x, y].
    pub at: Point,
    /// The rotation in degrees. A terminal at 0 on a wire lies along the wire; a connector pin on a wire always
    /// does, turned end for end from 180.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Degrees>,
    /// Mirrored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<bool>,
    /// A starter symbol's key (see `symbols`), or a project symbol's. Left out with a `device` (or its `tag`), the
    /// symbol that device has still to draw: its main symbol, then a contact its part offers, a connector's other half.
    /// Refused with the choices when there is more than one, and when nothing is left to draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Without `symbol`: the definition to place (default: the built-in Two-point coil, A1 and A2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<DefinitionId>,
    /// The device to add the symbol to: its ID or any tag the app prints for it (`-K01`, a sub-part's `-B07 X01`, a
    /// PLC slot's `-N01S03`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// A new device's tag, or the device that has that tag. A terminal strip is one device: placing a terminal
    /// with an existing strip's tag (`-X1`) adds that strip's next position, and a new tag starts a new strip, so
    /// give every terminal of one strip the same tag. For a row of terminals across wires use `terminalblocks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// A continuation's name: the potential or signal it carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A continuation's caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// A continuation: `at` is where its tip goes, not its tail, so it points into a wire that starts at `at` (an
    /// incoming arrow); a wire drawn from `at` then lands on its tip. Default: the tail is at `at`, and the first wire
    /// onto it turns it to face away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<bool>,
    /// A terminal level: the strip position it goes at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// A connector pin: its name (default the next free pin). With a device that lists its contacts, the contact to
    /// draw, by its numbers (`21/22`): its symbol is chosen for it, and it keeps those numbers. A main contact is drawn
    /// with the others of its symbol. A strip's terminal by its label, or a PLC slot's channel by its number, that the
    /// device offers and no page draws, likewise. Refused when it is not listed or is drawn already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    /// A PLC channel: its number (default the next free channel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<TextOrNumber>,
    /// A PLC slot: its node, an id or a tag (null: no node; absent: the last slot's, else the only
    /// one).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub node: Option<Option<String>>,
    /// A PLC slot: its number (default the next free one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_number: Option<TextOrNumber>,
    /// The function proposal: propose (the default), move, keep, or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    /// The location proposal: propose (the default), move, keep, half, or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// A new device's contacts offered, as `setprop contacts` takes them (`1/2 NC, 1/2 NC`, `3P+1NO`): set on the
    /// device this symbol makes, and a first contact takes its numbers from them. Refused with a device that exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<String>,
    /// A part of a library of this computer, by its Manufacturer Part No, for the device to have (see `partfind` and `partpick`): `EX-K09`,
    /// or `EX-K09 by Example Works` where more than one manufacturer has that number. Without
    /// `symbol`, `device` and `tag`, the symbol that the part is drawn by is placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// A new PLC slot made by its first channel cell: its channel count, 1–256 (absent: the project's
    /// `plc.<type>.channels`), so its pins are numbered for that count from the first channel. Refused with a slot that
    /// exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<u32>,
    /// Wire each free connection point of the symbol to the free one straight across from it, level or upright, up to
    /// this many millimetres away (5 to 500; the app starts at 80). Left out, nothing is joined. A symbol or a wire in
    /// between stops it, and it never joins two terminals, PE to anything else, two potentials, two supplies, or the far
    /// side of a load to a contact or another load. `joined_in_line` in the answer lists the wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join_in_line: Option<f64>,
}

impl PlaceParams {
    /// A place at `at` with nothing else said: the built-in coil.
    pub fn at(at: ecad_model::Pt) -> PlaceParams {
        PlaceParams {
            at: Point(at),
            rotation: None,
            mirror: None,
            symbol: None,
            definition: None,
            device: None,
            tag: None,
            name: None,
            caption: None,
            tip: None,
            position: None,
            pin: None,
            channel: None,
            node: None,
            slot_number: None,
            function: None,
            location: None,
            contacts: None,
            part: None,
            channels: None,
            join_in_line: None,
        }
    }

    /// The proposal modes `function` and `location` name.
    ///
    /// # Errors
    /// An empty word.
    pub(crate) fn modes(&self) -> Result<[Mode; 2], CmdError> {
        Mode::both(self.function.as_deref(), self.location.as_deref())
    }

    /// The device `device` names in `doc`: an ID or any tag the app prints for it.
    ///
    /// # Errors
    /// It names no device, or two.
    pub(crate) fn device_id(&self, doc: &ecad_model::Document) -> Result<Option<DeviceId>, CmdError> {
        rules::device_id(doc, self.device.as_deref())
    }
}

/// `place`: a symbol in any of its forms.
pub enum Place {}
impl Request for Place {
    const ID: &'static str = "place";
    type Params = PlaceParams;
    type Reply = PlaceReply;
}

impl Command for Place {
    fn run(params: PlaceParams, s: &mut Session) -> Result<PlaceReply, CmdError> {
        if params.join_in_line.is_some_and(|mm| !ecad_electrical::wires::facing::RANGE_MM.contains(&mm)) {
            return Err(CmdError::refused("`join_in_line` is a distance from 5 to 500 mm."));
        }
        // A starter symbol, as a new device or another symbol of one.
        if params.symbol.is_some() || params.device.is_some() || params.tag.is_some() || params.part.is_some() {
            return place_symbol(s, params);
        }
        place_definition(s, params)
    }
}

/// The refusal of `part` with a symbol that makes no device of its own.
const PART_WITH_DEVICE_SYMBOL: &str =
    "`part` goes with a symbol of a device (a coil, a breaker, a lamp); give another its part with partpick once it is placed.";

/// `place {at, rotation?, mirror?, symbol, device?, tag?}`.
/// The refusal of `contacts` with a symbol that is not a built-in device symbol.
const CONTACTS_WITH_DEVICE_SYMBOL: &str = "`contacts` goes with a built-in device symbol (a coil, a contact, a switch); set a project symbol's device offer with setprop contacts once it is placed.";

fn place_symbol(s: &mut Session, mut params: PlaceParams) -> Result<PlaceReply, CmdError> {
    if let Some(part) = params.part.as_deref().filter(|_| params.symbol.is_none() && params.device.is_none() && params.tag.is_none()) {
        params.symbol = Some(crate::commands::in_any_page(s, |p, _| crate::libraries::parts::symbol_of(p, part))?);
    }
    if params.definition.is_some() && params.symbol.is_some() {
        return Err(CmdError::refused("`symbol` and `definition` are mutually exclusive"));
    }
    let key = match params.symbol.clone() {
        Some(key) => in_project(s, |p, _pg, _page| Ok(crate::symbols::commands::key_of(p, &key)))?,
        // The device's own next symbol.
        None => {
            let next = in_project(s, |p, _pg, _page| {
                let doc = p.ledger.document();
                let named = rules::project_target(doc, params.device_id(doc)?, params.tag.as_deref())?.0;
                let device =
                    named.ok_or_else(|| CmdError::refused("`symbol` (a starter symbol key, see `symbols`) is required with `device` or `tag`"))?;
                match params.pin.as_deref() {
                    Some(pin) if ecad_electrical::connectors::connector_of(doc, device).is_none() => {
                        ecad_electrical::devices::next_symbol::contact(doc, device, pin)
                    }
                    _ => ecad_electrical::devices::next_symbol::only(doc, device),
                }
            })?;
            params.pin = next.pin.clone().or(params.pin);
            next.key()
        }
    };
    // A continuation arrow: the project's symbol for `continuation`, or the one named (open, filled, or a project symbol made as one).
    let arrow = in_project(s, |p, _pg, _page| {
        let doc = p.ledger.document();
        if ecad_electrical::continuations::names_an_arrow_symbol(doc, &key) {
            ecad_electrical::continuations::arrow_symbol(doc, &key).map(Some)
        } else {
            Ok(None)
        }
    })?;
    if let Some(symbol) = arrow {
        let at = params.at.0;
        let degrees = params.rotation.unwrap_or_default();
        let mirror = params.mirror.unwrap_or(false);
        return Ok(PlaceReply::Continuation(Box::new(crate::wires::commands::place_tagless(s, &params, symbol, at, degrees, mirror)?)));
    }
    // A project symbol's key places its newest version.
    let starter = match ecad_electrical::devices::json::starter(&key) {
        Ok(st) => st,
        Err(_) if params.contacts.is_some() => return Err(CmdError::refused(CONTACTS_WITH_DEVICE_SYMBOL)),
        Err(e) => {
            return crate::symbols::commands::place_project_key(s, &params, &key)?.map(|x| PlaceReply::ProjectSymbol(Box::new(x))).ok_or(e);
        }
    };
    // One that the project's standard draws with a symbol that is another thing.
    let other = in_project(s, |p, _pg, _page| Ok(ecad_electrical::symbols::drawn::is_another(p.ledger.document(), starter)))?;
    if other && params.pin.is_none() {
        if params.contacts.is_some() {
            return Err(CmdError::refused(CONTACTS_WITH_DEVICE_SYMBOL));
        }
        if let Some(x) = crate::symbols::commands::place_project_key(s, &params, &key)? {
            return Ok(PlaceReply::ProjectSymbol(Box::new(x)));
        }
    }
    // A project that stands on ISO draws ISO's where its standard's own can't be read. Any other is told what is missing.
    let instead = in_project(s, |p, _pg, _page| {
        let doc = p.ledger.document();
        let is_iso = matches!(ecad_electrical::symbols::drawn::drawn(doc, starter)?, ecad_electrical::symbols::drawn::Drawn::Iso(_));
        let meant = ecad_electrical::symbols::drawn::stand_in(doc, starter).filter(|_| is_iso);
        Ok(meant.map(|(l, by)| (l.name.to_string(), by.key.to_string())))
    })?;
    if let Some((library, by)) = instead {
        s.echo(format!("{library} draws `{by}` for `{key}`, and is not open on this computer: the built-in symbol is placed."));
    }
    let at = params.at.0;
    if !(at.is_finite() && at.x.abs() <= ecad_electrical::commands::input::MAX_COORD && at.y.abs() <= ecad_electrical::commands::input::MAX_COORD) {
        return Err(CmdError::refused(ecad_electrical::commands::input::OUT_OF_RANGE));
    }
    let degrees = params.rotation.unwrap_or_default();
    let mirror = params.mirror.unwrap_or(false);
    // Only a built-in device symbol takes an offer: terminals, channels, connector parts and continuations have none.
    let own_path = starter.kind == ecad_electrical::symbols::Kind::Tagless
        || ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(starter.key)
        || ecad_electrical::plc::channels::cell_type(starter).is_some()
        || matches!(starter.kind, ecad_electrical::symbols::Kind::ConnectorHalf { .. });
    if own_path && params.contacts.is_some() {
        return Err(CmdError::refused(CONTACTS_WITH_DEVICE_SYMBOL));
    }
    if own_path && params.part.is_some() {
        return Err(CmdError::refused(PART_WITH_DEVICE_SYMBOL));
    }
    if params.channels.is_some() && ecad_electrical::plc::channels::cell_type(starter).is_none() {
        return Err(CmdError::refused("`channels` goes with a new slot's first channel cell; plcadd takes it for a slot."));
    }
    // A continuation is a tagless component of its own.
    if starter.kind == ecad_electrical::symbols::Kind::Tagless {
        return Ok(PlaceReply::Continuation(Box::new(crate::wires::commands::place_tagless(
            s,
            &params,
            ecad_electrical::continuations::ArrowSymbol::Starter(starter),
            at,
            degrees,
            mirror,
        )?)));
    }
    // A level, a whole terminal, a disconnect or fuse terminal joins a strip as a position.
    if ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(starter.key) {
        return Ok(PlaceReply::Level(Box::new(crate::terminal_strips::commands::place_level(s, &params, starter, at, degrees, mirror)?)));
    }
    // A channel symbol joins a slot as a channel.
    if ecad_electrical::plc::channels::cell_type(starter).is_some() {
        return Ok(PlaceReply::Channel(Box::new(crate::plc::commands::channels::place_channel(s, &params, starter, at, degrees, mirror)?)));
    }
    // A connector half or pin makes or joins a connector.
    if let ecad_electrical::symbols::Kind::ConnectorHalf { .. } = starter.kind {
        return Ok(PlaceReply::Half(Box::new(crate::connectors::commands::place_half(s, &params, starter, at, degrees, mirror)?)));
    }
    rules::one_of(params.device.is_some(), params.tag.is_some(), "device")?;
    let modes = params.modes()?;
    let tag = params.tag.clone();
    let node = params.node.clone();
    let slot_number = params.slot_number.as_ref().map(TextOrNumber::text);
    let contacts = params.contacts.clone();
    let pin = params.pin.clone();
    let turn = params.rotation.is_none();
    let placed = in_project(s, |p, pg, page| {
        let doc = p.ledger.document();
        let device = params.device_id(doc)?;
        let mut target = rules::device_target(doc, device, tag.as_deref())?;
        // The contact picked from the device's list, with its own numbers.
        if let Some(pin) = pin.as_deref() {
            target = match target {
                // A slot's terminal by its printed text.
                ecad_electrical::devices::placing::Target::Join(c) if starter.kind == ecad_electrical::symbols::Kind::SlotTerminal => {
                    ecad_electrical::devices::placing::Target::Contact(c, vec![pin.trim().to_string()])
                }
                ecad_electrical::devices::placing::Target::Join(c) => {
                    let n = ecad_electrical::devices::next_symbol::contact_as(doc, c, pin, starter.key)?;
                    if n.key() != starter.key.to_string() {
                        return Err(CmdError::refused(format!(
                            "{} contact {pin} is drawn by `{}`, not `{}`: leave `symbol` out.",
                            ecad_electrical::devices::tags::tag_words(doc, c),
                            n.key(),
                            starter.key
                        )));
                    }
                    ecad_electrical::devices::placing::Target::Contact(c, n.labels)
                }
                _ => return Err(CmdError::refused("`pin` names a contact of a device that exists: give its `device` too.")),
            };
        }
        // A terminal clicked where a strip's terminal already is is refused, as on a wire.
        if starter.kind == ecad_electrical::symbols::Kind::TerminalBlock
            && let Some(x) = ecad_electrical::connectors::strip_connection_point_at(doc, page, at)
        {
            return Err(CmdError::refused(format!(
                "{} is already there. Click elsewhere on the wire.",
                ecad_electrical::terminal_strips::connection_point_words(doc, x)
            )));
        }
        // A terminal clicked on a wire lands on it, splitting it.
        let landing = (starter.kind == ecad_electrical::symbols::Kind::TerminalBlock)
            .then(|| ecad_electrical::wires::placing::landing_point(doc, page, at))
            .flatten();
        let origin = landing.map_or(at, |on| on.at);
        let mut placement = Placement { origin, rotation: Radians::from(degrees), mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        if let Some(on) = &landing {
            placement = ecad_electrical::terminal_strips::commands::terminal_strips::on_the_wire(doc, starter, on, placement).0;
        }
        // A slot body or terminal placed into its slot near the line of the slot's cells goes onto it: its L+ and M inside the
        // slot's one frame.
        if let ecad_electrical::devices::placing::Target::Join(c) = &target
            && (ecad_electrical::plc::node::SlotKind::of_symbol(starter).is_some() || starter.kind == ecad_electrical::symbols::Kind::SlotTerminal)
        {
            ecad_electrical::plc::channels::snap_to_slot_line(doc, *c, page, starter, &mut placement, turn);
        }
        let style = style(p);
        // A new CPU or coupler with no node named starts one, which takes the tag typed: the slot is named by its place there.
        let new_type = ecad_electrical::plc::node::SlotKind::begun_by(starter);
        let starts_node = new_type.is_some_and(ecad_electrical::plc::node::SlotKind::starts_node) && node.is_none();
        let node_tag = match &mut target {
            ecad_electrical::devices::placing::Target::New(typed) if starts_node => {
                let prefix = ecad_electrical::plc::node::prefix(doc);
                Some(p.indexes.tag_high.given(&p.ledger, typed.take(), &prefix)?)
            }
            _ => None,
        };
        // A joined contact takes its part's next free offered labels.
        let sort = ecad_electrical::symbols::delayed::Sort::of(starter);
        let offer_slot = match (&target, sort) {
            (ecad_electrical::devices::placing::Target::Join(c), Some(sort)) => {
                ecad_electrical::references::devices::table::offer_labels(doc, *c, sort, &ecad_electrical::devices::placing::labels_of(doc, *c))
                    .is_some()
            }
            (ecad_electrical::devices::placing::Target::Contact(..), _) => true,
            _ => false,
        };
        let mut plan =
            ecad_electrical::devices::placing::plan_place(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, style, starter, placement, target)?;
        if let Some(text) = contacts.as_deref() {
            ecad_electrical::devices::placing::with_offer(starter, &mut plan, text)?;
        }
        let mut on_wires = ecad_electrical::wires::dropped::Joined::default();
        let land = match (landing, plan.connection_points.first()) {
            (Some(on), Some((_, _, t))) => {
                // Each placed point with where its definition draws it: a terminal with a point on each side of its
                // circle splits the wire on the two facing sides.
                let def = ecad_electrical::symbols::drawn::drawn(doc, starter)?;
                let shown: Vec<(ecad_model::PointKey, ecad_model::ConnectionPointId, ecad_model::Pt)> = plan
                    .connection_points
                    .iter()
                    .filter_map(|(k, _, t)| def.connection_points.iter().find(|d| &d.key == k).map(|d| (k.clone(), *t, d.at)))
                    .collect();
                let land =
                    ecad_electrical::terminal_strips::commands::terminal_strips::land_level(p.ledger.document(), &mut p.ids, on, &shown, placement)?;
                plan.ops.extend(land.ops.clone());
                Some((*t, land))
            }
            _ => {
                on_wires = ecad_electrical::wires::dropped::join(&mut p.ledger, &mut p.ids, page, &plan.ops)?;
                plan.ops.append(&mut on_wires.ops);
                ecad_electrical::pages::erase::merge_route_edits(&mut plan.ops);
                None
            }
        };
        let across = crate::wires::in_line::join_across(p, page, params.join_in_line, &mut plan.ops)?;
        // A new slot goes in a node when the project has a node.
        let in_node = match new_type {
            Some(_) if node_tag.is_some() => None,
            Some(t) if !plan.joined => {
                let last = p.defaults.last_placed.map(|l| l.device);
                let at = ecad_electrical::plc::node::place_target(
                    p.ledger.document(),
                    Some(t),
                    node.as_ref().map(Option::as_deref),
                    slot_number.as_deref(),
                    last,
                )?;
                if let Some((r, s)) = at {
                    ecad_electrical::plc::node::put_new_slot(p.ledger.document(), &mut plan.ops, plan.component, r, s);
                }
                at.map(|x| (t, x))
            }
            _ => None,
        };
        // The context here proposes a function and a location; an
        // unset device takes it in this transaction, a device with another value is asked about.
        let proposed = crate::symbols::draw::plan_place(p, &plan.ops, modes, plan.component, page, origin, None).map_err(CmdError::from)?;
        plan.ops.extend(proposed.ops.iter().cloned());
        // Its node is made with the function and the location the slot has got.
        let in_node = match (new_type, &node_tag) {
            (Some(t), Some(given)) => {
                let s = slot_number.as_deref().map(ecad_electrical::plc::node::read_slot_number).transpose()?.unwrap_or(0);
                let r = ecad_electrical::plc::node::start(p.ledger.document(), &mut p.ids, &mut plan.ops, given, plan.component, s)?;
                Some((t, (r, s)))
            }
            _ => in_node,
        };
        let cut = ecad_electrical::wires::cut_words::cut_wires(p.ledger.document(), &on_wires);
        let on_wires_said = ecad_electrical::wires::cut_words::said(p.ledger.document(), &on_wires);
        // With the device's own values there, the part's own find their place.
        let part = params.part.as_deref().map(|n| crate::libraries::parts::with_placing(p, n, &mut plan.ops, plan.component)).transpose()?;
        let label = if land.is_some() { "Place terminal block".to_string() } else { plan.label.clone() };
        p.apply_edit(pg, "place", &label, plan.ops.clone())?;
        p.defaults.last_placed = Some(ecad_electrical::commands::run::LastPlaced { starter: Some(starter.key), device: plan.component });
        let doc = p.ledger.document();
        if let (true, Some(sort)) = (plan.joined, sort) {
            let labels: Vec<String> = plan.connection_points.iter().map(|(_, l, _)| l.clone()).collect();
            if let Some(line) = ecad_electrical::references::devices::table::over_line(doc, plan.component, &labels, sort) {
                pg.echo(line);
            }
        }
        let pages = ecad_electrical::devices::tags::page_numbers(doc, plan.component);
        let connection_points = plan
            .connection_points
            .iter()
            .map(|(k, l, t)| PlacedPoint { key: Some(k.clone()), label: Some(l.clone()), connection_point: *t })
            .collect();
        let proposed = crate::symbols::draw::finish_place(p, pg, plan.component, plan.joined, &proposed);
        let doc = p.ledger.document();
        let mut placed = PlacedSymbol {
            device: plan.component,
            representation: plan.representation,
            item: plan.item,
            definition: plan.definition,
            symbol: starter.key.to_string(),
            tag: plan.tag.clone(),
            joined: plan.joined,
            additional: plan.additional.is_some(),
            offer_slot,
            pages,
            connection_points,
            node: None,
            slot_number: None,
            split: None,
            cut,
            not_cut: ecad_electrical::wires::cut_words::not_cut(&on_wires),
            message: None,
            joined_in_line: ecad_electrical::wires::cut_words::in_line(doc, &across),
            proposed,
        };
        if let Some(shared) = &plan.additional {
            placed.message = Some(ecad_electrical::devices::placing::additional_words(&plan.tag, shared));
        }
        if let Some((t, (r, slot_number))) = in_node {
            // In a node it may be named by its number there.
            placed.tag = ecad_electrical::devices::tags::tag_words(doc, plan.component);
            let message =
                format!("Placed {} ({}) in {} slot {slot_number}.", placed.tag, t.noun(), ecad_electrical::devices::tags::tag_words(doc, r))
                    + &ecad_electrical::plc::node::second_cpu_words(doc, plan.component);
            placed.node = Some(r);
            placed.slot_number = Some(slot_number);
            placed.message = Some(message);
        }
        // A node placed while the book has no PLC nodes page: say where to add it (it is never
        // added by itself).
        if node_tag.is_some()
            && !doc.page_order().iter().any(|pg| ecad_electrical::pages::generated::kind_of(doc, *pg) == Some(ecad_model::GenKind::PlcNodes))
        {
            placed.message = Some(format!("Placed {}. {}", placed.tag, ecad_electrical::plc::sheets::ADD_NODES_PAGE));
        }
        on_wires_said.into_iter().chain(part.into_iter().flatten()).for_each(|m| pg.echo(m));
        if let Some((t, l)) = land {
            placed.split = Some(Split { route: l.route, new: l.new });
            placed.message = Some(ecad_electrical::connectors::land_words(doc, t, &l));
        }
        Ok(placed)
    })?;
    if let Some(m) = &placed.message {
        s.echo(m.clone());
    }
    Ok(PlaceReply::Symbol(Box::new(placed)))
}

/// `place {at, rotation?, mirror?, definition?}` without a starter symbol: the definition, or the
/// built-in coil.
fn place_definition(s: &mut Session, params: PlaceParams) -> Result<PlaceReply, CmdError> {
    let at = params.at.0;
    let degrees = params.rotation.unwrap_or_default();
    let mirror = params.mirror.unwrap_or(false);
    let wanted = params.definition;
    in_project(s, |p, pg, page| {
        let doc = p.ledger.document();
        let coil = ecad_electrical::symbols::builtin::builtin_coil()?;
        let mut ops = Vec::new();
        let (def_id, def) = match wanted {
            Some(d) => (d, doc.definitions().get(&d).cloned().ok_or(CmdError::not_found("definition", "no such definition"))?),
            None => match doc.definitions().iter().find(|(_, d)| ecad_electrical::symbols::builtin::is_builtin_coil(d, &coil)) {
                Some((id, d)) => (*id, d.clone()),
                None => {
                    let id: DefinitionId = p.ids.fresh();
                    ops.push(Op::EmbedDefinition { id, definition: coil.clone() });
                    (id, coil)
                }
            },
        };
        let (c, item, r): (DeviceId, ItemId, RepresentationId) = (p.ids.fresh(), p.ids.fresh(), p.ids.fresh());
        ops.push(Op::CreateDevice { id: c, device: Device { definition: Some(def_id), ..Device::default() } });
        let mut connection_points = Vec::new();
        for td in &def.connection_points {
            let t: ConnectionPointId = p.ids.fresh();
            ops.push(Op::AddConnectionPoint {
                id: t,
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: td.label.clone(),
                    key: Some(td.key.clone()),
                    accepts: td.accepts,
                    polarity: td.polarity,
                    protective_earth: ecad_electrical::symbols::seeds_pe(&def, &td.key),
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            });
            connection_points.push(PlacedPoint { key: Some(td.key.clone()), label: td.label.as_ref().map(ToString::to_string), connection_point: t });
        }
        let placement = Placement { origin: at, rotation: Radians::from(degrees), mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        ops.push(Op::AddItem { id: item, item: Item::new(page, plain_style(p), ItemKind::Symbol(SymbolInstance { definition: def_id, placement })) });
        ops.push(Op::LinkRepresentation {
            id: r,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(c),
                page,
                form: Form::Symbol,
                role: ecad_model::Role::Part(def.part_role),
                items: vec![item],
                connection_points: BTreeMap::new(),
                locked: false,
                draws: Default::default(),
            },
        });
        let mut on_wires = ecad_electrical::wires::dropped::join(&mut p.ledger, &mut p.ids, page, &ops)?;
        ops.append(&mut on_wires.ops);
        ecad_electrical::pages::erase::merge_route_edits(&mut ops);
        let across = crate::wires::in_line::join_across(p, page, params.join_in_line, &mut ops)?;
        let cut = ecad_electrical::wires::cut_words::cut_wires(p.ledger.document(), &on_wires);
        let on_wires_said = ecad_electrical::wires::cut_words::said(p.ledger.document(), &on_wires);
        p.apply_edit(pg, "place", "Place symbol", ops)?;
        on_wires_said.into_iter().for_each(|m| pg.echo(m));
        let not_cut = ecad_electrical::wires::cut_words::not_cut(&on_wires);
        let joined_in_line = ecad_electrical::wires::cut_words::in_line(p.ledger.document(), &across);
        Ok(PlaceReply::Definition(Box::new(PlacedDefinition {
            device: c,
            item,
            definition: def_id,
            connection_points,
            cut,
            not_cut,
            joined_in_line,
        })))
    })
}

// ---------------------------------------------------------------- devices made from plain drawing

/// Plain geometry (default: the selection) becomes one new component, drawn.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertcomponentParams {
    /// The geometry, as hex handles (default: the selection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handles: Option<Bounded<String, 0, MAX_HANDLES>>,
}

/// `convertcomponent`'s answer: the new device and its symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ConvertcomponentReply {
    /// The new device.
    pub device: DeviceId,
    /// Its symbol.
    pub representation: RepresentationId,
}
impl Reply for ConvertcomponentReply {}

/// `convertcomponent`: plain geometry becomes a device.
pub enum Convertcomponent {}
impl Request for Convertcomponent {
    const ID: &'static str = "convertcomponent";
    type Params = ConvertcomponentParams;
    type Reply = ConvertcomponentReply;
}

impl Command for Convertcomponent {
    fn run(params: ConvertcomponentParams, s: &mut Session) -> Result<ConvertcomponentReply, CmdError> {
        // Every entry must be a valid hex handle: a typo is an error, never a smaller set.
        let hs: Vec<Handle> = match params.handles {
            None => s.selection(),
            Some(b) => {
                b.0.iter()
                    .map(|h| Handle::parse_hex(h).ok_or_else(|| CmdError::refused(format!("`{}` is not a valid handle", json!(h)))))
                    .collect::<Result<_, _>>()?
            }
        };
        in_project(s, |p, pg, page| {
            let map = &p.pages.get(&page).ok_or(CmdError::refused(PAGE_VIEW_NOT_FOUND))?.map;
            let mut items = Vec::new();
            // Computed parts of a traditional-view cable are left out of a selection with other
            // objects; on their own they are refused below.
            let mut drawn = None;
            for h in hs {
                match map.get(h) {
                    Some(Mapped::Item(i)) if p.ledger.document().representation_of_item(i).is_none() => items.push(i),
                    Some(Mapped::Fan(k)) if !map.is_fan(k) => drawn = Some(k),
                    Some(Mapped::Fan(k)) => return Err(CmdError::refused(views::refusal(map, k))),
                    Some(_) => return Err(CmdError::refused("only plain geometry can be converted; part of the selection already has a meaning")),
                    None => return Err(CmdError::refused("the selection holds an object this page does not know")),
                }
            }
            if items.is_empty() {
                return Err(match drawn {
                    Some(k) => CmdError::refused(views::refusal(map, k)),
                    None => CmdError::refused("select the geometry to convert"),
                });
            }
            let done = device_rules::plan_convert(&mut p.ids, page, items);
            p.apply_edit(pg, "convertcomponent", "Convert to component", done.ops)?;
            Ok(ConvertcomponentReply { device: done.component, representation: done.representation })
        })
    }
}

/// A connection point on a drawn component.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddConnectionPointParams {
    /// An item of the component, as a hex handle.
    pub handle: String,
    /// Where the connection point is, [x, y].
    pub at: Point,
    /// Its label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// `addconnectionpoint`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AddConnectionPointReply {
    /// The new connection point.
    pub connection_point: ConnectionPointId,
}
impl Reply for AddConnectionPointReply {}

/// `addconnectionpoint`: a connection point on a drawn device.
pub enum AddConnectionPoint {}
impl Request for AddConnectionPoint {
    const ID: &'static str = "addconnectionpoint";
    type Params = AddConnectionPointParams;
    type Reply = AddConnectionPointReply;
}

impl Command for AddConnectionPoint {
    fn run(params: AddConnectionPointParams, s: &mut Session) -> Result<AddConnectionPointReply, CmdError> {
        let h = Handle::parse_hex(&params.handle).ok_or_else(|| CmdError::refused(format!("`{}` is not a valid handle", json!(params.handle))))?;
        let (at, label) = (params.at.0, params.label);
        in_project(s, |p, pg, page| {
            let map = &p.pages.get(&page).ok_or(CmdError::refused(PAGE_VIEW_NOT_FOUND))?.map;
            let item = match map.get(h) {
                Some(Mapped::Item(item)) => item,
                Some(Mapped::Fan(k)) => return Err(CmdError::refused(views::refusal(map, k))),
                _ => return Err(CmdError::refused("pick an item of a component")),
            };
            let (t, ops) = device_rules::plan_addconnectionpoint(p.ledger.document(), &mut p.ids, item, at, label)?;
            p.apply_edit(pg, "addconnectionpoint", "Add connection point", ops)?;
            Ok(AddConnectionPointReply { connection_point: t })
        })
    }
}

/// The refusal of a page with no view (a project in a state it should not be in).
const PAGE_VIEW_NOT_FOUND: &str = "page view not found";
