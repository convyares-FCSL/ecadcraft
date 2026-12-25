//! The rows of `setprop` for a PLC node's and a
//! module's keys. Each key that became a [`ecad_model::objects::plc::PlcRack`] or
//! [`ecad_model::objects::plc::PlcModule`] field builds one `ModifyDevice`, the value read here and stored
//! typed; the registry's other object-level `plc.*` entries (display choices) stay values of their own
//! (`crate::plc::setprop_rule`).
//!
//! | Key | On | Field |
//! | --- | --- | --- |
//! | `plc.rack`, `plc.slot` | module | its station (a tag or ID) and slot |
//! | `plc.channels` | module | how many channels it has (`16`), or how many of each kind (`4 DI, 2 DQ`) |
//! | `plc.groups` | module with channels of several kinds | `separate`: its inputs and its outputs are addressed each from their own bit 0; `by_place`: a channel by its place |
//! | `plc.signal` | module with channels of one kind | the signal of every channel |
//! | `plc.addr.start.input`, `.output`, `plc.addr.size` | module | the bytes its inputs and outputs are pinned at, and their size |
//! | `plc.ch.<i>.text`, `.address`, `.tag`, `.safe`, `.kind`, `.signal`, `.range`, `.min`, `.max`, `.unit`, `.safety`, `.not_used` | module | channel `i`'s own data |
//! | `plc.safety_rated`, `plc.ex_i`, `plc.calibration` | module | its attributes (yes/no) |
//! | `plc.protocol` | station with a coupler, communication module | its protocol |
//! | `plc.network`, `plc.network.address` | station | its network and address there |
//! | `plc.cpu.family` | station with a CPU | the CPU's family |
//! | `plc.cpu` | station with a coupler | the station whose CPU its slots belong to (a tag or ID, or none) |
//! | `plc.address.style` | station | its own address style (none: the project's) |
//! | `plc.slots`, `plc.slot.first` | station | its slot count and first slot (none: the project's) |
//! | `plc.address.start.input`, `.output` | station | its first input and output byte (none: the project's) |
//! | `plc.channel.first`, `plc.pins` | module | its first channel and pin layout (none: the project's) |
//! | `plc.address.analog.bytes`, `plc.address.iol.bytes` | module | its bytes a channel, the one its channels are (none: the project's) |

use ecad_model::objects::plc::{NetAddress, PlcModule, PlcRack, Protocol, RackHead, Signal};
use ecad_model::{DeviceId, Document, ObjectRef, Op, Word};

use crate::error::CmdError;
use crate::plc::{address, channels, edit, rack};
use crate::properties::commands::{Build, PropRule};

/// The `setprop` key of a module's signal.
pub(crate) const SIGNAL: &str = "plc.signal";
/// The `setprop` key of how a module's channels are grouped, and its words.
pub(crate) const GROUPS: &str = "plc.groups";
pub(crate) const SEPARATE: &str = "separate";
pub(crate) const BY_PLACE: &str = "by_place";
/// The `setprop` key of a module's safety rating.
pub(crate) const SAFETY_RATED: &str = "plc.safety_rated";
/// The `setprop` key of a module being intrinsically safe (Ex i).
pub(crate) const EX_I: &str = "plc.ex_i";
/// The `setprop` key of a module's calibration certificate.
pub(crate) const CALIBRATION: &str = "plc.calibration";
/// The `setprop` key of a coupler's or communication module's protocol.
pub(crate) const PROTOCOL: &str = "plc.protocol";
/// The `setprop` key of a station's network.
pub(crate) const NETWORK: &str = "plc.network";
/// The `setprop` key of a station's address on its network.
pub(crate) const NETWORK_ADDRESS: &str = "plc.network.address";
/// The `setprop` key of a CPU's family.
pub(crate) const CPU_FAMILY: &str = "plc.cpu.family";
/// The `setprop` key of a station's own address style.
pub(crate) const ADDRESS_STYLE: &str = "plc.address.style";

use crate::defaults::plc as d;

/// The PLC module keys `setprop` sets here (besides the channel keys).
const MODULE_KEYS: [&str; 15] = [
    rack::RACK_KEY,
    rack::SLOT_KEY,
    rack::CHANNELS_KEY,
    SIGNAL,
    GROUPS,
    address::START_INPUT_KEY,
    address::START_OUTPUT_KEY,
    address::SIZE_KEY,
    SAFETY_RATED,
    EX_I,
    CALIBRATION,
    d::CHANNEL_FIRST_KEY,
    d::PINS_KEY,
    d::ANALOG_BYTES_KEY,
    d::IOL_BYTES_KEY,
];
/// The PLC station keys `setprop` sets here.
const STATION_KEYS: [&str; 10] = [
    NETWORK,
    NETWORK_ADDRESS,
    rack::CPU_KEY,
    CPU_FAMILY,
    ADDRESS_STYLE,
    PROTOCOL,
    d::SLOTS_KEY,
    d::SLOT_FIRST_KEY,
    d::START_INPUT_KEY,
    d::START_OUTPUT_KEY,
];

/// Whether `key` is a PLC default a rack or card holds its own of in a typed field (set with
/// `setprop`, never as an object-level registry value).
pub(crate) fn is_typed_default(key: &str) -> bool {
    [
        d::SLOTS_KEY,
        d::SLOT_FIRST_KEY,
        d::START_INPUT_KEY,
        d::START_OUTPUT_KEY,
        d::CHANNEL_FIRST_KEY,
        d::PINS_KEY,
        d::ANALOG_BYTES_KEY,
        d::IOL_BYTES_KEY,
    ]
    .contains(&key)
}

/// A whole number from `min` to `max` typed for `key`, or none for a cleared value.
fn count(key: &str, v: Option<&str>, min: u32, max: u32) -> Result<Option<u32>, CmdError> {
    match v {
        None => Ok(None),
        Some(t) => ecad_model::naming::words::uint(t, max)
            .filter(|n| *n >= min && t.len() <= 5)
            .map(Some)
            .ok_or_else(|| CmdError::refused(format!("{key} is a whole number from {min} to {max}."))),
    }
}

/// These rows, asked before [`crate::properties::commands::PROP_RULES`].
pub(crate) static RULES: &[PropRule] = &[
    PropRule {
        what: "PLC slot fields",
        claims: |doc, o, k| module(doc, o).is_some() && (MODULE_KEYS.contains(&k) || k == PROTOCOL || channels::parse_ch_key(k).is_some()),
        build: Build::Record(plan_module),
    },
    PropRule {
        what: "PLC node fields",
        claims: |doc, o, k| station(doc, o).is_some() && STATION_KEYS.contains(&k),
        build: Build::Record(plan_station),
    },
    PropRule {
        what: "PLC field on a device that is not a slot or node",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && is_field_key(k),
        build: Build::Value(not_plc),
    },
];

/// Whether `k` names a module's or station's field.
fn is_field_key(k: &str) -> bool {
    MODULE_KEYS.contains(&k)
        || STATION_KEYS.contains(&k)
        || channels::parse_ch_key(k).is_some()
        || (ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::Plc)
            && ecad_model::naming::keys::is_reserved_on(ecad_model::naming::keys::Holder::Device, k))
}

/// The refusal of a module's or station's key on another device.
fn not_plc(doc: &Document, _: &ecad_model::registry::data::Registry, o: ObjectRef, key: &str, _: Option<&str>) -> Result<Option<String>, CmdError> {
    let (who, is) = match o {
        ObjectRef::Device(c) => (
            crate::devices::tags::tag_words(doc, c),
            match crate::plc::card_type_of(doc, c) {
                Some(t) if t.is_rack() => "a node",
                Some(_) => "a slot",
                None => "neither",
            },
        ),
        _ => ("That object".into(), "neither"),
    };
    let whose = if STATION_KEYS.contains(&key) && !MODULE_KEYS.contains(&key) { "a PLC node's" } else { "a PLC slot's" };
    Err(CmdError::refused(format!("{key} is {whose} field; {who} is {is}.")))
}

fn module(doc: &Document, o: ObjectRef) -> Option<DeviceId> {
    match o {
        ObjectRef::Device(c) => edit::module_of(doc, c).map(|_| c),
        _ => None,
    }
}

fn station(doc: &Document, o: ObjectRef) -> Option<DeviceId> {
    match o {
        ObjectRef::Device(c) => edit::station_of(doc, c).map(|_| c),
        _ => None,
    }
}

/// The one op `ops` hold, if any.
fn one(mut ops: Vec<Op>) -> Option<Op> {
    ops.pop()
}

fn yes_no(key: &str, v: Option<&str>) -> Result<bool, CmdError> {
    match v {
        None => Ok(false),
        Some(t) => ecad_model::naming::words::flag(t).ok_or_else(|| CmdError::refused(format!("{key} is yes or no."))),
    }
}

fn text<const N: usize>(key: &str, v: Option<&str>) -> Result<Option<ecad_model::naming::text::Text<N>>, CmdError> {
    v.map(ecad_model::naming::text::Text::<N>::new).transpose().map_err(|e| CmdError::refused(format!("{key}: {e}.")))
}

fn word<W: Word>(key: &str, v: Option<&str>) -> Result<Option<W>, CmdError> {
    match v {
        None => Ok(None),
        Some(t) => W::parse(t).map(Some).ok_or_else(|| CmdError::refused(format!("{t} is not a value of {key} ({}).", W::WORDS.join(", ")))),
    }
}

/// The kind all of module `m`'s channels are, or the refusal for a module with none or several.
fn one_kind(m: &PlcModule, who: &str) -> Result<ecad_model::objects::plc::ChannelKind, CmdError> {
    let mut kinds = m.groups.iter().map(|g| g.signal.kind()).chain((0..m.channel_count()).filter_map(|i| m.signal_of(i)).map(Signal::kind));
    let first = kinds.next().ok_or_else(|| CmdError::refused(format!("{who} has no channels.")))?;
    if kinds.any(|k| k != first) {
        return Err(CmdError::refused(format!("{who}'s channels are of several kinds: set the signal of each.")));
    }
    Ok(first)
}

/// The `ModifyDevice` of `setprop` `key` on module `o`.
///
/// # Errors
/// A value that does not read, or a key the module's function has no field for.
fn plan_module(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let c = module(doc, o).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let who = crate::devices::tags::tag_words(doc, c);
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let mut ops = Vec::new();
    if let Some((i, what)) = channels::parse_ch_key(key) {
        let checked = match what {
            crate::plc::signals::SAFE => {
                let m = edit::module_of(doc, c).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
                crate::plc::signals::safe_value_on(doc, c, m, i, v)?
            }
            _ => channels::ch_value(what, v)?,
        };
        channels::set_field(doc, &mut ops, c, i, what, checked.as_deref())?;
        return Ok(one(ops));
    }
    let mut module = edit::module_of(doc, c).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    match key {
        rack::RACK_KEY => {
            module.rack = match v.filter(|t| !t.eq_ignore_ascii_case("none")) {
                None => None,
                Some(t) => match rack::rack_named(doc, t)? {
                    r if r == c => return Err(CmdError::refused("A slot cannot be its own node.")),
                    r => Some(r),
                },
            };
        }
        rack::SLOT_KEY => {
            module.slot = match v {
                None => None,
                Some(t) => Some(
                    rack::slot_number(t).and_then(|s| u16::try_from(s).map_err(|_| CmdError::refused("A slot is a whole number from 0 to 999.")))?,
                ),
            };
        }
        rack::CHANNELS_KEY => {
            let said = crate::plc::types::ChannelsSaid::read(v.unwrap_or_default())?;
            crate::plc::commands::keeps_channels(doc, c, said.count())?;
            if module.groups.is_empty() && !crate::plc::card_type_of(doc, c).is_some_and(rack::CardType::keeps_channels) {
                return Err(CmdError::refused(format!("{who} has no channels.")));
            }
            said.give(&mut module, &who)?;
        }
        GROUPS => {
            if crate::plc::signals::kind_counts((0..module.channel_count()).filter_map(|i| module.signal_of(i))).len() < 2 {
                return Err(CmdError::refused(format!("{who}'s channels are not of several kinds: their addresses follow one another.")));
            }
            match v {
                None | Some(SEPARATE) => module.group_by_kind(),
                Some(BY_PLACE) => module.group_by_place(),
                Some(t) => return Err(CmdError::refused(format!("{t} is not a value of {key} ({SEPARATE}, {BY_PLACE})."))),
            }
        }
        SIGNAL => {
            let kind = one_kind(&module, &who)?;
            let s = crate::plc::signals::signal_named(kind, v.unwrap_or_default())?;
            for g in &mut module.groups {
                g.set_signal(s.clone());
            }
        }
        address::START_INPUT_KEY | address::START_OUTPUT_KEY | address::SIZE_KEY => {
            let size = key == address::SIZE_KEY;
            let max = if size { address::MAX_SIZE } else { address::MAX_BYTE };
            let n = match v {
                None => None,
                Some(t) => Some(
                    ecad_model::naming::words::uint(t, max)
                        .filter(|n| t.len() <= 5 && (!size || *n >= 1))
                        .ok_or_else(|| CmdError::refused(format!("{key} is a whole number of bytes from 0 to {max}.")))?,
                ),
            };
            match key {
                address::START_INPUT_KEY => module.address.start.input = n,
                address::START_OUTPUT_KEY => module.address.start.output = n,
                _ => module.address.size = n,
            }
        }
        SAFETY_RATED => {
            let yes = yes_no(key, v)?;
            if !yes && crate::plc::signals::safety_of(doc, c) == crate::plc::signals::SafetyRated::Part {
                return Err(CmdError::refused(format!("{who}'s part is safety-rated: that cannot be taken off the slot.")));
            }
            module.attributes.safety_rated = yes;
        }
        EX_I => module.attributes.intrinsically_safe = yes_no(key, v)?,
        CALIBRATION => module.attributes.calibration_certificate = yes_no(key, v)?,
        k if k == d::CHANNEL_FIRST_KEY => module.first_channel = word(key, v)?,
        k if k == d::PINS_KEY => module.pins = word(key, v)?,
        k if k == d::ANALOG_BYTES_KEY || k == d::IOL_BYTES_KEY => {
            // One field: its channels say which it is.
            let iol = one_kind(&module, &who).is_ok_and(|k| k == ecad_model::objects::plc::ChannelKind::IoLink);
            let own = if iol { &d::IOL_BYTES } else { &d::ANALOG_BYTES };
            if k != own.key {
                let what = if iol { "IO-Link ports" } else { "not IO-Link ports" };
                return Err(CmdError::refused(format!("{who}'s channels are {what}: set its bytes a channel with {}.", own.key)));
            }
            let max = if iol { u32::from(ecad_model::objects::plc::MAX_CHANNEL_BYTES) } else { 16 };
            module.channel_bytes = count(key, v, 1, max)?.and_then(|n| u8::try_from(n).ok());
        }
        PROTOCOL => match &mut module.plc_type {
            ecad_model::objects::plc::PlcType::Communication(x) => {
                x.protocol = word::<Protocol>(key, v)?.ok_or_else(|| CmdError::refused(format!("{key} needs a protocol.")))?;
            }
            _ => return Err(CmdError::refused(format!("{who} is not a communication link; only those have a protocol."))),
        },
        _ => return Err(CmdError::input("not a slot's key")),
    }
    edit::module(doc, &mut ops, c, |m| *m = module);
    Ok(one(ops))
}

/// The `ModifyDevice` of `setprop` `key` on station `o`.
///
/// # Errors
/// A value that does not read, or a key its head has no field for.
fn plan_station(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let c = station(doc, o).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let who = crate::devices::tags::tag_words(doc, c);
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let mut s: PlcRack = edit::station_of(doc, c).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    match key {
        NETWORK => s.network = text::<32>(key, v)?,
        NETWORK_ADDRESS => {
            s.address = match v {
                None => None,
                Some(t) => Some(NetAddress::parse(t).ok_or_else(|| {
                    CmdError::refused(format!(
                        "{t} is not a network address: an IP address (192.168.0.10) or a node number (0 to {}).",
                        ecad_model::objects::plc::MAX_NODE
                    ))
                })?),
            };
        }
        CPU_FAMILY => match &mut s.head {
            RackHead::Cpu { family } => *family = text::<32>(key, v)?,
            RackHead::Coupler { .. } => return Err(CmdError::refused(format!("{who} has a coupler at its head; only a CPU has a family."))),
        },
        rack::CPU_KEY => {
            let cpu = v.filter(|t| !t.eq_ignore_ascii_case("none")).map(|t| rack::rack_named(doc, t)).transpose()?;
            if s.head.is_cpu() {
                return Err(CmdError::refused(format!("{who} has a CPU of its own: only a node with a coupler names another's.")));
            }
            if let Some(r) = cpu.filter(|r| !edit::station_of(doc, *r).is_some_and(|s| s.head.is_cpu())) {
                return Err(CmdError::refused(format!("{} has no CPU of its own.", crate::devices::tags::tag_words(doc, r))));
            }
            s.head.set_cpu(cpu);
        }
        PROTOCOL => match &mut s.head {
            RackHead::Coupler { protocol, .. } => {
                *protocol = word::<Protocol>(key, v)?.ok_or_else(|| CmdError::refused(format!("{key} needs a protocol.")))?
            }
            RackHead::Cpu { .. } => return Err(CmdError::refused(format!("{who} has a CPU at its head; only a coupler has a protocol."))),
        },
        ADDRESS_STYLE => {
            s.address_style = match v {
                None => None,
                Some(t) => Some(
                    address::Style::parse(t)
                        .ok_or_else(|| {
                            CmdError::refused(format!("{t} is not a value of {key} ({}).", ecad_model::objects::plc::AddressStyle::WORDS.join(", ")))
                        })?
                        .stored(),
                ),
            };
        }
        k if k == d::SLOTS_KEY => {
            s.slots = count(key, v, 1, u32::from(ecad_model::objects::plc::MAX_SLOT))?.and_then(|n| u16::try_from(n).ok());
        }
        k if k == d::SLOT_FIRST_KEY => s.first_slot = word(key, v)?,
        k if k == d::START_INPUT_KEY => s.start.input = count(key, v, 0, address::MAX_BYTE)?,
        k if k == d::START_OUTPUT_KEY => s.start.output = count(key, v, 0, address::MAX_BYTE)?,
        _ => return Err(CmdError::input("not a node's key")),
    }
    let mut ops = Vec::new();
    edit::station(doc, &mut ops, c, |x| *x = s);
    Ok(one(ops))
}
