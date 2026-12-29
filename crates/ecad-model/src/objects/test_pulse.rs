//! Test pulses: the signal a safety relay or a safety output sends down each channel of a safety circuit, so that it sees
//! when two channels touch.
//!
//! # Semantics
//! - A pulse is a name and the device that sends it. `T1` of `-K3` and `T1` of `-K5` are two pulses.
//! - A connection point and a PLC channel say what they do with one ([`PointPulse`]): they **give** it or they **expect**
//!   it. A person says so; nothing guesses it from a point's label or side. With no device named, the pulse is the one of
//!   that name of the point's or channel's own device.
//! - A safety potential may name one ([`TestPulse`]), for a net whose output is not drawn. Where a point drawn on the net
//!   gives one, that is the net's and the potential's own is not read.
//! - Nothing said is no pulse, and no check speaks of it. A device since deleted sends nothing: the pulse stays as it was
//!   said, and matches no other.
//!
//! What a net carries is worked out in ecad-electrical.

use serde::{Deserialize, Serialize};

use crate::DeviceId;
use crate::naming::text::Text;

/// Most characters of a pulse's name.
pub const MAX_PULSE_NAME: usize = 24;
/// A test pulse's name on its device (`T1`).
pub type PulseName = Text<MAX_PULSE_NAME>;

/// A test pulse, as a potential names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestPulse {
    pub name: PulseName,
    /// The device that sends it; `None` when it is not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<DeviceId>,
}

crate::word_enum! {
    /// What a connection point or a PLC channel does with its test pulse.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PulseUse {
        /// It sends the pulse.
        Gives,
        /// It is an input that must see this pulse and no other.
        Expects,
    }
}

/// The test pulse of a connection point or a PLC channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointPulse {
    #[serde(rename = "use")]
    pub pulse_use: PulseUse,
    pub name: PulseName,
    /// The device that sends it, when that is not the point's or channel's own device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<DeviceId>,
}

impl PointPulse {
    /// The pulse, for a point or channel of device `own`.
    pub fn pulse(&self, own: DeviceId) -> TestPulse {
        TestPulse { name: self.name.clone(), from: Some(self.from.unwrap_or(own)) }
    }
}
