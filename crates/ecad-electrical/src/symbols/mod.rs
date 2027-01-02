//! The starter symbols: the ISO library in the program (`ecad-iso`), embedded into a project the first time
//! they are used, and the rules for symbols.
//!
//! # Semantics
//! - Each starter symbol is a [`Definition`] with an [`Origin`]: one fixed library ID for "ECAD
//!   starter symbols", a fixed definition ID per symbol, `library_seq` 1 and the content hash.
//!   A project's embedded copy is found by that origin, never by name.
//! - What a symbol *is* (its kind, default tag prefix, aliases and default description) stands in its file and is found by
//!   origin in the catalogue; the stored `Definition` holds none of it.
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
pub mod builder;
pub mod builtin;
pub mod catalogue;
pub(crate) mod cells;
pub mod commands;
pub mod delayed;
pub mod drawn;
pub mod draws;
pub mod graphics;
pub mod groups;
pub mod lock;
pub mod locked;
pub mod offers;
pub mod out_of_date;
pub mod panel_side;
pub mod poles;
pub mod project;
pub mod proposals;
pub mod reps;
pub mod rules;
pub(crate) mod smart;
pub mod starter_update;
pub mod table_rows;
pub mod taken;
use self::{catalogue::*, cells::*, graphics::*, project::*, rules::*};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::CmdError;
use ecad_model::{
    Definition, DefinitionId, DeviceGroup, DeviceType, Document, LibraryId, ObjectRef, Op, Origin, PartRole, PointKey, Primitive, Pt, Subject,
    SymbolFamily, Word,
};

/// The library ID of the starter symbols.
pub const STARTER_LIBRARY: LibraryId = ecad_library::ISO;

/// The terminal grid of the starter symbols, in millimetres (`ecad.symbol-grid`).
pub const SYMBOL_GRID_MM: f64 = 5.0;
/// A step of that grid in a project in inches, in inches.
pub const SYMBOL_GRID_INCH: f64 = 0.2;

/// How large a symbol is drawn in the project's own unit for each millimetre of its file, so that a step of its grid is 5 mm, or
/// 0.2 in in a project in inches: the whole symbol is 1.6 % larger there.
pub fn drawn_scale(doc: &Document) -> f64 {
    match doc.settings().length_unit {
        ecad_model::LengthUnit::Millimetre => 1.0,
        ecad_model::LengthUnit::Inch => SYMBOL_GRID_INCH / SYMBOL_GRID_MM,
    }
}

/// A step of the grid symbols stand on, in the project's own unit.
pub fn symbol_step(doc: &Document) -> f64 {
    SYMBOL_GRID_MM * drawn_scale(doc)
}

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
        CoilOnDelay,
        CoilOffDelay,
        NoOnDelay,
        NcOnDelay,
        NoOffDelay,
        NcOffDelay,
        CoOnDelay,
        CoOffDelay,
        CoilPulse,
        CoilLatching,
        CoilAc,
        Estop,
        Latchno,
        Latchnc,
        Latchnonc,
        Selnc,
        Selnonc,
        Keyno,
        Keynonc,
        Sel3back,
        Sel3back2,
        Power,
        Otripnc,
        Otripno,
        Mcb1n,
        Mccb,
        Isolator,
        Isolatorfuse,
        Rcd,
        Ups,
        Battery,
        Dcdc,
        Trafoct,
        Trafo3,
        Trafotap,
        Filter1,
        Filter3,
        Outlet,
        Motor6,
        Fan1,
        Fan3,
        Horn,
        Buzzer,
        Beacon,
        Prox2,
        Photo4,
        Lightemitter,
        Lightreceiver,
        Rtd2,
        Rtd4,
        Temptx,
        Tempno,
        Tempnc,
        Resistor,
        Diode,
        Varistor,
        Ptc,
        Rj45one,
        Usbaone,
        Usbbone,
        Screenstart,
        Screenmiddle,
        Screenend,
        Screenearth,
        Earthbar,
        Netswitch,
        Slsupply,
        Slbusbar,
        Sltrafo,
        Slgenerator,
        Slchangeover,
        Slsurge,
        Slisolator,
        Slisolatorfuse,
        Slfuse,
        Slmcb,
        Slmccb,
        Slrcd,
        Slrcbo,
        Slmpcb,
        Slcontactor,
        Sloverload,
        Slstarter,
        Slreversing,
        Slstardelta,
        Slsoftstarter,
        Sldrive,
        Slmotor,
        Slheater,
        Sloutlet,
        Slpsu,
        Slups,
        Slload,
        Slct,
        Slmeter,
        Sldevice,
        CoilSet,
        CoilReset,
        Capacitor,
        Capacitorpol,
        Potentiometer,
        Inductor,
        Bridge,
        Rc,
        Surge,
        Led,
        Ammeter,
        Voltmeter,
        Hourmeter,
        Ct,
        Earthfe,
        Frame,
        Usbcone,
        Usbc,
    }
}

use StarterKey as K;

impl StarterKey {
    /// Whether it is a continuation arrow (any head).
    pub const fn is_continuation(self) -> bool {
        matches!(self, K::Continuation | K::ContinuationFilled | K::ContinuationHexagon)
    }

    /// Whether it is the coil of a relay, a contactor or a timer, latching or not.
    pub const fn is_coil(self) -> bool {
        matches!(self, K::Coil | K::CoilOnDelay | K::CoilOffDelay | K::CoilPulse | K::CoilLatching | K::CoilAc | K::CoilSet | K::CoilReset)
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
            | K::CoilOnDelay
            | K::CoilOffDelay
            | K::NoOnDelay
            | K::NcOnDelay
            | K::NoOffDelay
            | K::NcOffDelay
            | K::CoOnDelay
            | K::CoOffDelay
            | K::CoilPulse
            | K::CoilLatching
            | K::CoilAc
            | K::CoilSet
            | K::CoilReset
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
            K::Estop
            | K::Latchno
            | K::Latchnc
            | K::Latchnonc
            | K::Selnc
            | K::Selnonc
            | K::Keyno
            | K::Keynonc
            | K::Sel3back
            | K::Sel3back2
            | K::Power
            | K::Isolator
            | K::Isolatorfuse => DeviceGroup::Switching,
            K::Mcb1n | K::Mccb | K::Rcd | K::Otripnc | K::Otripno => DeviceGroup::Protection,
            K::Ups | K::Dcdc | K::Trafoct | K::Trafo3 | K::Trafotap => DeviceGroup::PowerSupply,
            K::Motor6 | K::Fan1 | K::Fan3 => DeviceGroup::Motor,
            K::Horn | K::Buzzer | K::Beacon | K::Led => DeviceGroup::Indicator,
            K::Prox2 | K::Photo4 | K::Lightreceiver | K::Rtd2 | K::Rtd4 | K::Temptx | K::Tempno | K::Tempnc | K::Ptc => DeviceGroup::Sensor,
            K::Rj45one | K::Usbaone | K::Usbbone | K::Usbcone | K::Usbc => DeviceGroup::Connector,
            K::Battery
            | K::Filter1
            | K::Filter3
            | K::Outlet
            | K::Lightemitter
            | K::Resistor
            | K::Diode
            | K::Varistor
            | K::Screenstart
            | K::Screenmiddle
            | K::Screenend
            | K::Screenearth
            | K::Earthbar
            | K::Netswitch
            | K::Slsupply
            | K::Slbusbar
            | K::Sltrafo
            | K::Slgenerator
            | K::Slchangeover
            | K::Slsurge
            | K::Slisolator
            | K::Slisolatorfuse
            | K::Slfuse
            | K::Slmcb
            | K::Slmccb
            | K::Slrcd
            | K::Slrcbo
            | K::Slmpcb
            | K::Slcontactor
            | K::Sloverload
            | K::Slstarter
            | K::Slreversing
            | K::Slstardelta
            | K::Slsoftstarter
            | K::Sldrive
            | K::Slmotor
            | K::Slheater
            | K::Sloutlet
            | K::Slpsu
            | K::Slups
            | K::Slload
            | K::Slct
            | K::Slmeter
            | K::Capacitor
            | K::Capacitorpol
            | K::Potentiometer
            | K::Inductor
            | K::Bridge
            | K::Rc
            | K::Surge
            | K::Ammeter
            | K::Voltmeter
            | K::Hourmeter
            | K::Ct
            | K::Earthfe
            | K::Frame
            | K::Sldevice => DeviceGroup::General,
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
            | K::CoilOnDelay
            | K::CoilOffDelay
            | K::NoOnDelay
            | K::NcOnDelay
            | K::NoOffDelay
            | K::NcOffDelay
            | K::CoOnDelay
            | K::CoOffDelay
            | K::CoilPulse
            | K::CoilLatching
            | K::CoilAc
            | K::CoilSet
            | K::CoilReset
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
            | K::Chterm
            | K::Estop
            | K::Latchno
            | K::Latchnc
            | K::Latchnonc
            | K::Selnc
            | K::Selnonc
            | K::Keyno
            | K::Keynonc
            | K::Sel3back
            | K::Sel3back2
            | K::Power
            | K::Otripnc
            | K::Otripno
            | K::Mcb1n
            | K::Mccb
            | K::Isolator
            | K::Isolatorfuse
            | K::Rcd
            | K::Ups
            | K::Battery
            | K::Dcdc
            | K::Trafoct
            | K::Trafo3
            | K::Trafotap
            | K::Filter1
            | K::Filter3
            | K::Outlet
            | K::Motor6
            | K::Fan1
            | K::Fan3
            | K::Horn
            | K::Buzzer
            | K::Beacon
            | K::Prox2
            | K::Photo4
            | K::Lightemitter
            | K::Lightreceiver
            | K::Rtd2
            | K::Rtd4
            | K::Temptx
            | K::Tempno
            | K::Tempnc
            | K::Resistor
            | K::Diode
            | K::Varistor
            | K::Ptc
            | K::Rj45one
            | K::Usbaone
            | K::Usbbone
            | K::Screenstart
            | K::Screenmiddle
            | K::Screenend
            | K::Screenearth
            | K::Earthbar
            | K::Netswitch
            | K::Slsupply
            | K::Slbusbar
            | K::Sltrafo
            | K::Slgenerator
            | K::Slchangeover
            | K::Slsurge
            | K::Slisolator
            | K::Slisolatorfuse
            | K::Slfuse
            | K::Slmcb
            | K::Slmccb
            | K::Slrcd
            | K::Slrcbo
            | K::Slmpcb
            | K::Slcontactor
            | K::Sloverload
            | K::Slstarter
            | K::Slreversing
            | K::Slstardelta
            | K::Slsoftstarter
            | K::Sldrive
            | K::Slmotor
            | K::Slheater
            | K::Sloutlet
            | K::Slpsu
            | K::Slups
            | K::Slload
            | K::Slct
            | K::Slmeter
            | K::Capacitor
            | K::Capacitorpol
            | K::Potentiometer
            | K::Inductor
            | K::Bridge
            | K::Rc
            | K::Surge
            | K::Led
            | K::Ammeter
            | K::Voltmeter
            | K::Hourmeter
            | K::Ct
            | K::Earthfe
            | K::Frame
            | K::Usbcone
            | K::Usbc
            | K::Sldevice => None,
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

/// The second of a device that has two, a drive's.
const PE2_POINT: &str = "PE2";

/// Whether a point with this key is protective earth where its symbol says nothing of it.
pub fn is_earth_key(key: &ecad_model::PointKey) -> bool {
    matches!(key.as_def(), Some(PE_POINT | PE2_POINT))
}

/// What a symbol says of a point with this key that `is` protective earth, or is not: nothing where the key says it.
pub fn said_earth(key: &ecad_model::PointKey, is: bool) -> Option<bool> {
    (is != is_earth_key(key)).then_some(is)
}

/// Whether a connection point made from terminal `key` of definition `def` is a protective earth
/// point: what the symbol says of it ([`ConnectionPointDef::earth`](ecad_model::ConnectionPointDef)). Where it says nothing, a terminal
/// keyed `PE` or `PE2` is, and every point of the built-in PE terminal block and earth bars, or of a project's symbol made from one of them. Read from the symbol once, when the point is made; afterwards the point's own `protective_earth` is the data.
pub fn seeds_pe(def: &ecad_model::Definition, key: &ecad_model::PointKey) -> bool {
    if let Some(said) = def.connection_points.iter().find(|p| p.key == *key).and_then(|p| p.earth) {
        return said;
    }
    let is_earth = |s: &Starter| matches!(s.key, K::TerminalBlockPe | K::Earthbar | K::Earthbar5 | K::Earthbar10 | K::Earthbar20);
    is_earth_key(key) || catalogue::drawn_from(def).is_some_and(is_earth)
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
    pub aliases: &'static [String],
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
    /// The version of its definition.
    version: u64,
    /// Whether another symbol draws the same when it is told its number.
    is_size: bool,
}

/// Which connection points of a symbol are quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    /// None: every point is checked.
    None,
    /// Every point.
    All,
    /// Every point except these keys.
    AllBut(&'static [String]),
}

impl Starter {
    /// ISO's drawing of it, with its origin, read and hashed once per run, when it is first asked for (the Place preview asks for it
    /// every frame). What a project draws for the key is [`drawn::drawn`], which alone asks for this where a project is at hand.
    ///
    /// # Errors
    /// It does not read from the library, or its content hash could not be computed (never for the built-in symbols: a test reads each; a
    /// definition is never stored with a made-up origin hash).
    pub fn iso_definition(&self) -> Result<&'static Definition, CmdError> {
        static READ: [OnceLock<Result<Definition, CmdError>>; StarterKey::ALL.len()] = [const { OnceLock::new() }; StarterKey::ALL.len()];
        let Some(read) = READ.get(self.key as usize) else { return Err(CmdError::refused(format!("{} is not a starter symbol", self.key))) };
        read.get_or_init(|| self.read()).as_ref().map_err(Clone::clone)
    }

    fn read(&self) -> Result<Definition, CmdError> {
        let failed = |e: String| CmdError::refused(format!("The symbol {} could not be prepared ({e}).", self.name));
        let read = ecad_iso::symbol(self.key.word()).map_err(|e| failed(e.to_string()))?;
        let mut d = read.ok_or_else(|| failed("the library has none".into()))?.definition;
        let content_hash = ecad_file::definition_hash(&d).map_err(|e| failed(e.to_string()))?;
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
        self.iso_definition().map(|d| d.part_role).unwrap_or_default()
    }

    /// What a device this starter begins is: the type its definition declares. Read only when a
    /// definition or a device is made (the seed, stored from then on); a device's kind is its
    /// `device_type`, never its symbol's. Crate-private, so no other crate can ask a symbol.
    pub(crate) fn device_type(&self) -> DeviceType {
        self.iso_definition().map(|d| d.device_type.clone()).unwrap_or_default()
    }

    /// The version of this starter's definition (`library_seq`), as the library says.
    pub fn library_seq(&self) -> u64 {
        self.version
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
        match crate::defaults::symbols::prefix_entry(self.key).map(|e| e.builtin()) {
            Some(ecad_model::registry::Value::Text(t)) => t,
            _ => "",
        }
    }

    /// How many connection points it has by what it is: a half of four pins has four, whoever draws it.
    pub fn points(&self) -> usize {
        self.iso_definition().map_or(0, |d| d.connection_points.len())
    }

    /// The roles of the points of a PLC channel's symbol, in order, by what it is; none for any other symbol.
    pub fn channel_roles(&self) -> Vec<ecad_model::ChannelRole> {
        let of = |d: &Definition| d.connection_points.iter().filter_map(|point| point.key.role()).collect();
        self.iso_definition().ok().filter(|_| matches!(self.kind, Kind::Channel(_))).map(of).unwrap_or_default()
    }

    /// Whether it can be put on a page: one for a single-line drawing can only be looked at.
    pub fn goes_on_a_page(&self) -> bool {
        self.iso_definition().is_ok_and(|d| d.drawn_for.is_schematic())
    }

    /// Whether it is a ready size of a symbol that draws itself: in no list and no search, and placed by its key.
    pub fn is_size(&self) -> bool {
        self.is_size
    }

    /// Whether a person who picks a symbol for a page is shown it.
    pub fn is_offered(&self) -> bool {
        !self.is_size && self.goes_on_a_page()
    }

    /// Whether it can join an existing device (every starter symbol can, within the joining rules).
    pub fn joinable(&self) -> bool {
        true
    }

    /// The labels of the terminals of ISO's drawing of it ([`labels_of_definition`]).
    pub fn iso_labels(&self) -> Vec<String> {
        self.iso_definition().map(labels_of_definition).unwrap_or_default()
    }

    /// The box (width, height) of ISO's drawing of it, in millimetres ([`drawn::Drawn::size`]).
    pub fn iso_size(&self) -> (f64, f64) {
        self.iso_definition().map_or((0.0, 0.0), |d| drawn::Drawn::Iso(d).size(self))
    }
}

/// The labels of the terminals of `d`. The four sides of a terminal's circle are one terminal, named once. In a symbol
/// that draws itself a key says the place of a terminal (`11-2`), and what is printed there is its label (`21`).
pub(crate) fn labels_of_definition(d: &Definition) -> Vec<String> {
    let draws_itself = d.smart.is_some();
    let mut out: Vec<String> = Vec::new();
    for point in &d.connection_points {
        match (&point.key, &point.label) {
            (PointKey::Edge(_), Some(label)) => {
                if !out.iter().any(|l| l == label.as_str()) {
                    out.push(label.to_string());
                }
            }
            (PointKey::Def(_), Some(label)) if draws_itself => out.push(label.to_string()),
            (key, _) => out.push(key.to_string()),
        }
    }
    out
}
