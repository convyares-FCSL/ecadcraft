//! What today's PLC symbols declare and how a station's or module's stored
//! type reads as a [`CardType`].
//!
//! # Semantics
//! - Each PLC starter declares its full type with its data: `plccpu` a station with a CPU head,
//!   `plcim` a station with a coupler; `plcdi` → `DigitalIn`, `plcdq` → `DigitalOut`, `plcai` →
//!   `AnalogIn`, `plcao` → `AnalogOut`, `plcrtd` → `AnalogIn` with the RTD signal, `plciol` →
//!   `Communication::IoLinkMaster` (its ports its channels), `plcps` and `plcpm` → `System`
//!   (power supply, power feed), `plccm` → `Communication::Link`. The channel symbols declare their card's;
//!   `chtc` an RTD card's with the thermocouple signal.
//! - A new module's channel count is the project's `plc.<type>.channels` at the moment it is made
//!   ([`new_type`]); from then on the count is the module's own.
//! - [`CardType::of_type`] reads the stored type; nothing is worked out from a symbol.

use ecad_model::objects::plc::{
    ChannelGroup, CommLink, CommRole, Communication, IoLinkMaster, ModuleFunction, PlcModule, PlcRack, Protocol, RackHead, Signal, SystemKind,
    SystemModule,
};
use ecad_model::{DeviceType, Word};

use crate::plc::rack::CardType;
use crate::symbols::StarterKey as K;
use ecad_model::registry::Scope;

/// The built-in count of a new module's channels, before the project's registry value.
const fn standard_count(t: CardType) -> u16 {
    match t {
        CardType::Di | CardType::Dq => 16,
        CardType::Ai | CardType::Ao | CardType::Rtd | CardType::Iol => 4,
        CardType::Cpu | CardType::Im | CardType::Ps | CardType::Pm | CardType::Cm | CardType::Module => 0,
    }
}

fn module(function: ModuleFunction) -> DeviceType {
    DeviceType::PlcModule(PlcModule::new(function))
}

fn group(signal: Signal, t: CardType) -> ChannelGroup {
    ChannelGroup::new(signal, standard_count(t))
}

/// The type a PLC module of card type `t` starts with.
pub fn of_card(t: CardType) -> DeviceType {
    match t {
        CardType::Cpu => DeviceType::PlcRack(PlcRack { head: RackHead::Cpu { family: None }, ..PlcRack::default() }),
        CardType::Im => DeviceType::PlcRack(PlcRack { head: RackHead::Coupler { protocol: Protocol::Profinet }, ..PlcRack::default() }),
        CardType::Di => module(ModuleFunction::DigitalIn(group(Signal::Dc24v, t))),
        CardType::Dq => module(ModuleFunction::DigitalOut(group(Signal::Dc24v, t))),
        CardType::Ai => module(ModuleFunction::AnalogIn(group(Signal::Current4To20, t))),
        CardType::Ao => module(ModuleFunction::AnalogOut(group(Signal::Current4To20, t))),
        CardType::Rtd => module(ModuleFunction::AnalogIn(group(Signal::Rtd, t))),
        CardType::Iol => module(ModuleFunction::Communication(Communication::IoLinkMaster(IoLinkMaster { channels: group(Signal::IoLink, t) }))),
        CardType::Ps => module(ModuleFunction::System(SystemModule { kind: SystemKind::PowerSupply })),
        CardType::Pm => module(ModuleFunction::System(SystemModule { kind: SystemKind::PowerFeed })),
        CardType::Cm => module(ModuleFunction::Communication(Communication::Link(CommLink {
            protocol: Protocol::Other,
            role: CommRole::Gateway,
            ports: Vec::new(),
        }))),
        CardType::Module => module(ModuleFunction::System(SystemModule { kind: SystemKind::EndCap })),
    }
}

/// The card type starter `key` draws as a body or a channel, if it is a PLC symbol.
fn card_of_starter(key: K) -> Option<CardType> {
    Some(match key {
        K::Plccpu => CardType::Cpu,
        K::Plcim => CardType::Im,
        K::Plcdi | K::Di | K::Chdi => CardType::Di,
        K::Plcdq | K::Do | K::Chdq => CardType::Dq,
        K::Plcai | K::Chai => CardType::Ai,
        K::Plcao | K::Chao => CardType::Ao,
        K::Plcrtd | K::Chrtd | K::Chtc => CardType::Rtd,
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
    // A cell declaring a signal (`chtc`) begins a card whose channels carry it.
    if let (Some((_, Some(signal))), DeviceType::PlcModule(m)) = (crate::plc::points::cell_of(key), &mut d) {
        for g in m.function.groups_mut() {
            g.signal = signal;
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
        && let [g] = m.function.groups_mut().as_mut_slice()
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
            DeviceType::PlcModule(m) => Some(match &m.function {
                ModuleFunction::DigitalIn(_) => CardType::Di,
                ModuleFunction::DigitalOut(_) => CardType::Dq,
                ModuleFunction::AnalogIn(g) => match g.signal {
                    Signal::Rtd | Signal::Thermocouple => CardType::Rtd,
                    Signal::Dc24v | Signal::Ac230v | Signal::Relay | Signal::Current4To20 | Signal::Voltage0To10 | Signal::IoLink => CardType::Ai,
                },
                ModuleFunction::AnalogOut(_) => CardType::Ao,
                ModuleFunction::Communication(Communication::IoLinkMaster(_)) => CardType::Iol,
                ModuleFunction::Communication(Communication::Link(_)) => CardType::Cm,
                ModuleFunction::System(s) => match s.kind {
                    SystemKind::PowerSupply => CardType::Ps,
                    SystemKind::PowerFeed | SystemKind::PotentialDistribution | SystemKind::Fusing | SystemKind::EndCap | SystemKind::Shield => {
                        CardType::Pm
                    }
                },
                ModuleFunction::Mixed(_)
                | ModuleFunction::Position(_)
                | ModuleFunction::Drive(_)
                | ModuleFunction::Measurement(_)
                | ModuleFunction::SafetyLogic(_) => CardType::Module,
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
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NewCard {
    /// Its channels, 1–[`ecad_model::objects::plc::MAX_CHANNELS`] (absent: the project's `plc.<type>.channels`).
    pub channels: Option<u32>,
    /// A signal its type's data lists (`thermocouple` on an RTD card; absent: its type's own).
    pub signal: Option<Signal>,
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
/// `c` is not a card with channels made in `ops`, a count out of range, or a signal its type's data does not list.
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
    let Some(device) = made else { return Err(CmdError::refused("`channels` and `signal` go with a new card.")) };
    let t = CardType::of_type(&device.device_type).filter(|t| t.has_channels());
    let (Some(t), DeviceType::PlcModule(m)) = (t, &mut device.device_type) else {
        return Err(CmdError::refused("`channels` and `signal` go with a PLC card that has channels."));
    };
    if let Some(s) = new.signal {
        let listed: Vec<Signal> =
            crate::plc::points::table().entries().filter(|(ct, sig, _)| *ct == t && sig.is_some()).filter_map(|(_, s, _)| s).collect();
        let own = m.function.groups().first().map(|g| g.signal);
        if Some(s) != own && !listed.contains(&s) {
            let words: Vec<&str> = own.into_iter().chain(listed).map(|s| s.word()).collect();
            return Err(CmdError::refused(format!("A {} card's channels carry {}; `{}` is not one.", t.code(), words.join(" or "), s.word())));
        }
    }
    if let Some(n) = new.channels
        && !(1..=max).contains(&n)
    {
        return Err(CmdError::refused(format!("A card has 1–{max} channels, not {n}.")));
    }
    let [g] = m.function.groups_mut().try_into().map_err(|_| CmdError::refused("That card has several channel groups; set them in Properties."))?;
    if let Some(s) = new.signal {
        g.signal = s;
    }
    if let Some(n) = new.channels.and_then(|n| u16::try_from(n).ok()) {
        g.count = n;
    }
    Ok(())
}
