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
const FUSE_BANK: &[&str] = &["fuse bank", "fuse block", "distribution", "protection", "fuse distribution", "24 V distribution", "fuse board"];
const PROTECTOR: &[&str] = &[
    "ecp",
    "electronic circuit protector",
    "electronic fuse",
    "electronic circuit breaker",
    "24 V distribution",
    "protection",
    "ecb",
    "24 V protection",
];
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
    "manual motor starter",
];
const OVERLOAD: &[&str] = &["overload", "overload relay", "thermal overload", "olr", "motor protection", "3-pole", "protection"];
const SOCKET: &[&str] = &["socket", "female", "connector", "female connector", "receptacle", "inline socket", "connector half"];
const PLUG: &[&str] = &["plug", "male", "connector", "male connector", "inline plug", "connector half"];
const M12_S: &[&str] = &["m12", "fieldbus", "profinet", "io-link", "socket", "connector", "sensor connector", "sensor lead"];
const M12_P: &[&str] = &["m12", "fieldbus", "profinet", "io-link", "plug", "connector", "sensor connector"];
const USB: &[&str] = &["usb", "bulkhead", "connector", "usb port", "usb bulkhead", "panel usb"];
// Aliases.
const PINPAIR: &[&str] = &["pin pair", "mated pin", "plug and socket", "connector pin", "connector", "mated pins", "plug and socket pin"];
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
    st(
        K::No,
        "NO contact",
        &["make", "normally open", "contact", "n/o", "make contact", "form a", "auxiliary contact", "aux contact", "relay contact"],
        Kind::Contact { make: true },
        def_id(2),
    ),
    st(
        K::Nc,
        "NC contact",
        &["break", "normally closed", "contact", "n/c", "break contact", "form b", "auxiliary contact", "aux contact", "relay contact"],
        Kind::Contact { make: false },
        def_id(3),
    ),
    st(
        K::Power3,
        "Power contacts, 3-pole",
        &["main contacts", "contactor", "contactor contacts", "main poles", "contactor poles", "three pole"],
        PART,
        def_id(4),
    )
    .of(SymbolFamily::Contacts)
    .with_poles(POWER3),
    st(K::Mcb1, "MCB 1-pole", &["breaker", "circuit breaker", "miniature circuit breaker"], HEAD, def_id(5)).of(SymbolFamily::Protection),
    st(K::Mcb2, "MCB 2-pole", &["breaker", "circuit breaker", "miniature circuit breaker"], HEAD, def_id(6)).of(SymbolFamily::Protection),
    st(K::Fuse, "Fuse", &["fuse", "fuse holder", "fuse link", "cartridge fuse"], HEAD, def_id(7)).of(SymbolFamily::Protection),
    st(K::Psu, "Power supply", &["psu", "ac/dc", "power supply unit", "dc supply", "rectifier", "smps"], HEAD, def_id(8)).of(SymbolFamily::Supplies),
    st(
        K::Pbno,
        "Push button, NO",
        &["push", "button", "start", "pushbutton", "push-button", "start button", "reset button", "momentary"],
        Kind::Contact { make: true },
        def_id(9),
    ),
    st(
        K::Pbnc,
        "Push button, NC",
        &["push", "button", "stop", "pushbutton", "push-button", "stop button", "momentary"],
        Kind::Contact { make: false },
        def_id(10),
    ),
    st(
        K::Sel,
        "Selector switch, 2-position",
        &["selector", "switch", "rotary switch", "on-off switch", "maintained switch", "cam switch"],
        Kind::Contact { make: true },
        def_id(11),
    ),
    st(K::Lamp, "Indicator lamp", &["lamp", "light", "pilot", "pilot light", "led", "panel light", "signal lamp"], HEAD, def_id(12))
        .of(SymbolFamily::Signals)
        .either_way(),
    st(K::Motor3, "Motor, 3-phase", &["motor", "three phase motor", "induction motor", "ac motor", "pump", "fan"], HEAD, def_id(13))
        .of(SymbolFamily::Actuators),
    st(K::Motor1, "Motor, single-phase", &["motor", "single phase motor", "ac motor", "fan motor"], HEAD, def_id(14)).of(SymbolFamily::Actuators),
    st(K::Motordc, "Motor, DC", &["motor", "dc motor", "brushed motor"], HEAD, def_id(23)).of(SymbolFamily::Actuators),
    st(K::Trafo, "Transformer", &["control transformer", "isolating transformer", "step down"], HEAD, def_id(15)).of(SymbolFamily::Supplies),
    st(K::TerminalBlock, "Terminal", &["terminal", "clamp", "terminal block", "din rail terminal", "feed-through"], Kind::TerminalBlock, def_id(16)),
    // A protective-earth terminal; it joins a strip like `connection_point`.
    st(
        K::TerminalBlockPe,
        "PE terminal",
        &["pe terminal", "earth terminal", "ground terminal", "earth block", "green yellow terminal"],
        Kind::TerminalBlock,
        def_id(21),
    ),
    st(K::Di, "PLC digital input", &["plc", "input", "di", "di point", "io point"], Kind::Channel(Wiring::Di), def_id(17)),
    st(K::Do, "PLC digital output", &["plc", "output", "do", "io point"], Kind::Channel(Wiring::Dq), def_id(18)),
    st(
        K::Continuation,
        "Reference arrow",
        &["continuation", "arrow", "potential", "link", "off-page connector", "cross reference", "go to", "wire reference"],
        Kind::Tagless,
        def_id(20),
    ),
    st(
        K::ContinuationFilled,
        "Reference arrow, filled head",
        &["continuation", "arrow", "filled", "link", "off-page connector", "cross reference"],
        Kind::Tagless,
        def_id(22),
    ),
    st(
        K::ContinuationHexagon,
        "Reference arrow, hexagon",
        &["continuation", "arrow", "hexagon", "flag", "link", "off-page connector", "cross reference"],
        Kind::Tagless,
        def_id(24),
    ),
    // ---- Contacts and protection.
    st(
        K::Co,
        "Change-over contact",
        &["change-over", "changeover", "c/o", "spdt", "contact", "relay", "form c", "relay contact", "two-way contact"],
        Kind::ChangeOver,
        cp(1),
    )
    .of(SymbolFamily::Contacts),
    st(
        K::Swco,
        "Switch, change-over",
        &["change-over", "switch", "toggle", "toggle switch", "changeover switch", "two-way switch", "2-way switch", "auto/manual", "spdt switch"],
        Kind::ChangeOver,
        cp(2),
    )
    .of(SymbolFamily::Contacts),
    st(K::Power1, "Power contact, 1-pole", &["main contacts", "contactor", "1-pole", "contactor contact", "main pole", "single pole"], PART, cp(19))
        .with_poles(POWER1)
        .of(SymbolFamily::Contacts),
    st(K::Power2, "Power contacts, 2-pole", &["main contacts", "contactor", "2-pole", "contactor contacts", "double pole"], PART, cp(20))
        .with_poles(POWER2)
        .of(SymbolFamily::Contacts),
    st(
        K::Power4,
        "Power contacts, 4-pole",
        &["main contacts", "contactor", "4-pole", "contactor contacts", "four pole", "switched neutral"],
        PART,
        cp(3),
    )
    .with_poles(POWER4)
    .of(SymbolFamily::Contacts),
    st(
        K::Rcbo2,
        "RCBO, 1P+N",
        &[
            "rcbo",
            "residual current",
            "breaker",
            "protection",
            "combined rcd mcb",
            "residual current breaker",
            "gfci breaker",
            "earth leakage breaker",
        ],
        HEAD,
        cp(4),
    )
    .of(SymbolFamily::Protection),
    st(
        K::Rcd2,
        "RCD, 2-pole",
        &["rcd", "rccb", "residual current", "protection", "residual current device", "earth leakage", "gfci", "ground fault"],
        HEAD,
        cp(5),
    )
    .of(SymbolFamily::Protection),
    st(
        K::Rcd4,
        "RCD, 4-pole",
        &["rcd", "rccb", "residual current", "protection", "residual current device", "earth leakage", "gfci", "ground fault"],
        HEAD,
        cp(6),
    )
    .of(SymbolFamily::Protection),
    st(K::Ssrin, "SSR input", &["ssr", "solid state relay", "relay", "solid-state relay", "ssr coil", "ssr control"], HEAD, cp(7))
        .of(SymbolFamily::Contacts),
    // One normally-open power pole: the output switches its load as a contactor's main contact does, so it has a
    // reference to the input as every contact has to its coil.
    st(K::Ssrout, "SSR output", &["ssr", "solid state relay", "contact", "solid-state relay", "ssr contact", "heater relay"], PART, cp(8))
        .with_poles(SSR_OUT)
        .of(SymbolFamily::Contacts),
    st(
        K::FuseTerminalBlock,
        "Fuse terminal",
        &["fuse", "terminal", "fuse holder", "protection", "fused terminal", "fuse terminal block", "din rail fuse holder"],
        HEAD,
        cp(9),
    )
    .of(SymbolFamily::Protection),
    st(K::Fusebank4, "Fuse bank, 4-way", FUSE_BANK, HEAD, cp(10)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank6, "Fuse bank, 6-way", FUSE_BANK, HEAD, cp(11)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank8, "Fuse bank, 8-way", FUSE_BANK, HEAD, cp(12)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank10, "Fuse bank, 10-way", FUSE_BANK, HEAD, cp(13)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    st(K::Fusebank12, "Fuse bank, 12-way", FUSE_BANK, HEAD, cp(14)).of(SymbolFamily::Protection).quiet_at(Quiet::AllBut(&["L+"])),
    // ---- Power circuit switchgear: the main isolator, breakers and the motor's protection.
    st(K::Isolator3, "Switch-disconnector, 3-pole", ISOLATOR, HEAD, cp(15)).of(SymbolFamily::Protection),
    st(K::Mcb3, "MCB 3-pole", &["mcb", "breaker", "circuit breaker", "3-pole", "protection", "miniature circuit breaker"], HEAD, cp(16))
        .of(SymbolFamily::Protection),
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
    st(K::Prox3, "Proximity switch, 3-wire PNP", &["proximity", "prox", "inductive", "sensor", "inductive sensor", "pnp sensor"], HEAD, sa(1))
        .of(SymbolFamily::Sensors),
    st(K::Floatno, "Float switch, NO", &["float", "level", "sensor", "level switch", "tank level"], Kind::Contact { make: true }, sa(2))
        .of(SymbolFamily::Sensors),
    st(K::Floatnc, "Float switch, NC", &["float", "level", "sensor", "level switch", "tank level"], Kind::Contact { make: false }, sa(3))
        .of(SymbolFamily::Sensors),
    st(
        K::Rollerno,
        "Position switch with roller, NO",
        &["roller", "limit", "position", "sensor", "limit switch", "end switch", "microswitch"],
        Kind::Contact { make: true },
        sa(4),
    )
    .of(SymbolFamily::Sensors),
    st(
        K::Rollernc,
        "Position switch with roller, NC",
        &["roller", "limit", "position", "sensor", "limit switch", "end switch", "microswitch"],
        Kind::Contact { make: false },
        sa(5),
    )
    .of(SymbolFamily::Sensors),
    st(
        K::Interlocknc,
        "Interlock switch, NC",
        &["interlock", "guard", "safety", "door switch", "sensor", "safety switch", "gate switch"],
        Kind::Contact { make: false },
        sa(6),
    )
    .of(SymbolFamily::Sensors),
    st(
        K::Interlockno,
        "Interlock switch, NO",
        &["interlock", "guard", "safety", "sensor", "door switch", "safety switch", "gate switch"],
        Kind::Contact { make: true },
        sa(7),
    )
    .of(SymbolFamily::Sensors),
    st(K::Valve, "Solenoid valve", &["valve", "solenoid", "actuator", "valve coil", "sov", "pneumatic valve"], HEAD, sa(8))
        .of(SymbolFamily::Actuators)
        .either_way(),
    st(K::Valve2, "Dual solenoid valve", &["valve", "solenoid", "dual", "actuator", "double solenoid", "dual coil", "bistable valve"], HEAD, sa(9))
        .of(SymbolFamily::Actuators)
        .either_way(),
    st(K::Tc, "Thermocouple", &["thermocouple", "temperature", "sensor", "tc", "type k", "temperature sensor", "temp probe"], HEAD, sa(10))
        .of(SymbolFamily::Sensors),
    st(K::Pressureno, "Pressure switch, NO", &["pressure", "pressostat", "sensor", "vacuum switch"], Kind::Contact { make: true }, sa(12))
        .of(SymbolFamily::Sensors),
    st(K::Pressurenc, "Pressure switch, NC", &["pressure", "pressostat", "sensor", "vacuum switch"], Kind::Contact { make: false }, sa(13))
        .of(SymbolFamily::Sensors),
    st(K::Flowno, "Flow switch, NO", &["flow", "sensor", "flow sensor", "paddle switch"], Kind::Contact { make: true }, sa(14))
        .of(SymbolFamily::Sensors),
    st(K::Flownc, "Flow switch, NC", &["flow", "sensor", "flow sensor", "paddle switch"], Kind::Contact { make: false }, sa(15))
        .of(SymbolFamily::Sensors),
    st(
        K::Photo3,
        "Photoelectric sensor, 3-wire PNP",
        &["photoelectric", "light", "optical", "sensor", "photocell", "optical sensor", "light sensor"],
        HEAD,
        sa(16),
    )
    .of(SymbolFamily::Sensors),
    st(
        K::Pressuretx,
        "Pressure transmitter, 2-wire",
        &["pressure", "transducer", "4-20 mA", "sensor", "pressure transducer", "pressure sensor"],
        HEAD,
        sa(17),
    )
    .of(SymbolFamily::Sensors),
    st(K::Flowtx, "Flow transmitter, 2-wire", &["flow", "meter", "4-20 mA", "sensor", "transducer", "loop powered"], HEAD, sa(18))
        .of(SymbolFamily::Sensors),
    st(K::Leveltx, "Level transmitter, 2-wire", &["level", "4-20 mA", "sensor", "transducer", "loop powered"], HEAD, sa(19))
        .of(SymbolFamily::Sensors),
    st(
        K::Gastx,
        "Gas detector, 3-wire",
        &["gas", "leak", "hydrogen", "sensor", "gas sensor", "hydrogen detector", "leak detector", "h2 sensor"],
        HEAD,
        sa(20),
    )
    .of(SymbolFamily::Sensors),
    st(K::Rtd3, "Resistance thermometer, 3-wire", &["rtd", "pt100", "temperature", "sensor", "pt1000", "temperature sensor"], HEAD, sa(21))
        .of(SymbolFamily::Sensors),
    st(K::Heater, "Heater", &["heater", "heating element", "heat", "anti-condensation heater", "cabinet heater", "trace heating"], HEAD, sa(11))
        .of(SymbolFamily::Actuators),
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
    half(
        K::Dsub9s,
        "D-sub socket, 9-way",
        &["d-sub", "dsub", "sub-d", "socket", "fieldbus", "profibus", "connector", "serial connector", "rs232", "db9"],
        S,
        cn(13),
    ),
    half(
        K::Dsub15s,
        "D-sub socket, 15-way",
        &["d-sub", "dsub", "sub-d", "socket", "fieldbus", "profibus", "connector", "serial connector", "rs232", "db15"],
        S,
        cn(14),
    ),
    half(
        K::Dsub25s,
        "D-sub socket, 25-way",
        &["d-sub", "dsub", "sub-d", "socket", "fieldbus", "profibus", "connector", "serial connector", "rs232", "db25"],
        S,
        cn(15),
    ),
    half(K::Dsub9p, "D-sub plug, 9-way", &["d-sub", "dsub", "sub-d", "plug", "fieldbus", "profibus", "connector", "db9"], P, cn(16)),
    half(K::Dsub15p, "D-sub plug, 15-way", &["d-sub", "dsub", "sub-d", "plug", "fieldbus", "profibus", "connector", "db15"], P, cn(17)),
    half(K::Dsub25p, "D-sub plug, 25-way", &["d-sub", "dsub", "sub-d", "plug", "fieldbus", "profibus", "connector", "db25"], P, cn(18)),
    half(K::M12s4, "M12 socket, 4-pin", M12_S, S, cn(19)),
    half(K::M12s5, "M12 socket, 5-pin", M12_S, S, cn(20)),
    half(K::M12s8, "M12 socket, 8-pin", M12_S, S, cn(21)),
    half(K::M12p4, "M12 plug, 4-pin", M12_P, P, cn(22)),
    half(K::M12p5, "M12 plug, 5-pin", M12_P, P, cn(23)),
    half(K::M12p8, "M12 plug, 8-pin", M12_P, P, cn(24)),
    conn(K::Rj45, "RJ45 bulkhead", &["rj45", "ethernet", "profinet", "bulkhead", "connector", "network socket", "cat6", "patch panel"], cn(25)),
    conn(K::Usba, "USB-A bulkhead", USB, cn(26)),
    conn(K::Usbb, "USB-B bulkhead", USB, cn(27)),
    // ---- Connector pins, drawn one by one across wires.
    half(K::Pinpair, "Connector pin pair", PINPAIR, Side::Both, cn(28)),
    half(K::Pins, "Connector socket pin", PIN_S, S, cn(29)),
    half(K::Pinp, "Connector plug pin", PIN_P, P, cn(30)),
    // ---- Cable marks, drawn on a cable's cores with `cablemark` (never a device).
    st(K::Twist, "Twisted pair", &["twisted pair", "twist", "pair", "cable"], Kind::CableMark, cn(31)).of(SymbolFamily::Connectors),
    st(K::Screen, "Cable screen", &["screen", "shield", "screened", "shielded", "cable", "screened cable", "braid"], Kind::CableMark, cn(32))
        .of(SymbolFamily::Connectors),
    // ---- PLC slot bodies; channels join as `di`/`do`.
    slot(K::Plccpu, "PLC CPU", &["plc", "cpu", "controller", "card", "processor"], pc(1)),
    slot(K::Plcps, "PLC power supply", &["plc", "power", "card", "plc psu", "backplane supply", "power card"], pc(2)),
    slot(K::Plcdi, "PLC digital input slot", &["plc", "di", "input", "card", "di card", "digital input module", "digital input card"], pc(3))
        .quiet_at(Quiet::All),
    slot(
        K::Plcdq,
        "PLC digital output slot",
        &["plc", "dq", "do", "output", "card", "dq card", "digital output module", "digital output card"],
        pc(4),
    )
    .quiet_at(Quiet::All),
    slot(K::Plcai, "PLC analogue input slot", &["plc", "ai", "analogue", "card", "ai card", "analogue input module", "analog input card"], pc(5))
        .quiet_at(Quiet::All),
    slot(K::Plcao, "PLC analogue output slot", &["plc", "ao", "analogue", "card", "ao card", "analogue output module", "analog output card"], pc(6))
        .quiet_at(Quiet::All),
    slot(K::Plcrtd, "PLC RTD slot", &["plc", "rtd", "temperature", "card", "rtd card", "temperature module"], pc(7)).quiet_at(Quiet::All),
    slot(K::Plciol, "PLC IO-Link master", &["plc", "io-link", "iol", "card", "smart sensor card"], pc(8)).quiet_at(Quiet::All),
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
    lvl(
        K::TerminalBlockDisconnect,
        "Disconnect terminal",
        &["disconnect", "knife", "isolating", "terminal", "knife disconnect", "test terminal", "isolating terminal", "test disconnect"],
        mt(19),
    ),
    lvl(K::TerminalBlockFuse, "Fuse terminal (strip position)", &["fuse terminal", "fuse", "terminal", "fused terminal", "strip fuse"], mt(20)),
    // ---- A head module (a node of its own), a power module and a
    // communication module, as slot bodies.
    slot(K::Plcim, "PLC bus coupler", &["plc", "im", "interface", "head", "remote", "station", "card", "interface module", "remote io head"], pc(9)),
    slot(K::Plcpm, "PLC power feed slot", &["plc", "pm", "power", "card", "potential distribution", "feed terminal", "power module"], pc(10)),
    slot(
        K::Plccm,
        "PLC communication slot",
        &["plc", "cm", "communication", "fieldbus", "card", "serial card", "rs485", "gateway", "comms module"],
        pc(11),
    )
    .quiet_at(Quiet::All),
    // ---- One channel cell per slot type with channels; cells side
    // by side read as the slot. Every point is quiet (a spare channel is normal).
    cell(K::Chdi, "PLC digital input channel", &["plc", "di", "input", "channel", "di point", "io point"], Wiring::Di, pc(12)),
    cell(K::Chdq, "PLC digital output channel", &["plc", "dq", "do", "output", "channel", "dq point", "io point"], Wiring::Dq, pc(13)),
    cell(K::Chai, "PLC analogue input channel", &["plc", "ai", "analogue", "channel", "ai point", "io point", "analog input"], Wiring::Ai, pc(14)),
    cell(K::Chao, "PLC analogue output channel", &["plc", "ao", "analogue", "channel", "ao point", "io point", "analog output"], Wiring::Ao, pc(15)),
    cell(K::Chrtd, "PLC RTD channel", &["plc", "rtd", "temperature", "channel", "temperature input", "rtd input"], Wiring::Rtd, pc(16)),
    cell(
        K::Chtc,
        "PLC thermocouple channel",
        &["plc", "thermocouple", "temperature", "channel", "temperature input", "thermocouple input"],
        Wiring::Thermocouple,
        pc(18),
    ),
    cell(
        K::Chiol,
        "PLC IO-Link port",
        &["plc", "io-link", "iol", "port", "channel", "io-link channel", "iol port", "smart sensor"],
        Wiring::Iol,
        pc(17),
    ),
    // ---- A supply, a common or a shield of a slot, beside its channels.
    st(
        K::Chterm,
        "PLC slot terminal",
        &["plc", "slot", "terminal", "common", "supply", "shield", "supply terminal", "card terminal"],
        Kind::SlotTerminal,
        pc(19),
    )
    .of(SymbolFamily::Plc)
    .quiet_at(Quiet::All),
    // ---- Emergency stops, safety relays, drives, earth and what has no symbol of its own ([`super::controls`]).
    st(K::Estop1, "Emergency stop, 1 NC", ESTOP, PART, ct(1)).of(SymbolFamily::Contacts).with_poles(&[(PoleKind::Nc, false)]),
    st(K::Estop2, "Emergency stop, 2 NC", ESTOP, PART, ct(2)).of(SymbolFamily::Contacts).with_poles(&[(PoleKind::Nc, false); 2]),
    st(K::Estop3, "Emergency stop, 2 NC + 1 NO", ESTOP, PART, ct(3)).of(SymbolFamily::Contacts).with_poles(&[
        (PoleKind::Nc, false),
        (PoleKind::Nc, false),
        (PoleKind::No, false),
    ]),
    st(
        K::Sel3,
        "Selector switch, 3-position",
        &["selector", "switch", "hand-off-auto", "hoa", "auto-off-manual", "1-0-2", "rotary switch", "three position"],
        PART,
        ct(4),
    )
    .of(SymbolFamily::Contacts)
    .with_poles(&[(PoleKind::No, false); 2]),
    st(K::Safetyrelay, "Safety relay, 3 NO + 1 NC", SAFETY, HEAD, ct(5)).of(SymbolFamily::Actuators).quiet_at(Quiet::AllBut(SAFETY_WIRED)),
    st(K::Safetyhead, "Safety relay, without its contacts", SAFETY, HEAD, ct(6)).of(SymbolFamily::Actuators).quiet_at(Quiet::AllBut(SAFETY_WIRED)),
    st(K::Drive3, "Drive, 3-phase supply", DRIVE, HEAD, ct(7))
        .of(SymbolFamily::Actuators)
        .quiet_at(Quiet::AllBut(&["L1", "L2", "L3", "PE", "U", "V", "W"])),
    st(K::Drive1, "Drive, single-phase supply", DRIVE, HEAD, ct(8))
        .of(SymbolFamily::Actuators)
        .quiet_at(Quiet::AllBut(&["L", "N", "PE", "U", "V", "W"])),
    st(K::Drivectl, "Drive, control terminals", DRIVE, PART, ct(9)).of(SymbolFamily::Actuators).quiet_at(Quiet::All),
    st(K::Earth, "Earth point", &["ground", "pe", "chassis", "earth stud"], HEAD, ct(10)).of(SymbolFamily::Terminals),
    st(K::Earthpe, "Protective earth", &["ground", "pe", "earth stud"], HEAD, ct(11)).of(SymbolFamily::Terminals),
    st(K::Earthbar5, "Earth bar, 5 screws", EARTH_BAR, HEAD, ct(12)).of(SymbolFamily::Terminals).quiet_at(Quiet::All),
    st(K::Earthbar10, "Earth bar, 10 screws", EARTH_BAR, HEAD, ct(13)).of(SymbolFamily::Terminals).quiet_at(Quiet::All),
    st(K::Earthbar20, "Earth bar, 20 screws", EARTH_BAR, HEAD, ct(14)).of(SymbolFamily::Terminals).quiet_at(Quiet::All),
    st(K::Blackbox, "Black box", &["device box", "generic device", "box", "custom device", "module"], HEAD, ct(15))
        .of(SymbolFamily::Plc)
        .quiet_at(Quiet::All),
    st(K::Psuok1, "Power supply, two outputs and DC OK", SUPPLY_OK, HEAD, ct(16))
        .of(SymbolFamily::Supplies)
        .quiet_at(Quiet::AllBut(&["L", "N", "PE", "+1", "-1"])),
    st(K::Psuok3, "Power supply, 3-phase, two outputs and DC OK", SUPPLY_OK, HEAD, ct(17))
        .of(SymbolFamily::Supplies)
        .quiet_at(Quiet::AllBut(&["L1", "L2", "L3", "PE", "+1", "-1"])),
    st(K::Psu3, "Power supply, 3-phase", &["psu", "ac/dc", "power supply unit", "three phase", "smps"], HEAD, ct(18)).of(SymbolFamily::Supplies),
];

const ESTOP: &[&str] = &["e-stop", "estop", "mushroom button", "stop button", "panic button", "not-halt"];
const SAFETY: &[&str] = &["safety module", "e-stop relay", "guard monitoring relay", "safety controller", "dual channel"];
/// What a safety relay does not work without.
const SAFETY_WIRED: &[&str] = &["A1", "A2", "S11", "S21", "S12", "S22", "S34"];
const DRIVE: &[&str] = &["vfd", "vsd", "inverter", "frequency converter", "variable speed drive", "servo drive", "motor drive"];
const EARTH_BAR: &[&str] = &["earth rail", "ground bar", "pe bar", "busbar", "earth terminal"];
const SUPPLY_OK: &[&str] = &["psu", "ac/dc", "power supply unit", "healthy contact", "dc ok", "smps"];

/// Emergency stops to earth: definition IDs `0x600 + n`.
const fn ct(n: u128) -> DefinitionId {
    def_id(0x600 + n)
}

const TWO: &[&str] =
    &["two-level", "double-deck", "stacked", "terminal", "double deck", "double deck terminal", "two level", "stacked terminal", "two tier"];
const THREE: &[&str] = &["three-level", "stacked", "terminal", "triple deck", "triple deck terminal", "three level", "three tier"];
const LNPE: &[&str] = &["installation terminal", "l/n/pe", "stacked", "terminal", "mains terminal", "live neutral earth"];
const SENSOR: &[&str] =
    &["sensor terminal", "three-level", "stacked", "terminal", "initiator terminal", "actuator terminal", "3-wire terminal", "pnp terminal"];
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
