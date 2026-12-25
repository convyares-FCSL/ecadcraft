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
    AnalogSignal, Channel, ChannelGroup, ChannelKind, CommLink, CommRole, Drive, DriveKind, PlcModule, PlcRack, PlcType, Protocol, RackHead, Signal,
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

/// The stated type a slot of card type `t` has; `None` for a node's head, and for a type of the person's own, which they
/// name.
pub fn stated(t: CardType) -> Option<PlcType> {
    Some(match t {
        CardType::Cpu | CardType::Im | CardType::Custom => return None,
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
    })
}

/// The type a node's head `t` starts with.
fn head(t: CardType) -> DeviceType {
    let head = if t == CardType::Im { RackHead::Coupler { protocol: Protocol::Profinet, cpu: None } } else { RackHead::Cpu { family: None } };
    DeviceType::PlcRack(PlcRack { head, ..PlcRack::default() })
}

/// The type a PLC module of card type `t` starts with, with the channels it starts with.
pub fn of_card(t: CardType) -> DeviceType {
    stated(t).map_or_else(|| head(t), of_stated)
}

/// The type a slot of the stated type `plc_type` starts with, with the channels it starts with.
pub fn of_stated(plc_type: PlcType) -> DeviceType {
    let t = CardType::of_stated(&plc_type);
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
/// the project's `plc.<type>.channels`, and a coupler names the project's CPU when it has one and no other.
pub(crate) fn new_type(doc: &ecad_model::Document, declared: &DeviceType) -> DeviceType {
    let mut t = declared.clone();
    if let DeviceType::PlcRack(s) = &mut t
        && !s.head.is_cpu()
    {
        s.head.set_cpu(crate::plc::rack::only_cpu(doc));
    }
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
    /// The card type of a stated type, without its data.
    pub fn of_stated(t: &PlcType) -> CardType {
        match t {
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
        }
    }

    /// The card type a stored type reads as; `None` for a device that is not a station or module.
    pub(crate) fn of_type(t: &DeviceType) -> Option<CardType> {
        match t {
            DeviceType::PlcRack(r) => Some(match r.head {
                RackHead::Cpu { .. } => CardType::Cpu,
                RackHead::Coupler { .. } => CardType::Im,
            }),
            DeviceType::PlcModule(m) => Some(CardType::of_stated(&m.plc_type)),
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

/// What a new card is made with besides its symbol's type: its stated type, its channels and the signal they carry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewCard {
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
        let number = |t: &str| crate::plc::rack::parse_channels(t).and_then(|n| u16::try_from(n).ok());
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

    /// Give slot `who`'s module `m` these channels. One that stays of its kind keeps its signal, and each keeps the rest of
    /// what is said of it, but a safe state its new kind cannot hold.
    ///
    /// # Errors
    /// Only how many, for a slot that does not say of what kind.
    pub fn give(&self, m: &mut PlcModule, who: &str) -> Result<(), crate::CmdError> {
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

impl NewCard {
    /// Nothing said.
    pub fn is_none(&self) -> bool {
        self.plc_type.is_none() && self.channels.is_none() && self.signal.is_none()
    }
}

/// Gives the card `c` that `ops` create the type, channels and signal of `new`, so its pins are numbered for that count
/// from its first channel.
///
/// # Errors
/// `c` is not a card with channels made in `ops`, a count out of range, or a signal its channels do not carry.
pub fn shape_new_card(doc: &ecad_model::Document, ops: &mut [ecad_model::Op], c: ecad_model::DeviceId, new: NewCard) -> Result<(), crate::CmdError> {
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
    let DeviceType::PlcModule(m) = &mut device.device_type else {
        return Err(CmdError::refused("`channels` and `signal` go with a PLC slot that has channels."));
    };
    if let Some(n) = &new.channels {
        let max = ecad_model::objects::plc::MAX_CHANNELS;
        if !(1..=u32::from(max)).contains(&n.count()) {
            return Err(CmdError::refused(format!("A slot has 1–{max} channels, not {}.", n.count())));
        }
        let t = CardType::of_stated(&m.plc_type);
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
