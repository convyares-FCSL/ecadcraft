//! What the PLC symbols declare and how a slot's stored
//! type reads as a [`SlotKind`].
//!
//! # Semantics
//! - Each PLC starter declares its full type with its data: `plccpu` a CPU slot,
//!   `plcim` a coupler slot; `plcdi`, `plcdq`, `plcai`, `plcao` and `plciol` a slot of that type with channels
//!   of its signal; `plcrtd` an analogue input slot whose channels carry Pt100; `plcps` and `plcpm` a system slot
//!   (power supply, power feed), `plccm` a communication one. The channel symbols declare a slot with channels wired as
//!   they are; `chrtd` and `chtc` an analogue input slot's, with Pt100 and thermocouple K.
//! - A new slot's channel count is the project's `plc.<type>.channels` at the moment it is made
//!   ([`new_type`]); from then on the count is the slot's own.
//! - [`SlotKind::of_type`] reads the stored type; nothing is worked out from a symbol.

use ecad_model::DeviceType;
use ecad_model::objects::plc::{AnalogSignal, ChannelGroup, ChannelKind, CommRole, Cpu, Drive, DriveKind, PlcSlot, PlcType, Signal, SystemKind};

use crate::plc::slot_kind::SlotKind;
use crate::symbols::StarterKey as K;
use ecad_model::registry::Scope;

pub use crate::plc::new_slot::{ChannelsSaid, NewSlot, shape_new_slot};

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

/// The stated type a slot of slot type `t` has; `None` for a type of the person's own, which they name.
pub fn stated(t: SlotKind) -> Option<PlcType> {
    Some(match t {
        SlotKind::Custom => return None,
        SlotKind::Cpu => PlcType::Cpu(Cpu::default()),
        SlotKind::Im => PlcType::Coupler,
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
        SlotKind::Cm => PlcType::Communication(CommRole::Gateway),
        SlotKind::Ps => PlcType::System(SystemKind::PowerSupply),
        SlotKind::Pm => PlcType::System(SystemKind::PowerFeed),
        SlotKind::PotentialDistribution => PlcType::System(SystemKind::PotentialDistribution),
        SlotKind::Fusing => PlcType::System(SystemKind::Fusing),
        SlotKind::EndCap => PlcType::System(SystemKind::EndCap),
        SlotKind::Shield => PlcType::System(SystemKind::Shield),
    })
}

/// The type a PLC slot of slot type `t` starts with, with the channels it starts with.
pub fn of_slot(t: SlotKind) -> DeviceType {
    stated(t).map_or_else(|| DeviceType::PlcSlot(PlcSlot::default()), of_stated)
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
/// the project's `plc.<type>.channels`.
pub(crate) fn new_type(doc: &ecad_model::Document, declared: &DeviceType) -> DeviceType {
    let mut t = declared.clone();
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
            PlcType::Cpu(_) => SlotKind::Cpu,
            PlcType::Coupler => SlotKind::Im,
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

    /// The slot type a stored type reads as; `None` for a device that is not a slot.
    pub(crate) fn of_type(t: &DeviceType) -> Option<SlotKind> {
        match t {
            DeviceType::PlcSlot(m) => Some(SlotKind::of_stated(&m.plc_type)),
            DeviceType::PlcNode(_)
            | DeviceType::PowerSupply(_)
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
