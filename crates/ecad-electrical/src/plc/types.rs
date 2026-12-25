//! What today's PLC symbols declare and how a node's or slot's stored
//! type reads as a [`SlotKind`].
//!
//! # Semantics
//! - Each PLC starter declares its full type with its data: `plccpu` a node with a CPU head,
//!   `plcim` a node with a coupler; `plcdi`, `plcdq`, `plcai`, `plcao` and `plciol` a slot of that type with channels
//!   of its signal; `plcrtd` an analogue input slot whose channels carry Pt100; `plcps` and `plcpm` a system slot
//!   (power supply, power feed), `plccm` a communication one. The channel symbols declare a slot with channels wired as
//!   they are; `chrtd` and `chtc` an analogue input slot's, with Pt100 and thermocouple K.
//! - A new slot's channel count is the project's `plc.<type>.channels` at the moment it is made
//!   ([`new_type`]); from then on the count is the slot's own.
//! - [`SlotKind::of_type`] reads the stored type; nothing is worked out from a symbol.

use ecad_model::DeviceType;
use ecad_model::objects::plc::{
    AnalogSignal, Channel, ChannelGroup, ChannelKind, CommLink, CommRole, Drive, DriveKind, NodeHead, PlcNode, PlcSlot, PlcType, Protocol, Signal,
    SystemKind,
};

use crate::plc::node::SlotKind;
use crate::symbols::StarterKey as K;
use ecad_model::registry::Scope;

/// The built-in count of a new slot's channels, before the project's registry value.
const fn standard_count(t: SlotKind) -> u16 {
    match t {
        SlotKind::Di | SlotKind::Dq => 16,
        SlotKind::Ai | SlotKind::Ao | SlotKind::Iol => 4,
        SlotKind::Mixed => 8,
        SlotKind::Position | SlotKind::Measurement => 1,
        SlotKind::Cpu
        | SlotKind::Im
        | SlotKind::Ps
        | SlotKind::Pm
        | SlotKind::Cm
        | SlotKind::Drive
        | SlotKind::SafetyLogic
        | SlotKind::PotentialDistribution
        | SlotKind::Fusing
        | SlotKind::EndCap
        | SlotKind::Shield
        | SlotKind::Custom => 0,
    }
}

/// The stated type a slot of slot type `t` has; `None` for a node's head, and for a type of the person's own, which they
/// name.
pub fn stated(t: SlotKind) -> Option<PlcType> {
    Some(match t {
        SlotKind::Cpu | SlotKind::Im | SlotKind::Custom => return None,
        SlotKind::Di => PlcType::DigitalIn,
        SlotKind::Dq => PlcType::DigitalOut,
        SlotKind::Ai => PlcType::AnalogIn,
        SlotKind::Ao => PlcType::AnalogOut,
        SlotKind::Mixed => PlcType::Mixed,
        SlotKind::Iol => PlcType::IoLink,
        SlotKind::Position => PlcType::Position,
        SlotKind::Drive => PlcType::Drive(Drive { kind: DriveKind::Servo, axes: 1 }),
        SlotKind::Measurement => PlcType::Measurement,
        SlotKind::SafetyLogic => PlcType::SafetyLogic,
        SlotKind::Cm => PlcType::Communication(CommLink { protocol: Protocol::Other, role: CommRole::Gateway, ports: Vec::new() }),
        SlotKind::Ps => PlcType::System(SystemKind::PowerSupply),
        SlotKind::Pm => PlcType::System(SystemKind::PowerFeed),
        SlotKind::PotentialDistribution => PlcType::System(SystemKind::PotentialDistribution),
        SlotKind::Fusing => PlcType::System(SystemKind::Fusing),
        SlotKind::EndCap => PlcType::System(SystemKind::EndCap),
        SlotKind::Shield => PlcType::System(SystemKind::Shield),
    })
}

/// The type a node's head `t` starts with.
fn head(t: SlotKind) -> DeviceType {
    let head = if t == SlotKind::Im { NodeHead::Coupler { protocol: Protocol::Profinet, cpu: None } } else { NodeHead::Cpu { family: None } };
    DeviceType::PlcNode(PlcNode { head, ..PlcNode::default() })
}

/// The type a PLC slot of slot type `t` starts with, with the channels it starts with.
pub fn of_slot(t: SlotKind) -> DeviceType {
    stated(t).map_or_else(|| head(t), of_stated)
}

/// The type a slot of the stated type `plc_type` starts with, with the channels it starts with.
pub fn of_stated(plc_type: PlcType) -> DeviceType {
    let t = SlotKind::of_stated(&plc_type);
    let group = |s: Signal| ChannelGroup::new(s, standard_count(t));
    let groups = match t {
        SlotKind::Mixed => vec![group(Signal::first_of(ChannelKind::DigitalIn)), group(Signal::first_of(ChannelKind::DigitalOut))],
        _ => t.first_signal().map(group).into_iter().collect(),
    };
    DeviceType::PlcSlot(PlcSlot::new(plc_type, groups))
}

/// The slot type starter `key` draws as a body or a channel, if it is a PLC symbol.
fn kind_of_starter(key: K) -> Option<SlotKind> {
    Some(match key {
        K::Plccpu => SlotKind::Cpu,
        K::Plcim => SlotKind::Im,
        K::Plcdi | K::Di | K::Chdi => SlotKind::Di,
        K::Plcdq | K::Do | K::Chdq => SlotKind::Dq,
        K::Plcai | K::Plcrtd | K::Chai | K::Chrtd | K::Chtc => SlotKind::Ai,
        K::Plcao | K::Chao => SlotKind::Ao,
        K::Plciol | K::Chiol => SlotKind::Iol,
        K::Plcps => SlotKind::Ps,
        K::Plcpm => SlotKind::Pm,
        K::Plccm => SlotKind::Cm,
        _ => return None,
    })
}

/// What a device starter `key` begins is, with its data.
pub(crate) fn starter_type(key: K) -> DeviceType {
    let Some(t) = kind_of_starter(key) else { return DeviceType::of_group(key.device_group()) };
    let mut d = of_slot(t);
    // A temperature body or cell begins a slot whose channels carry that signal.
    let temperature = match key {
        K::Plcrtd | K::Chrtd => Some(AnalogSignal::Pt100),
        K::Chtc => Some(AnalogSignal::ThermocoupleK),
        _ => None,
    };
    if let (Some(s), DeviceType::PlcSlot(m)) = (temperature, &mut d) {
        for g in &mut m.groups {
            g.signal = Signal::AnalogIn(s.clone());
        }
    }
    d
}

/// The type a new device declared `declared` is made with in `doc`: a slot's channel count is
/// the project's `plc.<type>.channels`, and a coupler names the project's CPU when it has one and no other.
pub(crate) fn new_type(doc: &ecad_model::Document, declared: &DeviceType) -> DeviceType {
    let mut t = declared.clone();
    if let DeviceType::PlcNode(s) = &mut t
        && !s.head.is_cpu()
    {
        s.head.set_cpu(crate::plc::node::only_cpu(doc));
    }
    let Some(slot) = SlotKind::of_type(&t) else { return t };
    let Some(entry) = slot.channels_entry() else { return t };
    let n = ecad_model::registry::resolve(doc, entry, Scope::project()).number();
    // The registry holds 0–256.
    let n = if n.is_finite() && n >= 0.0 { (n as u16).min(ecad_model::objects::plc::MAX_CHANNELS) } else { standard_count(slot) };
    if let DeviceType::PlcSlot(m) = &mut t
        && let [g] = m.groups.as_mut_slice()
    {
        g.count = n;
    }
    t
}

impl SlotKind {
    /// The slot type of a stated type, without its data.
    pub fn of_stated(t: &PlcType) -> SlotKind {
        match t {
            PlcType::DigitalIn => SlotKind::Di,
            PlcType::DigitalOut => SlotKind::Dq,
            PlcType::AnalogIn => SlotKind::Ai,
            PlcType::AnalogOut => SlotKind::Ao,
            PlcType::Mixed => SlotKind::Mixed,
            PlcType::IoLink => SlotKind::Iol,
            PlcType::Position => SlotKind::Position,
            PlcType::Drive(_) => SlotKind::Drive,
            PlcType::Communication(_) => SlotKind::Cm,
            PlcType::Measurement => SlotKind::Measurement,
            PlcType::SafetyLogic => SlotKind::SafetyLogic,
            PlcType::System(SystemKind::PowerSupply) => SlotKind::Ps,
            PlcType::System(SystemKind::PowerFeed) => SlotKind::Pm,
            PlcType::System(SystemKind::PotentialDistribution) => SlotKind::PotentialDistribution,
            PlcType::System(SystemKind::Fusing) => SlotKind::Fusing,
            PlcType::System(SystemKind::EndCap) => SlotKind::EndCap,
            PlcType::System(SystemKind::Shield) => SlotKind::Shield,
            PlcType::Custom(_) => SlotKind::Custom,
        }
    }

    /// The slot type a stored type reads as; `None` for a device that is not a node or slot.
    pub(crate) fn of_type(t: &DeviceType) -> Option<SlotKind> {
        match t {
            DeviceType::PlcNode(r) => Some(match r.head {
                NodeHead::Cpu { .. } => SlotKind::Cpu,
                NodeHead::Coupler { .. } => SlotKind::Im,
            }),
            DeviceType::PlcSlot(m) => Some(SlotKind::of_stated(&m.plc_type)),
            DeviceType::PowerSupply(_)
            | DeviceType::Protection(_)
            | DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        }
    }
}

/// What a new slot is made with besides its symbol's type: its stated type, its channels and the signal they carry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewSlot {
    /// Its stated type (absent: its symbol's).
    pub plc_type: Option<PlcType>,
    /// Its channels, 1–[`ecad_model::objects::plc::MAX_CHANNELS`]: how many, or how many of each kind (absent: the project's
    /// `plc.<type>.channels`).
    pub channels: Option<ChannelsSaid>,
    /// The signal its channels carry, of their kind, as [`Signal::parse`] reads it (absent: its symbol's).
    pub signal: Option<String>,
}

/// The channels of a slot as a person writes them: `16`, or `4 DI, 2 DQ, 2 AI`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelsSaid {
    Count(u16),
    Kinds(Vec<(ChannelKind, u16)>),
}

impl ChannelsSaid {
    /// What `text` says.
    ///
    /// # Errors
    /// Neither form, more channels than a slot has, or a kind there is not, with those there are.
    pub fn read(text: &str) -> Result<ChannelsSaid, crate::CmdError> {
        use crate::CmdError;
        let max = ecad_model::objects::plc::MAX_CHANNELS;
        let refused = || CmdError::refused(format!("A slot has 0 to {max} channels: say how many (`16`), or how many of each kind (`4 DI, 2 DQ`)."));
        let number = |t: &str| crate::plc::node::parse_channels(t).and_then(|n| u16::try_from(n).ok());
        if let Some(n) = number(text) {
            return Ok(ChannelsSaid::Count(n));
        }
        let mut kinds = Vec::new();
        for part in text.split(',') {
            let (n, kind) = part.trim().split_once(char::is_whitespace).ok_or_else(refused)?;
            kinds.push((crate::plc::signals::kind_named(kind)?, number(n).ok_or_else(refused)?));
        }
        kinds.retain(|(_, n)| *n > 0);
        if kinds.is_empty() || kinds.iter().map(|(_, n)| u32::from(*n)).sum::<u32>() > u32::from(max) {
            return Err(refused());
        }
        Ok(ChannelsSaid::Kinds(kinds))
    }

    /// How many there are in all.
    pub fn count(&self) -> u32 {
        match self {
            ChannelsSaid::Count(n) => u32::from(*n),
            ChannelsSaid::Kinds(kinds) => kinds.iter().map(|(_, n)| u32::from(*n)).sum(),
        }
    }

    /// Give slot `who`'s slot `m` these channels. One that stays of its kind keeps its signal, and each keeps the rest of
    /// what is said of it, but a safe state its new kind cannot hold.
    ///
    /// # Errors
    /// Only how many, for a slot that does not say of what kind.
    pub fn give(&self, m: &mut PlcSlot, who: &str) -> Result<(), crate::CmdError> {
        let kinds = match self {
            ChannelsSaid::Count(n) => {
                if m.set_channel_count(*n) || *n == 0 {
                    return Ok(());
                }
                return Err(crate::CmdError::refused(format!("{who} has no channels yet: say of what kind, such as `{n} DI`.")));
            }
            ChannelsSaid::Kinds(kinds) => kinds,
        };
        let old = m.clone();
        let mut at = 0u32;
        m.groups.clear();
        for (kind, n) in kinds {
            let was = |i: u32| (i < old.channel_count()).then(|| old.signal_of(i)).flatten().filter(|s| s.kind() == *kind);
            let end = at.saturating_add(u32::from(*n));
            let signal = (at..end).find_map(was).cloned().unwrap_or_else(|| Signal::first_of(*kind));
            m.groups.push(ChannelGroup::new(signal, *n));
            at = end;
        }
        if old.is_by_place() {
            m.group_by_place();
        } else {
            m.group_by_kind();
        }
        for (i, said) in old.channels() {
            let kind = m.signal_of(i).map(Signal::kind);
            let mut ch = Channel { signal: old.signal_of(i).filter(|s| Some(s.kind()) == kind).cloned(), ..said.clone() };
            crate::plc::signals::drop_what_does_not_fit(&mut ch, kind);
            m.edit_channel(i, |x| *x = ch);
        }
        Ok(())
    }
}

impl NewSlot {
    /// Nothing said.
    pub fn is_none(&self) -> bool {
        self.plc_type.is_none() && self.channels.is_none() && self.signal.is_none()
    }
}

/// Gives the slot `c` that `ops` create the type, channels and signal of `new`, so its pins are numbered for that count
/// from its first channel.
///
/// # Errors
/// `c` is not a slot with channels made in `ops`, a count out of range, or a signal its channels do not carry.
pub fn shape_new_slot(doc: &ecad_model::Document, ops: &mut [ecad_model::Op], c: ecad_model::DeviceId, new: NewSlot) -> Result<(), crate::CmdError> {
    use crate::CmdError;
    if new.is_none() {
        return Ok(());
    }
    let made = ops.iter_mut().find_map(|op| match op {
        ecad_model::Op::CreateDevice { id, device } if *id == c => Some(device),
        _ => None,
    });
    let Some(device) = made else { return Err(CmdError::refused("`channels` and `signal` go with a new slot.")) };
    if let Some(t) = new.plc_type {
        device.device_type = new_type(doc, &of_stated(t));
    }
    let DeviceType::PlcSlot(m) = &mut device.device_type else {
        return Err(CmdError::refused("`channels` and `signal` go with a PLC slot that has channels."));
    };
    if let Some(n) = &new.channels {
        let max = ecad_model::objects::plc::MAX_CHANNELS;
        if !(1..=u32::from(max)).contains(&n.count()) {
            return Err(CmdError::refused(format!("A slot has 1–{max} channels, not {}.", n.count())));
        }
        let t = SlotKind::of_stated(&m.plc_type);
        if m.groups.is_empty() && !t.keeps_channels() {
            return Err(CmdError::refused("`channels` and `signal` go with a PLC slot that has channels."));
        }
        n.give(m, "A slot of that type")?;
    }
    if let Some(s) = &new.signal {
        let [g] = m.groups.as_mut_slice() else {
            return Err(CmdError::refused(if m.groups.is_empty() {
                "`channels` and `signal` go with a PLC slot that has channels."
            } else {
                "That slot's channels are of several kinds: set them one by one."
            }));
        };
        g.signal = crate::plc::signals::signal_named(g.signal.kind(), s)?;
    }
    Ok(())
}
