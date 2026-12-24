//! What today's PLC symbols declare and how a station's or module's stored
//! type reads as a [`CardType`].
//!
//! # Semantics
//! - Each PLC starter declares its full type with its data: `plccpu` a station with a CPU head,
//!   `plcim` a station with a coupler; `plcdi`, `plcdq`, `plcai`, `plcao` and `plciol` a slot of that type with channels
//!   of its signal; `plcrtd` an analogue input slot whose channels carry Pt100; `plcps` and `plcpm` a system slot
//!   (power supply, power feed), `plccm` a communication one. The channel symbols declare a slot with channels wired as
//!   they are; `chrtd` and `chtc` an analogue input slot's, with Pt100 and thermocouple K.
//! - A new module's channel count is the project's `plc.<type>.channels` at the moment it is made
//!   ([`new_type`]); from then on the count is the module's own.
//! - [`CardType::of_type`] reads the stored type; nothing is worked out from a symbol.

use ecad_model::DeviceType;
use ecad_model::objects::plc::{
    AnalogSignal, ChannelGroup, ChannelKind, CommLink, CommRole, Drive, DriveKind, PlcModule, PlcRack, PlcType, Protocol, RackHead, Signal,
    SystemKind,
};

use crate::plc::rack::CardType;
use crate::symbols::StarterKey as K;
use ecad_model::registry::Scope;

/// The built-in count of a new module's channels, before the project's registry value.
const fn standard_count(t: CardType) -> u16 {
    match t {
        CardType::Di | CardType::Dq => 16,
        CardType::Ai | CardType::Ao | CardType::Iol => 4,
        CardType::Mixed => 8,
        CardType::Position | CardType::Measurement => 1,
        CardType::Cpu
        | CardType::Im
        | CardType::Ps
        | CardType::Pm
        | CardType::Cm
        | CardType::Drive
        | CardType::SafetyLogic
        | CardType::PotentialDistribution
        | CardType::Fusing
        | CardType::EndCap
        | CardType::Shield
        | CardType::Custom => 0,
    }
}

/// The type a PLC module of card type `t` starts with, with the channels it starts with. A type of the person's own is
/// named by them; here it takes the word it is shown by.
pub fn of_card(t: CardType) -> DeviceType {
    let plc_type = match t {
        CardType::Cpu => return DeviceType::PlcRack(PlcRack { head: RackHead::Cpu { family: None }, ..PlcRack::default() }),
        CardType::Im => {
            return DeviceType::PlcRack(PlcRack { head: RackHead::Coupler { protocol: Protocol::Profinet }, ..PlcRack::default() });
        }
        CardType::Di => PlcType::DigitalIn,
        CardType::Dq => PlcType::DigitalOut,
        CardType::Ai => PlcType::AnalogIn,
        CardType::Ao => PlcType::AnalogOut,
        CardType::Mixed => PlcType::Mixed,
        CardType::Iol => PlcType::IoLink,
        CardType::Position => PlcType::Position,
        CardType::Drive => PlcType::Drive(Drive { kind: DriveKind::Servo, axes: 1 }),
        CardType::Measurement => PlcType::Measurement,
        CardType::SafetyLogic => PlcType::SafetyLogic,
        CardType::Cm => PlcType::Communication(CommLink { protocol: Protocol::Other, role: CommRole::Gateway, ports: Vec::new() }),
        CardType::Ps => PlcType::System(SystemKind::PowerSupply),
        CardType::Pm => PlcType::System(SystemKind::PowerFeed),
        CardType::PotentialDistribution => PlcType::System(SystemKind::PotentialDistribution),
        CardType::Fusing => PlcType::System(SystemKind::Fusing),
        CardType::EndCap => PlcType::System(SystemKind::EndCap),
        CardType::Shield => PlcType::System(SystemKind::Shield),
        CardType::Custom => ecad_model::naming::text::Text::new(t.shown()).map_or(PlcType::Mixed, PlcType::Custom),
    };
    let group = |s: Signal| ChannelGroup::new(s, standard_count(t));
    let groups = match t {
        CardType::Mixed => vec![group(Signal::first_of(ChannelKind::DigitalIn)), group(Signal::first_of(ChannelKind::DigitalOut))],
        _ => t.first_signal().map(group).into_iter().collect(),
    };
    DeviceType::PlcModule(PlcModule::new(plc_type, groups))
}

/// The card type starter `key` draws as a body or a channel, if it is a PLC symbol.
fn card_of_starter(key: K) -> Option<CardType> {
    Some(match key {
        K::Plccpu => CardType::Cpu,
        K::Plcim => CardType::Im,
        K::Plcdi | K::Di | K::Chdi => CardType::Di,
        K::Plcdq | K::Do | K::Chdq => CardType::Dq,
        K::Plcai | K::Plcrtd | K::Chai | K::Chrtd | K::Chtc => CardType::Ai,
        K::Plcao | K::Chao => CardType::Ao,
        K::Plciol | K::Chiol => CardType::Iol,
        K::Plcps => CardType::Ps,
        K::Plcpm => CardType::Pm,
        K::Plccm => CardType::Cm,
        _ => return None,
    })
}

/// What a device starter `key` begins is, with its data.
pub(crate) fn starter_type(key: K) -> DeviceType {
    let Some(t) = card_of_starter(key) else { return DeviceType::of_group(key.device_group()) };
    let mut d = of_card(t);
    // A temperature body or cell begins a slot whose channels carry that signal.
    let temperature = match key {
        K::Plcrtd | K::Chrtd => Some(AnalogSignal::Pt100),
        K::Chtc => Some(AnalogSignal::ThermocoupleK),
        _ => None,
    };
    if let (Some(s), DeviceType::PlcModule(m)) = (temperature, &mut d) {
        for g in &mut m.groups {
            g.signal = Signal::AnalogIn(s.clone());
        }
    }
    d
}

/// The type a new device declared `declared` is made with in `doc`: a module's channel count is
/// the project's `plc.<type>.channels`.
pub(crate) fn new_type(doc: &ecad_model::Document, declared: &DeviceType) -> DeviceType {
    let mut t = declared.clone();
    let Some(card) = CardType::of_type(&t) else { return t };
    let Some(entry) = card.channels_entry() else { return t };
    let n = ecad_model::registry::resolve(doc, entry, Scope::project()).number();
    // The registry holds 0–256.
    let n = if n.is_finite() && n >= 0.0 { (n as u16).min(ecad_model::objects::plc::MAX_CHANNELS) } else { standard_count(card) };
    if let DeviceType::PlcModule(m) = &mut t
        && let [g] = m.groups.as_mut_slice()
    {
        g.count = n;
    }
    t
}

impl CardType {
    /// The card type a stored type reads as; `None` for a device that is not a station or module.
    pub(crate) fn of_type(t: &DeviceType) -> Option<CardType> {
        match t {
            DeviceType::PlcRack(r) => Some(match r.head {
                RackHead::Cpu { .. } => CardType::Cpu,
                RackHead::Coupler { .. } => CardType::Im,
            }),
            DeviceType::PlcModule(m) => Some(match &m.plc_type {
                PlcType::DigitalIn => CardType::Di,
                PlcType::DigitalOut => CardType::Dq,
                PlcType::AnalogIn => CardType::Ai,
                PlcType::AnalogOut => CardType::Ao,
                PlcType::Mixed => CardType::Mixed,
                PlcType::IoLink => CardType::Iol,
                PlcType::Position => CardType::Position,
                PlcType::Drive(_) => CardType::Drive,
                PlcType::Communication(_) => CardType::Cm,
                PlcType::Measurement => CardType::Measurement,
                PlcType::SafetyLogic => CardType::SafetyLogic,
                PlcType::System(SystemKind::PowerSupply) => CardType::Ps,
                PlcType::System(SystemKind::PowerFeed) => CardType::Pm,
                PlcType::System(SystemKind::PotentialDistribution) => CardType::PotentialDistribution,
                PlcType::System(SystemKind::Fusing) => CardType::Fusing,
                PlcType::System(SystemKind::EndCap) => CardType::EndCap,
                PlcType::System(SystemKind::Shield) => CardType::Shield,
                PlcType::Custom(_) => CardType::Custom,
            }),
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

/// What a new card is made with besides its type: its channel count and the signal its channels carry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewCard {
    /// Its channels, 1–[`ecad_model::objects::plc::MAX_CHANNELS`] (absent: the project's `plc.<type>.channels`).
    pub channels: Option<u32>,
    /// The signal its channels carry, of their kind, as [`Signal::parse`] reads it (absent: its symbol's).
    pub signal: Option<String>,
}

impl NewCard {
    /// Nothing said.
    pub fn is_none(&self) -> bool {
        self.channels.is_none() && self.signal.is_none()
    }
}

/// Gives the card `c` that `ops` create the count and signal of `new`, so its pins are numbered for that count
/// from its first channel.
///
/// # Errors
/// `c` is not a card with channels made in `ops`, a count out of range, or a signal its channels do not carry.
pub fn shape_new_card(ops: &mut [ecad_model::Op], c: ecad_model::DeviceId, new: NewCard) -> Result<(), crate::CmdError> {
    use crate::CmdError;
    if new.is_none() {
        return Ok(());
    }
    let max = u32::from(ecad_model::objects::plc::MAX_CHANNELS);
    let made = ops.iter_mut().find_map(|op| match op {
        ecad_model::Op::CreateDevice { id, device } if *id == c => Some(device),
        _ => None,
    });
    let Some(device) = made else { return Err(CmdError::refused("`channels` and `signal` go with a new slot.")) };
    let channels = match &mut device.device_type {
        DeviceType::PlcModule(m) => Some(&mut m.groups).filter(|g| !g.is_empty()),
        _ => None,
    };
    let Some(groups) = channels else { return Err(CmdError::refused("`channels` and `signal` go with a PLC slot that has channels.")) };
    if let Some(n) = new.channels
        && !(1..=max).contains(&n)
    {
        return Err(CmdError::refused(format!("A slot has 1–{max} channels, not {n}.")));
    }
    let [g] = groups.as_mut_slice() else {
        return Err(CmdError::refused("That slot's channels are of several kinds: set them one by one."));
    };
    if let Some(s) = &new.signal {
        g.signal = crate::plc::signals::signal_named(g.signal.kind(), s)?;
    }
    if let Some(n) = new.channels.and_then(|n| u16::try_from(n).ok()) {
        g.count = n;
    }
    Ok(())
}
