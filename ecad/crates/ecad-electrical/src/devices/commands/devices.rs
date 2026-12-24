//! The rules of the device commands: tag settings
//! (`tagsettings`), deleting a wire, device or cable (`ecaddelete`, `devicedelete`), and the ops of
//! `convertcomponent` and `addconnectionpoint`. Typed input in, ops and a plain result (or a
//! [`CmdError`]) out.
//!
//! Each command is one definition ([`Symbols`], [`Devices`], [`Deviceprops`], [`Ecaddelete`],
//! [`Devicedelete`], [`Tagsettings`]).
//!
//! Excludes: what a handle on the page is (the engine crate's page map), and `convertcomponent` and
//! `addconnectionpoint` themselves (the engine crate's: they read the page's handles).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use ecad_model::{
    CableId, ConnectionPoint, ConnectionPointId, Device, DeviceId, Document, Form, IdAllocator, ItemId, Noun, Op, PageId, ProjectSettings, Pt,
    Representation, RepresentationId, RouteEnd, RouteId, Subject, WireId,
};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::devices;
use crate::error::CmdError;

// ---------------------------------------------------------------- tagsettings

/// The `tagsettings` prefix key of busbars, which have no symbol.
pub const BUSBAR_KEY: &str = "busbar";

/// Tag settings to write: the padding, and per starter symbol key the prefix (`None`: back to the
/// built-in one).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TagSettings {
    pub padding: Option<u8>,
    pub prefixes: Vec<(String, Option<String>)>,
    /// The busbar prefix, when given (`Some(None)`: back to the built-in one).
    pub busbar: Option<Option<String>>,
}

/// The tag settings `tagsettings` is given: `padding` digits,
/// and per starter symbol the project's own prefix (`None`: the built-in one).
///
/// # Errors
/// A padding out of range, an unknown symbol, a prefix that is not 1 to
/// [`devices::MAX_PREFIX_LETTERS`] letters.
pub(crate) fn tag_settings(padding: Option<u64>, prefixes: impl IntoIterator<Item = (String, Option<String>)>) -> Result<TagSettings, CmdError> {
    let max = ecad_model::naming::tag::MAX_PADDING;
    let padding = match padding {
        None => None,
        Some(n) => Some(
            Some(n)
                .filter(|n| (1..=u64::from(max)).contains(n))
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| CmdError::refused(format!("`padding` must be a whole number from 1 to {max}")))?,
        ),
    };
    let mut changes = Vec::new();
    let mut busbar = None;
    for (k, v) in prefixes {
        let prefix = match v {
            None => None,
            Some(t) => Some(
                devices::valid_prefix(&t)
                    .ok_or_else(|| CmdError::refused(format!("A prefix is 1 to {} letters, for example K or SR.", devices::MAX_PREFIX_LETTERS)))?,
            ),
        };
        // A busbar has no symbol: its prefix is a project setting of its own.
        if k == BUSBAR_KEY {
            busbar = Some(prefix);
            continue;
        }
        let symbol = devices::json::starter(&k)?;
        changes.push((symbol.key.to_string(), prefix));
    }
    Ok(TagSettings { padding, prefixes: changes, busbar })
}

/// Apply tag settings read by [`tag_settings`] to `after`: a prefix equal to the built-in one is
/// stored as none.
pub(crate) fn apply_tag_settings(after: &mut ProjectSettings, settings: TagSettings) {
    if let Some(n) = settings.padding {
        after.tag_padding = Some(n);
    }
    for (k, v) in settings.prefixes {
        crate::devices::set_starter_prefix(after, &k, v.as_deref());
    }
    if let Some(p) = settings.busbar {
        set_busbar_prefix(after, p.as_deref());
    }
}

/// Set (with `None` remove) the project's busbar prefix in `s`: the built-in one, or text that is not a prefix, is
/// stored as none.
pub(crate) fn set_busbar_prefix(s: &mut ProjectSettings, prefix: Option<&str>) {
    s.busbar_prefix = prefix.filter(|p| *p != devices::tags::BUSBAR_PREFIX).and_then(ecad_model::naming::prefix::TagPrefix::stored);
}

// ---------------------------------------------------------------- ecaddelete

/// What `ecaddelete` deletes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doomed {
    /// A wire: the routes drawn straight between its two connection points.
    Wire(WireId),
    /// A drawn route.
    Route(RouteId),
    Device(DeviceId),
    Cable(CableId),
}

/// A planned delete.
#[derive(Debug, Clone, PartialEq)]
pub struct Deleted {
    pub ops: Vec<Op>,
    /// A rack's cards that left it.
    pub released: usize,
    /// A cable's wires, which stay.
    pub kept: Option<usize>,
    /// What to say, when there is something to say.
    pub message: Option<String>,
}

/// Ops removing every representation of `subject` with its items.
fn remove_representations(doc: &Document, subject: Subject) -> Vec<Op> {
    let mut ops = Vec::new();
    for (rid, r) in doc.representations_of(subject) {
        ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
        for i in &r.items {
            if let Some(item) = doc.items().get(i) {
                ops.push(Op::RemoveItem { id: *i, item: item.clone() });
            }
        }
    }
    ops
}

/// The ops deleting devices `cs` with their symbols (but those in `gone`, which the edit already
/// unlinks) and connection points; their links go and a rack's cards leave it. Their routes are
/// the caller's: it frees every doomed point in one pass, so no route is edited twice. Also how many
/// cards were released.
pub(crate) fn delete_devices_ops(doc: &Document, cs: &[DeviceId], gone: &std::collections::BTreeSet<RepresentationId>) -> (Vec<Op>, usize) {
    let (mut ops, mut released) = (Vec::new(), 0);
    for c in cs {
        let Some(component) = doc.devices().get(c) else { continue };
        for (rid, r) in doc.representations_of(Subject::Device(*c)).filter(|(rid, _)| !gone.contains(rid)) {
            ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
            ops.extend(r.items.iter().filter_map(|i| doc.items().get(i).map(|item| Op::RemoveItem { id: *i, item: item.clone() })));
        }
        for (t, term) in doc.connection_points_of(*c) {
            ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
        }
        if crate::plc::edit::station_of(doc, *c).is_some() {
            let (r, n) = crate::plc::rack::release_cards(doc, *c);
            ops.extend(r);
            released += n;
        }
        // A link between two doomed devices goes once.
        for op in crate::devices::commands::device_links::unlink_ops(doc, *c) {
            if !ops.contains(&op) {
                ops.push(op);
            }
        }
        ops.push(Op::DeleteDevice { id: *c, device: component.clone() });
    }
    (ops, released)
}

fn kept_words(n: usize) -> String {
    match n {
        0 => "0 wires are".into(),
        1 => "1 wire is".into(),
        n => format!("{n} wires are"),
    }
}

/// The ops removing routes `routes` with their drawings; routes landing on them end free.
fn remove_routes(doc: &Document, routes: &[RouteId]) -> Vec<Op> {
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    for r in routes {
        edits.free_tees(*r);
    }
    for r in routes {
        edits.forget(*r);
    }
    let mut ops = edits.ops();
    for r in routes {
        ops.extend(crate::wires::routes::remove_route_ops(doc, *r));
    }
    ops
}

/// The routes drawn straight between `wire`'s two connection points.
fn direct_routes(doc: &Document, wire: &ecad_model::Wire) -> Vec<RouteId> {
    let [a, b] = wire.ends;
    doc.routes_at(a)
        .filter(|r| doc.routes().get(r).is_some_and(|x| x.ends.contains(&RouteEnd::Point(a)) && x.ends.contains(&RouteEnd::Point(b))))
        .collect()
}

/// How many lines join wire `w` along its way: deleting it leaves each with a free end.
pub fn joined_to_wire(doc: &Document, w: WireId) -> usize {
    let Some(wire) = doc.wires().get(&w) else { return 0 };
    let direct = direct_routes(doc, wire);
    doc.routes().values().filter(|r| r.ends.iter().any(|e| matches!(e, RouteEnd::On { route, .. } if direct.contains(route)))).count()
}

/// `ecaddelete {wire} | {route} | {device} | {cable}`: the object with its drawings, in
/// one transaction. A wire goes with the routes drawn straight between its two connection points
/// (the commit's rewrite takes it away) and leaves its cables; a route goes with its drawing, and
/// routes landing on it end free; a device's connection points let go of their routes and a
/// rack's cards leave it; a cable's wires stay
/// answer O3).
///
/// # Errors
/// No such conductor, route, component or cable; a wire with no route drawn straight between its
/// points.
pub(crate) fn plan_delete(doc: &Document, doomed: Doomed) -> Result<Deleted, CmdError> {
    let mut ops = Vec::new();
    match doomed {
        Doomed::Wire(c) => {
            let wire = doc.wires().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Wire))?;
            let direct = direct_routes(doc, wire);
            if direct.is_empty() {
                return Err(CmdError::refused("This wire is not drawn as one line between its two points; erase the lines it runs along instead."));
            }
            for cable in doc.cables_of(c) {
                if let Some(k) = doc.cables().get(&cable) {
                    let after = ecad_model::Cable { cores: k.cores.iter().filter(|m| m.wire() != Some(c)).cloned().collect(), ..k.clone() };
                    ops.extend(Op::modify_cable(cable, k, after));
                }
            }
            ops.extend(remove_routes(doc, &direct));
            let message = match joined_to_wire(doc, c) {
                0 => None,
                1 => Some("Deleted the wire; 1 line joined to it now ends free".to_string()),
                n => Some(format!("Deleted the wire; {n} lines joined to it now end free")),
            };
            Ok(Deleted { ops, released: 0, kept: None, message })
        }
        Doomed::Route(r) => {
            if !doc.routes().contains_key(&r) {
                return Err(CmdError::NotFound(ecad_model::Noun::Wire));
            }
            Ok(Deleted { ops: remove_routes(doc, &[r]), released: 0, kept: None, message: None })
        }
        Doomed::Device(c) => {
            if !doc.devices().contains_key(&c) {
                return Err(CmdError::NotFound(ecad_model::Noun::Device));
            }
            // Its sub-parts go with it, in the same transaction.
            let subs: Vec<DeviceId> = doc.sub_parts_of(c).collect();
            let all: Vec<DeviceId> = std::iter::once(c).chain(subs.iter().copied()).collect();
            let points: Vec<ConnectionPointId> = all.iter().flat_map(|d| doc.connection_points_of(*d).map(|(t, _)| t)).collect();
            ops.extend(crate::wires::routes::free_points_ops(doc, points));
            let (deleted, released) = delete_devices_ops(doc, &all, &std::collections::BTreeSet::new());
            ops.extend(deleted);
            let mut message =
                (released > 0).then(|| format!("Deleted {}; {}", devices::tags::tag_words(doc, c), crate::plc::rack::released_words(released)));
            if !subs.is_empty() {
                message = Some(format!(
                    "{} with its sub-parts {}",
                    message.unwrap_or_else(|| format!("Deleted {}", devices::tags::tag_words(doc, c))),
                    subs.iter().map(|s| devices::tags::tag_words(doc, *s)).collect::<Vec<_>>().join(", ")
                ));
            }
            if let Some(cleared) = crate::circuits::trace::cleared_words(doc, c) {
                message = Some(format!("{}; {cleared}", message.unwrap_or_else(|| format!("Deleted {}", devices::tags::tag_words(doc, c)))));
            }
            Ok(Deleted { ops, released, kept: None, message })
        }
        Doomed::Cable(k) => {
            let cable = doc.cables().get(&k).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
            // Its named points go with it: the lines on them end free.
            ops.extend(crate::wires::routes::free_points_ops(doc, cable.cores.iter().flat_map(|c| c.through.iter().copied())));
            ops.extend(remove_representations(doc, Subject::Cable(k)));
            ops.push(Op::DeleteCable { id: k, cable: cable.clone() });
            let kept = cable.cores.iter().filter(|m| m.position != ecad_model::CorePosition::Unplaced).count();
            let message = format!("Cable {} deleted; its {} kept.", k.hex(), kept_words(kept));
            Ok(Deleted { ops, released: 0, kept: Some(kept), message: Some(message) })
        }
    }
}

/// What goes with a device when it is deleted, and what it leaves behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoesWith {
    /// Its symbols on drawing pages (its sub-parts' too), and the numbers of those pages in book order.
    pub symbols: usize,
    pub pages: Vec<String>,
    /// It is placed on a panel.
    pub on_panel: bool,
    /// Its sub-parts' tags.
    pub sub_parts: Vec<String>,
    /// The wires left with a free end.
    pub wires: usize,
    /// The slots a node leaves on no node.
    pub slots: usize,
    /// The wires and cables it is set to protect, which are then set to none.
    pub protected: usize,
}

/// What deleting device `c` takes with it. Reads the wires once: ask when it is about to be shown.
pub fn goes_with(doc: &Document, c: DeviceId) -> GoesWith {
    let subs: Vec<DeviceId> = doc.sub_parts_of(c).collect();
    let all: Vec<DeviceId> = std::iter::once(c).chain(subs.iter().copied()).collect();
    let reps = || all.iter().flat_map(|d| doc.representations_of(Subject::Device(*d))).map(|(_, r)| r);
    let drawn: Vec<PageId> = reps().filter(|r| r.role != ecad_model::Role::Footprint).map(|r| r.page).collect();
    let points: std::collections::BTreeSet<ConnectionPointId> = all.iter().flat_map(|d| doc.connection_points_of(*d).map(|(t, _)| t)).collect();
    GoesWith {
        symbols: drawn.len(),
        pages: doc.page_order().iter().filter(|p| drawn.contains(p)).map(|p| crate::references::cables::page_number(doc, *p)).collect(),
        on_panel: reps().any(|r| r.role == ecad_model::Role::Footprint),
        sub_parts: subs.iter().map(|s| devices::tags::tag_words(doc, *s)).collect(),
        wires: doc.wires().values().filter(|w| w.ends.iter().any(|e| points.contains(e))).count(),
        slots: if crate::plc::edit::station_of(doc, c).is_some() { crate::plc::rack::release_cards(doc, c).1 } else { 0 },
        protected: {
            let (wires, cables) = crate::circuits::trace::protected_count(doc, c);
            wires + cables
        },
    }
}

impl GoesWith {
    /// `Deleted -K01 with its 3 symbols on pages 2, 4 and its place on the panel; 6 wires now end free.`
    fn deleted_words(&self, tag: &str) -> String {
        let mut with = Vec::new();
        // One symbol is the device itself on the page.
        if self.symbols > 1 {
            let page = if self.pages.len() == 1 { "page" } else { "pages" };
            with.push(format!("its {} symbols on {page} {}", self.symbols, self.pages.join(", ")));
        }
        if self.on_panel {
            with.push("its place on the panel".to_string());
        }
        if !self.sub_parts.is_empty() {
            with.push(format!("its sub-parts {}", self.sub_parts.join(", ")));
        }
        let mut said = format!("Deleted {tag}");
        if !with.is_empty() {
            said = format!("{said} with {}", crate::cables::commands::cables::and_list(&with));
        }
        if self.wires > 0 {
            said = format!(
                "{said}; {} now end{} free",
                if self.wires == 1 { "1 wire".into() } else { format!("{} wires", self.wires) },
                if self.wires == 1 { "s" } else { "" }
            );
        }
        if self.protected > 0 {
            said = format!("{said}; it no longer protects {} of the wires and cables", self.protected);
        }
        format!("{said}.")
    }
}

// ---------------------------------------------------------------- convertcomponent, addconnectionpoint

/// A component made of drawn geometry ([`plan_convert`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    pub component: DeviceId,
    pub representation: RepresentationId,
    pub ops: Vec<Op>,
}

/// `convertcomponent`: plain geometry `items` on `page` become one new component,
/// drawn.
pub fn plan_convert(ids: &mut IdAllocator, page: PageId, items: Vec<ItemId>) -> Converted {
    let (component, representation): (DeviceId, RepresentationId) = (ids.fresh(), ids.fresh());
    let ops = vec![
        Op::CreateDevice { id: component, device: Device::default() },
        Op::LinkRepresentation {
            id: representation,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(component),
                page,
                form: Form::Drawn,
                role: ecad_model::Role::Drawn,
                items,
                connection_points: BTreeMap::new(),
            },
        },
    ];
    Converted { component, representation, ops }
}

/// The refusal of an item that belongs to no component.
pub(crate) const NOT_A_COMPONENTS_ITEM: &str = "that item is not part of a component";

/// `addconnectionpoint`: a connection point labelled `label` at `at` on the drawn
/// component that `item` is part of.
///
/// # Errors
/// An item of no component; a placed symbol (its connection points come from its definition); a
/// label that is not a valid connection point name.
pub fn plan_addconnectionpoint(
    doc: &Document, ids: &mut IdAllocator, item: ItemId, at: Pt, label: Option<String>,
) -> Result<(ConnectionPointId, Vec<Op>), CmdError> {
    let label = label.as_deref().map(crate::devices::point_label).transpose()?;
    let (rid, r) = doc.representation_of_item(item).ok_or(CmdError::refused(NOT_A_COMPONENTS_ITEM))?;
    let Subject::Device(c) = r.subject else { return Err(CmdError::refused(NOT_A_COMPONENTS_ITEM)) };
    if r.form != Form::Drawn {
        return Err(CmdError::refused("connection points of placed symbols come from their definition"));
    }
    let t: ConnectionPointId = ids.fresh();
    let mut after = r.clone();
    after.connection_points.insert(t, at);
    let ops = vec![
        Op::AddConnectionPoint {
            id: t,
            connection_point: ConnectionPoint {
                owner: c.into(),
                label,
                key: None,
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                role: None,
            },
        },
        Op::ModifyRepresentation { id: rid, before: r.clone(), after },
    ];
    Ok((t, ops))
}

/// Every starter symbol's prefix as this project uses it (`-K`).
pub(crate) fn prefixes(doc: &ecad_model::Document) -> BTreeMap<String, String> {
    crate::symbols::catalogue::STARTERS
        .iter()
        // Junctions and continuations have no tag.
        .filter(|s| s.kind != crate::symbols::Kind::Tagless)
        .map(|s| (s.key.to_string(), format!("-{}", devices::prefix_for(doc, s))))
        .chain(std::iter::once((BUSBAR_KEY.to_string(), format!("-{}", devices::tags::busbar_prefix(doc)))))
        .collect()
}

// ---------------------------------------------------------------- the commands (generic)

/// The starter symbols and devices matching `query`. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolsParams {
    /// What to look for (absent: everything).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

/// `symbols`: find a starter symbol or a device.
pub enum Symbols {}
impl Request for Symbols {
    const ID: &'static str = "symbols";
    type Params = SymbolsParams;
    type Reply = devices::json::SymbolsReply;
}

impl Generic for Symbols {
    const TITLE: &'static str = "Find Symbol";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: SymbolsParams, cx: &mut Cx<'_>) -> Result<Outcome<devices::json::SymbolsReply>, CmdError> {
        Ok(Outcome::answer(devices::json::symbols(cx.doc, p.query.as_deref())))
    }
}

/// The devices whose tag starts with `tag`. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevicesParams {
    /// The start of the tags to list (absent: every device).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// `devices`: list the devices.
pub enum Devices {}
impl Request for Devices {
    const ID: &'static str = "devices";
    type Params = DevicesParams;
    type Reply = devices::json::DevicesReply;
}

impl Generic for Devices {
    const TITLE: &'static str = "List Devices";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: DevicesParams, cx: &mut Cx<'_>) -> Result<Outcome<devices::json::DevicesReply>, CmdError> {
        Ok(Outcome::answer(devices::json::devices_listed(cx.doc, p.tag.as_deref())))
    }
}

/// A device's properties. Read only; the interactive form changes them.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevicepropsParams {
    /// The device.
    pub device: DeviceId,
}

/// `deviceprops`: a device's properties.
pub enum Deviceprops {}
impl Request for Deviceprops {
    const ID: &'static str = "deviceprops";
    type Params = DevicepropsParams;
    type Reply = devices::json::DeviceProps;
}

impl Generic for Deviceprops {
    const TITLE: &'static str = "Device Properties";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: DevicepropsParams, cx: &mut Cx<'_>) -> Result<Outcome<devices::json::DeviceProps>, CmdError> {
        if !cx.doc.devices().contains_key(&p.device) {
            return Err(CmdError::NotFound(Noun::Device));
        }
        Ok(Outcome::answer(devices::json::device_props(cx.doc, p.device)))
    }
}

/// Deletes one wire, device or cable with its drawings, in one transaction; give exactly one of `wire`,
/// `device` and `cable`. A cable's wires stay.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EcaddeleteParams {
    /// A wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// A device (or any component).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// A cable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
}

/// `ecaddelete`'s answer: `how` says what else the delete did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum EcaddeleteReply {
    /// Deleted, nothing else.
    Deleted,
    /// A cable deleted; its wires stay.
    KeptWires {
        /// How many wires stay.
        kept: usize,
        /// What to tell the person.
        message: String,
    },
    /// A rack deleted; its cards left it.
    ReleasedCards {
        /// How many cards left it.
        released: usize,
        /// What to tell the person.
        message: String,
    },
}
impl Reply for EcaddeleteReply {}

/// `ecaddelete`: delete a wire, device or cable.
pub enum Ecaddelete {}
impl Request for Ecaddelete {
    const ID: &'static str = "ecaddelete";
    type Params = EcaddeleteParams;
    type Reply = EcaddeleteReply;
}

impl Generic for Ecaddelete {
    const TITLE: &'static str = "Delete Electrical Object";

    fn run(p: EcaddeleteParams, cx: &mut Cx<'_>) -> Result<Outcome<EcaddeleteReply>, CmdError> {
        let doomed = match (p.wire, p.device, p.cable) {
            (Some(c), _, _) => Doomed::Wire(c),
            (None, Some(c), _) => Doomed::Device(c),
            (None, None, Some(k)) => Doomed::Cable(k),
            (None, None, None) => return Err(CmdError::refused("`wire`, `device` or `cable` (hex id) is required")),
        };
        let done = plan_delete(cx.doc, doomed)?;
        // A rack's release is also echoed.
        let (answer, echo) = match (done.kept, done.message) {
            (Some(kept), Some(message)) => (EcaddeleteReply::KeptWires { kept, message }, None),
            (None, Some(message)) => (EcaddeleteReply::ReleasedCards { released: done.released, message: message.clone() }, Some(message)),
            _ => (EcaddeleteReply::Deleted, None),
        };
        Ok(Outcome::edit("Delete", done.ops, answer).echo(echo))
    }
}

/// Deletes a device with every symbol of it, as `ecaddelete` does.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DevicedeleteParams {
    /// The device.
    pub device: DeviceId,
}

/// `devicedelete`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DevicedeleteReply {
    /// What to tell the person.
    pub message: String,
}
impl Reply for DevicedeleteReply {}

/// `devicedelete`: delete a device with its symbols.
pub enum Devicedelete {}
impl Request for Devicedelete {
    const ID: &'static str = "devicedelete";
    type Params = DevicedeleteParams;
    type Reply = DevicedeleteReply;
}

impl Generic for Devicedelete {
    const TITLE: &'static str = "Delete Device";

    fn run(p: DevicedeleteParams, cx: &mut Cx<'_>) -> Result<Outcome<DevicedeleteReply>, CmdError> {
        let tag = devices::tags::tag_words(cx.doc, p.device);
        let with = goes_with(cx.doc, p.device);
        let done = plan_delete(cx.doc, Doomed::Device(p.device))?;
        // A rack's release is also echoed.
        let echo = done.message.filter(|_| done.kept.is_none());
        let message = with.deleted_words(&tag);
        Ok(Outcome::edit("Delete", done.ops, DevicedeleteReply { message }).echo(echo))
    }
}

/// How many digits automatic tag numbers have, and the project's own prefix per starter symbol ({"coil": "KA"};
/// null goes back to the built-in one). One transaction; with nothing to change, or no parameters, it records
/// nothing and lists the settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TagsettingsParams {
    /// Digits of automatic tag numbers, 1 to 6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<u64>,
    /// Per starter symbol, the project's prefix (null: the built-in one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefixes: Option<BTreeMap<String, Option<String>>>,
}

/// `tagsettings`' answer: the settings as they are now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TagsettingsReply {
    /// Whether anything changed.
    pub changed: bool,
    /// Digits of automatic tag numbers.
    pub padding: u8,
    /// Every starter symbol's prefix (`-K`), by its key.
    pub prefixes: BTreeMap<String, String>,
}
impl Reply for TagsettingsReply {}

/// `tagsettings`: tag padding and prefixes.
pub enum Tagsettings {}
impl Request for Tagsettings {
    const ID: &'static str = "tagsettings";
    type Params = TagsettingsParams;
    type Reply = TagsettingsReply;
}

impl Generic for Tagsettings {
    const TITLE: &'static str = "Tag Settings";

    fn run(p: TagsettingsParams, cx: &mut Cx<'_>) -> Result<Outcome<TagsettingsReply>, CmdError> {
        let settings = tag_settings(p.padding, p.prefixes.unwrap_or_default())?;
        let before = cx.doc.settings().clone();
        let mut after = before.clone();
        apply_tag_settings(&mut after, settings);
        let changed = after != before;
        let ops = if changed { vec![Op::SetProjectSettings { before, after }] } else { Vec::new() };
        Ok(Outcome::edit_then("Tag settings", ops, move |doc| TagsettingsReply { changed, padding: devices::padding(doc), prefixes: prefixes(doc) }))
    }
}
