//! The rules of `place`: which device a placed
//! symbol joins, or which tag a new one takes, for each form of `place`, and the checks of a
//! tagless symbol's name and caption. Typed input in, a target or a refusal out.
//!
//! [`PlaceReply`] is what `place` answers, one struct per form.
//!
//! Excludes: building the symbol's ops (each form's own planner: [`crate::devices::placing::plan_place`],
//! the strip, slot and connector planners) and committing (the engine crate's `place`).

use ecad_model::naming::id::{AidId, ItemId, RouteId};
use ecad_model::naming::tag::{self, Style};
use ecad_model::{ChannelRole, ConnectionPointId, DefinitionId, DeviceId, Document, End, Noun, PointKey, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::devices::{self};

use crate::commands::run::Reply;
use crate::devices::placing::Target;
use crate::error::CmdError;
use crate::symbols::proposals::Proposed;
use crate::symbols::{Side, Starter};

/// The device `device` names: an ID or any tag the app prints for it ([`devices::tags::device_named`];
/// `None` when not given).
///
/// # Errors
/// It names no device (an ID of none: "No such device."), or two.
pub fn device_id(doc: &Document, device: Option<&str>) -> Result<Option<DeviceId>, CmdError> {
    match device {
        None => Ok(None),
        Some(t) if t.trim().len() == 32 && DeviceId::parse(t.trim()).is_some_and(|c| !doc.devices().contains_key(&c)) => {
            Err(CmdError::NotFound(Noun::Device))
        }
        Some(t) => devices::tags::device_named(doc, t).map(Some),
    }
}

/// Refuse `device` and `tag` together: `tag` names a new `what`, `device` joins one.
///
/// # Errors
/// Both given.
pub fn one_of(device: bool, tag: bool, what: &str) -> Result<(), CmdError> {
    match device && tag {
        true => Err(CmdError::input(format!("`tag` is for a new {what}; `device` joins an existing one"))),
        false => Ok(()),
    }
}

fn style(doc: &Document) -> Style {
    crate::defaults::print::tag_style(doc)
}

/// What a starter symbol `place`d makes: another symbol of `device`, a new device
/// tagged `tag`, or a new device with the next automatic tag.
///
/// # Errors
/// No such device; a connector half's tag; a tag that does not read.
pub fn device_target(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<Target, CmdError> {
    match (device, tag) {
        (Some(c), _) if doc.devices().contains_key(&c) => Ok(Target::Join(c)),
        (Some(_), _) => Err(CmdError::NotFound(Noun::Device)),
        (None, Some(t)) => {
            if let Some(Ok((c, Some(side), _))) = crate::connectors::resolve(doc, t) {
                return Err(CmdError::refused(format!(
                    "{} is the {} half of {}. Pick another tag.",
                    t.trim(),
                    side.word(),
                    devices::tags::tag_words(doc, c)
                )));
            }
            if let Some(c) = devices::tags::printed_named(doc, t) {
                return Ok(Target::Join(c));
            }
            Ok(Target::New(Some(tag::enter(t, style(doc))?)))
        }
        (None, None) => Ok(Target::New(None)),
    }
}

/// What a project symbol `place`d joins (pack re-run, bug 2): `device`, or the
/// device that already holds the typed tag (a tag is an identity), else a new device with that
/// tag. Devices and cables share one namespace.
///
/// # Errors
/// A tag that does not read, or a cable's.
pub fn project_target(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<(Option<DeviceId>, Option<tag::Entry>), CmdError> {
    let Some(t) = tag else { return Ok((device, None)) };
    if let Some(c) = devices::tags::printed_named(doc, t) {
        return Ok((Some(c), None));
    }
    free_or_held(doc, tag::enter(t, style(doc))?, "device")
}

/// The device that holds the typed tag, or the typed tag to give a new one.
fn free_or_held(doc: &Document, typed: tag::Entry, noun: &str) -> Result<(Option<DeviceId>, Option<tag::Entry>), CmdError> {
    let tag::Entry::Tag(given) = &typed else { return Ok((None, Some(typed))) };
    match devices::tags::holder_of(doc, &given.key(), None) {
        Some(c) => Ok((Some(c), None)),
        None if !doc.cables_with(&given.key()).is_empty() => {
            Err(CmdError::refused(format!("Tag {} is a cable's; choose another tag for a {noun}.", given.shown())))
        }
        None => Ok((None, Some(typed))),
    }
}

/// The strip a level symbol joins: `device`, or the strip tagged `tag`, else a
/// new strip with that tag (`None`, `None`: a new strip with the next tag).
///
/// # Errors
/// No such device; a device that is not a strip; a tag that does not read, or a cable's.
pub fn strip_target(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<(Option<DeviceId>, Option<tag::Entry>), CmdError> {
    let not_strip = |c: DeviceId| {
        CmdError::refused(format!(
            "{} is not a terminal strip. Name a strip (-X01), or leave it out for a new one.",
            devices::tags::tag_words(doc, c)
        ))
    };
    match (device, tag) {
        (Some(c), _) if !doc.devices().contains_key(&c) => Err(CmdError::NotFound(Noun::Device)),
        (Some(c), _) if crate::terminal_strips::strip_of(doc, c).is_none() => Err(not_strip(c)),
        (Some(c), _) => Ok((Some(c), None)),
        (None, Some(t)) => {
            if let Some(c) = devices::tags::printed_named(doc, t) {
                return if crate::terminal_strips::strip_of(doc, c).is_some() { Ok((Some(c), None)) } else { Err(not_strip(c)) };
            }
            let typed = tag::enter(t, devices::padding(doc))?;
            if let tag::Entry::Tag(given) = &typed
                && let Some(c) = devices::tags::holder_of(doc, &given.key(), None)
            {
                return if crate::terminal_strips::strip_of(doc, c).is_some() { Ok((Some(c), None)) } else { Err(not_strip(c)) };
            }
            free_or_held(doc, typed, "strip")
        }
        (None, None) => Ok((None, None)),
    }
}

/// The slot a channel symbol joins: `device`, or the device tagged `tag`, else a
/// new slot with that tag (`None`, `None`: a new slot with the next tag).
///
/// # Errors
/// No such device; a tag that does not read.
pub fn slot_target(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<(Option<DeviceId>, Option<tag::Entry>), CmdError> {
    match (device, tag) {
        (Some(c), _) if doc.devices().contains_key(&c) => Ok((Some(c), None)),
        (Some(_), _) => Err(CmdError::NotFound(Noun::Device)),
        (None, Some(t)) => {
            if let Some(c) = devices::tags::printed_named(doc, t) {
                return Ok((Some(c), None));
            }
            let typed = tag::enter(t, style(doc))?;
            Ok(match &typed {
                tag::Entry::Tag(g) => match devices::tags::holder_of(doc, &g.key(), None) {
                    Some(c) => (Some(c), None),
                    None => (None, Some(typed)),
                },
                tag::Entry::Next(_) => (None, Some(typed)),
            })
        }
        (None, None) => Ok((None, None)),
    }
}

/// The connector a half or pin symbol of `side` joins: `device` (an ID or a
/// tag), or the connector a half's tag (`-X01.P`) or a tag names, else a new connector with that
/// tag.
///
/// # Errors
/// A device that cannot be found; both `device` and `tag`; the other half's tag; a cable's tag; a
/// device that is not a connector.
pub fn connector_target(
    doc: &Document, side: Side, device: Option<&str>, tag: Option<&str>,
) -> Result<(Option<DeviceId>, Option<tag::Entry>), CmdError> {
    let mut found = crate::connectors::commands::device_for(doc, device, side)?;
    one_of(device.is_some(), tag.is_some(), "connector")?;
    let mut new_tag = None;
    if let Some(t) = tag
        && let Some(named) = crate::connectors::resolve(doc, t)
    {
        // A half's tag (`-X01.P`) names its connector and that half.
        let (c, half, _) = named?;
        if let Some(h) = half {
            crate::connectors::commands::check_half(doc, t, c, h, side)?;
        }
        found = Some(c);
    } else if let Some(t) = tag {
        let (c, typed) = free_or_held(doc, tag::enter(t, style(doc))?, "device")?;
        found = c.or(found);
        new_tag = typed;
    }
    if let Some(c) = found
        && !crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating)
    {
        return Err(CmdError::refused(crate::connectors::not_a_connector(doc, c)));
    }
    Ok((found, new_tag))
}

/// A tagless symbol's name and caption as `place` takes them: a
/// continuation is part of no device, needs a name and may have a caption.
///
/// # Errors
/// `device` or `tag` given; a name or caption that does not read; no name for a continuation; a
/// caption on anything but a continuation.
pub fn tagless(starter: &Starter, joins: bool, name: Option<&str>, caption: Option<&str>) -> Result<(Option<String>, Option<String>), CmdError> {
    if joins {
        return Err(CmdError::refused(format!("A {} has no tag and is not part of a device.", starter.name.to_lowercase())));
    }
    let name = match name {
        Some(n) => Some(crate::wires::valid_name(n)?),
        None => None,
    };
    if starter.key.is_continuation() && name.is_none() {
        return Err(CmdError::input("`name` is required for a reference (the potential or signal it carries, e.g. 24V)"));
    }
    // A continuation may be placed with its caption.
    let caption = match caption {
        None => None,
        Some(_) if !starter.key.is_continuation() => {
            return Err(CmdError::refused(format!("Only reference arrows have a caption; that is a {}.", starter.name.to_lowercase())));
        }
        Some(t) => crate::continuations::caption_text(Some(t))?,
    };
    Ok((name, caption))
}

/// `place`'s answer: `placed` says which form placed what.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "placed", rename_all = "snake_case")]
pub enum PlaceReply {
    /// A starter symbol, as a new device or another symbol of one.
    Symbol(Box<PlacedSymbol>),
    /// A continuation (a drawing aid, no device).
    Continuation(Box<PlacedContinuation>),
    /// A terminal level, joining a strip as a position.
    Level(Box<PlacedLevel>),
    /// A PLC channel, joining a slot.
    Channel(Box<PlacedChannel>),
    /// A connector half or pin.
    Half(Box<PlacedHalf>),
    /// A project symbol.
    ProjectSymbol(Box<PlacedProjectSymbol>),
    /// A definition (by default the built-in two-point coil), with no starter symbol.
    Definition(Box<PlacedDefinition>),
}
impl Reply for PlaceReply {}

impl PlaceReply {
    /// The device placed or joined (none for a continuation).
    pub fn component(&self) -> Option<DeviceId> {
        match self {
            PlaceReply::Symbol(x) => Some(x.device),
            PlaceReply::Continuation(_) => None,
            PlaceReply::Level(x) => Some(x.device),
            PlaceReply::Channel(x) => Some(x.device),
            PlaceReply::Half(x) => Some(x.device),
            PlaceReply::ProjectSymbol(x) => Some(x.device),
            PlaceReply::Definition(x) => Some(x.device),
        }
    }

    /// The wires drawn straight across to the points it faces.
    pub fn joined_in_line(&self) -> &[InLineWire] {
        match self {
            PlaceReply::Symbol(x) => &x.joined_in_line,
            PlaceReply::Continuation(_) => &[],
            PlaceReply::Level(x) => &x.joined_in_line,
            PlaceReply::Channel(x) => &x.joined_in_line,
            PlaceReply::Half(x) => &x.joined_in_line,
            PlaceReply::ProjectSymbol(x) => &x.joined_in_line,
            PlaceReply::Definition(x) => &x.joined_in_line,
        }
    }

    /// The message the place said, if any.
    pub fn message(&self) -> Option<&str> {
        match self {
            PlaceReply::Symbol(x) => x.message.as_deref(),
            PlaceReply::Level(x) => Some(&x.message),
            PlaceReply::Channel(x) => Some(&x.message),
            PlaceReply::Half(x) => Some(&x.message),
            PlaceReply::Continuation(_) | PlaceReply::ProjectSymbol(_) | PlaceReply::Definition(_) => None,
        }
    }
}

/// A connection point a placed symbol made: its definition key, label and ID.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedPoint {
    /// Its key in the definition.
    pub key: Option<PointKey>,
    /// Its label.
    pub label: Option<String>,
    /// The connection point.
    pub connection_point: ConnectionPointId,
}

/// A wire split where a symbol landed on it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Split {
    /// The route split: it keeps its first end.
    pub route: RouteId,
    /// The new second part.
    pub new: RouteId,
}

/// A wire cut where a symbol was put on it: each part ends on a connection point of the symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CutWire {
    /// Its line, which keeps its first end.
    pub route: RouteId,
    /// The wire as it was, by its number or its ends.
    pub wire: String,
}

/// A wire drawn straight across from a placed symbol to a point it faces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InLineWire {
    /// Its line.
    pub route: RouteId,
    /// The symbol's connection point.
    pub from: ConnectionPointId,
    /// The connection point it faces.
    pub to: ConnectionPointId,
    /// The two points in words (`-K1:1 to -Q1:2`).
    pub words: String,
}

/// `place` of a starter symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedSymbol {
    /// The device.
    pub device: DeviceId,
    /// The new symbol.
    pub representation: RepresentationId,
    /// Its drawn item.
    pub item: ItemId,
    /// Its definition.
    pub definition: DefinitionId,
    /// The starter symbol's key.
    pub symbol: String,
    /// The device's tag.
    pub tag: String,
    /// Whether it joined a device that was there.
    pub joined: bool,
    /// Whether it joined as an additional main symbol (the device's main symbol drawn again).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub additional: bool,
    /// Whether a joined contact took its part's next offered labels.
    pub offer_slot: bool,
    /// The pages the device is now drawn on, by position.
    pub pages: Vec<usize>,
    /// Its connection points, in definition order.
    pub connection_points: Vec<PlacedPoint>,
    /// A new PLC slot's node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<DeviceId>,
    /// A new PLC slot's number in that node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_number: Option<u32>,
    /// A terminal block that landed on a wire: the wire split.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    /// The wires cut where the symbol stands on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<CutWire>,
    /// Why the symbol is not wired into a wire it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_cut: Option<String>,
    /// What to tell the person, for a slot in a node or a terminal block on a wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
    /// What the place proposed for function and location.
    #[serde(flatten)]
    pub proposed: Proposed,
}

/// A wire end a continuation attached to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Attached {
    /// The wire's route.
    pub route: RouteId,
    /// Which of its ends.
    pub end: End,
}

/// `place` of a continuation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedContinuation {
    /// The continuation.
    pub aid: AidId,
    /// Its symbol.
    pub representation: RepresentationId,
    /// Its drawn item.
    pub item: ItemId,
    /// Its definition.
    pub definition: DefinitionId,
    /// The starter symbol's key.
    pub symbol: String,
    /// Its connection point.
    pub connection_point: ConnectionPointId,
    /// Its name: the potential or signal it carries.
    pub name: Option<String>,
    /// Its caption.
    pub caption: Option<String>,
    /// The loose wire ends it attached to.
    pub attached: Vec<Attached>,
    /// The number the net keeps and the ones dropped, when it joined nets with different numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_number: Option<crate::wires::kept_number::KeptNumber>,
}

/// `place` of a terminal level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedLevel {
    /// The strip.
    pub device: DeviceId,
    /// The starter symbol's key.
    pub symbol: String,
    /// The strip's tag.
    pub tag: String,
    /// The position it went at.
    pub position: String,
    /// Whether it joined a strip that was there.
    pub joined: bool,
    /// Its connection points.
    pub connection_points: Vec<PlacedPoint>,
    /// A level that landed on a wire: the wire split.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    /// What to tell the person.
    pub message: String,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
    /// What the place proposed for function and location.
    #[serde(flatten)]
    pub proposed: Proposed,
}

/// A connection point of a placed PLC channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelPoint {
    /// Its role in the channel.
    pub role: ChannelRole,
    /// Its pin label.
    pub label: String,
    /// Its key on the slot.
    pub key: Option<PointKey>,
    /// The connection point.
    pub connection_point: ConnectionPointId,
}

/// `place` of a PLC channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedChannel {
    /// The slot.
    pub device: DeviceId,
    /// The slot's tag.
    pub tag: String,
    /// Whether it joined a slot that was there.
    pub joined: bool,
    /// The channel's number, as the slot numbers them.
    pub channel: u32,
    /// The channel's index on the slot, from 0.
    pub index: u32,
    /// The new cell.
    pub representation: RepresentationId,
    /// Its drawn item.
    pub item: ItemId,
    /// The starter symbol's key.
    pub symbol: String,
    /// Its connection points.
    pub connection_points: Vec<ChannelPoint>,
    /// What to tell the person.
    pub message: String,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
    /// What the place proposed for function and location.
    #[serde(flatten)]
    pub proposed: Proposed,
}

/// A pin of a placed connector half.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HalfPoint {
    /// The connection point.
    pub connection_point: ConnectionPointId,
    /// The half it is on.
    pub side: Side,
    /// The half's key.
    pub key: Option<PointKey>,
    /// Its label, as drawn: the pin's name.
    pub label: String,
    /// The pin's name.
    pub pin: String,
    /// The pin in words (`-X1:3`).
    pub name: String,
}

/// `place` of a connector half or pin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedHalf {
    /// The connector.
    pub device: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Whether it joined a connector that was there.
    pub joined: bool,
    /// The new symbol.
    pub representation: RepresentationId,
    /// Its definition.
    pub definition: DefinitionId,
    /// The starter symbol's key.
    pub symbol: String,
    /// The pins it draws.
    pub connection_points: Vec<HalfPoint>,
    /// The wires a pin landed on, split.
    pub split: Vec<Split>,
    /// What to tell the person.
    pub message: String,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
    /// What the place proposed for function and location.
    #[serde(flatten)]
    pub proposed: Proposed,
}

/// `place` of a project symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedProjectSymbol {
    /// The device.
    pub device: DeviceId,
    /// The new symbol.
    pub representation: RepresentationId,
    /// The project symbol's version placed.
    pub definition: DefinitionId,
    /// The device's tag.
    pub tag: String,
    /// Whether it joined a device that was there.
    pub joined: bool,
    /// Whether it joined as an additional main symbol (the device's main symbol drawn again).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub additional: bool,
    /// Its connection points, in definition order.
    pub connection_points: Vec<PlacedPoint>,
    /// The wires cut where the symbol stands on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<CutWire>,
    /// Why the symbol is not wired into a wire it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_cut: Option<String>,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
    /// What the place proposed for function and location.
    #[serde(flatten)]
    pub proposed: Proposed,
}

/// `place` of a definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlacedDefinition {
    /// The new device.
    pub device: DeviceId,
    /// Its drawn item.
    pub item: ItemId,
    /// The definition placed.
    pub definition: DefinitionId,
    /// Its connection points.
    pub connection_points: Vec<PlacedPoint>,
    /// The wires cut where the symbol stands on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<CutWire>,
    /// Why the symbol is not wired into a wire it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_cut: Option<String>,
    /// The wires drawn straight across to the points it faces, where `join_in_line` asked for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_in_line: Vec<InLineWire>,
}
