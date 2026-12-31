//! What a new PLC slot is made with besides its symbol's type: its stated type, its channels and the signal they carry.

use crate::plc::slot_kind::{SlotKind, parse_channels};
use crate::plc::types::{new_type, of_stated};
use ecad_model::DeviceType;
use ecad_model::objects::plc::{Channel, ChannelGroup, ChannelKind, PlcSlot, PlcType, Signal};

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
        let number = |t: &str| parse_channels(t).and_then(|n| u16::try_from(n).ok());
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
        device.network_connections = crate::devices::network::starting(doc, &device.device_type);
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
