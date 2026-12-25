//! `ecadduplicate`: other devices and cables like ones there are, each with the next tag and on no page yet.
//!
//! What a copy takes is what the person chose for the thing (its description, parts, ratings, location and own
//! fields). What says where the first one is drawn or wired stays with it: symbols, wires, cores in use, links.
//!
//! # Semantics
//! - A **PLC slot** goes in the next free slot of its node. Its channels keep their signals; their descriptions,
//!   addresses, ranges and PLC variables say what the first one's are wired to, so they are not copied.
//! - A **PLC node** takes its slots with it, at the same slot numbers. Its network address and start bytes are its own.
//! - A **terminal strip** keeps its terminals, none of them drawn.
//! - Several at once are one edit. A slot or a sub-part given with the node or device it belongs to is copied with it,
//!   once.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::objects::plc::{AddressPin, Channel, IoStart, PlcModule, PlcRack};
use ecad_model::objects::sub_part::PartOf;
use ecad_model::{Cable, CableId, Device, DeviceId, DeviceType, Document, IdAllocator, Ledger, Noun, Op};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::{TagHigh, tag_words};
use crate::error::CmdError;

/// Makes other devices or cables like the ones given, each with the next tag, in one transaction. A copy has the first
/// one's description, parts, ratings, location and function, and is on no page yet (a device's sub-parts are copied with
/// it). A PLC slot's copy goes in the next free slot of its node, a node's copy takes its slots with it, and a terminal
/// strip's has the same terminals, all spare. Wires, symbols, links, and what a PLC channel is wired to are not copied.
/// Refused for a sub-part alone, a busbar and a device whose tag has no number.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EcadduplicateParams {
    /// A device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// A cable: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// Several devices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceId>,
    /// Several cables: IDs or tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cables: Vec<String>,
}

/// What `ecadduplicate` made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Made {
    /// A device.
    Device(DeviceId),
    /// A cable.
    Cable(CableId),
}

/// `ecadduplicate`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EcadduplicateReply {
    /// The copies, devices first; not the sub-parts and slots copied with one.
    pub made: Vec<Made>,
    /// Their tags, in the same order.
    pub tags: Vec<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for EcadduplicateReply {}

/// `ecadduplicate`: other devices and cables like these.
pub enum Ecadduplicate {}
impl Request for Ecadduplicate {
    const ID: &'static str = "ecadduplicate";
    type Params = EcadduplicateParams;
    type Reply = EcadduplicateReply;
}

/// Why a device is not duplicated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotDuplicated {
    /// It belongs to another device.
    SubPart,
    /// It joins the terminals it is drawn on.
    Busbar,
    /// Its tag has no number to count on from, or it has none.
    NoNumber,
}

impl NotDuplicated {
    /// The refusal in words, for device `tag`.
    fn words(self, tag: &str) -> String {
        match self {
            NotDuplicated::SubPart => format!("{tag} belongs to another device: duplicate that device, and its sub-parts are copied with it."),
            NotDuplicated::Busbar => format!("{tag} is a busbar: it is made on the terminals it joins (`busbar`)."),
            NotDuplicated::NoNumber => format!("{tag} has no numbered tag to count on from. Give it one first."),
        }
    }
}

/// Why `device` is not duplicated, or `None` when it can be.
fn not_duplicated(device: &Device) -> Option<NotDuplicated> {
    if device.part_of.is_some() {
        return Some(NotDuplicated::SubPart);
    }
    match device.device_type {
        DeviceType::Busbar(_) => Some(NotDuplicated::Busbar),
        DeviceType::PowerSupply(_)
        | DeviceType::Protection(_)
        | DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Connector(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::PlcRack(_)
        | DeviceType::PlcModule(_)
        | DeviceType::General => numbered_prefix(device).is_none().then_some(NotDuplicated::NoNumber),
    }
}

/// Whether a copy of one of `with` has a copy of `id` already: its device's sub-part, or its node's slot.
fn copied_with(doc: &Document, id: DeviceId, device: &Device, with: &BTreeSet<DeviceId>) -> bool {
    let node = matches!(crate::plc::rack::rack_ref(doc, id), crate::plc::rack::RackRef::Rack(r) if with.contains(&r));
    node || device.part_of.as_ref().is_some_and(|p| with.contains(&p.device))
}

/// Why the devices `ids` are not duplicated together, or `None` when they can be.
pub fn not_duplicated_together(doc: &Document, ids: &BTreeSet<DeviceId>) -> Option<NotDuplicated> {
    ids.iter()
        .filter_map(|id| Some((*id, doc.devices().get(id)?)))
        .filter(|(id, d)| !copied_with(doc, *id, d, ids))
        .find_map(|(_, d)| not_duplicated(d))
}

/// The prefix of `device`'s tag (`-K` of `-K01`).
fn numbered_prefix(device: &Device) -> Option<String> {
    device.tag().and_then(ecad_model::naming::tag::parse).map(|(p, _)| p)
}

/// `device` without what belongs to its own symbols: where their texts stand and how they are linked.
fn undrawn(device: &Device) -> Device {
    let mut d = Device { symbol_links: Vec::new(), ..device.clone() };
    d.properties.retain(|k, _| !crate::devices::text_place::is_symbol_key(k));
    d
}

/// `m` as a slot of node `rack`'s `slot`: what it is stays, what its channels are wired to does not.
fn slot_copy(m: &PlcModule, rack: Option<DeviceId>, slot: Option<u16>) -> PlcModule {
    let mut m = PlcModule { rack, slot, address: AddressPin { start: None, ..m.address }, ..m.clone() };
    for g in &mut m.groups {
        for x in g.channels.values_mut() {
            *x = Channel { signal: x.signal.clone(), safe: x.safe.clone(), safety: x.safety, ..Channel::default() };
        }
        g.channels.retain(|_, x| !x.is_empty());
    }
    m
}

/// The devices of one edit's copies.
struct Copier<'a, 'c> {
    ledger: &'a Ledger,
    ids: &'c mut IdAllocator,
    high: &'c mut TagHigh,
    /// Each copied device's sub-parts, read in one pass.
    sub_parts: BTreeMap<DeviceId, Vec<DeviceId>>,
    /// The document with the copied strips' part lines written out, when one of them has any.
    keyed: Option<Document>,
    ops: Vec<Op>,
}

impl Copier<'_, '_> {
    /// Copy `id` and its sub-parts as `device`, tagged with the next number of `prefix`.
    fn device(&mut self, id: DeviceId, device: Device, prefix: &str) -> Result<DeviceId, CmdError> {
        let given = self.high.given(self.ledger, None, prefix)?;
        let new: DeviceId = self.ids.fresh();
        self.ops.push(Op::CreateDevice { id: new, device: crate::devices::with_given(undrawn(&device), &given)? });
        for sub in self.sub_parts.remove(&id).unwrap_or_default() {
            let Some(d) = self.ledger.document().devices().get(&sub) else { continue };
            let part_of = d.part_of.as_ref().map(|p| Box::new(PartOf { device: new, name: p.name.clone() }));
            self.ops.push(Op::CreateDevice { id: self.ids.fresh(), device: Device { part_of, ..undrawn(d) } });
        }
        Ok(new)
    }

    /// Copy node `id` with its slots.
    fn node(&mut self, id: DeviceId, device: &Device, node: &PlcRack, prefix: &str) -> Result<DeviceId, CmdError> {
        let doc = self.ledger.document();
        let own = PlcRack { address: None, start: IoStart::default(), ..node.clone() };
        let new = self.device(id, Device { device_type: DeviceType::PlcRack(own), ..device.clone() }, prefix)?;
        for (c, _) in crate::plc::rack::cards_naming(doc, id) {
            let (Some(d), Some(m)) = (doc.devices().get(&c), crate::plc::edit::module_of(doc, c)) else { continue };
            let device_type = DeviceType::PlcModule(slot_copy(m, Some(new), m.slot));
            let slot_prefix = numbered_prefix(d).unwrap_or_else(|| prefix.to_string());
            self.device(c, Device { device_type, ..d.clone() }, &slot_prefix)?;
        }
        Ok(new)
    }
}

/// A device to copy, and its tag's prefix.
struct Asked<'a> {
    id: DeviceId,
    device: &'a Device,
    prefix: String,
    /// A PLC slot's place on its node.
    slot: Option<u32>,
}

/// The devices `ids` to copy, each once, without those copied with another of them. Everything that can be refused is
/// refused here, before a tag is given out.
fn asked(doc: &Document, ids: impl IntoIterator<Item = DeviceId>) -> Result<Vec<Asked<'_>>, CmdError> {
    let mut seen = BTreeSet::new();
    let ids: Vec<DeviceId> = ids.into_iter().filter(|id| seen.insert(*id)).collect();
    let mut free: BTreeMap<DeviceId, crate::plc::rack::FreeSlots> = BTreeMap::new();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let device = doc.devices().get(&id).ok_or(CmdError::NotFound(Noun::Device))?;
        if copied_with(doc, id, device, &seen) {
            continue;
        }
        let refused = |why: NotDuplicated| CmdError::refused(why.words(&tag_words(doc, id)));
        if let Some(why) = not_duplicated(device) {
            return Err(refused(why));
        }
        let prefix = numbered_prefix(device).ok_or_else(|| refused(NotDuplicated::NoNumber))?;
        let node = match crate::plc::rack::rack_ref(doc, id) {
            crate::plc::rack::RackRef::Rack(r) => Some(r),
            _ => None,
        };
        let slot = node.map(|r| free.entry(r).or_insert_with(|| crate::plc::rack::FreeSlots::of(doc, r)).take(doc)).transpose()?;
        out.push(Asked { id, device, prefix, slot });
    }
    Ok(out)
}

/// The ops that copy `list`, the copies, and what a person is told of each beside its tag.
fn duplicate_devices(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, list: &[Asked<'_>]) -> Result<(Vec<Op>, Vec<Copied>), CmdError> {
    let doc = ledger.document();
    let mut wanted: BTreeSet<DeviceId> = list.iter().map(|a| a.id).collect();
    for a in list.iter().filter(|a| matches!(a.device.device_type, DeviceType::PlcRack(_))) {
        wanted.extend(doc.plc_modules(a.id));
    }
    let mut sub_parts: BTreeMap<DeviceId, Vec<DeviceId>> = BTreeMap::new();
    for (id, d) in doc.devices() {
        if let Some(p) = d.part_of.as_ref().filter(|p| wanted.contains(&p.device)) {
            sub_parts.entry(p.device).or_default().push(*id);
        }
    }
    let lined: Vec<DeviceId> =
        list.iter().filter(|a| a.device.device_type.as_strip().is_some() && !a.device.accessories.is_empty()).map(|a| a.id).collect();
    let keyed = (!lined.is_empty()).then(|| crate::reports::accessories::keyed(doc, Some(&lined)));
    let mut to = Copier { ledger, ids, high, sub_parts, keyed, ops: Vec::new() };
    let mut made = Vec::with_capacity(list.len());
    for Asked { id, device, prefix, slot } in list {
        let mut said = Vec::new();
        let new = match &device.device_type {
            DeviceType::PlcRack(node) => {
                let slots = doc.plc_modules(*id).count();
                if slots > 0 {
                    said.push(format!("Its {} copied with it.", if slots == 1 { "slot is".into() } else { format!("{slots} slots are") }));
                }
                to.node(*id, device, node, prefix)?
            }
            DeviceType::PlcModule(m) => {
                let rack = m.rack.filter(|_| slot.is_some());
                if let (Some(r), Some(s)) = (rack, slot) {
                    said.push(format!("It is in {} slot {s}.", tag_words(doc, r)));
                }
                let copy = slot_copy(m, rack, slot.and_then(|s| u16::try_from(s).ok()));
                to.device(*id, Device { device_type: DeviceType::PlcModule(copy), ..(*device).clone() }, prefix)?
            }
            DeviceType::TerminalStrip(s) => {
                let copy = crate::terminal_strips::commands::copy::copy_of(doc, to.keyed.as_ref().unwrap_or(doc), *id, device, s)?;
                said.push("Its terminals are all spare.".into());
                if copy.renumbered > 0 {
                    said.push(format!("Spares are numbered by type, so {} of them have another number.", copy.renumbered));
                }
                if copy.left_out {
                    said.push("Fuse ratings and level labels are not copied.".into());
                }
                to.device(*id, copy.device, prefix)?
            }
            _ => to.device(*id, (*device).clone(), prefix)?,
        };
        made.push(Copied { made: Made::Device(new), said });
    }
    Ok((to.ops, made))
}

/// A copy, and what a person is told of it beside its tag.
struct Copied {
    made: Made,
    said: Vec<String>,
}

fn duplicate_cable(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: CableId) -> Result<(Made, Op), CmdError> {
    let doc = ledger.document();
    let cable = doc.cables().get(&id).ok_or(CmdError::NotFound(Noun::Cable))?;
    let given = crate::devices::tags::new_cable_tag(ledger, high, None)?;
    let mut copy = Cable {
        tag: ecad_model::naming::tag::TagSlot::new(Some(crate::devices::stored_tag(&given.text)?), given.state),
        // Its cores are in use, its first end and its protection are where it runs: the copy runs nowhere yet.
        cores: Vec::new(),
        from_end: None,
        protected_by: None,
        ..cable.clone()
    };
    copy.properties.retain(|k, _| !crate::devices::text_place::is_symbol_key(k));
    crate::styles::cable::sync_offered_cores(doc, &Cable::default(), &mut copy);
    let new: CableId = ids.fresh();
    Ok((Made::Cable(new), Op::CreateCable { id: new, cable: copy }))
}

/// A copy's tag, once it is made.
fn tag_made(doc: &Document, made: Made) -> String {
    match made {
        Made::Device(d) => tag_words(doc, d),
        Made::Cable(k) => crate::cables::cable_title(doc, k),
    }
}

impl Generic for Ecadduplicate {
    const TITLE: &'static str = "Duplicate Device or Cable";

    fn run(p: EcadduplicateParams, cx: &mut Cx<'_>) -> Result<Outcome<EcadduplicateReply>, CmdError> {
        let doc: &Document = cx.doc;
        let devices = asked(doc, p.device.into_iter().chain(p.devices))?;
        let mut cables: Vec<CableId> = Vec::new();
        let mut seen = BTreeSet::new();
        for k in p.cable.iter().chain(&p.cables) {
            let k = crate::cables::commands::cables::cable_named(doc, k)?;
            if seen.insert(k) {
                cables.push(k);
            }
        }
        let of = match (devices.as_slice(), cables.as_slice()) {
            ([], []) => return Err(CmdError::input("say what to copy with `device`, `cable`, `devices` or `cables`")),
            ([d], []) => tag_words(doc, d.id),
            ([], [k]) => crate::cables::cable_title(doc, *k),
            (d, k) => format!("{} rows", d.len() + k.len()),
        };
        let (mut ops, mut made) = duplicate_devices(cx.ledger, cx.ids, cx.tag_high, &devices)?;
        for k in cables {
            let (copy, op) = duplicate_cable(cx.ledger, cx.ids, cx.tag_high, k)?;
            ops.push(op);
            made.push(Copied { made: copy, said: Vec::new() });
        }
        let label = format!("Duplicate {of}");
        Ok(Outcome::edit_then(label, ops, move |doc| {
            let tags: Vec<String> = made.iter().map(|c| tag_made(doc, c.made)).collect();
            let message = match made.as_slice() {
                [one] => {
                    let mut words = vec![format!("Made {}, a copy of {of}.", tags.join(", "))];
                    words.extend(one.said.iter().cloned());
                    words.push("It is not on a page yet.".into());
                    words.join(" ")
                }
                many => format!("Made {} copies: {}. They are not on a page yet.", many.len(), tags.join(", ")),
            };
            EcadduplicateReply { made: made.iter().map(|c| c.made).collect(), tags, message }
        })
        .echo_message())
    }
}
