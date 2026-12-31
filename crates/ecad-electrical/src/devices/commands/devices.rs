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
use std::collections::{BTreeMap, BTreeSet};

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
/// The `tagsettings` prefix key of cables, which have no symbol.
pub const CABLE_KEY: &str = "cable";

/// Tag settings to write: the padding, and per starter symbol key the prefix (`None`: back to the
/// built-in one).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TagSettings {
    pub padding: Option<u8>,
    pub prefixes: Vec<(String, Option<String>)>,
    /// The busbar prefix, when given (`Some(None)`: back to the built-in one).
    pub busbar: Option<Option<String>>,
    /// The cable prefix, when given (`Some(None)`: back to the built-in one).
    pub cable: Option<Option<String>>,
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
    let (mut busbar, mut cable) = (None, None);
    for (k, v) in prefixes {
        let prefix = match v {
            None => None,
            Some(t) => Some(
                devices::valid_prefix(&t)
                    .ok_or_else(|| CmdError::refused(format!("A prefix is 1 to {} letters, for example K or SR.", devices::MAX_PREFIX_LETTERS)))?,
            ),
        };
        // A busbar and a cable have no symbol: their prefixes are project settings of their own.
        match k.as_str() {
            BUSBAR_KEY => busbar = Some(prefix),
            CABLE_KEY => cable = Some(prefix),
            _ => changes.push((devices::json::starter(&k)?.key.to_string(), prefix)),
        }
    }
    Ok(TagSettings { padding, prefixes: changes, busbar, cable })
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
    if let Some(p) = settings.cable {
        set_cable_prefix(after, p.as_deref());
    }
}

/// Set (with `None` remove) the project's busbar prefix in `s`: the built-in one, or text that is not a prefix, is
/// stored as none.
pub(crate) fn set_busbar_prefix(s: &mut ProjectSettings, prefix: Option<&str>) {
    s.busbar_prefix = prefix.filter(|p| *p != devices::tags::BUSBAR_PREFIX).and_then(ecad_model::naming::prefix::TagPrefix::stored);
}

/// Set (with `None` remove) the project's cable prefix in `s`, as [`set_busbar_prefix`] does the busbar's.
pub(crate) fn set_cable_prefix(s: &mut ProjectSettings, prefix: Option<&str>) {
    s.cable_prefix = prefix.filter(|p| *p != devices::tags::CABLE_PREFIX).and_then(ecad_model::naming::prefix::TagPrefix::stored);
}

// ---------------------------------------------------------------- ecaddelete

/// What a delete takes, each once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Doomed {
    /// Wires: each with the routes drawn straight between its two connection points.
    pub wires: BTreeSet<WireId>,
    pub devices: BTreeSet<DeviceId>,
    pub cables: BTreeSet<CableId>,
}

/// A planned delete.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deleted {
    pub ops: Vec<Op>,
    /// The slots that left a deleted node.
    pub released: usize,
    /// A lone cable's wires, which stay.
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
/// unlinks) and connection points; their links go and a node's slots leave it. Their routes are
/// the caller's: it frees every doomed point in one pass, so no route is edited twice. Also how many
/// slots were released.
pub(crate) fn delete_devices_ops(doc: &Document, cs: &[DeviceId], gone: &BTreeSet<RepresentationId>) -> (Vec<Op>, usize) {
    let doomed: BTreeSet<DeviceId> = cs.iter().copied().collect();
    let mut ops = crate::devices::commands::device_links::unlink_ops(doc, &doomed);
    let mut released = 0;
    for c in cs {
        let Some(component) = doc.devices().get(c) else { continue };
        for (rid, r) in doc.representations_of(Subject::Device(*c)).filter(|(rid, _)| !gone.contains(rid)) {
            ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
            ops.extend(r.items.iter().filter_map(|i| doc.items().get(i).map(|item| Op::RemoveItem { id: *i, item: item.clone() })));
        }
        for (t, term) in doc.connection_points_of(*c) {
            ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
        }
        if crate::plc::edit::node_of(doc, *c).is_some() {
            let (r, n) = crate::plc::node::release_slots(doc, *c, &doomed);
            ops.extend(r);
            released += n;
            ops.extend(crate::plc::drawn_overview::remove_ops(doc, *c, gone));
        }
        ops.extend(off_the_panel(doc, *c));
        ops.push(Op::DeleteDevice { id: *c, device: component.clone() });
    }
    (ops, released)
}

/// The op that takes busbar `c`'s place on a panel with it, if it lies on one.
pub(crate) fn off_the_panel(doc: &Document, c: DeviceId) -> Option<Op> {
    crate::panel::busbar_place(doc, c).map(|(id, item)| Op::DeletePanelItem { id, item: item.clone() })
}

fn kept_words(n: usize) -> String {
    match n {
        0 => "0 wires are".into(),
        1 => "1 wire is".into(),
        n => format!("{n} wires are"),
    }
}

/// The routes drawn straight between `wire`'s two connection points.
fn direct_routes(doc: &Document, wire: &ecad_model::Wire) -> Vec<RouteId> {
    let [a, b] = wire.ends;
    doc.routes_at(a)
        .filter(|r| doc.routes().get(r).is_some_and(|x| x.ends.contains(&RouteEnd::Point(a)) && x.ends.contains(&RouteEnd::Point(b))))
        .collect()
}

/// How many lines join the wires `ws` along their way: deleting them leaves each with a free end.
pub fn joined_to_wires(doc: &Document, ws: &BTreeSet<WireId>) -> usize {
    let direct: BTreeSet<RouteId> = ws.iter().filter_map(|w| doc.wires().get(w)).flat_map(|w| direct_routes(doc, w)).collect();
    let lands = |r: &ecad_model::Route| r.ends.iter().any(|e| e.route().is_some_and(|on| direct.contains(&on)));
    doc.routes().iter().filter(|(id, r)| !direct.contains(id) && lands(r)).count()
}

/// The sub-parts of the devices `cs`, and theirs, that are not in `cs` themselves.
fn sub_parts(doc: &Document, cs: &BTreeSet<DeviceId>) -> Vec<DeviceId> {
    let mut seen = cs.clone();
    cs.iter().flat_map(|c| doc.all_sub_parts_of(*c)).filter(|s| seen.insert(*s)).collect()
}

/// `ecaddelete`: the objects with their drawings, in one transaction. A wire goes with the routes drawn straight between
/// its two connection points (the commit's rewrite takes it away) and leaves its cables, and routes landing on it end
/// free; a device's connection points let go of their routes, its sub-parts go with it and a node's slots leave it; a
/// cable's wires stay.
///
/// # Errors
/// No such wire, device or cable; a wire with no route drawn straight between its points.
pub(crate) fn plan_delete(doc: &Document, doomed: &Doomed) -> Result<Deleted, CmdError> {
    let one = doomed.wires.len() + doomed.devices.len() + doomed.cables.len() == 1;
    let mut direct: BTreeSet<RouteId> = BTreeSet::new();
    let mut held_by: BTreeSet<CableId> = BTreeSet::new();
    for w in &doomed.wires {
        let routes = direct_routes(doc, doc.wires().get(w).ok_or(CmdError::NotFound(Noun::Wire))?);
        if routes.is_empty() {
            let which = if one { "This wire".to_string() } else { format!("Wire {}", crate::cables::slash::bare_wire_name(doc, *w)) };
            return Err(CmdError::refused(format!(
                "{which} is not drawn as one line between its two points; erase the lines it runs along instead."
            )));
        }
        direct.extend(routes);
        held_by.extend(doc.cables_of(*w));
    }
    if doomed.devices.iter().any(|c| !doc.devices().contains_key(c)) {
        return Err(CmdError::NotFound(Noun::Device));
    }
    let subs = sub_parts(doc, &doomed.devices);
    let all: Vec<DeviceId> = doomed.devices.iter().chain(&subs).copied().collect();

    let mut ops = Vec::new();
    for cable in held_by.difference(&doomed.cables) {
        if let Some(k) = doc.cables().get(cable) {
            let stays = |m: &&ecad_model::Core| m.wire().is_none_or(|w| !doomed.wires.contains(&w));
            let after = ecad_model::Cable { cores: k.cores.iter().filter(stays).cloned().collect(), ..k.clone() };
            ops.extend(Op::modify_cable(*cable, k, after));
        }
    }
    // Every route is changed once, whatever it lets go of.
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    direct.iter().for_each(|r| edits.free_tees(*r));
    for t in all.iter().flat_map(|d| doc.connection_points_of(*d).map(|(t, _)| t)) {
        edits.repoint(t, RouteEnd::Free);
    }
    // A cable's named points go with it: the lines on them end free.
    for t in doomed.cables.iter().filter_map(|k| doc.cables().get(k)).flat_map(|k| &k.cores).flat_map(|c| c.through.iter().copied()) {
        edits.repoint(t, RouteEnd::Free);
    }
    direct.iter().for_each(|r| edits.forget(*r));
    ops.extend(edits.ops());
    ops.extend(direct.iter().flat_map(|r| crate::wires::routes::remove_route_ops(doc, *r)));
    let (deleted, released) = delete_devices_ops(doc, &all, &BTreeSet::new());
    ops.extend(deleted);
    let mut kept = None;
    for k in &doomed.cables {
        let cable = doc.cables().get(k).ok_or(CmdError::NotFound(Noun::Cable))?;
        ops.extend(remove_representations(doc, Subject::Cable(*k)));
        ops.push(Op::DeleteCable { id: *k, cable: cable.clone() });
        kept = one.then(|| cable.cores.iter().filter(|m| m.position != ecad_model::CorePosition::Unplaced).count());
    }
    let message = match (kept, doomed.cables.first()) {
        (Some(n), Some(k)) => Some(format!("Cable {} deleted; its {} kept.", crate::cables::cable_title(doc, *k), kept_words(n))),
        _ => deleted_words(doc, doomed, &subs, released, one),
    };
    Ok(Deleted { ops, released, kept, message })
}

/// What a delete of wires and devices says; `None` when one alone goes and nothing else with it.
fn deleted_words(doc: &Document, doomed: &Doomed, subs: &[DeviceId], released: usize, one: bool) -> Option<String> {
    let tags = |v: &mut dyn Iterator<Item = &DeviceId>| v.map(|d| devices::tags::tag_words(doc, *d)).collect::<Vec<_>>();
    let counted = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
    let what = match (one, doomed.wires.len()) {
        (true, 1) => "the wire".to_string(),
        (true, _) => tags(&mut doomed.devices.iter()).concat(),
        _ => {
            let each = [counted(doomed.devices.len(), "device"), counted(doomed.wires.len(), "wire"), counted(doomed.cables.len(), "cable")];
            crate::cables::commands::cables::and_list(&each.into_iter().flatten().collect::<Vec<_>>())
        }
    };
    let mut also = Vec::new();
    if !subs.is_empty() {
        also.push(format!(" with {} sub-parts {}", if one { "its" } else { "their" }, tags(&mut subs.iter()).join(", ")));
    }
    if released > 0 {
        also.push(format!("; {}", crate::plc::node::released_words(released)));
    }
    also.extend(crate::circuits::trace::cleared_words(doc, &doomed.devices).map(|w| format!("; {w}")));
    match joined_to_wires(doc, &doomed.wires) {
        0 => {}
        1 => also.push(format!("; 1 line joined to {} now ends free", if one { "it" } else { "them" })),
        n => also.push(format!("; {n} lines joined to {} now end free", if one { "it" } else { "them" })),
    }
    (!one || !also.is_empty()).then(|| format!("Deleted {what}{}", also.concat()))
}

/// What goes with devices when they are deleted, and what they leave behind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoesWith {
    /// Their symbols on drawing pages (their sub-parts' too), and the numbers of those pages in book order.
    pub symbols: usize,
    pub pages: Vec<String>,
    /// One is placed on a panel.
    pub on_panel: bool,
    /// Their sub-parts' tags.
    pub sub_parts: Vec<String>,
    /// The wires left with a free end.
    pub wires: usize,
    /// The slots a node leaves on no node.
    pub slots: usize,
    /// The wires and cables they are set to protect, which are then set to none.
    pub protected: usize,
}

/// What deleting the devices `cs` together takes with them. Reads the devices and wires once: ask when it is about to be
/// shown.
pub fn goes_with(doc: &Document, cs: &BTreeSet<DeviceId>) -> GoesWith {
    let subs = sub_parts(doc, cs);
    let all: Vec<DeviceId> = cs.iter().chain(&subs).copied().collect();
    let reps = || all.iter().flat_map(|d| doc.representations_of(Subject::Device(*d))).map(|(_, r)| r);
    let drawn: Vec<PageId> = reps().filter(|r| r.role != ecad_model::Role::Footprint).map(|r| r.page).collect();
    let pages: BTreeSet<PageId> = drawn.iter().copied().collect();
    let points: BTreeSet<ConnectionPointId> = all.iter().flat_map(|d| doc.connection_points_of(*d).map(|(t, _)| t)).collect();
    GoesWith {
        symbols: drawn.len(),
        pages: doc.page_order().iter().filter(|p| pages.contains(p)).map(|p| crate::references::cables::page_number(doc, *p)).collect(),
        on_panel: reps().any(|r| r.role == ecad_model::Role::Footprint) || all.iter().any(|d| crate::panel::busbar_place(doc, *d).is_some()),
        sub_parts: subs.iter().map(|s| devices::tags::tag_words(doc, *s)).collect(),
        wires: doc.wires().values().filter(|w| w.ends.iter().any(|e| points.contains(e))).count(),
        slots: cs.iter().flat_map(|c| doc.plc_slots(*c)).filter(|m| !cs.contains(m)).count(),
        protected: {
            let (wires, cables) = crate::circuits::trace::protected_count(doc, cs);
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
                locked: false,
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
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        },
        Op::ModifyRepresentation { id: rid, before: r.clone(), after },
    ];
    Ok((t, ops))
}

/// The prefix of every starter symbol, of a busbar and of a cable, as this project uses it (`-K`).
pub(crate) fn prefixes(doc: &ecad_model::Document) -> BTreeMap<String, String> {
    crate::symbols::catalogue::STARTERS
        .iter()
        // Junctions and continuations have no tag.
        .filter(|s| s.kind != crate::symbols::Kind::Tagless)
        .map(|s| (s.key.to_string(), format!("-{}", devices::prefix_for(doc, s))))
        .chain(
            [(BUSBAR_KEY, devices::tags::busbar_prefix(doc)), (CABLE_KEY, devices::tags::cable_prefix(doc))]
                .map(|(k, p)| (k.to_string(), format!("-{p}"))),
        )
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

/// Deletes wires, devices and cables with their drawings, in one transaction. A cable's wires stay, and a node's slots
/// that are not deleted with it are then on no node.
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
    /// Several wires.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<WireId>,
    /// Several devices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceId>,
    /// Several cables.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cables: Vec<CableId>,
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
    /// A node deleted; its slots left it.
    ReleasedSlots {
        /// How many slots left it.
        released: usize,
        /// What to tell the person.
        message: String,
    },
    /// Several deleted.
    Several {
        /// What to tell the person.
        message: String,
    },
}
impl Reply for EcaddeleteReply {}

/// `ecaddelete`: delete wires, devices and cables.
pub enum Ecaddelete {}
impl Request for Ecaddelete {
    const ID: &'static str = "ecaddelete";
    type Params = EcaddeleteParams;
    type Reply = EcaddeleteReply;
}

impl Generic for Ecaddelete {
    const TITLE: &'static str = "Delete Electrical Object";

    fn run(p: EcaddeleteParams, cx: &mut Cx<'_>) -> Result<Outcome<EcaddeleteReply>, CmdError> {
        let doomed = Doomed {
            wires: p.wire.into_iter().chain(p.wires).collect(),
            devices: p.device.into_iter().chain(p.devices).collect(),
            cables: p.cable.into_iter().chain(p.cables).collect(),
        };
        let n = doomed.wires.len() + doomed.devices.len() + doomed.cables.len();
        if n == 0 {
            return Err(CmdError::refused("say what to delete with `wire`, `device`, `cable`, `wires`, `devices` or `cables` (hex ids)"));
        }
        let done = plan_delete(cx.doc, &doomed)?;
        // A node's release is also echoed.
        let (answer, echo) = match (done.kept, done.message) {
            (Some(kept), Some(message)) => (EcaddeleteReply::KeptWires { kept, message }, None),
            (None, Some(message)) if n > 1 => (EcaddeleteReply::Several { message: message.clone() }, Some(message)),
            (None, Some(message)) => (EcaddeleteReply::ReleasedSlots { released: done.released, message: message.clone() }, Some(message)),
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
        let one = BTreeSet::from([p.device]);
        let with = goes_with(cx.doc, &one);
        let done = plan_delete(cx.doc, &Doomed { devices: one, ..Doomed::default() })?;
        // A node's release is also echoed.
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
    /// Per type letter, what it stands for in the project's words, 1 to 60 characters (`{"K": "Contactors and relays"}`;
    /// null: nothing). The Device browser heads its groups by type with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_words: Option<BTreeMap<String, Option<String>>>,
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
    /// Every type letter of the project's symbols and devices, and what it stands for (null: nothing typed).
    pub letter_words: BTreeMap<String, Option<String>>,
}
impl Reply for TagsettingsReply {}

/// `tagsettings`: tag padding, prefixes and what each type letter stands for.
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
        for (letter, words) in p.letter_words.unwrap_or_default() {
            devices::type_letters::set(&mut after, &letter, words.as_deref())?;
        }
        let changed = after != before;
        let ops = if changed { vec![Op::SetProjectSettings { before, after }] } else { Vec::new() };
        Ok(Outcome::edit_then("Tag settings", ops, move |doc| TagsettingsReply {
            changed,
            padding: devices::padding(doc),
            prefixes: prefixes(doc),
            letter_words: devices::type_letters::in_use(doc),
        }))
    }
}
