//! PLC stations, modules and channels: the data of the device groups
//! [`crate::DeviceType::PlcRack`] and [`crate::DeviceType::PlcModule`].
//!
//! # Semantics
//! - A **station** ([`PlcRack`]) is on a network with an address; its head is a typed choice, a
//!   CPU or a coupler ([`RackHead`]). Usually one station has the CPU; the others have couplers.
//! - A **module** ([`PlcModule`], a slot) names its station by ID (`rack`), its slot number, and its one
//!   stated PLC type ([`PlcType`], in generic names, never a vendor's). Safety-rated, intrinsically
//!   safe (Ex i) and a calibration certificate are [`ModuleAttributes`], never types: a safe digital
//!   input is still [`PlcType::DigitalIn`].
//! - Its **channels** do not depend on its type: they live in its channel groups ([`ChannelGroup`]), each
//!   the [`Signal`] of its channels (which way they go and exactly what they carry), how many, and each
//!   channel's own data by index. A channel that states a signal of its own carries that one; every
//!   other carries its group's ([`PlcModule::signal_of`] is the one read). Channels are numbered across
//!   the groups in order ([`PlcModule::channel`]).
//! - A channel of a value can state what the value stands for ([`Channel::range`], `0..10 bar`). It is a safety channel
//!   where its slot is safety-rated, unless it states otherwise ([`PlcModule::safety_of`]).
//! - Everything is strict on read: an unknown word or field, or invalid text, is a read error.
//!
//! This module holds the stored data and the reads every caller shares. Address blocks, the I/O
//! list, the station overview and the Checks are in `ecad-electrical`'s `plc` module.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::DeviceId;
use crate::geometry::units::{MilliAmps, RatedVoltage, Watts};
use crate::naming::text::Text;
use crate::objects::signal_range::SignalRange;

/// The highest slot number.
pub const MAX_SLOT: u16 = 999;
/// The most channels a group has.
pub const MAX_CHANNELS: u16 = 256;
/// The highest bus node number of a station's network address.
pub const MAX_NODE: u16 = 65_535;
/// The highest byte of a pinned address start.
pub const MAX_BYTE: u32 = 65_535;
/// The largest pinned block size, in bytes.
pub const MAX_SIZE: u32 = 4_096;
/// The most bytes one channel takes (an IO-Link port's process data).
pub const MAX_CHANNEL_BYTES: u8 = 32;
/// The largest supply voltage of a station's head, in volts.
const MAX_SUPPLY_VOLTS: f64 = 1000.0;
/// The largest backplane current a station's head supplies, in milliamperes (100 A).
const MAX_BACKPLANE_MILLIAMPS: f64 = 100_000.0;
/// The largest power a station's head takes, in watts.
const MAX_HEAD_WATTS: f64 = 10_000.0;
/// The largest backplane current a module draws, in milliamperes (10 A).
const MAX_MODULE_MILLIAMPS: f64 = 10_000.0;

/// A channel description.
pub type ChannelText = Text<80>;
/// A channel's typed address.
pub type ChannelAddress = Text<32>;
/// A channel's PLC tag (its symbol name in the PLC program).
pub type PlcTag = Text<128>;

// ------------------------------------------------------------------------------------- station

/// A PLC station: on a network, with an address there, and a CPU or a coupler
/// at its head. Its head's supply, the backplane current it supplies to the modules and the
/// power it takes come from its datasheet.
///
/// # Example
/// ```
/// use ecad_model::objects::plc::{PlcRack, RackHead, Protocol};
/// let s = PlcRack { head: RackHead::Coupler { protocol: Protocol::Ethercat, cpu: None }, ..PlcRack::default() };
/// assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"head":{"coupler":{"protocol":"ethercat"}}}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlcRack {
    /// The network it is on (`Line 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Text<32>>,
    /// Its address there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<NetAddress>,
    pub head: RackHead,
    /// How its modules' channels are addressed; `None` follows the project's
    /// `plc.address.style`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address_style: Option<AddressStyle>,
    /// The supply its CPU or coupler takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<RatedVoltage>,
    /// The current its head supplies to the modules on the backplane; their draw stays under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backplane_budget: Option<MilliAmps>,
    /// The power its head takes, for supply sizing and cabinet heat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Watts>,
    /// How many slots it has, 1–[`MAX_SLOT`]; `None` follows the project's `plc.slots`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "slots_in_range")]
    pub slots: Option<u16>,
    /// The number of its first slot; `None` follows the project's `plc.slot.first`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_slot: Option<FirstNumber>,
    /// The first input and output byte its modules' blocks count from; each `None` follows the
    /// project's `plc.address.start.input` / `.output`.
    #[serde(default, skip_serializing_if = "IoStart::is_none")]
    pub start: IoStart,
}

/// The first input and output byte of a station or a module (0–[`MAX_BYTE`]), each when set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IoStart {
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "start_in_range")]
    pub input: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "start_in_range")]
    pub output: Option<u32>,
}

impl IoStart {
    /// Whether neither is set.
    pub fn is_none(&self) -> bool {
        self.input.is_none() && self.output.is_none()
    }
}

crate::word_enum! {
    /// The number of a station's first slot or a module's first channel: `0` or `1`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum FirstNumber {
        #[strum(serialize = "0")]
        Zero,
        #[strum(serialize = "1")]
        One,
    }
}

impl FirstNumber {
    /// The number itself.
    pub fn number(self) -> u32 {
        match self {
            FirstNumber::Zero => 0,
            FirstNumber::One => 1,
        }
    }
}

crate::word_enum! {
    /// How a module's connection points are numbered: role by role (every channel's first point,
    /// then every channel's second…; `role`) or channel by channel (`channel`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PinLayout {
        Role,
        Channel,
    }
}

impl PlcRack {
    /// Why its data is not well formed, if it is not: a datasheet value out of range or not a
    /// number.
    pub fn problem(&self) -> Option<String> {
        let within = |x: f64, max: f64| x.is_finite() && x > 0.0 && x <= max;
        let bad = self.supply.is_some_and(|v| !within(v.volts.0, MAX_SUPPLY_VOLTS))
            || self.backplane_budget.is_some_and(|a| !within(a.0, MAX_BACKPLANE_MILLIAMPS))
            || self.power.is_some_and(|w| !within(w.0, MAX_HEAD_WATTS));
        bad.then(|| "a datasheet value of a PLC node is out of range".to_string())
    }
}

/// What heads a station.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum RackHead {
    /// A CPU (usually one per project), with its family (`S7-1500`, written by the person).
    Cpu {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        family: Option<Text<32>>,
    },
    /// A fieldbus coupler, and the node whose CPU reads and sets its slots' channels. With none it is addressed on
    /// its own. A node with a CPU of its own names no other.
    Coupler {
        protocol: Protocol,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cpu: Option<DeviceId>,
    },
}

impl Default for RackHead {
    fn default() -> Self {
        RackHead::Cpu { family: None }
    }
}

impl RackHead {
    /// Whether the head is a CPU.
    pub fn is_cpu(&self) -> bool {
        match self {
            RackHead::Cpu { .. } => true,
            RackHead::Coupler { .. } => false,
        }
    }

    /// The node whose CPU a coupler names.
    pub fn cpu(&self) -> Option<DeviceId> {
        match self {
            RackHead::Cpu { .. } => None,
            RackHead::Coupler { cpu, .. } => *cpu,
        }
    }

    /// Name node `to`'s CPU, or none. Nothing on a CPU.
    pub fn set_cpu(&mut self, to: Option<DeviceId>) {
        if let RackHead::Coupler { cpu, .. } = self {
            *cpu = to;
        }
    }
}

/// A station's address on its network: an IPv4 address or a bus node number.
///
/// # Semantics
/// Written as text: four dotted numbers are an IP address (`192.168.0.10`), a whole number a node
/// (`3`). Anything else is refused on input and a read error in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetAddress {
    /// An IPv4 address (`core::net`: plain data, no system access).
    Ip(core::net::Ipv4Addr),
    Node(u16),
}

impl NetAddress {
    /// The address `text` names, if it is one.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::plc::NetAddress;
    /// assert_eq!(NetAddress::parse("3"), Some(NetAddress::Node(3)));
    /// assert!(matches!(NetAddress::parse("192.168.0.10"), Some(NetAddress::Ip(_))));
    /// assert_eq!(NetAddress::parse("3a"), None);
    /// ```
    pub fn parse(text: &str) -> Option<NetAddress> {
        let t = text.trim();
        if t.contains('.') {
            return t.parse::<core::net::Ipv4Addr>().ok().map(NetAddress::Ip);
        }
        crate::naming::words::uint(t, u32::from(MAX_NODE)).filter(|_| t.len() <= 5).and_then(|n| u16::try_from(n).ok()).map(NetAddress::Node)
    }
}

impl fmt::Display for NetAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetAddress::Ip(a) => write!(f, "{a}"),
            NetAddress::Node(n) => write!(f, "{n}"),
        }
    }
}

impl Serialize for NetAddress {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for NetAddress {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        match NetAddress::parse(&text) {
            Some(a) if a.to_string() == text => Ok(a),
            _ => Err(serde::de::Error::custom(format!("`{}` is not a network address (an IP address or a node number)", text.escape_debug()))),
        }
    }
}

crate::word_enum! {
    /// A network or link protocol: a coupler's fieldbus, a communication module's protocol.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Protocol {
        Ethercat,
        Profinet,
        EthernetIp,
        ModbusTcp,
        ModbusRtu,
        Profibus,
        Canopen,
        Devicenet,
        CcLink,
        Powerlink,
        AsInterface,
        Serial,
        Other,
    }
}

impl Protocol {
    /// As a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Ethercat => "EtherCAT",
            Protocol::Profinet => "PROFINET",
            Protocol::EthernetIp => "EtherNet/IP",
            Protocol::ModbusTcp => "Modbus TCP",
            Protocol::ModbusRtu => "Modbus RTU",
            Protocol::Profibus => "PROFIBUS",
            Protocol::Canopen => "CANopen",
            Protocol::Devicenet => "DeviceNet",
            Protocol::CcLink => "CC-Link",
            Protocol::Powerlink => "POWERLINK",
            Protocol::AsInterface => "AS-Interface",
            Protocol::Serial => "Serial",
            Protocol::Other => "Other",
        }
    }
}

/// A coupler's fieldbus.
pub type Fieldbus = Protocol;

crate::word_enum! {
    /// How a station's channels are addressed: `I0.0` (`byte.bit`), `%IX0.0`
    /// (`iec`), `%I0.0` (`percent`), by slot (`slot`), or not at all (`none`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum AddressStyle {
        #[strum(serialize = "byte.bit")]
        ByteBit,
        Iec,
        Percent,
        Slot,
        None,
    }
}

// -------------------------------------------------------------------------------------- module

/// A module in a PLC station.
///
/// # Example
/// ```
/// use ecad_model::objects::plc::{ChannelGroup, DigitalSignal, PlcModule, PlcType, Signal};
/// let m = PlcModule::new(PlcType::DigitalIn, vec![ChannelGroup::new(Signal::DigitalIn(DigitalSignal::Dc24v), 16)]);
/// assert_eq!(m.channel_count(), 16);
/// assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"plc_type":"digital_in","groups":[{"signal":{"digital_in":"dc24v"},"count":16}]}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlcModule {
    /// Its station.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<DeviceId>,
    /// Its slot there, 0–[`MAX_SLOT`].
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "slot_in_range")]
    pub slot: Option<u16>,
    /// What it is, as a person states it: never worked out from its channels.
    pub plc_type: PlcType,
    /// Its channels, by groups that carry one signal; none for a slot without channels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ChannelGroup>,
    #[serde(default, skip_serializing_if = "ModuleAttributes::is_none")]
    pub attributes: ModuleAttributes,
    /// Its pinned address block, when the person set one.
    #[serde(default, skip_serializing_if = "AddressPin::is_none")]
    pub address: AddressPin,
    /// The supply it takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<RatedVoltage>,
    /// The current it draws from the backplane, from its datasheet: checked against its
    /// station's supplied current. 0 mA is a slot that draws nothing (a power feed); `None` is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backplane_current: Option<MilliAmps>,
    /// The number of its first channel; `None` follows the project's `plc.channel.first`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_channel: Option<FirstNumber>,
    /// How its connection points are numbered; `None` follows the project's `plc.pins`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<PinLayout>,
    /// The bytes one of its channels takes in its address block, 1–[`MAX_CHANNEL_BYTES`]: an
    /// analogue channel's or an IO-Link port's, as each channel's signal says. `None` follows the project's
    /// `plc.address.analog.bytes` / `plc.address.iol.bytes`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "channel_bytes_in_range")]
    pub channel_bytes: Option<u8>,
    /// How its channels are addressed; `None` follows its station's `address_style`, else the project's
    /// `plc.address.style`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address_style: Option<AddressStyle>,
}

impl Default for PlcModule {
    fn default() -> Self {
        PlcModule::new(PlcType::DigitalIn, vec![ChannelGroup::new(Signal::DigitalIn(DigitalSignal::Dc24v), 0)])
    }
}

/// A module's pinned address blocks: the first byte of its inputs and of its outputs, and their size in bytes
/// (1–[`MAX_SIZE`]), each when set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressPin {
    #[serde(default, skip_serializing_if = "IoStart::is_none")]
    pub start: IoStart,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "size_in_range")]
    pub size: Option<u32>,
}

fn slot_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    let v = Option::<u16>::deserialize(d)?;
    match v {
        Some(n) if n > MAX_SLOT => Err(serde::de::Error::custom(format!("slot {n} is over {MAX_SLOT}"))),
        v => Ok(v),
    }
}

fn slots_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    match Option::<u16>::deserialize(d)? {
        Some(n) if n == 0 || n > MAX_SLOT => Err(serde::de::Error::custom(format!("{n} slots is not 1 to {MAX_SLOT}"))),
        v => Ok(v),
    }
}

fn channel_bytes_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    match Option::<u8>::deserialize(d)? {
        Some(n) if n == 0 || n > MAX_CHANNEL_BYTES => Err(serde::de::Error::custom(format!("{n} bytes a channel is not 1 to {MAX_CHANNEL_BYTES}"))),
        v => Ok(v),
    }
}

fn count_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let n = u16::deserialize(d)?;
    if n > MAX_CHANNELS { Err(serde::de::Error::custom(format!("{n} channels is over {MAX_CHANNELS}"))) } else { Ok(n) }
}

fn start_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    match Option::<u32>::deserialize(d)? {
        Some(n) if n > MAX_BYTE => Err(serde::de::Error::custom(format!("start byte {n} is over {MAX_BYTE}"))),
        v => Ok(v),
    }
}

fn size_in_range<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    match Option::<u32>::deserialize(d)? {
        Some(n) if n == 0 || n > MAX_SIZE => Err(serde::de::Error::custom(format!("block size {n} is not 1 to {MAX_SIZE}"))),
        v => Ok(v),
    }
}

impl AddressPin {
    /// Whether nothing is pinned.
    pub fn is_none(&self) -> bool {
        self.start.is_none() && self.size.is_none()
    }
}

/// Properties of a module or its channels, never types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleAttributes {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub safety_rated: bool,
    /// Ex i.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub intrinsically_safe: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calibration_certificate: bool,
}

impl ModuleAttributes {
    /// Whether no attribute is set.
    pub fn is_none(&self) -> bool {
        !self.safety_rated && !self.intrinsically_safe && !self.calibration_certificate
    }
}

/// What a slot is: one value a person states, in generic names, never a vendor's. A CPU and a bus coupler are the
/// [`RackHead`] of their station.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlcType {
    DigitalIn,
    DigitalOut,
    AnalogIn,
    AnalogOut,
    /// Channels of more than one kind.
    Mixed,
    /// An IO-Link master: its ports are its channels.
    IoLink,
    /// Encoders, SSI, counters.
    Position,
    /// Stepper, servo and DC motor drives.
    Drive(Drive),
    /// Gateways, serial interfaces, sub-buses.
    Communication(CommLink),
    /// Data acquisition: power measurement, vibration, strain gauges.
    Measurement,
    SafetyLogic,
    /// Power feeds, potential distribution, fusing, end caps, shield.
    System(SystemKind),
    /// A type of the person's own, by its name.
    Custom(Text<32>),
}

/// A drive module's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub kind: DriveKind,
    pub axes: u8,
}

crate::word_enum! {
    /// What a drive module drives.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DriveKind {
        Stepper,
        Servo,
        DcMotor,
    }
}

/// A communication link's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommLink {
    pub protocol: Protocol,
    pub role: CommRole,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<Port>,
}

crate::word_enum! {
    /// What a communication module is to its station.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum CommRole {
        Gateway,
        Serial,
        Fieldbus,
    }
}

/// A communication port, with its name as printed on the module.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Text<32>>,
}

crate::word_enum! {
    /// What a system module is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SystemKind {
        /// A power supply module making the station's supply.
        PowerSupply,
        /// A power feed into the station's potential groups.
        PowerFeed,
        PotentialDistribution,
        Fusing,
        EndCap,
        Shield,
    }
}

/// One group of channels carrying one signal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelGroup {
    /// What its channels carry, but for one that states its own.
    pub signal: Signal,
    /// How many channels the group has, 0–[`MAX_CHANNELS`].
    #[serde(deserialize_with = "count_in_range")]
    pub count: u16,
    /// Each channel's own data, by index in the group; a channel with none is not listed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<u16, Channel>,
}

impl ChannelGroup {
    /// `count` channels of `signal`, none with data of its own.
    pub fn new(signal: Signal, count: u16) -> ChannelGroup {
        ChannelGroup { signal, count, channels: BTreeMap::new() }
    }

    /// The signal of its channel `x`: the channel's own, else the group's.
    pub fn signal_of(&self, x: u16) -> &Signal {
        self.channels.get(&x).and_then(|c| c.signal.as_ref()).unwrap_or(&self.signal)
    }

    /// Add a channel that carries `signal`, with the data of its own `said`.
    fn take(&mut self, said: Option<&Channel>, signal: &Signal) {
        let own = Channel { signal: (*signal != self.signal).then(|| signal.clone()), ..said.cloned().unwrap_or_default() };
        if !own.is_empty() {
            self.channels.insert(self.count, own);
        }
        self.count = self.count.saturating_add(1);
    }

    /// Give every one of its channels `signal`, those with one of their own too.
    pub fn set_signal(&mut self, signal: Signal) {
        self.signal = signal;
        self.channels.retain(|_, c| {
            c.signal = None;
            !c.is_empty()
        });
    }
}

/// Which way a channel goes: a signal into the PLC, one out of it, or both (an IO-Link port).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
    Both,
}

impl Direction {
    /// Whether the PLC reads it.
    pub fn reads(self) -> bool {
        self != Direction::Output
    }

    /// Whether the PLC sets it.
    pub fn sets(self) -> bool {
        self != Direction::Input
    }
}

crate::word_enum! {
    /// The kind of a channel's signal, without which one it is ([`Signal::kind`]).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ChannelKind {
        DigitalIn,
        DigitalOut,
        AnalogIn,
        AnalogOut,
        IoLink,
        Position,
        Measurement,
    }
}

impl ChannelKind {
    pub fn direction(self) -> Direction {
        match self {
            ChannelKind::DigitalIn | ChannelKind::AnalogIn | ChannelKind::Position | ChannelKind::Measurement => Direction::Input,
            ChannelKind::DigitalOut | ChannelKind::AnalogOut => Direction::Output,
            ChannelKind::IoLink => Direction::Both,
        }
    }

    /// Whether a channel is one value that stands for something in the plant ([`SignalRange`]): not a bit, and not the
    /// several values of an IO-Link port.
    pub fn has_range(self) -> bool {
        match self {
            ChannelKind::AnalogIn | ChannelKind::AnalogOut | ChannelKind::Position | ChannelKind::Measurement => true,
            ChannelKind::DigitalIn | ChannelKind::DigitalOut | ChannelKind::IoLink => false,
        }
    }

    /// Whether a channel is one bit, not a value of some bytes.
    pub fn is_digital(self) -> bool {
        matches!(self, ChannelKind::DigitalIn | ChannelKind::DigitalOut)
    }

    /// Its signals to choose from; any other is typed as a signal of the person's own.
    pub fn signals(self) -> Vec<Signal> {
        match self {
            ChannelKind::DigitalIn => DigitalSignal::LISTED.iter().filter(|s| **s != DigitalSignal::Relay).cloned().map(Signal::DigitalIn).collect(),
            ChannelKind::DigitalOut => DigitalSignal::LISTED.iter().cloned().map(Signal::DigitalOut).collect(),
            ChannelKind::AnalogIn => AnalogSignal::LISTED.iter().cloned().map(Signal::AnalogIn).collect(),
            ChannelKind::AnalogOut => {
                AnalogSignal::LISTED.iter().filter(|s| s.sensor() == AnalogSensor::Electrical).cloned().map(Signal::AnalogOut).collect()
            }
            ChannelKind::IoLink => vec![Signal::IoLink],
            ChannelKind::Position => PositionSignal::LISTED.iter().cloned().map(Signal::Position).collect(),
            ChannelKind::Measurement => MeasurementSignal::LISTED.iter().cloned().map(Signal::Measurement).collect(),
        }
    }
}

/// A signal of the person's own, as they name it (`0..50 mV`).
pub type SignalText = Text<32>;

/// Before the name of a signal of the person's own, where a signal is written as text (`custom: 0..50 mV`).
pub const CUSTOM_SIGNAL: &str = "custom:";

/// Signals by their exact names, and one of the person's own.
macro_rules! signals {
    ($(#[$m:meta])* pub enum $name:ident { $($(#[$vm:meta])* $v:ident = $word:literal, $label:literal;)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $name {
            $($(#[$vm])* #[serde(rename = $word)] $v,)*
            /// One of the person's own.
            #[serde(rename = "custom")]
            Custom(SignalText),
        }

        impl $name {
            /// Every one with a name here.
            pub const LISTED: &'static [$name] = &[$($name::$v),*];

            /// The exact names of those.
            pub const LABELS: &'static [&'static str] = &[$($label),*];

            /// As it is written in a command: its word (`pt100`), or `custom:` and its name.
            pub fn text(&self) -> String {
                match self {
                    $($name::$v => $word.to_string(),)*
                    $name::Custom(t) => format!("{CUSTOM_SIGNAL} {t}"),
                }
            }

            /// As a person reads it: its exact name.
            pub fn label(&self) -> &str {
                match self {
                    $($name::$v => $label,)*
                    $name::Custom(t) => t.as_str(),
                }
            }

            /// The one `text` names: a word or an exact name in any case, or `custom:` and a name.
            pub fn parse(text: &str) -> Option<$name> {
                let t = text.trim();
                if let Some(own) = t.get(..CUSTOM_SIGNAL.len()).filter(|p| p.eq_ignore_ascii_case(CUSTOM_SIGNAL)).and_then(|p| t.get(p.len()..)) {
                    return SignalText::new(own).ok().map($name::Custom);
                }
                $name::LISTED.iter().find(|s| s.text().eq_ignore_ascii_case(t) || s.label().eq_ignore_ascii_case(t)).cloned()
            }
        }
    };
}

pub(crate) use signals;

signals! {
    /// What a digital channel carries.
    pub enum DigitalSignal {
        Dc24v = "dc24v", "24 V";
        Dc48v = "dc48v", "48 V";
        Ac120v = "ac120v", "120 V AC";
        Ac230v = "ac230v", "230 V AC";
        /// A dry contact of the slot's own (outputs).
        Relay = "relay", "relay";
    }
}

signals! {
    /// What an analogue channel carries.
    pub enum AnalogSignal {
        Current4To20 = "current_4_to_20", "4..20 mA";
        Current0To20 = "current_0_to_20", "0..20 mA";
        Voltage0To10 = "voltage_0_to_10", "0..10 V";
        VoltagePlusMinus10 = "voltage_plus_minus_10", "-10..10 V";
        Voltage0To5 = "voltage_0_to_5", "0..5 V";
        Pt100 = "pt100", "Pt100";
        Pt1000 = "pt1000", "Pt1000";
        Ni100 = "ni100", "Ni100";
        Ni1000 = "ni1000", "Ni1000";
        ThermocoupleB = "thermocouple_b", "Thermocouple B";
        ThermocoupleE = "thermocouple_e", "Thermocouple E";
        ThermocoupleJ = "thermocouple_j", "Thermocouple J";
        ThermocoupleK = "thermocouple_k", "Thermocouple K";
        ThermocoupleN = "thermocouple_n", "Thermocouple N";
        ThermocoupleR = "thermocouple_r", "Thermocouple R";
        ThermocoupleS = "thermocouple_s", "Thermocouple S";
        ThermocoupleT = "thermocouple_t", "Thermocouple T";
    }
}

signals! {
    /// What a position channel reads.
    pub enum PositionSignal {
        Encoder = "encoder", "Encoder";
        Ssi = "ssi", "SSI";
        Counter = "counter", "Counter";
    }
}

signals! {
    /// What a measurement channel measures.
    pub enum MeasurementSignal {
        Power = "power", "Power";
        Vibration = "vibration", "Vibration";
        StrainGauge = "strain_gauge", "Strain gauge";
    }
}

/// What an analogue signal comes from, which decides how a channel for it is wired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogSensor {
    /// A current or a voltage.
    Electrical,
    /// A resistance thermometer.
    Rtd,
    Thermocouple,
}

impl AnalogSignal {
    /// What it comes from; one of the person's own is taken as a current or a voltage.
    pub fn sensor(&self) -> AnalogSensor {
        match self {
            AnalogSignal::Current4To20
            | AnalogSignal::Current0To20
            | AnalogSignal::Voltage0To10
            | AnalogSignal::VoltagePlusMinus10
            | AnalogSignal::Voltage0To5
            | AnalogSignal::Custom(_) => AnalogSensor::Electrical,
            AnalogSignal::Pt100 | AnalogSignal::Pt1000 | AnalogSignal::Ni100 | AnalogSignal::Ni1000 => AnalogSensor::Rtd,
            AnalogSignal::ThermocoupleB
            | AnalogSignal::ThermocoupleE
            | AnalogSignal::ThermocoupleJ
            | AnalogSignal::ThermocoupleK
            | AnalogSignal::ThermocoupleN
            | AnalogSignal::ThermocoupleR
            | AnalogSignal::ThermocoupleS
            | AnalogSignal::ThermocoupleT => AnalogSensor::Thermocouple,
        }
    }
}

/// The signal of a channel: which way it goes and exactly what it carries, as one value, so an output can never be
/// said to be an encoder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    DigitalIn(DigitalSignal),
    DigitalOut(DigitalSignal),
    AnalogIn(AnalogSignal),
    AnalogOut(AnalogSignal),
    /// One IO-Link port.
    IoLink,
    Position(PositionSignal),
    Measurement(MeasurementSignal),
}

impl Signal {
    pub fn kind(&self) -> ChannelKind {
        match self {
            Signal::DigitalIn(_) => ChannelKind::DigitalIn,
            Signal::DigitalOut(_) => ChannelKind::DigitalOut,
            Signal::AnalogIn(_) => ChannelKind::AnalogIn,
            Signal::AnalogOut(_) => ChannelKind::AnalogOut,
            Signal::IoLink => ChannelKind::IoLink,
            Signal::Position(_) => ChannelKind::Position,
            Signal::Measurement(_) => ChannelKind::Measurement,
        }
    }

    pub fn direction(&self) -> Direction {
        self.kind().direction()
    }

    /// The signal a channel of `kind` starts with.
    pub fn first_of(kind: ChannelKind) -> Signal {
        match kind {
            ChannelKind::DigitalIn => Signal::DigitalIn(DigitalSignal::Dc24v),
            ChannelKind::DigitalOut => Signal::DigitalOut(DigitalSignal::Dc24v),
            ChannelKind::AnalogIn => Signal::AnalogIn(AnalogSignal::Current4To20),
            ChannelKind::AnalogOut => Signal::AnalogOut(AnalogSignal::Current4To20),
            ChannelKind::IoLink => Signal::IoLink,
            ChannelKind::Position => Signal::Position(PositionSignal::Encoder),
            ChannelKind::Measurement => Signal::Measurement(MeasurementSignal::Power),
        }
    }

    /// The signal of `kind` that `text` names: its word (`pt100`) or exact name (`Pt100`) in any case, or `custom:` and
    /// a name of the person's own.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::plc::{ChannelKind, Signal};
    /// let s = |t| Signal::parse(ChannelKind::AnalogIn, t).map(|s| s.label().to_string());
    /// assert_eq!(s("thermocouple_k").as_deref(), Some("Thermocouple K"));
    /// assert_eq!(s("0..10 v").as_deref(), Some("0..10 V"));
    /// assert_eq!(s("custom: 0..50 mV").as_deref(), Some("0..50 mV"));
    /// assert_eq!(s("0..50 mV"), None);
    /// ```
    pub fn parse(kind: ChannelKind, text: &str) -> Option<Signal> {
        match kind {
            ChannelKind::DigitalIn => DigitalSignal::parse(text).map(Signal::DigitalIn),
            ChannelKind::DigitalOut => DigitalSignal::parse(text).map(Signal::DigitalOut),
            ChannelKind::AnalogIn => AnalogSignal::parse(text).map(Signal::AnalogIn),
            ChannelKind::AnalogOut => AnalogSignal::parse(text).map(Signal::AnalogOut),
            ChannelKind::IoLink => ["io_link", "IO-Link"].iter().any(|w| w.eq_ignore_ascii_case(text.trim())).then_some(Signal::IoLink),
            ChannelKind::Position => PositionSignal::parse(text).map(Signal::Position),
            ChannelKind::Measurement => MeasurementSignal::parse(text).map(Signal::Measurement),
        }
    }

    /// As [`Signal::parse`] reads it back.
    pub fn text(&self) -> String {
        match self {
            Signal::DigitalIn(s) | Signal::DigitalOut(s) => s.text(),
            Signal::AnalogIn(s) | Signal::AnalogOut(s) => s.text(),
            Signal::IoLink => "io_link".into(),
            Signal::Position(s) => s.text(),
            Signal::Measurement(s) => s.text(),
        }
    }

    /// As a person reads it: its exact name (`24 V`, `4..20 mA`, `Thermocouple K`).
    pub fn label(&self) -> &str {
        match self {
            Signal::DigitalIn(s) | Signal::DigitalOut(s) => s.label(),
            Signal::AnalogIn(s) | Signal::AnalogOut(s) => s.label(),
            Signal::IoLink => "IO-Link",
            Signal::Position(s) => s.label(),
            Signal::Measurement(s) => s.label(),
        }
    }
}

crate::word_enum! {
    /// Whether a channel is part of a safety function: wired and programmed as the slot's safety manual says, or an
    /// ordinary one.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ChannelSafety {
        Safety,
        Standard,
    }
}

impl ChannelSafety {
    /// As it prints on the I/O list.
    pub fn label(self) -> &'static str {
        match self {
            Self::Safety => "Safety",
            Self::Standard => "Standard",
        }
    }
}

/// One channel's own data.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    /// The signal it carries, when that is not its group's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<Signal>,
    /// Its description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<ChannelText>,
    /// An address typed over the automatic one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<ChannelAddress>,
    /// Its PLC tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<PlcTag>,
    /// What an output does when the PLC stops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe: Option<SafeState>,
    /// What its value stands for in the plant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<SignalRange>,
    /// Whether it is a safety channel, when that is not its slot's to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<ChannelSafety>,
    /// Stated not to be used: nothing is to be wired to it, and its checks are quiet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_used: bool,
}

impl Channel {
    /// Whether it holds nothing (and so is not listed).
    pub fn is_empty(&self) -> bool {
        *self == Channel::default()
    }
}

/// What an output does when the PLC stops: a digital output `off`, `on` or `hold`; an analogue
/// output `hold`, `min`, `max` or a value (`4 mA`).
///
/// # Semantics
/// Written as its word, or the value's text. A text that is one of the words in another case is a
/// read error (the words are stored in lower case).
///
/// # Example
/// ```
/// use ecad_model::objects::plc::SafeState;
/// assert_eq!(SafeState::parse("Hold"), Some(SafeState::Hold));
/// assert_eq!(SafeState::parse("4 mA").map(|s| s.to_string()), Some("4 mA".to_string()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SafeState {
    Off,
    On,
    Hold,
    Min,
    Max,
    Value(Text<16>),
}

impl SafeState {
    /// The words, as stored.
    pub const WORDS: [&'static str; 5] = ["off", "on", "hold", "min", "max"];

    /// The word of a worded state; `None` for a value.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            SafeState::Off => Some("off"),
            SafeState::On => Some("on"),
            SafeState::Hold => Some("hold"),
            SafeState::Min => Some("min"),
            SafeState::Max => Some("max"),
            SafeState::Value(_) => None,
        }
    }

    /// The state `text` names: a word in any case, else a value of 1 to 16 characters.
    pub fn parse(text: &str) -> Option<SafeState> {
        let t = text.trim();
        let worded = [SafeState::Off, SafeState::On, SafeState::Hold, SafeState::Min, SafeState::Max];
        let word = worded.into_iter().find(|s| s.word().is_some_and(|w| w.eq_ignore_ascii_case(t)));
        word.or_else(|| Text::new(t).ok().map(SafeState::Value))
    }
}

impl fmt::Display for SafeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SafeState::Value(v) => f.write_str(v.as_str()),
            SafeState::Off | SafeState::On | SafeState::Hold | SafeState::Min | SafeState::Max => f.write_str(self.word().unwrap_or_default()),
        }
    }
}

impl Serialize for SafeState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for SafeState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        match SafeState::parse(&text) {
            Some(s) if s.to_string() == text => Ok(s),
            _ => Err(serde::de::Error::custom(format!("`{}` is not a safe state (off, on, hold, min, max or a value)", text.escape_debug()))),
        }
    }
}

impl PlcType {
    /// Its word (`digital_in`), for messages; one of the person's own by its name.
    pub fn word(&self) -> &str {
        match self {
            PlcType::DigitalIn => "digital_in",
            PlcType::DigitalOut => "digital_out",
            PlcType::AnalogIn => "analog_in",
            PlcType::AnalogOut => "analog_out",
            PlcType::Mixed => "mixed",
            PlcType::IoLink => "io_link",
            PlcType::Position => "position",
            PlcType::Drive(_) => "drive",
            PlcType::Communication(_) => "communication",
            PlcType::Measurement => "measurement",
            PlcType::SafetyLogic => "safety_logic",
            PlcType::System(k) => crate::Word::word(*k),
            PlcType::Custom(t) => t.as_str(),
        }
    }
}

impl crate::Document {
    /// The modules naming station `rack` (whether or not it is a station now), in ID order: the
    /// index's station → modules map, never a walk of the project.
    pub fn plc_modules(&self, rack: DeviceId) -> impl Iterator<Item = DeviceId> + '_ {
        crate::document::index::referrers(&self.index.station_modules, &rack)
    }

    /// The nodes whose coupler names `cpu` as its CPU, in ID order, from the index.
    pub fn plc_nodes(&self, cpu: DeviceId) -> impl Iterator<Item = DeviceId> + '_ {
        crate::document::index::referrers(&self.index.cpu_stations, &cpu)
    }
}

impl PlcModule {
    /// A module of `plc_type` with these channels, in no station, with nothing pinned.
    pub fn new(plc_type: PlcType, groups: Vec<ChannelGroup>) -> PlcModule {
        PlcModule {
            rack: None,
            slot: None,
            plc_type,
            groups,
            attributes: ModuleAttributes::default(),
            address: AddressPin::default(),
            supply: None,
            backplane_current: None,
            first_channel: None,
            pins: None,
            channel_bytes: None,
            address_style: None,
        }
    }

    /// Why its datasheet values are not well formed, if they are not: out of range or not a
    /// number. A slot can draw nothing from the backplane.
    pub fn problem(&self) -> Option<String> {
        let within = |x: f64, max: f64| x.is_finite() && (0.0..=max).contains(&x);
        let bad = self.backplane_current.is_some_and(|a| !within(a.0, MAX_MODULE_MILLIAMPS));
        bad.then(|| "a datasheet value of a PLC slot is out of range".to_string())
    }

    /// How many channels it has, over all its groups.
    pub fn channel_count(&self) -> u32 {
        self.groups.iter().map(|g| u32::from(g.count)).sum()
    }

    /// Give the module `n` channels: more join its last group, and a later group left with none
    /// goes. `false` when it has no channel group.
    pub fn set_channel_count(&mut self, n: u16) -> bool {
        let last = self.groups.len().saturating_sub(1);
        let mut left = n;
        for (k, g) in self.groups.iter_mut().enumerate() {
            g.count = if k == last { left } else { g.count.min(left) };
            left = left.saturating_sub(g.count);
        }
        // The first stays with no channels too: it keeps what they carry.
        let mut first = true;
        self.groups.retain(|g| std::mem::take(&mut first) || g.count > 0);
        !self.groups.is_empty()
    }

    /// The group channel `i` (counted over the module) is in, and its index there. A channel past
    /// the last group's count is the last group's.
    pub fn locate(&self, i: u32) -> Option<(usize, u16)> {
        let mut first = 0u32;
        for (n, g) in self.groups.iter().enumerate() {
            let end = first.saturating_add(u32::from(g.count));
            if i < end || n + 1 == self.groups.len() {
                return u16::try_from(i.checked_sub(first)?).ok().map(|x| (n, x));
            }
            first = end;
        }
        None
    }

    /// Whether its channels are each set as an input or an output, so that an address follows the channel's place:
    /// a group then holds channels of more than one kind. Otherwise every group is of one kind.
    pub fn is_by_place(&self) -> bool {
        self.groups.iter().any(|g| (0..g.count).any(|x| g.signal_of(x).kind() != g.signal.kind()))
    }

    /// Put channels of one kind that follow each other in a group of their own.
    pub fn group_by_kind(&mut self) {
        let mut groups: Vec<ChannelGroup> = Vec::new();
        for old in &self.groups {
            for x in 0..old.count {
                let signal = old.signal_of(x);
                if groups.last().is_none_or(|g| g.signal.kind() != signal.kind()) {
                    let of_group = if old.signal.kind() == signal.kind() { &old.signal } else { signal };
                    groups.push(ChannelGroup::new(of_group.clone(), 0));
                }
                let Some(g) = groups.last_mut() else { continue };
                g.take(old.channels.get(&x), signal);
            }
        }
        self.regroup(groups);
    }

    /// Put every channel in one group, so that its address follows its place.
    pub fn group_by_place(&mut self) {
        let Some(first) = self.groups.first() else { return };
        let mut one = ChannelGroup::new(first.signal.clone(), 0);
        for old in &self.groups {
            for x in 0..old.count {
                one.take(old.channels.get(&x), old.signal_of(x));
            }
        }
        self.regroup(vec![one]);
    }

    /// Take `groups` for its own, of as many channels; what is said of a channel past the last stays with it.
    fn regroup(&mut self, mut groups: Vec<ChannelGroup>) {
        let (Some(old), Some(new)) = (self.groups.last(), groups.last_mut()) else { return };
        for (x, c) in old.channels.range(old.count..) {
            new.channels.insert(x.saturating_sub(old.count).saturating_add(new.count), c.clone());
        }
        self.groups = groups;
    }

    /// The signal of channel `i`: its own, else its group's.
    pub fn signal_of(&self, i: u32) -> Option<&Signal> {
        let (g, x) = self.locate(i)?;
        self.groups.get(g).map(|g| g.signal_of(x))
    }

    /// Whether channel `i` is a safety channel: as it states, else one where the slot is safety-rated (`rated`: its part
    /// says so). `None`: nobody says.
    pub fn safety_of(&self, i: u32, rated: bool) -> Option<ChannelSafety> {
        let own = self.channel(i).and_then(|c| c.safety);
        own.or_else(|| (rated || self.attributes.safety_rated).then_some(ChannelSafety::Safety))
    }

    /// Channel `i`'s own data, if it has any.
    pub fn channel(&self, i: u32) -> Option<&Channel> {
        let (g, x) = self.locate(i)?;
        self.groups.get(g)?.channels.get(&x)
    }

    /// Every channel with data of its own, by its index over the module.
    pub fn channels(&self) -> Vec<(u32, &Channel)> {
        let mut out = Vec::new();
        let mut first = 0u32;
        for g in &self.groups {
            out.extend(g.channels.iter().map(|(i, c)| (first.saturating_add(u32::from(*i)), c)));
            first = first.saturating_add(u32::from(g.count));
        }
        out
    }

    /// Change channel `i`'s own data with `f`; a channel left with none is dropped. `false` when
    /// the module has no channel group.
    pub fn edit_channel(&mut self, i: u32, f: impl FnOnce(&mut Channel)) -> bool {
        let Some((g, x)) = self.locate(i) else { return false };
        let Some(group) = self.groups.get_mut(g) else { return false };
        let ch = group.channels.entry(x).or_default();
        f(ch);
        // One way to say it: a range of nothing is no range, and the group's signal is not said again on the channel.
        if ch.range.as_ref().is_some_and(SignalRange::is_empty) {
            ch.range = None;
        }
        if ch.signal.as_ref() == Some(&group.signal) {
            ch.signal = None;
        }
        if ch.is_empty() {
            group.channels.remove(&x);
        }
        true
    }
}
