//! `ecadduplicate`: another device or cable like one there is, with the next tag and on no page yet.
//!
//! What a copy takes is what the person chose for the thing (its description, parts, ratings, location and own
//! fields). What says where the first one is drawn or wired stays with it: symbols, wires, cores in use, links.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::objects::sub_part::PartOf;
use ecad_model::{Cable, CableId, Device, DeviceId, DeviceType, Document, IdAllocator, Ledger, Noun, Op};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::{TagHigh, tag_words};
use crate::error::CmdError;

/// Makes another device or cable like the one given, with the next tag, in one transaction; give exactly one of
/// `device` and `cable`. The copy has the first one's description, parts, ratings, location and function, and is on
/// no page yet (a device's sub-parts are copied with it). Wires, symbols and links are not copied. Refused for a
/// sub-part, a terminal strip, a busbar, PLC hardware and a device whose tag has no number.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EcadduplicateParams {
    /// A device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// A cable: an ID or a tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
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
    /// The copy.
    pub made: Made,
    /// Its tag.
    pub tag: String,
    /// What to tell the person.
    pub message: String,
}
impl Reply for EcadduplicateReply {}

/// `ecadduplicate`: another device or cable like this one.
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
    /// Its terminals are numbered, linked and wired one by one.
    TerminalStrip,
    /// It joins the terminals it is drawn on.
    Busbar,
    /// It has a place on a node, addresses and channels.
    Plc,
    /// Its tag has no number to count on from, or it has none.
    NoNumber,
}

impl NotDuplicated {
    /// The refusal in words, for device `tag`.
    fn words(self, tag: &str) -> String {
        match self {
            NotDuplicated::SubPart => format!("{tag} belongs to another device: duplicate that device, and its sub-parts are copied with it."),
            NotDuplicated::TerminalStrip => format!("{tag} is a terminal strip: make a new strip (`stripnew`) and give it its terminals."),
            NotDuplicated::Busbar => format!("{tag} is a busbar: it is made on the terminals it joins (`busbar`)."),
            NotDuplicated::Plc => format!("{tag} is PLC hardware: add it from the catalogue (`plcadd`), which gives it its slot and channels."),
            NotDuplicated::NoNumber => format!("{tag} has no numbered tag to count on from. Give it one first."),
        }
    }
}

/// Why `device` is not duplicated, or `None` when it can be.
pub fn not_duplicated(device: &Device) -> Option<NotDuplicated> {
    if device.part_of.is_some() {
        return Some(NotDuplicated::SubPart);
    }
    match device.device_type {
        DeviceType::TerminalStrip(_) => Some(NotDuplicated::TerminalStrip),
        DeviceType::Busbar(_) => Some(NotDuplicated::Busbar),
        DeviceType::PlcRack(_) | DeviceType::PlcModule(_) => Some(NotDuplicated::Plc),
        DeviceType::PowerSupply(_)
        | DeviceType::Protection(_)
        | DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Connector(_)
        | DeviceType::General => numbered_prefix(device).is_none().then_some(NotDuplicated::NoNumber),
    }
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

fn duplicate_device(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: DeviceId) -> Result<(Made, String, Vec<Op>), CmdError> {
    let doc = ledger.document();
    let device = doc.devices().get(&id).ok_or(CmdError::NotFound(Noun::Device))?;
    let refused = |why: NotDuplicated| CmdError::refused(why.words(&tag_words(doc, id)));
    if let Some(why) = not_duplicated(device) {
        return Err(refused(why));
    }
    let prefix = numbered_prefix(device).ok_or_else(|| refused(NotDuplicated::NoNumber))?;
    let given = high.given(ledger, None, &prefix)?;
    let new: DeviceId = ids.fresh();
    let mut ops = vec![Op::CreateDevice { id: new, device: crate::devices::with_given(undrawn(device), &given)? }];
    // Each sub-part's copy belongs to the copy of its device, which is made before it.
    let mut copies = std::collections::BTreeMap::from([(id, new)]);
    for sub in doc.all_sub_parts_of(id) {
        let Some(d) = doc.devices().get(&sub) else { continue };
        let Some((p, device)) = d.part_of.as_ref().and_then(|p| Some((p, *copies.get(&p.device)?))) else { continue };
        let copy = ids.fresh();
        copies.insert(sub, copy);
        ops.push(Op::CreateDevice { id: copy, device: Device { part_of: Some(Box::new(PartOf { device, name: p.name.clone() })), ..undrawn(d) } });
    }
    Ok((Made::Device(new), given.shown(), ops))
}

fn duplicate_cable(ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: CableId) -> Result<(Made, String, Vec<Op>), CmdError> {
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
    Ok((Made::Cable(new), given.shown(), vec![Op::CreateCable { id: new, cable: copy }]))
}

impl Generic for Ecadduplicate {
    const TITLE: &'static str = "Duplicate Device or Cable";

    fn run(p: EcadduplicateParams, cx: &mut Cx<'_>) -> Result<Outcome<EcadduplicateReply>, CmdError> {
        let doc: &Document = cx.doc;
        let (of, (made, tag, ops)) = match (p.device, p.cable) {
            (Some(d), None) => (tag_words(doc, d), duplicate_device(cx.ledger, cx.ids, cx.tag_high, d)?),
            (None, Some(k)) => {
                let k = crate::cables::commands::cables::cable_named(doc, &k)?;
                (crate::cables::cable_title(doc, k), duplicate_cable(cx.ledger, cx.ids, cx.tag_high, k)?)
            }
            _ => return Err(CmdError::input("give one of `device` and `cable`")),
        };
        let message = format!("Made {tag}, a copy of {of}. It is not on a page yet.");
        Ok(Outcome::edit(format!("Duplicate {of}"), ops, EcadduplicateReply { made, tag, message }).echo_message())
    }
}
