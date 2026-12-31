//! The starter catalogue: the [`STARTERS`] table and its lookups.

use super::*;
use crate::plc::points::Wiring;
use ecad_model::Join;
use ecad_model::objects::devices::PoleKind;

const fn def_id(n: u128) -> DefinitionId {
    DefinitionId(0x0000_ecad_0018_5ea1_0000_0000_0001_0000 + n)
}

/// A catalogue entry in the group its kind has, with no quiet points; [`Starter::of`],
/// [`Starter::quiet_at`], [`Starter::with_poles`] and [`Starter::either_way`] set the rest. A contact draws one pole, normally
/// open when it makes; a change-over draws one change-over pole.
pub(super) const fn st(key: StarterKey, name: &'static str, aliases: &'static [&'static str], kind: Kind, id: DefinitionId) -> Starter {
    let poles: &'static [(PoleKind, bool)] = match kind {
        Kind::Contact { make: true } => &[(PoleKind::No, false)],
        Kind::Contact { make: false } => &[(PoleKind::Nc, false)],
        Kind::ChangeOver => &[(PoleKind::Co, false)],
        Kind::TerminalBlock
        | Kind::Channel(_)
        | Kind::SlotTerminal
        | Kind::Fixed { .. }
        | Kind::Tagless
        | Kind::ConnectorHalf { .. }
        | Kind::CableMark => &[],
    };
    let group = match kind {
        Kind::Contact { .. } | Kind::ChangeOver => SymbolFamily::Contacts,
        Kind::TerminalBlock => SymbolFamily::Terminals,
        Kind::Channel(_) | Kind::SlotTerminal => SymbolFamily::Plc,
        Kind::ConnectorHalf { .. } | Kind::CableMark => SymbolFamily::Connectors,
        Kind::Tagless => SymbolFamily::References,
        Kind::Fixed { .. } => SymbolFamily::Other,
    };
    Starter { key, name, aliases, kind, id, group, quiet: Quiet::None, poles, either_way: false }
}

/// One normally-open power pole.
const POWER1: &[(PoleKind, bool)] = &[(PoleKind::No, true)];
/// Two normally-open power poles.
const POWER2: &[(PoleKind, bool)] = &[(PoleKind::No, true); 2];
/// Three normally-open power poles: a contactor's main contacts.
const POWER3: &[(PoleKind, bool)] = &[(PoleKind::No, true); 3];
/// Four normally-open power poles.
const POWER4: &[(PoleKind, bool)] = &[(PoleKind::No, true); 4];
/// One normally-open power pole: a solid state relay's output.
const SSR_OUT: &[(PoleKind, bool)] = &[(PoleKind::No, true)];

impl Starter {
    pub(super) const fn with_poles(self, poles: &'static [(PoleKind, bool)]) -> Starter {
        Starter { poles, ..self }
    }

    pub(super) const fn of(self, group: SymbolFamily) -> Starter {
        Starter { group, ..self }
    }

    pub(super) const fn quiet_at(self, quiet: Quiet) -> Starter {
        Starter { quiet, ..self }
    }

    pub(super) const fn either_way(self) -> Starter {
        Starter { either_way: true, ..self }
    }
}

const HEAD: Kind = Kind::Fixed { exclusive: true };
const PART: Kind = Kind::Fixed { exclusive: false };

// Aliases, shared by several entries.
const FUSE_BANK: &[&str] = &["fuse bank", "fuse block", "distribution", "protection"];
const PROTECTOR: &[&str] =
    &["ecp", "electronic circuit protector", "electronic fuse", "electronic circuit breaker", "24 V distribution", "protection"];
const ISOLATOR: &[&str] = &[
    "isolator",
    "main isolator",
    "main switch",
    "switch-disconnector",
    "switch disconnector",
    "disconnector",
    "rotary isolator",
    "load break switch",
    "3-pole",
];
const MPCB: &[&str] = &[
    "mpcb",
    "motor circuit breaker",
    "motor breaker",
    "motor protection",
    "motor protective breaker",
    "motor starter",
    "breaker",
    "3-pole",
    "protection",
];
const OVERLOAD: &[&str] = &["overload", "overload relay", "thermal overload", "olr", "motor protection", "3-pole", "protection"];
const SOCKET: &[&str] = &["socket", "female", "connector"];
const PLUG: &[&str] = &["plug", "male", "connector"];
const DSUB_S: &[&str] = &["d-sub", "dsub", "sub-d", "socket", "fieldbus", "profibus", "connector"];
const DSUB_P: &[&str] = &["d-sub", "dsub", "sub-d", "plug", "fieldbus", "profibus", "connector"];
const M12_S: &[&str] = &["m12", "fieldbus", "profinet", "io-link", "socket", "connector"];
const M12_P: &[&str] = &["m12", "fieldbus", "profinet", "io-link", "plug", "connector"];
const USB: &[&str] = &["usb", "bulkhead", "connector"];
// Aliases.
const PINPAIR: &[&str] = &["pin pair", "mated pin", "plug and socket", "connector pin", "connector"];
const PIN_S: &[&str] = &["socket pin", "female pin", "connector pin", "connector"];
const PIN_P: &[&str] = &["plug pin", "male pin", "connector pin", "connector"];

/// A connector body: a head, every pin quiet (prefix `X`, `defaults::symbols`).
const fn conn(key: StarterKey, name: &'static str, aliases: &'static [&'static str], id: DefinitionId) -> Starter {
    st(key, name, aliases, HEAD, id).of(SymbolFamily::Connectors).quiet_at(Quiet::All)
}

/// A mating connector half or pin: every pin quiet.
const fn half(key: StarterKey, name: &'static str, aliases: &'static [&'static str], side: Side, id: DefinitionId) -> Starter {
    st(key, name, aliases, Kind::ConnectorHalf { side }, id).of(SymbolFamily::Connectors).quiet_at(Quiet::All)
}

const S: Side = Side::Socket;
const P: Side = Side::Plug;

/// Contacts and protection: definition IDs `0x100 + n`.
const fn cp(n: u128) -> DefinitionId {
    def_id(0x100 + n)
}

/// Sensors and actuators: `0x200 + n`.
const fn sa(n: u128) -> DefinitionId {
    def_id(0x200 + n)
}

/// Connectors: `0x300 + n`.
const fn cn(n: u128) -> DefinitionId {
    def_id(0x300 + n)
}

/// PLC slot bodies: `0x400 + n`.
const fn pc(n: u128) -> DefinitionId {
    def_id(0x400 + n)
}

/// A PLC slot body: a head (prefix `A`, `defaults::symbols`).
const fn slot(key: StarterKey, name: &'static str, aliases: &'static [&'static str], id: DefinitionId) -> Starter {
    st(key, name, aliases, HEAD, id).of(SymbolFamily::Plc)
}

/// The catalogue, in table order. A definition ID is never
/// reused or changed once it has been on `dev`.
pub const STARTERS: &[Starter] = &[
    st(K::Coil, "Contactor / relay coil", &["coil", "relay", "contactor"], HEAD, def_id(1)).of(SymbolFamily::Actuators).either_way(),
    st(K::No, "NO contact", &["make", "normally open", "contact"], Kind::Contact { make: true }, def_id(2)),
    st(K::Nc, "NC contact", &["break", "normally closed", "contact"], Kind::Contact { make: false }, def_id(3)),
    st(K::Power3, "Power contacts, 3-pole", &["main contacts", "contactor"], PART, def_id(4)).of(SymbolFamily::Contacts).with_poles(POWER3),
    st(K::Mcb1, "MCB 1-pole", &["breaker", "circuit breaker"], HEAD, def_id(5)).of(SymbolFamily::Protection),
    st(K::Mcb2, "MCB 2-pole", &["breaker", "circuit breaker"], HEAD, def_id(6)).of(SymbolFamily::Protection),
    st(K::Fuse, "Fuse", &["fuse"], HEAD, def_id(7)).of(SymbolFamily::Protection),
    st(K::Psu, "Power supply", &["psu", "ac/dc"], HEAD, def_id(8)).of(SymbolFamily::Supplies),
    st(K::Pbno, "Push button, NO", &["push", "button", "start"], Kind::Contact { make: true }, def_id(9)),
    st(K::Pbnc, "Push button, NC", &["push", "button", "stop"], Kind::Contact { make: false }, def_id(10)),
    st(K::Sel, "Selector switch, 2-position", &["selector", "switch"], Kind::Contact { make: true }, def_id(11)),
    st(K::Lamp, "Indicator lamp", &["lamp", "light", "pilot"], HEAD, def_id(12)).of(SymbolFamily::Signals).either_way(),
    st(K::Motor3, "Motor, 3-phase", &["motor"], HEAD, def_id(13)).of(SymbolFamily::Actuators),
    st(K::Motor1, "Motor, single-phase", &["motor"], HEAD, def_id(14)).of(SymbolFamily::Actuators),
    st(K::Motordc, "Motor, DC", &["motor", "dc motor"], HEAD, def_id(23)).of(SymbolFamily::Actuators),
    st(K::Trafo, "Transformer", &["control transformer"], HEAD, def_id(15)).of(SymbolFamily::Supplies),
    st(K::TerminalBlock, "Terminal", &["terminal", "clamp"], Kind::TerminalBlock, def_id(16)),
    // A protective-earth terminal; it joins a strip like `connection_point`.
    st(K::TerminalBlockPe, "PE terminal", &["pe terminal", "earth terminal"], Kind::TerminalBlock, def_id(21)),
    st(K::Di, "PLC digital input", &["plc", "input", "di"], Kind::Channel(Wiring::Di), def_id(17)),
    st(K::Do, "PLC digital output", &["plc", "output", "do"], Kind::Channel(Wiring::Dq), def_id(18)),
    st(K::Continuation, "Reference arrow", &["continuation", "arrow", "potential", "link"], Kind::Tagless, def_id(20)),
    st(K::ContinuationFilled, "Reference arrow, filled head", &["continuation", "arrow", "filled", "link"], Kind::Tagless, def_id(22)),
    st(K::ContinuationHexagon, "Reference arrow, hexagon", &["continuation", "arrow", "hexagon", "flag", "link"], Kind::Tagless, def_id(24)),
    // ---- Contacts and protection.
    st(K::Co, "Change-over contact", &["change-over", "changeover", "c/o", "spdt", "contact", "relay"], Kind::ChangeOver, cp(1))
        .of(SymbolFamily::Contacts),
    st(K::Swco, "Switch, change-over", &["change-over", "switch", "toggle"], Kind::ChangeOver, cp(2)).of(SymbolFamily::Contacts),
    st(K::Power1, "Power contact, 1-pole", &["main contacts", "contactor", "1-pole"], PART, cp(19)).with_poles(POWER1).of(SymbolFamily::Contacts),
    st(K::Power2, "Power contacts, 2-pole", &["main contacts", "contactor", "2-pole"], PART, cp(20)).with_poles(POWER2).of(SymbolFamily::Contacts),
    st(K::Power4, "Power contacts, 4-pole", &["main contacts", "contactor", "4-pole"], PART, cp(3)).with_poles(POWER4).of(SymbolFamily::Contacts),
    st(K::Rcbo2, "RCBO, 1P+N", &["rcbo", "residual current", "breaker", "protection"], HEAD, cp(4)).of(SymbolFamily::Protection),
    st(K::Rcd2, "RCD, 2-pole", &["rcd", "rccb", "residual current", "protection"], HEAD, cp(5)).of(SymbolFamily::Protection),
    st(K::Rcd4, "RCD, 4-pole", &["rcd", "rccb", "residual current", "protection"], HEAD, cp(6)).of(SymbolFamily::Protection),
    st(K::Ssrin, "SSR input", &["ssr", "solid state relay", "relay"], HEAD, cp(7)).of(SymbolFamily::Contacts),
    // One normally-open power pole: the output switches its load as a contactor's main contact does, so it has a
    // reference to the input as every contact has to its coil.
    st(K::Ssrout, "SSR output", &["ssr", "solid state relay", "contact"], PART, cp(8)).with_poles(SSR_OUT).of(SymbolFamily::Contacts),
    st(K::FuseTerminalBlock, "Fuse terminal", &["fuse", "terminal", "fuse holder", "protection"], HEAD, cp(9)).of(SymbolFamily::Protection),
    st(K::Fusebank4, "Fuse bank, 4-way", FUSE_BANK, HEAD, cp(10)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank6, "Fuse bank, 6-way", FUSE_BANK, HEAD, cp(11)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank8, "Fuse bank, 8-way", FUSE_BANK, HEAD, cp(12)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank10, "Fuse bank, 10-way", FUSE_BANK, HEAD, cp(13)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank12, "Fuse bank, 12-way", FUSE_BANK, HEAD, cp(14)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    // ---- Power circuit switchgear: the main isolator, breakers and the motor's protection.
    st(K::Isolator3, "Switch-disconnector, 3-pole", ISOLATOR, HEAD, cp(15)).of(SymbolFamily::Protection),
    st(K::Mcb3, "MCB 3-pole", &["mcb", "breaker", "circuit breaker", "3-pole", "protection"], HEAD, cp(16)).of(SymbolFamily::Protection),
    st(K::Mpcb3, "Motor circuit breaker, 3-pole", MPCB, HEAD, cp(17)).of(SymbolFamily::Protection),
    st(K::Overload3, "Overload relay, 3-pole", OVERLOAD, HEAD, cp(18)).of(SymbolFamily::Protection),
    // ---- Electronic circuit protectors: whole, or the feed with each channel where its load is.
    st(K::Ecp2, "Electronic circuit protector, 2 channels", PROTECTOR, HEAD, cp(21)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Ecp4, "Electronic circuit protector, 4 channels", PROTECTOR, HEAD, cp(22)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Ecp8, "Electronic circuit protector, 8 channels", PROTECTOR, HEAD, cp(23)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Ecpfeed, "Electronic circuit protector, feed", PROTECTOR, HEAD, cp(24)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Ecpchannel, "Electronic circuit protector, channel", PROTECTOR, PART, cp(25)).of(SymbolFamily::Protection).quiet_at(Quiet::All),
    st(K::Ecpreset, "Electronic circuit protector, reset input", PROTECTOR, PART, cp(26)).of(SymbolFamily::Protection).quiet_at(Quiet::All),
    // ---- Sensors and field devices.
    st(K::Prox3, "Proximity switch, 3-wire PNP", &["proximity", "prox", "inductive", "sensor"], HEAD, sa(1)).of(SymbolFamily::Sensors),
    st(K::Floatno, "Float switch, NO", &["float", "level", "sensor"], Kind::Contact { make: true }, sa(2)).of(SymbolFamily::Sensors),
    st(K::Floatnc, "Float switch, NC", &["float", "level", "sensor"], Kind::Contact { make: false }, sa(3)).of(SymbolFamily::Sensors),
    st(K::Rollerno, "Position switch with roller, NO", &["roller", "limit", "position", "sensor"], Kind::Contact { make: true }, sa(4))
        .of(SymbolFamily::Sensors),
    st(K::Rollernc, "Position switch with roller, NC", &["roller", "limit", "position", "sensor"], Kind::Contact { make: false }, sa(5))
        .of(SymbolFamily::Sensors),
    st(K::Interlocknc, "Interlock switch, NC", &["interlock", "guard", "safety", "door switch", "sensor"], Kind::Contact { make: false }, sa(6))
        .of(SymbolFamily::Sensors),
    st(K::Interlockno, "Interlock switch, NO", &["interlock", "guard", "safety", "sensor"], Kind::Contact { make: true }, sa(7))
        .of(SymbolFamily::Sensors),
    st(K::Valve, "Solenoid valve", &["valve", "solenoid", "actuator"], HEAD, sa(8)).of(SymbolFamily::Actuators).either_way(),
    st(K::Valve2, "Dual solenoid valve", &["valve", "solenoid", "dual", "actuator"], HEAD, sa(9)).of(SymbolFamily::Actuators).either_way(),
    st(K::Tc, "Thermocouple", &["thermocouple", "temperature", "sensor"], HEAD, sa(10)).of(SymbolFamily::Sensors),
    st(K::Pressureno, "Pressure switch, NO", &["pressure", "pressostat", "sensor"], Kind::Contact { make: true }, sa(12)).of(SymbolFamily::Sensors),
    st(K::Pressurenc, "Pressure switch, NC", &["pressure", "pressostat", "sensor"], Kind::Contact { make: false }, sa(13)).of(SymbolFamily::Sensors),
    st(K::Flowno, "Flow switch, NO", &["flow", "sensor"], Kind::Contact { make: true }, sa(14)).of(SymbolFamily::Sensors),
    st(K::Flownc, "Flow switch, NC", &["flow", "sensor"], Kind::Contact { make: false }, sa(15)).of(SymbolFamily::Sensors),
    st(K::Photo3, "Photoelectric sensor, 3-wire PNP", &["photoelectric", "light", "optical", "sensor"], HEAD, sa(16)).of(SymbolFamily::Sensors),
    st(K::Pressuretx, "Pressure transmitter, 2-wire", &["pressure", "transducer", "4-20 mA", "sensor"], HEAD, sa(17)).of(SymbolFamily::Sensors),
    st(K::Flowtx, "Flow transmitter, 2-wire", &["flow", "meter", "4-20 mA", "sensor"], HEAD, sa(18)).of(SymbolFamily::Sensors),
    st(K::Leveltx, "Level transmitter, 2-wire", &["level", "4-20 mA", "sensor"], HEAD, sa(19)).of(SymbolFamily::Sensors),
    st(K::Gastx, "Gas detector, 3-wire", &["gas", "leak", "hydrogen", "sensor"], HEAD, sa(20)).of(SymbolFamily::Sensors),
    st(K::Rtd3, "Resistance thermometer, 3-wire", &["rtd", "pt100", "temperature", "sensor"], HEAD, sa(21)).of(SymbolFamily::Sensors),
    st(K::Heater, "Heater", &["heater", "heating element", "heat"], HEAD, sa(11)).of(SymbolFamily::Actuators),
    // ---- Connector bodies; halves only, mating is M1 1.11.
    // The mating halves are connector halves, version 2.
    half(K::Socket2, "Socket, 2-pin", SOCKET, S, cn(1)),
    half(K::Socket3, "Socket, 3-pin", SOCKET, S, cn(2)),
    half(K::Socket4, "Socket, 4-pin", SOCKET, S, cn(3)),
    half(K::Socket6, "Socket, 6-pin", SOCKET, S, cn(4)),
    half(K::Socket8, "Socket, 8-pin", SOCKET, S, cn(5)),
    half(K::Socket12, "Socket, 12-pin", SOCKET, S, cn(6)),
    half(K::Plug2, "Plug, 2-pin", PLUG, P, cn(7)),
    half(K::Plug3, "Plug, 3-pin", PLUG, P, cn(8)),
    half(K::Plug4, "Plug, 4-pin", PLUG, P, cn(9)),
    half(K::Plug6, "Plug, 6-pin", PLUG, P, cn(10)),
    half(K::Plug8, "Plug, 8-pin", PLUG, P, cn(11)),
    half(K::Plug12, "Plug, 12-pin", PLUG, P, cn(12)),
    half(K::Dsub9s, "D-sub socket, 9-way", DSUB_S, S, cn(13)),
    half(K::Dsub15s, "D-sub socket, 15-way", DSUB_S, S, cn(14)),
    half(K::Dsub25s, "D-sub socket, 25-way", DSUB_S, S, cn(15)),
    half(K::Dsub9p, "D-sub plug, 9-way", DSUB_P, P, cn(16)),
    half(K::Dsub15p, "D-sub plug, 15-way", DSUB_P, P, cn(17)),
    half(K::Dsub25p, "D-sub plug, 25-way", DSUB_P, P, cn(18)),
    half(K::M12s4, "M12 socket, 4-pin", M12_S, S, cn(19)),
    half(K::M12s5, "M12 socket, 5-pin", M12_S, S, cn(20)),
    half(K::M12s8, "M12 socket, 8-pin", M12_S, S, cn(21)),
    half(K::M12p4, "M12 plug, 4-pin", M12_P, P, cn(22)),
    half(K::M12p5, "M12 plug, 5-pin", M12_P, P, cn(23)),
    half(K::M12p8, "M12 plug, 8-pin", M12_P, P, cn(24)),
    conn(K::Rj45, "RJ45 bulkhead", &["rj45", "ethernet", "profinet", "bulkhead", "connector"], cn(25)),
    conn(K::Usba, "USB-A bulkhead", USB, cn(26)),
    conn(K::Usbb, "USB-B bulkhead", USB, cn(27)),
    // ---- Connector pins, drawn one by one across wires.
    half(K::Pinpair, "Connector pin pair", PINPAIR, Side::Both, cn(28)),
    half(K::Pins, "Connector socket pin", PIN_S, S, cn(29)),
    half(K::Pinp, "Connector plug pin", PIN_P, P, cn(30)),
    // ---- Cable marks, drawn on a cable's cores with `cablemark` (never a device).
    st(K::Twist, "Twisted pair", &["twisted pair", "twist", "pair", "cable"], Kind::CableMark, cn(31)).of(SymbolFamily::Connectors),
    st(K::Screen, "Cable screen", &["screen", "shield", "screened", "shielded", "cable"], Kind::CableMark, cn(32)).of(SymbolFamily::Connectors),
    // ---- PLC slot bodies; channels join as `di`/`do`.
    slot(K::Plccpu, "PLC CPU", &["plc", "cpu", "controller", "card"], pc(1)),
    slot(K::Plcps, "PLC power supply", &["plc", "power", "card"], pc(2)),
    slot(K::Plcdi, "PLC digital input slot", &["plc", "di", "input", "card"], pc(3)).quiet_at(Quiet::All),
    slot(K::Plcdq, "PLC digital output slot", &["plc", "dq", "do", "output", "card"], pc(4)).quiet_at(Quiet::All),
    slot(K::Plcai, "PLC analogue input slot", &["plc", "ai", "analogue", "card"], pc(5)).quiet_at(Quiet::All),
    slot(K::Plcao, "PLC analogue output slot", &["plc", "ao", "analogue", "card"], pc(6)).quiet_at(Quiet::All),
    slot(K::Plcrtd, "PLC RTD slot", &["plc", "rtd", "temperature", "card"], pc(7)).quiet_at(Quiet::All),
    slot(K::Plciol, "PLC IO-Link master", &["plc", "io-link", "iol", "card"], pc(8)).quiet_at(Quiet::All),
    // ---- Multi-level terminal blocks. Geometry, points and bridges come from
    // `terminal_block_types`; `terminal_block_fuse` shares `fuse_terminal_block`'s drawing.
    lvl(K::TerminalBlock2L1, "Two-level terminal, level 1", TWO, mt(1)),
    lvl(K::TerminalBlock2L2, "Two-level terminal, level 2", TWO, mt(2)),
    lvl(K::TerminalBlock2, "Two-level terminal", TWO, mt(3)),
    lvl(K::TerminalBlock2BridgedL1, "Two-level terminal, bridged, level 1", TWO, mt(4)),
    lvl(K::TerminalBlock2BridgedL2, "Two-level terminal, bridged, level 2", TWO, mt(5)),
    lvl(K::TerminalBlock2Bridged, "Two-level terminal, bridged", TWO, mt(6)),
    lvl(K::TerminalBlock3L1, "Three-level terminal, level 1", THREE, mt(7)),
    lvl(K::TerminalBlock3L2, "Three-level terminal, level 2", THREE, mt(8)),
    lvl(K::TerminalBlock3L3, "Three-level terminal, level 3", THREE, mt(9)),
    lvl(K::TerminalBlock3, "Three-level terminal", THREE, mt(10)),
    lvl(K::TerminalBlock3BridgedL1, "Three-level terminal, bridged, level 1", THREE, mt(28)),
    lvl(K::TerminalBlock3BridgedL2, "Three-level terminal, bridged, level 2", THREE, mt(29)),
    lvl(K::TerminalBlock3BridgedL3, "Three-level terminal, bridged, level 3", THREE, mt(30)),
    lvl(K::TerminalBlock3Bridged, "Three-level terminal, bridged", THREE, mt(31)),
    lvl(K::TerminalBlockLnpeL1, "L/N/PE terminal, level L", LNPE, mt(11)),
    lvl(K::TerminalBlockLnpeL2, "L/N/PE terminal, level N", LNPE, mt(12)),
    lvl(K::TerminalBlockLnpeL3, "L/N/PE terminal, level PE", LNPE, mt(13)),
    lvl(K::TerminalBlockLnpe, "L/N/PE terminal", LNPE, mt(14)),
    lvl(K::TerminalBlockSensorL1, "Sensor terminal, level S", SENSOR, mt(15)),
    lvl(K::TerminalBlockSensorL2, "Sensor terminal, level +", SENSOR, mt(16)),
    lvl(K::TerminalBlockSensorL3, "Sensor terminal, level -", SENSOR, mt(17)),
    lvl(K::TerminalBlockSensor, "Sensor terminal", SENSOR, mt(18)),
    lvl(K::TerminalBlockSensor2L1, "Sensor terminal, two decks, level 1S", SENSOR2, mt(21)),
    lvl(K::TerminalBlockSensor2L2, "Sensor terminal, two decks, level 1+", SENSOR2, mt(22)),
    lvl(K::TerminalBlockSensor2L3, "Sensor terminal, two decks, level 1-", SENSOR2, mt(23)),
    lvl(K::TerminalBlockSensor2L4, "Sensor terminal, two decks, level 2S", SENSOR2, mt(24)),
    lvl(K::TerminalBlockSensor2L5, "Sensor terminal, two decks, level 2+", SENSOR2, mt(25)),
    lvl(K::TerminalBlockSensor2L6, "Sensor terminal, two decks, level 2-", SENSOR2, mt(26)),
    lvl(K::TerminalBlockSensor2, "Sensor terminal, two decks", SENSOR2, mt(27)),
    lvl(K::TerminalBlockDisconnect, "Disconnect terminal", &["disconnect", "knife", "isolating", "terminal"], mt(19)),
    lvl(K::TerminalBlockFuse, "Fuse terminal (strip position)", &["fuse terminal", "fuse", "terminal"], mt(20)),
    // ---- A head module (a node of its own), a power module and a
    // communication module, as slot bodies.
    slot(K::Plcim, "PLC bus coupler", &["plc", "im", "interface", "head", "remote", "station", "card"], pc(9)),
    slot(K::Plcpm, "PLC power feed slot", &["plc", "pm", "power", "card"], pc(10)),
    slot(K::Plccm, "PLC communication slot", &["plc", "cm", "communication", "fieldbus", "card"], pc(11)).quiet_at(Quiet::All),
    // ---- One channel cell per slot type with channels; cells side
    // by side read as the slot. Every point is quiet (a spare channel is normal).
    cell(K::Chdi, "PLC digital input channel", &["plc", "di", "input", "channel"], Wiring::Di, pc(12)),
    cell(K::Chdq, "PLC digital output channel", &["plc", "dq", "do", "output", "channel"], Wiring::Dq, pc(13)),
    cell(K::Chai, "PLC analogue input channel", &["plc", "ai", "analogue", "channel"], Wiring::Ai, pc(14)),
    cell(K::Chao, "PLC analogue output channel", &["plc", "ao", "analogue", "channel"], Wiring::Ao, pc(15)),
    cell(K::Chrtd, "PLC RTD channel", &["plc", "rtd", "temperature", "channel"], Wiring::Rtd, pc(16)),
    cell(K::Chtc, "PLC thermocouple channel", &["plc", "thermocouple", "temperature", "channel"], Wiring::Thermocouple, pc(18)),
    cell(K::Chiol, "PLC IO-Link port", &["plc", "io-link", "iol", "port", "channel"], Wiring::Iol, pc(17)),
    // ---- A supply, a common or a shield of a slot, beside its channels.
    st(K::Chterm, "PLC slot terminal", &["plc", "slot", "terminal", "common", "supply", "shield"], Kind::SlotTerminal, pc(19))
        .of(SymbolFamily::Plc)
        .quiet_at(Quiet::All),
];

const TWO: &[&str] = &["two-level", "double-deck", "stacked", "terminal"];
const THREE: &[&str] = &["three-level", "stacked", "terminal"];
const LNPE: &[&str] = &["installation terminal", "l/n/pe", "stacked", "terminal"];
const SENSOR: &[&str] = &["sensor terminal", "three-level", "stacked", "terminal"];
const SENSOR2: &[&str] = &["sensor terminal", "two-deck", "double-deck", "six-level", "stacked", "terminal"];

/// Multi-level terminal starters: `0x500 + n`.
const fn mt(n: u128) -> DefinitionId {
    def_id(0x500 + n)
}

/// A multi-level terminal starter: joins a strip as a level.
const fn lvl(key: StarterKey, name: &'static str, aliases: &'static [&'static str], id: DefinitionId) -> Starter {
    st(key, name, aliases, Kind::TerminalBlock, id)
}

/// The starter symbol with key `key`.
///
/// # Semantics
/// [`STARTERS`] holds one row per [`StarterKey`] in variant order, checked when the crate
/// compiles ([`KEYED_IN_ORDER`]), so the row is the one at the key's index.
pub fn starter(key: StarterKey) -> &'static Starter {
    &STARTERS[key as usize]
}

/// Compile-time check that row `i` of [`STARTERS`] is keyed by variant `i`, and that there is a row
/// for every variant.
const KEYED_IN_ORDER: () = {
    assert!(STARTERS.len() == <StarterKey as strum::VariantArray>::VARIANTS.len(), "one STARTERS row per StarterKey");
    let mut i = 0;
    while i < STARTERS.len() {
        assert!(STARTERS[i].key as usize == i, "STARTERS rows follow StarterKey's order");
        i += 1;
    }
};
const _: () = KEYED_IN_ORDER;

/// The starter symbol a key word names (case-insensitive, trimmed): for a word someone typed or a
/// file holds. Code that knows which starter it means uses [`starter`] with its [`StarterKey`].
pub fn by_key(key: &str) -> Option<&'static Starter> {
    <StarterKey as ecad_model::Word>::parse(key).map(starter)
}

/// The starter symbol an identity names: one of [`STARTER_LIBRARY`]'s fixed IDs.
pub fn by_symbol(id: ecad_model::naming::prefix::SymbolId) -> Option<&'static Starter> {
    if id.library != STARTER_LIBRARY {
        return None;
    }
    STARTERS.iter().find(|s| s.id == id.definition)
}

/// The symbol a name names: a starter's word, else the key of a project symbol the project holds.
/// Input stays by name; what is stored is the identity.
pub fn symbol_named(doc: &Document, name: &str) -> Option<ecad_model::naming::prefix::SymbolId> {
    match by_key(name) {
        Some(s) => Some(s.symbol()),
        None => super::project::project_by_key(doc, name).map(|v| v.symbol()),
    }
}

/// The starter symbol an embedded definition was made from, by its origin.
pub fn of_definition(d: &Definition) -> Option<&'static Starter> {
    let o = d.origin.as_ref()?;
    if o.library != STARTER_LIBRARY {
        return None;
    }
    STARTERS.iter().find(|s| s.id == o.definition)
}

/// The part of definition `d`'s graphics its symbol draws on a page: all of it, but of a PLC channel cell or a slot's
/// terminal its edge alone, the first of them: its slot draws the rest ([`crate::plc::draw`]).
pub fn on_page(d: &Definition) -> &[ecad_model::Graphic] {
    let is_cell = of_definition(d).is_some_and(|s| s.kind == Kind::SlotTerminal || super::cells::cell_shape(s.key).is_some());
    d.graphics.get(..1).filter(|_| is_cell).unwrap_or(&d.graphics)
}

/// The project's embedded copy of `s` as this catalogue builds it, found by origin: library,
/// definition **and content hash**, so a project holding an older version of a
/// starter embeds the current one beside it for new placements.
pub fn embedded(doc: &Document, s: &Starter) -> Option<DefinitionId> {
    let hash = s.definition().ok()?.origin.as_ref()?.content_hash;
    doc.definitions()
        .iter()
        .find(|(_, d)| d.origin.as_ref().is_some_and(|o| o.library == STARTER_LIBRARY && o.definition == s.id && o.content_hash == hash))
        .map(|(id, _)| *id)
}

/// The kind of a stored definition: its starter's, except that a connector half embedded before
/// Is the exclusive head it was then.
/// A project symbol: an edited starter keeps its starter's kind; any
/// other is a device of its own (`join: device`) or part of a named device (`join: part`), with
/// fixed labels.
pub fn kind_of_definition(d: &Definition) -> Option<Kind> {
    if is_project_symbol(d) {
        if let Some(k) = d.derived_from.as_ref().and_then(|o| starter_of_origin(o)).map(|s| s.kind) {
            return Some(k);
        }
        return Some(Kind::Fixed { exclusive: join_of(d) != Join::Part });
    }
    if crate::cables::cable_marks::is_wide_screen(d) {
        return Some(Kind::CableMark);
    }
    let s = of_definition(d)?;
    Some(match s.kind {
        Kind::ConnectorHalf { .. } if !is_mating(d) => HEAD,
        k @ (Kind::Contact { .. }
        | Kind::TerminalBlock
        | Kind::Channel(_)
        | Kind::SlotTerminal
        | Kind::ChangeOver
        | Kind::Fixed { .. }
        | Kind::Tagless
        | Kind::CableMark
        | Kind::ConnectorHalf { .. }) => k,
    })
}

pub(crate) fn is_fuse_bank(s: &Starter) -> bool {
    s.key.fuse_bank_ways().is_some()
}
