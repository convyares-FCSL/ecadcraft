//! The starter symbols: about 18 IEC 60617-style definitions built into
//! the app, embedded into a project the first time they are used.
//!
//! # Semantics
//! - Each starter symbol is a [`Definition`] with an [`Origin`]: one fixed library ID for "ECAD
//!   starter symbols", a fixed definition ID per symbol, `library_seq` 1 and the content hash.
//!   A project's embedded copy is found by that origin, never by name.
//! - What a symbol *is* (its kind, default tag prefix, aliases and default description) is kept
//!   here, in the catalogue, keyed by origin; the stored `Definition` holds none of it.
//! - Geometry is in millimetres, local frame, y up, symbol centre at (0,0), terminals on a 5 mm
//!   grid. Poles stand 5 mm apart, at the same x in every symbol with as many poles: two at 0 and 5, three at -5, 0 and 5,
//!   four at -5, 0, 5 and 10. The shapes follow IEC 60617 forms but are drawn new for ECAD.
//!
//! The catalogue is in groups of a kind ([`groups`]: contacts, protection, sensors, connectors,
//! PLC slot bodies…), with text anchors for the text placement ([`anchors`]), the rating rule
//! ([`setprop_rule`]) and quiet points ([`is_quiet`]).
//!
//! The catalogue reads no project; [`setprop_rule`] reads one to find a fuse bank's fuses, and the
//! project-symbol helpers read its symbol versions.
//! Nothing here changes a project.

#![deny(clippy::wildcard_enum_match_arm)]

pub mod anchors;
mod arrows;
pub(crate) use arrows::arrow_texts;
pub mod builder;
pub mod builtin;
pub mod catalogue;
pub(crate) mod cells;
pub mod commands;
mod controls;
mod does;
pub mod graphics;
pub mod groups;
pub mod lock;
pub mod offers;
pub mod poles;
pub(crate) mod printed;
pub mod project;
pub mod proposals;
pub mod reps;
pub mod rules;
pub mod starter_update;
pub mod table_rows;
use self::{catalogue::*, cells::*, graphics::*, project::*, rules::*};
use ecad_model::geometry::units::Radians;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::CmdError;
use ecad_model::{
    ConnectionPointDef, Definition, DefinitionId, DeviceGroup, DeviceType, Document, LibraryId, ObjectRef, Op, Origin, PartRole, PointKey, Primitive,
    Pt, Subject, SymbolFamily, Word,
};

/// The library ID of the starter symbols.
pub const STARTER_LIBRARY: LibraryId = LibraryId(0x0000_ecad_0018_5ea1_0000_0000_0000_0001);

/// The terminal grid of the starter symbols, in millimetres (`ecad.symbol-grid`).
pub const SYMBOL_GRID_MM: f64 = 5.0;

/// How a symbol joins a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A contact: its labels follow the IEC sequence digit (`13`/`14`, `21`/`22`…). `make` for
    /// a normally-open contact.
    Contact { make: bool },
    /// A single terminal: numbered 1, 2, 3…
    TerminalBlock,
    /// A PLC channel of a slot of this type: it joins a slot as its next free
    /// channel, its points labelled with pins and keyed `.<i>.<role>` ([`crate::plc::channels`]).
    Channel(crate::plc::points::Wiring),
    /// A terminal of a PLC slot that is no channel's point: a supply, a common or a shield. It joins a slot as the next of
    /// its terminals not drawn yet, labelled with its printed text ([`crate::plc::terminals`]).
    SlotTerminal,
    /// A change-over contact: common, NC and NO, numbered by the next IEC sequence
    /// digit (`11`/`12`/`14`, `21`/`22`/`24`…), see [`changeover_labels`].
    ChangeOver,
    /// Fixed labels from the definition. `exclusive`: a device holds at most one of these.
    Fixed { exclusive: bool },
    /// A tagless component of its own, never part of a device: a continuation.
    Tagless,
    /// A connector half, or one pin of one or both halves: its
    /// connection points are written as the side keys `.s` / `.p` with the pin names as labels,
    /// and it joins a connector by [`crate::connectors`]' rules. Catalogue code, never stored.
    ConnectorHalf { side: Side },
    /// A mark drawn on a cable's cores (a twist, a screen): no connection points, never a device; placed by
    /// `cablemark` ([`crate::cables::cable_marks`]).
    CableMark,
}

/// Which half of a connector a symbol draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The socket half (female contacts): side key `.s`.
    Socket,
    /// The plug half (male contacts): side key `.p`.
    Plug,
    /// Both halves of one pin (the pin pair): `.s` and `.p`.
    Both,
}

impl From<ecad_model::Side> for Side {
    fn from(s: ecad_model::Side) -> Side {
        match s {
            ecad_model::Side::Socket => Side::Socket,
            ecad_model::Side::Plug => Side::Plug,
        }
    }
}

impl Side {
    /// The side key a pin of this side is stored under (`.s` / `.p`); `None` for [`Side::Both`].
    pub fn key(self) -> Option<PointKey> {
        match self {
            Side::Socket => Some(SOCKET_KEY),
            Side::Plug => Some(PLUG_KEY),
            Side::Both => None,
        }
    }

    /// The side of a side key.
    pub fn of_key(key: &PointKey) -> Option<Side> {
        key.side().map(Side::from)
    }

    /// The other half.
    pub fn other(self) -> Side {
        match self {
            Side::Socket => Side::Plug,
            Side::Plug => Side::Socket,
            Side::Both => Side::Both,
        }
    }

    /// `socket`, `plug` or `both`.
    pub fn word(self) -> &'static str {
        match self {
            Side::Socket => "socket",
            Side::Plug => "plug",
            Side::Both => "both",
        }
    }

    /// The side letter of the per-half property keys (`half.s.*`); `None` for [`Side::Both`].
    pub fn letter(self) -> Option<char> {
        match self {
            Side::Socket => Some('s'),
            Side::Plug => Some('p'),
            Side::Both => None,
        }
    }
}

/// The terminal key of a socket pin.
pub(crate) const SOCKET_KEY: PointKey = PointKey::Side(ecad_model::Side::Socket);
/// The terminal key of a plug pin.
pub(crate) const PLUG_KEY: PointKey = PointKey::Side(ecad_model::Side::Plug);

ecad_model::word_enum! {
    /// The key of a starter symbol: one value per row of [`STARTERS`], in table
    /// order, stored and typed as its word (`coil`, `no`, `terminal_block2.1`…). Variants are the
    /// words in camel case, `.` written `L` (level).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum StarterKey {
        Coil,
        No,
        Nc,
        Power3,
        Mcb1,
        Mcb2,
        Fuse,
        Psu,
        Pbno,
        Pbnc,
        Sel,
        Lamp,
        Motor3,
        Motor1,
        Motordc,
        Trafo,
        TerminalBlock,
        TerminalBlockPe,
        Di,
        Do,
        Continuation,
        ContinuationFilled,
        ContinuationHexagon,
        Co,
        Swco,
        Power1,
        Power2,
        Power4,
        Rcbo2,
        Rcd2,
        Rcd4,
        Ssrin,
        Ssrout,
        FuseTerminalBlock,
        Fusebank4,
        Fusebank6,
        Fusebank8,
        Fusebank10,
        Fusebank12,
        Isolator3,
        Mcb3,
        Mpcb3,
        Overload3,
        Ecp2,
        Ecp4,
        Ecp8,
        Ecpfeed,
        Ecpchannel,
        Ecpreset,
        Prox3,
        Floatno,
        Floatnc,
        Rollerno,
        Rollernc,
        Interlocknc,
        Interlockno,
        Valve,
        Valve2,
        Tc,
        Pressureno,
        Pressurenc,
        Flowno,
        Flownc,
        Photo3,
        Pressuretx,
        Flowtx,
        Leveltx,
        Gastx,
        Rtd3,
        Heater,
        Socket2,
        Socket3,
        Socket4,
        Socket6,
        Socket8,
        Socket12,
        Plug2,
        Plug3,
        Plug4,
        Plug6,
        Plug8,
        Plug12,
        Dsub9s,
        Dsub15s,
        Dsub25s,
        Dsub9p,
        Dsub15p,
        Dsub25p,
        M12s4,
        M12s5,
        M12s8,
        M12p4,
        M12p5,
        M12p8,
        Rj45,
        Usba,
        Usbb,
        Pinpair,
        Pins,
        Pinp,
        Twist,
        Screen,
        Plccpu,
        Plcps,
        Plcdi,
        Plcdq,
        Plcai,
        Plcao,
        Plcrtd,
        Plciol,
        #[strum(serialize = "terminal_block2.1")]
        TerminalBlock2L1,
        #[strum(serialize = "terminal_block2.2")]
        TerminalBlock2L2,
        #[strum(serialize = "terminal_block2")]
        TerminalBlock2,
        #[strum(serialize = "terminal_block2_bridged.1")]
        TerminalBlock2BridgedL1,
        #[strum(serialize = "terminal_block2_bridged.2")]
        TerminalBlock2BridgedL2,
        #[strum(serialize = "terminal_block2_bridged")]
        TerminalBlock2Bridged,
        #[strum(serialize = "terminal_block3.1")]
        TerminalBlock3L1,
        #[strum(serialize = "terminal_block3.2")]
        TerminalBlock3L2,
        #[strum(serialize = "terminal_block3.3")]
        TerminalBlock3L3,
        #[strum(serialize = "terminal_block3")]
        TerminalBlock3,
        #[strum(serialize = "terminal_block3_bridged.1")]
        TerminalBlock3BridgedL1,
        #[strum(serialize = "terminal_block3_bridged.2")]
        TerminalBlock3BridgedL2,
        #[strum(serialize = "terminal_block3_bridged.3")]
        TerminalBlock3BridgedL3,
        #[strum(serialize = "terminal_block3_bridged")]
        TerminalBlock3Bridged,
        #[strum(serialize = "terminal_block_lnpe.1")]
        TerminalBlockLnpeL1,
        #[strum(serialize = "terminal_block_lnpe.2")]
        TerminalBlockLnpeL2,
        #[strum(serialize = "terminal_block_lnpe.3")]
        TerminalBlockLnpeL3,
        TerminalBlockLnpe,
        #[strum(serialize = "terminal_block_sensor.1")]
        TerminalBlockSensorL1,
        #[strum(serialize = "terminal_block_sensor.2")]
        TerminalBlockSensorL2,
        #[strum(serialize = "terminal_block_sensor.3")]
        TerminalBlockSensorL3,
        TerminalBlockSensor,
        #[strum(serialize = "terminal_block_sensor2.1")]
        TerminalBlockSensor2L1,
        #[strum(serialize = "terminal_block_sensor2.2")]
        TerminalBlockSensor2L2,
        #[strum(serialize = "terminal_block_sensor2.3")]
        TerminalBlockSensor2L3,
        #[strum(serialize = "terminal_block_sensor2.4")]
        TerminalBlockSensor2L4,
        #[strum(serialize = "terminal_block_sensor2.5")]
        TerminalBlockSensor2L5,
        #[strum(serialize = "terminal_block_sensor2.6")]
        TerminalBlockSensor2L6,
        TerminalBlockSensor2,
        TerminalBlockDisconnect,
        TerminalBlockFuse,
        Plcim,
        Plcpm,
        Plccm,
        Chdi,
        Chdq,
        Chai,
        Chao,
        Chrtd,
        Chtc,
        Chiol,
        Chterm,
        Estop1,
        Estop2,
        Estop3,
        Sel3,
        Safetyrelay,
        Safetyhead,
        Drive3,
        Drive1,
        Drivectl,
        Earth,
        Earthpe,
        Earthbar5,
        Earthbar10,
        Earthbar20,
        Blackbox,
        Psuok1,
        Psuok3,
        Psu3,
    }
}

use StarterKey as K;

impl StarterKey {
    /// Whether it is a continuation arrow (any head).
    pub const fn is_continuation(self) -> bool {
        matches!(self, K::Continuation | K::ContinuationFilled | K::ContinuationHexagon)
    }

    /// The group a device this starter begins belongs to: what the starter
    /// declares in its definition's [`Definition::device_type`]. Continuations are
    /// `General` for now: they are not drawing aids yet.
    pub fn device_group(self) -> DeviceGroup {
        match self {
            K::Psu | K::Trafo | K::Psuok1 | K::Psuok3 | K::Psu3 => DeviceGroup::PowerSupply,
            K::Fuse
            | K::Mcb1
            | K::Mcb2
            | K::Rcbo2
            | K::Rcd2
            | K::Rcd4
            | K::FuseTerminalBlock
            | K::Fusebank4
            | K::Fusebank6
            | K::Fusebank8
            | K::Fusebank10
            | K::Fusebank12
            | K::Mcb3
            | K::Mpcb3
            | K::Overload3
            | K::Ecp2
            | K::Ecp4
            | K::Ecp8
            | K::Ecpfeed
            | K::Ecpchannel
            | K::Ecpreset => DeviceGroup::Protection,
            K::Coil
            | K::No
            | K::Nc
            | K::Co
            | K::Power1
            | K::Power2
            | K::Power3
            | K::Power4
            | K::Ssrin
            | K::Ssrout
            | K::Pbno
            | K::Pbnc
            | K::Sel
            | K::Swco
            | K::Isolator3
            | K::Estop1
            | K::Estop2
            | K::Estop3
            | K::Sel3
            | K::Safetyrelay
            | K::Safetyhead => DeviceGroup::Switching,
            K::Prox3
            | K::Floatno
            | K::Floatnc
            | K::Rollerno
            | K::Rollernc
            | K::Interlockno
            | K::Interlocknc
            | K::Tc
            | K::Pressureno
            | K::Pressurenc
            | K::Flowno
            | K::Flownc
            | K::Photo3
            | K::Pressuretx
            | K::Flowtx
            | K::Leveltx
            | K::Gastx
            | K::Rtd3 => DeviceGroup::Sensor,
            K::Motor1 | K::Motor3 | K::Motordc => DeviceGroup::Motor,
            K::Heater | K::Valve | K::Valve2 => DeviceGroup::Load,
            K::Lamp => DeviceGroup::Indicator,
            K::TerminalBlock
            | K::TerminalBlockPe
            | K::TerminalBlock2L1
            | K::TerminalBlock2L2
            | K::TerminalBlock2
            | K::TerminalBlock2BridgedL1
            | K::TerminalBlock2BridgedL2
            | K::TerminalBlock2Bridged
            | K::TerminalBlock3BridgedL1
            | K::TerminalBlock3BridgedL2
            | K::TerminalBlock3BridgedL3
            | K::TerminalBlock3Bridged
            | K::TerminalBlock3L1
            | K::TerminalBlock3L2
            | K::TerminalBlock3L3
            | K::TerminalBlock3
            | K::TerminalBlockLnpeL1
            | K::TerminalBlockLnpeL2
            | K::TerminalBlockLnpeL3
            | K::TerminalBlockLnpe
            | K::TerminalBlockSensorL1
            | K::TerminalBlockSensorL2
            | K::TerminalBlockSensorL3
            | K::TerminalBlockSensor
            | K::TerminalBlockSensor2L1
            | K::TerminalBlockSensor2L2
            | K::TerminalBlockSensor2L3
            | K::TerminalBlockSensor2L4
            | K::TerminalBlockSensor2L5
            | K::TerminalBlockSensor2L6
            | K::TerminalBlockSensor2
            | K::TerminalBlockDisconnect
            | K::TerminalBlockFuse => DeviceGroup::TerminalStrip,
            K::Socket2
            | K::Socket3
            | K::Socket4
            | K::Socket6
            | K::Socket8
            | K::Socket12
            | K::Plug2
            | K::Plug3
            | K::Plug4
            | K::Plug6
            | K::Plug8
            | K::Plug12
            | K::Dsub9s
            | K::Dsub15s
            | K::Dsub25s
            | K::Dsub9p
            | K::Dsub15p
            | K::Dsub25p
            | K::M12s4
            | K::M12s5
            | K::M12s8
            | K::M12p4
            | K::M12p5
            | K::M12p8
            | K::Rj45
            | K::Usba
            | K::Usbb
            | K::Pinpair
            | K::Pins
            | K::Pinp => DeviceGroup::Connector,
            // A cable mark is never a device; its group is never read.
            K::Twist | K::Screen => DeviceGroup::General,
            K::Plcps
            | K::Plcpm
            | K::Plccm
            | K::Plccpu
            | K::Plcim
            | K::Plcdi
            | K::Plcdq
            | K::Plcai
            | K::Plcao
            | K::Plcrtd
            | K::Plciol
            | K::Di
            | K::Do
            | K::Chdi
            | K::Chdq
            | K::Chai
            | K::Chao
            | K::Chrtd
            | K::Chtc
            | K::Chiol
            | K::Chterm => DeviceGroup::PlcSlot,
            K::Continuation | K::ContinuationFilled | K::ContinuationHexagon => DeviceGroup::General,
            // What feeds a motor through a drive is not followed: its inside is its own.
            K::Drive3 | K::Drive1 | K::Drivectl | K::Earth | K::Earthpe | K::Earthbar5 | K::Earthbar10 | K::Earthbar20 | K::Blackbox => {
                DeviceGroup::General
            }
        }
    }

    /// The ways of a fuse bank key (`fusebank8` → 8); `None` for any other key.
    pub fn fuse_bank_ways(self) -> Option<usize> {
        match self {
            K::Fusebank4 => Some(4),
            K::Fusebank6 => Some(6),
            K::Fusebank8 => Some(8),
            K::Fusebank10 => Some(10),
            K::Fusebank12 => Some(12),
            K::Coil
            | K::No
            | K::Nc
            | K::Power3
            | K::Mcb1
            | K::Mcb2
            | K::Isolator3
            | K::Mcb3
            | K::Mpcb3
            | K::Overload3
            | K::Ecp2
            | K::Ecp4
            | K::Ecp8
            | K::Ecpfeed
            | K::Ecpchannel
            | K::Ecpreset
            | K::Fuse
            | K::Psu
            | K::Pbno
            | K::Pbnc
            | K::Sel
            | K::Lamp
            | K::Motor3
            | K::Motor1
            | K::Motordc
            | K::Trafo
            | K::TerminalBlock
            | K::TerminalBlockPe
            | K::Di
            | K::Do
            | K::Continuation
            | K::ContinuationFilled
            | K::ContinuationHexagon
            | K::Co
            | K::Swco
            | K::Power1
            | K::Power2
            | K::Power4
            | K::Rcbo2
            | K::Rcd2
            | K::Rcd4
            | K::Ssrin
            | K::Ssrout
            | K::FuseTerminalBlock
            | K::Prox3
            | K::Floatno
            | K::Floatnc
            | K::Rollerno
            | K::Rollernc
            | K::Interlocknc
            | K::Interlockno
            | K::Valve
            | K::Valve2
            | K::Tc
            | K::Pressureno
            | K::Pressurenc
            | K::Flowno
            | K::Flownc
            | K::Photo3
            | K::Pressuretx
            | K::Flowtx
            | K::Leveltx
            | K::Gastx
            | K::Rtd3
            | K::Heater
            | K::Estop1
            | K::Estop2
            | K::Estop3
            | K::Sel3
            | K::Safetyrelay
            | K::Safetyhead
            | K::Drive3
            | K::Drive1
            | K::Drivectl
            | K::Earth
            | K::Earthpe
            | K::Earthbar5
            | K::Earthbar10
            | K::Earthbar20
            | K::Blackbox
            | K::Psuok1
            | K::Psuok3
            | K::Psu3
            | K::Socket2
            | K::Socket3
            | K::Socket4
            | K::Socket6
            | K::Socket8
            | K::Socket12
            | K::Plug2
            | K::Plug3
            | K::Plug4
            | K::Plug6
            | K::Plug8
            | K::Plug12
            | K::Dsub9s
            | K::Dsub15s
            | K::Dsub25s
            | K::Dsub9p
            | K::Dsub15p
            | K::Dsub25p
            | K::M12s4
            | K::M12s5
            | K::M12s8
            | K::M12p4
            | K::M12p5
            | K::M12p8
            | K::Rj45
            | K::Usba
            | K::Usbb
            | K::Pinpair
            | K::Pins
            | K::Pinp
            | K::Twist
            | K::Screen
            | K::Plccpu
            | K::Plcps
            | K::Plcdi
            | K::Plcdq
            | K::Plcai
            | K::Plcao
            | K::Plcrtd
            | K::Plciol
            | K::TerminalBlock2L1
            | K::TerminalBlock2L2
            | K::TerminalBlock2
            | K::TerminalBlock2BridgedL1
            | K::TerminalBlock2BridgedL2
            | K::TerminalBlock2Bridged
            | K::TerminalBlock3BridgedL1
            | K::TerminalBlock3BridgedL2
            | K::TerminalBlock3BridgedL3
            | K::TerminalBlock3Bridged
            | K::TerminalBlock3L1
            | K::TerminalBlock3L2
            | K::TerminalBlock3L3
            | K::TerminalBlock3
            | K::TerminalBlockLnpeL1
            | K::TerminalBlockLnpeL2
            | K::TerminalBlockLnpeL3
            | K::TerminalBlockLnpe
            | K::TerminalBlockSensorL1
            | K::TerminalBlockSensorL2
            | K::TerminalBlockSensorL3
            | K::TerminalBlockSensor
            | K::TerminalBlockSensor2L1
            | K::TerminalBlockSensor2L2
            | K::TerminalBlockSensor2L3
            | K::TerminalBlockSensor2L4
            | K::TerminalBlockSensor2L5
            | K::TerminalBlockSensor2L6
            | K::TerminalBlockSensor2
            | K::TerminalBlockDisconnect
            | K::TerminalBlockFuse
            | K::Plcim
            | K::Plcpm
            | K::Plccm
            | K::Chdi
            | K::Chdq
            | K::Chai
            | K::Chao
            | K::Chrtd
            | K::Chtc
            | K::Chiol
            | K::Chterm => None,
        }
    }
}

impl StarterKey {
    /// The channels a symbol of an electronic circuit protector draws (`ecp4` → 4, its feed and its reset input none);
    /// `None` for any other key.
    pub fn protector_channels(self) -> Option<u8> {
        const DRAWN: &[(StarterKey, u8)] = &[(K::Ecp2, 2), (K::Ecp4, 4), (K::Ecp8, 8), (K::Ecpfeed, 0), (K::Ecpchannel, 1), (K::Ecpreset, 0)];
        DRAWN.iter().find(|(k, _)| *k == self).map(|(_, n)| *n)
    }
}

impl std::fmt::Display for StarterKey {
    /// Its word.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self.word())
    }
}

/// The definition key of a device's protective earth terminal (a motor's, a power supply's).
pub(crate) const PE_POINT: &str = "PE";

/// Whether a connection point made from terminal `key` of definition `def` is a protective earth
/// point: every point of the PE terminal block and of an earth bar, and a terminal keyed `PE` (`PE2`: the second of a drive). Read from the
/// symbol once, when the point is made; afterwards the point's own `protective_earth` is the data.
pub fn seeds_pe(def: &ecad_model::Definition, key: &ecad_model::PointKey) -> bool {
    let of_symbol = |s: &Starter| {
        s.key == K::TerminalBlockPe || controls::screws(s.key) > 0 || (matches!(s.key, K::Drive3 | K::Drive1) && key.as_def() == Some("PE2"))
    };
    key.as_def() == Some(PE_POINT) || catalogue::of_definition(def).is_some_and(of_symbol)
}

/// The role a connection point labelled `label` of a device of type `ty` starts with, from its
/// terminal marking: a power supply's `L`, `L1`–`L3`, `N` and `PE` are its supply side, its other
/// points its outputs; a transformer's primary (`1…`) is its supply side, its other points its
/// outputs; a protective device's poles have their line side as supply and their load side as output
/// ([`marked_side`](ecad_model::objects::devices::Protection::marked_side)). Any
/// other device's points start with none. Read once, when the point is made;
/// afterwards the point's own `role` is the data.
pub fn seeds_role(ty: Option<&ecad_model::DeviceType>, label: &str, polarity: Option<ecad_model::Polarity>) -> Option<ecad_model::PointRole> {
    use ecad_model::objects::devices::PowerSupply;
    use ecad_model::{DeviceType, PointRole};
    let supply = match ty? {
        DeviceType::PowerSupply(PowerSupply::Transformer(_)) => label.starts_with('1'),
        // Its healthy contact is on neither side.
        DeviceType::PowerSupply(PowerSupply::Psu(_)) if ecad_model::naming::words::is_digits(label) => return None,
        DeviceType::PowerSupply(PowerSupply::Psu(_)) => matches!(label.to_ascii_uppercase().as_str(), "L" | "L1" | "L2" | "L3" | "N" | "PE"),
        DeviceType::Protection(p) => return p.marked_side(label, polarity),
        DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => return None,
    };
    Some(if supply { PointRole::Supply } else { PointRole::Output })
}

/// The side a point made from `td` of symbol `def`, labelled `label`, starts on: the symbol's own, else what its marking
/// says ([`seeds_role`]). A protective device's earth is on neither side, nor are the points of its auxiliary contact.
pub(crate) fn starts_on(
    ty: Option<&ecad_model::DeviceType>, def: &ecad_model::Definition, td: &ecad_model::ConnectionPointDef, label: &str,
) -> Option<ecad_model::PointRole> {
    let protects = matches!(ty, Some(ecad_model::DeviceType::Protection(_)));
    if td.role.is_none() && protects && (def.part_role == PartRole::Contact || seeds_pe(def, &td.key)) {
        return None;
    }
    td.role.or_else(|| seeds_role(ty, label, td.polarity))
}

/// One starter symbol in the catalogue.
#[derive(Debug, Clone)]
pub struct Starter {
    /// The short key typed at prompts and used in JSON (`coil`, `no`…).
    pub key: StarterKey,
    /// Its name and default description.
    pub name: &'static str,
    /// Words that also find it.
    pub aliases: &'static [&'static str],
    pub kind: Kind,
    /// Its fixed definition ID inside [`STARTER_LIBRARY`].
    pub id: DefinitionId,
    /// The group of its kind the symbol lists show it in; a search also finds it by the group's word.
    pub group: SymbolFamily,
    /// Its connection points that may stay unwired without an `Unconnected` check:
    /// spare connector pins, spare fuse outputs, a slot's supply points.
    pub quiet: Quiet,
    /// The contact poles it draws, in order: normally open or closed, and whether a power pole.
    /// A contact's one pole follows from its kind; a pole set declares its own.
    pub poles: &'static [(ecad_model::objects::devices::PoleKind, bool)],
    /// It works either way round though its points are marked + and - (a plain coil or lamp).
    pub either_way: bool,
}

/// Which connection points of a symbol are quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    /// None: every point is checked.
    None,
    /// Every point.
    All,
    /// Every point except these keys.
    AllBut(&'static [&'static str]),
}

impl Starter {
    /// The definition with its origin, built and hashed once per run (the Place preview asks for it
    /// every frame).
    ///
    /// # Errors
    /// Its content hash could not be computed (never for the built-in symbols; a definition is
    /// never stored with a made-up origin hash).
    pub fn definition(&self) -> Result<&'static Definition, CmdError> {
        static BUILT: OnceLock<BTreeMap<StarterKey, Result<Definition, CmdError>>> = OnceLock::new();
        let built = BUILT.get_or_init(|| STARTERS.iter().map(|s| (s.key, s.build())).collect());
        match built.get(&self.key) {
            Some(Ok(d)) => Ok(d),
            Some(Err(e)) => Err(e.clone()),
            None => Err(CmdError::refused(format!("{} is not a starter symbol", self.key))),
        }
    }

    fn build(&self) -> Result<Definition, CmdError> {
        // A connector half's bridge joins the side keys written at placement.
        let bridges = match self.kind {
            Kind::ConnectorHalf { .. } => vec![vec![SOCKET_KEY, PLUG_KEY]],
            Kind::CableMark => Vec::new(),
            Kind::Contact { .. }
            | Kind::TerminalBlock
            | Kind::Channel(_)
            | Kind::SlotTerminal
            | Kind::ChangeOver
            | Kind::Fixed { .. }
            | Kind::Tagless => controls::bridges(self.key)
                .or_else(|| printed::bridges(self.key))
                .unwrap_or_else(|| crate::terminal_strips::terminal_blocks::bridges(self.key)),
        };
        let name = ecad_model::DefinitionName::new(self.name)
            .map_err(|e| CmdError::refused(format!("The symbol {} could not be prepared ({e}).", self.name)))?;
        let (graphics, connection_points) = controls::drawing(self.key).zip(controls::points(self.key)).unwrap_or_else(|| printed::printed(self));
        let has_polarity = !self.either_way && connection_points.iter().any(|t| t.polarity.is_some());
        let mut d = Definition {
            behaviour: Box::new(does::of(self, &connection_points)),
            bridges,
            graphics: graphics.into_iter().map(Into::into).collect(),
            texts: printed::texts(self.key, &connection_points),
            connection_points,
            device_type: self.device_type(),
            part_role: self.part_role(),
            defaults: ecad_model::SymbolDefaults {
                has_polarity,
                // What makes a copy of it a reference arrow too.
                family: self.key.is_continuation().then_some(SymbolFamily::References),
                ..Default::default()
            },
            ..Definition::new(name)
        };
        let content_hash =
            ecad_file::definition_hash(&d).map_err(|e| CmdError::refused(format!("The symbol {} could not be prepared ({e}).", self.name)))?;
        d.origin = Some(Origin { library: STARTER_LIBRARY, definition: self.id, library_seq: self.library_seq(), content_hash });
        Ok(d)
    }

    /// Its identity: its fixed ID in [`STARTER_LIBRARY`], what a project stores for it.
    pub fn symbol(&self) -> ecad_model::naming::prefix::SymbolId {
        ecad_model::naming::prefix::SymbolId { library: STARTER_LIBRARY, definition: self.id }
    }

    /// A placed copy's part in its device: the part its definition
    /// declares. The power pole sets (`power1` to `power4`) are a contactor's contacts.
    pub fn part_role(&self) -> PartRole {
        match self.kind {
            Kind::ConnectorHalf { .. } if crate::connectors::pins::is_pin_starter(self) => PartRole::Pin,
            Kind::Fixed { exclusive: false } if !self.poles.is_empty() => PartRole::Contact,
            k @ (Kind::ConnectorHalf { .. }
            | Kind::Fixed { .. }
            | Kind::Contact { .. }
            | Kind::TerminalBlock
            | Kind::Channel(_)
            | Kind::SlotTerminal
            | Kind::ChangeOver
            | Kind::Tagless
            | Kind::CableMark) => part_of_kind(k),
        }
    }

    /// What a device this starter begins is: the type its definition declares. Read only when a
    /// definition or a device is made (the seed, stored from then on); a device's kind is its
    /// `device_type`, never its symbol's. Crate-private, so no other crate can ask a symbol.
    pub(crate) fn device_type(&self) -> DeviceType {
        let t = crate::plc::types::starter_type(self.key);
        // A protective device's kind is its symbol's.
        if let DeviceType::Protection(_) = t {
            use ecad_model::objects::devices::ProtectionKind as P;
            let kind = if self.key.fuse_bank_ways().is_some() {
                P::FuseBank
            } else if matches!(self.key, K::Mcb1 | K::Mcb2 | K::Mcb3) {
                P::Mcb
            } else if self.key == K::Mpcb3 {
                P::MotorBreaker
            } else if self.key == K::Overload3 {
                P::Overload
            } else if self.key == K::Rcbo2 {
                P::Rcbo
            } else if matches!(self.key, K::Rcd2 | K::Rcd4) {
                P::Rcd
            } else if self.key == K::FuseTerminalBlock {
                P::FuseTerminalBlock
            } else {
                P::Fuse
            };
            // A fuse bank stores its ways, from its symbol, when it is placed.
            if let (P::FuseBank, Some(ways)) = (kind, self.key.fuse_bank_ways().and_then(|n| u8::try_from(n).ok())) {
                return DeviceType::Protection(ecad_model::objects::devices::Protection::FuseBank(ecad_model::objects::devices::FuseBank {
                    ways,
                    ..Default::default()
                }));
            }
            // An electronic circuit protector stores its channels in the same way.
            if let Some(channels) = self.key.protector_channels() {
                return DeviceType::Protection(ecad_model::objects::devices::Protection::ElectronicProtector(
                    ecad_model::objects::devices::ElectronicProtector { channels, ..Default::default() },
                ));
            }
            return DeviceType::Protection(kind.empty());
        }
        // What operates a switching device is its symbol's.
        if let DeviceType::Switching(_) = t {
            use ecad_model::objects::devices::OperatorKind as O;
            let kind = if matches!(self.key, K::Ssrin | K::Ssrout) {
                O::SolidState
            } else if matches!(self.key, K::Pbno | K::Pbnc | K::Sel | K::Swco | K::Isolator3 | K::Estop1 | K::Estop2 | K::Estop3 | K::Sel3) {
                O::Manual
            } else {
                O::Coil
            };
            return DeviceType::Switching(kind.empty());
        }
        // What a sensor senses and outputs is its symbol's.
        if let DeviceType::Sensor(_) = t {
            use ecad_model::objects::devices::{Output as O, Sensing as S, Sensor};
            let known = [
                (&[K::Prox3][..], S::Proximity, O::Pnp),
                (&[K::Floatno, K::Floatnc][..], S::Float, O::Contact),
                (&[K::Rollerno, K::Rollernc][..], S::Limit, O::Contact),
                (&[K::Interlockno, K::Interlocknc][..], S::Interlock, O::Contact),
                (&[K::Tc][..], S::Temperature, O::Thermocouple),
                (&[K::Rtd3][..], S::Temperature, O::Signal),
                (&[K::Pressureno, K::Pressurenc][..], S::Pressure, O::Contact),
                (&[K::Flowno, K::Flownc][..], S::Flow, O::Contact),
                (&[K::Photo3][..], S::Light, O::Pnp),
                (&[K::Pressuretx][..], S::Pressure, O::Signal),
                (&[K::Flowtx][..], S::Flow, O::Signal),
                (&[K::Leveltx][..], S::Level, O::Signal),
                (&[K::Gastx][..], S::Gas, O::Signal),
            ];
            if let Some((_, sensing, output)) = known.iter().find(|(keys, _, _)| keys.contains(&self.key)) {
                return DeviceType::Sensor(Box::new(Sensor::empty(sensing.clone(), *output)));
            }
            return t;
        }
        // What a motor runs on is its symbol's.
        if let DeviceType::Motor(_) = t {
            use ecad_model::objects::devices::{Motor, MotorKind};
            let kind = if self.key == K::Motor1 {
                MotorKind::SinglePhase
            } else if self.key == K::Motordc {
                MotorKind::Dc
            } else {
                MotorKind::ThreePhase
            };
            return DeviceType::Motor(Motor::empty(kind));
        }
        // An indicator's signal is a starter default, stored when it is created: a
        // lamp is steady. Its colour starts empty.
        if let DeviceType::Indicator(_) = t {
            use ecad_model::objects::devices::{Indicator, SignalType};
            return DeviceType::Indicator(Indicator::empty(SignalType::Steady));
        }
        // Whether it is a power supply or a transformer is its symbol's.
        if let DeviceType::PowerSupply(_) = t {
            use ecad_model::objects::devices::{PowerSupply, Psu, Transformer};
            return DeviceType::PowerSupply(if self.key == K::Trafo {
                PowerSupply::Transformer(Transformer::default())
            } else {
                PowerSupply::Psu(Psu::default())
            });
        }
        // A connector's family is its symbol's (a pin's: plain); a half or pin has mating halves, a
        // bulkhead is one piece.
        if let DeviceType::Connector(_) = t {
            let mut x = ecad_model::objects::devices::Connector::of_family(crate::connectors::family_of(self).unwrap_or_default());
            x.mating = matches!(self.kind, Kind::ConnectorHalf { .. });
            return DeviceType::Connector(Box::new(x));
        }
        t
    }

    /// The version of this starter's definition (`library_seq`): 2 for the 24 mating halves that
    /// were changed, 1 for every other.
    pub fn library_seq(&self) -> u64 {
        match self.kind {
            Kind::ConnectorHalf { side: Side::Socket | Side::Plug } if !matches!(self.key, K::Pins | K::Pinp) => 2,
            Kind::Contact { .. }
            | Kind::TerminalBlock
            | Kind::Channel(_)
            | Kind::SlotTerminal
            | Kind::ChangeOver
            | Kind::Fixed { .. }
            | Kind::Tagless
            | Kind::CableMark
            | Kind::ConnectorHalf { .. } => 1,
        }
    }

    /// The side of a connector half or pin starter.
    pub fn side(&self) -> Option<Side> {
        match self.kind {
            Kind::ConnectorHalf { side } => Some(side),
            Kind::Contact { .. }
            | Kind::TerminalBlock
            | Kind::Channel(_)
            | Kind::SlotTerminal
            | Kind::ChangeOver
            | Kind::Fixed { .. }
            | Kind::Tagless
            | Kind::CableMark => None,
        }
    }

    /// Its built-in tag prefix (IEC 81346), without `-`, as the defaults registry holds it
    /// (`symbol.<key>.prefix`, [`crate::defaults::symbols`]); empty for a tagless symbol. A
    /// project's own prefix is [`crate::devices::prefix_for`].
    pub fn prefix(&self) -> &'static str {
        crate::defaults::symbols::prefix_entry(self.key).map_or("", crate::defaults::symbols::builtin_prefix)
    }

    /// Whether it can join an existing device (every starter symbol can, within the joining rules).
    pub fn joinable(&self) -> bool {
        true
    }

    /// The labels of its terminals as the definition gives them.
    pub fn labels(&self) -> Vec<String> {
        connection_points(self.key).into_iter().map(|t| t.key.to_string()).collect()
    }

    /// Its box (width, height) in millimetres; a PLC channel cell is as wide as its cell (its share of its slot,
    /// whose frame draws the edge).
    pub fn size(&self) -> (f64, f64) {
        let Ok(d) = self.definition() else { return (0.0, 0.0) };
        let (lo, hi) = bounds(d);
        let own = cells::cell_shape(self.key).map(|(w, _)| w).or((self.key == K::Chterm).then_some(cells::TERMINAL_WIDTH));
        let w = own.unwrap_or((hi.x - lo.x).max(0.0));
        (w, (hi.y - lo.y).max(0.0))
    }
}
