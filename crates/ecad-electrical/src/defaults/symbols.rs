//! The component library defaults: append `pub static` entries and list them in
//! [`ENTRIES`].
//!
//! # Semantics
//! One entry per tagged symbol: its built-in tag prefix, `symbol.<key>.prefix`. The project level is the project's
//! `tag_prefixes` setting, keyed by the symbol's identity as Tag Settings writes it: one project path, never a project property
//! too. The prefix itself is the letter in the symbol's own file ([`letters`]); [`crate::symbols::Starter::prefix`] reads
//! it. Ratings have no default: nothing is registered until a family needs a real value. Labels, quiet points
//! and text anchors are catalogue code in [`crate::symbols`], not entries.

use std::fmt::Write;
use std::sync::LazyLock;

use ecad_model::{Document, ProjectSettings};

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope, Value};

const GROUP: &str = "Tag prefixes";
/// A standard (reserved) and the project may override a prefix.
const SP: &[Level] = &[Level::Standard, Level::Project];

/// A prefix as Tag Settings accepts it ([`crate::devices::prefixes::valid_prefix`]): 1 to
/// [`crate::devices::prefixes::MAX_PREFIX_LETTERS`] letters, with or without a leading `-`.
fn prefix_ok(t: &str) -> bool {
    crate::devices::prefixes::valid_prefix(t).is_some()
}

const PREFIX: Kind = Kind::Parsed { max_chars: crate::devices::prefixes::MAX_PREFIX_LETTERS + 1, parse: prefix_ok };

/// One prefix entry per symbol key: `NAME = "key", "built-in prefix", "symbol name";`. Each entry
/// reads its project level from `settings.tag_prefixes`, under its starter's identity.
macro_rules! prefixes {
    ($($name:ident = $var:ident $key:literal, $symbol:literal;)*) => {
        $(
            pub static $name: Entry = Entry {
                key: concat!("symbol.", $key, ".prefix"),
                label: concat!("Tag prefix: ", $symbol),
                group: GROUP,

                kind: PREFIX,
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SP,
                project: ProjectSource::Settings({
                    fn read(s: &ProjectSettings) -> Option<Value<'_>> {
                        crate::devices::prefixes::starter_prefix(s, $key).map(|p| Value::Text(p.as_str()))
                    }
                    read
                }),
            };
        )*

        /// Every entry of this file, in the order `defaults` lists them.
        pub static ENTRIES: &[&Entry] = &[$(&$name),*];

        /// The prefix entry of symbol `key` (its catalogue key).
        pub fn prefix_entry(key: crate::symbols::StarterKey) -> Option<&'static Entry> {
            match key {
                $(crate::symbols::StarterKey::$var => Some(&$name),)*
                // The multi-level terminal starters register theirs as `terminal_block.<key>.prefix`.
                // Its new starters register theirs as `plc.<key>.prefix`.
                _ => crate::defaults::terminal_blocks::prefix_entry(key).or_else(|| crate::defaults::plc::prefix_entry(key)),
            }
        }
    };
}

prefixes! {
    COIL = Coil "coil", "Contactor / relay coil";
    NO = No "no", "NO contact";
    NC = Nc "nc", "NC contact";
    POWER3 = Power3 "power3", "Power contacts, 3-pole";
    MCB1 = Mcb1 "mcb1", "MCB";
    MCB2 = Mcb2 "mcb2", "MCB, 2-pole";
    FUSE = Fuse "fuse", "Fuse";
    PSU = Psu "psu", "Power supply";
    PBNO = Pbno "pbno", "Push button, NO";
    PBNC = Pbnc "pbnc", "Push button, NC";
    SEL = Sel "sel", "Selector switch, 2-position";
    LAMP = Lamp "lamp", "Indicator lamp";
    MOTOR3 = Motor3 "motor3", "Motor, 3-phase";
    MOTOR1 = Motor1 "motor1", "Motor, single-phase";
    MOTORDC = Motordc "motordc", "Motor, DC";
    TRAFO = Trafo "trafo", "Transformer";
    TERMINAL_BLOCK = TerminalBlock "terminal_block", "Terminal";
    TERMINAL_BLOCK_PE = TerminalBlockPe "terminal_block_pe", "PE terminal";
    DI = Di "di", "PLC digital input";
    DO = Do "do", "PLC digital output";
    CO = Co "co", "Change-over contact";
    SWCO = Swco "swco", "Switch, change-over";
    POWER1 = Power1 "power1", "Power contact, 1-pole";
    POWER2 = Power2 "power2", "Power contacts, 2-pole";
    POWER4 = Power4 "power4", "Power contacts, 4-pole";
    RCBO2 = Rcbo2 "rcbo2", "RCBO, 1-pole and N";
    RCD2 = Rcd2 "rcd2", "RCD, 2-pole";
    RCD4 = Rcd4 "rcd4", "RCD, 4-pole";
    SSRIN = Ssrin "ssrin", "SSR input";
    SSROUT = Ssrout "ssrout", "SSR output";
    FUSE_TERMINAL_BLOCK = FuseTerminalBlock "fuse_terminal_block", "Fuse terminal";
    FUSEBANK4 = Fusebank4 "fusebank4", "Fuse bank, 4-way";
    FUSEBANK6 = Fusebank6 "fusebank6", "Fuse bank, 6-way";
    FUSEBANK8 = Fusebank8 "fusebank8", "Fuse bank, 8-way";
    FUSEBANK10 = Fusebank10 "fusebank10", "Fuse bank, 10-way";
    FUSEBANK12 = Fusebank12 "fusebank12", "Fuse bank, 12-way";
    ISOLATOR3 = Isolator3 "isolator3", "Switch-disconnector, 3-pole";
    MCB3 = Mcb3 "mcb3", "MCB, 3-pole";
    MPCB3 = Mpcb3 "mpcb3", "Motor circuit breaker, 3-pole";
    OVERLOAD3 = Overload3 "overload3", "Overload relay, 3-pole";
    ECP2 = Ecp2 "ecp2", "Electronic circuit protector, 2 channels";
    ECP4 = Ecp4 "ecp4", "Electronic circuit protector, 4 channels";
    ECP8 = Ecp8 "ecp8", "Electronic circuit protector, 8 channels";
    ECPFEED = Ecpfeed "ecpfeed", "Electronic circuit protector, feed";
    ECPCHANNEL = Ecpchannel "ecpchannel", "Electronic circuit protector, channel";
    ECPRESET = Ecpreset "ecpreset", "Electronic circuit protector, reset input";
    PROX3 = Prox3 "prox3", "Proximity switch, 3-wire PNP";
    FLOATNO = Floatno "floatno", "Float switch, NO";
    FLOATNC = Floatnc "floatnc", "Float switch, NC";
    ROLLERNO = Rollerno "rollerno", "Position switch with roller, NO";
    ROLLERNC = Rollernc "rollernc", "Position switch with roller, NC";
    INTERLOCKNC = Interlocknc "interlocknc", "Interlock switch, NC";
    INTERLOCKNO = Interlockno "interlockno", "Interlock switch, NO";
    VALVE = Valve "valve", "Solenoid valve";
    VALVE2 = Valve2 "valve2", "Dual solenoid valve";
    TC = Tc "tc", "Thermocouple";
    PRESSURENO = Pressureno "pressureno", "Pressure switch, NO";
    PRESSURENC = Pressurenc "pressurenc", "Pressure switch, NC";
    FLOWNO = Flowno "flowno", "Flow switch, NO";
    FLOWNC = Flownc "flownc", "Flow switch, NC";
    PHOTO3 = Photo3 "photo3", "Photoelectric sensor, 3-wire PNP";
    PRESSURETX = Pressuretx "pressuretx", "Pressure transmitter, 2-wire";
    FLOWTX = Flowtx "flowtx", "Flow transmitter, 2-wire";
    LEVELTX = Leveltx "leveltx", "Level transmitter, 2-wire";
    GASTX = Gastx "gastx", "Gas detector, 3-wire";
    RTD3 = Rtd3 "rtd3", "Resistance thermometer, 3-wire";
    HEATER = Heater "heater", "Heater";
    SOCKET2 = Socket2 "socket2", "Socket, 2-pin";
    SOCKET3 = Socket3 "socket3", "Socket, 3-pin";
    SOCKET4 = Socket4 "socket4", "Socket, 4-pin";
    SOCKET6 = Socket6 "socket6", "Socket, 6-pin";
    SOCKET8 = Socket8 "socket8", "Socket, 8-pin";
    SOCKET12 = Socket12 "socket12", "Socket, 12-pin";
    PLUG2 = Plug2 "plug2", "Plug, 2-pin";
    PLUG3 = Plug3 "plug3", "Plug, 3-pin";
    PLUG4 = Plug4 "plug4", "Plug, 4-pin";
    PLUG6 = Plug6 "plug6", "Plug, 6-pin";
    PLUG8 = Plug8 "plug8", "Plug, 8-pin";
    PLUG12 = Plug12 "plug12", "Plug, 12-pin";
    DSUB9S = Dsub9s "dsub9s", "D-sub socket, 9-way";
    DSUB15S = Dsub15s "dsub15s", "D-sub socket, 15-way";
    DSUB25S = Dsub25s "dsub25s", "D-sub socket, 25-way";
    DSUB9P = Dsub9p "dsub9p", "D-sub plug, 9-way";
    DSUB15P = Dsub15p "dsub15p", "D-sub plug, 15-way";
    DSUB25P = Dsub25p "dsub25p", "D-sub plug, 25-way";
    M12S4 = M12s4 "m12s4", "M12 socket, 4-pin";
    M12S5 = M12s5 "m12s5", "M12 socket, 5-pin";
    M12S8 = M12s8 "m12s8", "M12 socket, 8-pin";
    M12P4 = M12p4 "m12p4", "M12 plug, 4-pin";
    M12P5 = M12p5 "m12p5", "M12 plug, 5-pin";
    M12P8 = M12p8 "m12p8", "M12 plug, 8-pin";
    RJ45 = Rj45 "rj45", "RJ45 bulkhead";
    USBA = Usba "usba", "USB-A bulkhead";
    USBB = Usbb "usbb", "USB-B bulkhead";
    // The connector pins.
    PINPAIR = Pinpair "pinpair", "Connector pin pair";
    PINS = Pins "pins", "Connector socket pin";
    PINP = Pinp "pinp", "Connector plug pin";
    PLCCPU = Plccpu "plccpu", "PLC CPU";
    PLCPS = Plcps "plcps", "PLC power supply";
    PLCDI = Plcdi "plcdi", "PLC digital input slot";
    PLCDQ = Plcdq "plcdq", "PLC digital output slot";
    PLCAI = Plcai "plcai", "PLC analogue input slot";
    PLCAO = Plcao "plcao", "PLC analogue output slot";
    PLCRTD = Plcrtd "plcrtd", "PLC RTD slot";
    PLCIOL = Plciol "plciol", "PLC IO-Link master";
    ESTOP1 = Estop1 "estop1", "Emergency stop, 1 NC";
    ESTOP2 = Estop2 "estop2", "Emergency stop, 2 NC";
    ESTOP3 = Estop3 "estop3", "Emergency stop, 2 NC + 1 NO";
    SEL3 = Sel3 "sel3", "Selector switch, 3-position";
    SAFETYRELAY = Safetyrelay "safetyrelay", "Safety relay, 3 NO + 1 NC";
    SAFETYHEAD = Safetyhead "safetyhead", "Safety relay, without its contacts";
    DRIVE3 = Drive3 "drive3", "Drive, 3-phase supply";
    DRIVE1 = Drive1 "drive1", "Drive, single-phase supply";
    DRIVECTL = Drivectl "drivectl", "Drive, control terminals";
    EARTH = Earth "earth", "Earth point";
    EARTHPE = Earthpe "earthpe", "Protective earth";
    EARTHBAR5 = Earthbar5 "earthbar5", "Earth bar, 5 termination points";
    EARTHBAR10 = Earthbar10 "earthbar10", "Earth bar, 10 termination points";
    EARTHBAR20 = Earthbar20 "earthbar20", "Earth bar, 20 termination points";
    BLACKBOX = Blackbox "blackbox", "Black box";
    PSUOK1 = Psuok1 "psuok1", "Power supply, two outputs and DC OK";
    PSUOK3 = Psuok3 "psuok3", "Power supply, 3-phase, two outputs and DC OK";
    PSU3 = Psu3 "psu3", "Power supply, 3-phase";
    COIL_ON_DELAY = CoilOnDelay "coil_on_delay", "Timer coil, on-delay";
    COIL_OFF_DELAY = CoilOffDelay "coil_off_delay", "Timer coil, off-delay";
    NO_ON_DELAY = NoOnDelay "no_on_delay", "NO contact, on-delay";
    NC_ON_DELAY = NcOnDelay "nc_on_delay", "NC contact, on-delay";
    NO_OFF_DELAY = NoOffDelay "no_off_delay", "NO contact, off-delay";
    NC_OFF_DELAY = NcOffDelay "nc_off_delay", "NC contact, off-delay";
    CO_ON_DELAY = CoOnDelay "co_on_delay", "Change-over contact, on-delay";
    CO_OFF_DELAY = CoOffDelay "co_off_delay", "Change-over contact, off-delay";
    COIL_PULSE = CoilPulse "coil_pulse", "Timer coil, pulse";
    COIL_LATCHING = CoilLatching "coil_latching", "Latching relay coil";
    COIL_AC = CoilAc "coil_ac", "AC relay coil";
    ESTOP = Estop "estop", "Emergency stop";
    LATCHNO = Latchno "latchno", "Push button, latching, NO";
    LATCHNC = Latchnc "latchnc", "Push button, latching, NC";
    LATCHNONC = Latchnonc "latchnonc", "Push button, latching, NO and NC";
    SELNC = Selnc "selnc", "Selector switch, 2-position, NC";
    SELNONC = Selnonc "selnonc", "Selector switch, 2-position, NO and NC";
    KEYNO = Keyno "keyno", "Key switch, NO";
    KEYNONC = Keynonc "keynonc", "Key switch, NO and NC";
    SEL3BACK = Sel3back "sel3back", "Selector switch, 3-position, spring return";
    SEL3BACK2 = Sel3back2 "sel3back2", "Selector switch, 3-position, spring return from 2";
    POWER = Power "power", "Power contacts";
    OTRIPNC = Otripnc "otripnc", "Overload trip contact, NC";
    OTRIPNO = Otripno "otripno", "Overload trip contact, NO";
    MCB1N = Mcb1n "mcb1n", "MCB, 1-pole and N";
    MCCB = Mccb "mccb", "MCCB, adjustable trip";
    ISOLATOR = Isolator "isolator", "Switch-disconnector";
    ISOLATORFUSE = Isolatorfuse "isolatorfuse", "Fused switch-disconnector";
    RCD = Rcd "rcd", "RCD";
    UPS = Ups "ups", "DC UPS";
    BATTERY = Battery "battery", "Battery";
    DCDC = Dcdc "dcdc", "DC/DC converter";
    TRAFOCT = Trafoct "trafoct", "Transformer, earthed centre tap";
    TRAFO3 = Trafo3 "trafo3", "Transformer, 3-phase";
    TRAFOTAP = Trafotap "trafotap", "Transformer with taps";
    FILTER1 = Filter1 "filter1", "Mains filter, single-phase";
    FILTER3 = Filter3 "filter3", "Mains filter, 3-phase";
    OUTLET = Outlet "outlet", "Socket outlet";
    MOTOR6 = Motor6 "motor6", "Motor, 3-phase, 6 terminals";
    FAN1 = Fan1 "fan1", "Fan, single-phase";
    FAN3 = Fan3 "fan3", "Fan, 3-phase";
    HORN = Horn "horn", "Horn";
    BUZZER = Buzzer "buzzer", "Buzzer";
    BEACON = Beacon "beacon", "Beacon, flashing";
    PROX2 = Prox2 "prox2", "Proximity switch, 2-wire";
    PHOTO4 = Photo4 "photo4", "Photoelectric sensor, 4-wire PNP";
    LIGHTEMITTER = Lightemitter "lightemitter", "Light barrier, emitter";
    LIGHTRECEIVER = Lightreceiver "lightreceiver", "Light barrier, receiver";
    RTD2 = Rtd2 "rtd2", "Resistance thermometer, 2-wire";
    RTD4 = Rtd4 "rtd4", "Resistance thermometer, 4-wire";
    TEMPTX = Temptx "temptx", "Temperature transmitter, 2-wire";
    TEMPNO = Tempno "tempno", "Temperature switch, NO";
    TEMPNC = Tempnc "tempnc", "Temperature switch, NC";
    RESISTOR = Resistor "resistor", "Resistor";
    DIODE = Diode "diode", "Diode";
    VARISTOR = Varistor "varistor", "Varistor";
    PTC = Ptc "ptc", "PTC thermistor";
    RJ45ONE = Rj45one "rj45one", "RJ45 bulkhead, one cable";
    USBAONE = Usbaone "usbaone", "USB-A bulkhead, one cable";
    USBBONE = Usbbone "usbbone", "USB-B bulkhead, one cable";
    EARTHBAR = Earthbar "earthbar", "Earth bar";
    NETSWITCH = Netswitch "netswitch", "Network switch";
    SLSUPPLY = Slsupply "slsupply", "Incoming supply, single-line";
    SLBUSBAR = Slbusbar "slbusbar", "Busbar, single-line";
    SLTRAFO = Sltrafo "sltrafo", "Transformer, single-line";
    SLGENERATOR = Slgenerator "slgenerator", "Generator, single-line";
    SLCHANGEOVER = Slchangeover "slchangeover", "Change-over switch, single-line";
    SLSURGE = Slsurge "slsurge", "Surge arrester, single-line";
    SLISOLATOR = Slisolator "slisolator", "Switch-disconnector, single-line";
    SLISOLATORFUSE = Slisolatorfuse "slisolatorfuse", "Fused switch-disconnector, single-line";
    SLFUSE = Slfuse "slfuse", "Fuse, single-line";
    SLMCB = Slmcb "slmcb", "MCB, single-line";
    SLMCCB = Slmccb "slmccb", "MCCB, adjustable trip, single-line";
    SLRCD = Slrcd "slrcd", "RCD, single-line";
    SLRCBO = Slrcbo "slrcbo", "RCBO, single-line";
    SLMPCB = Slmpcb "slmpcb", "Motor circuit breaker, single-line";
    SLCONTACTOR = Slcontactor "slcontactor", "Contactor, single-line";
    SLOVERLOAD = Sloverload "sloverload", "Overload relay, single-line";
    SLSTARTER = Slstarter "slstarter", "Starter, direct-on-line, single-line";
    SLREVERSING = Slreversing "slreversing", "Starter, reversing, single-line";
    SLSTARDELTA = Slstardelta "slstardelta", "Starter, star-delta, single-line";
    SLSOFTSTARTER = Slsoftstarter "slsoftstarter", "Soft starter, single-line";
    SLDRIVE = Sldrive "sldrive", "Drive, single-line";
    SLMOTOR = Slmotor "slmotor", "Motor, single-line";
    SLHEATER = Slheater "slheater", "Heater, single-line";
    SLOUTLET = Sloutlet "sloutlet", "Socket outlet, single-line";
    SLPSU = Slpsu "slpsu", "Power supply, single-line";
    SLUPS = Slups "slups", "UPS with battery, single-line";
    SLLOAD = Slload "slload", "Load, single-line";
    SLCT = Slct "slct", "Current transformer, single-line";
    SLMETER = Slmeter "slmeter", "Meter, single-line";
    SLDEVICE = Sldevice "sldevice", "Generic device, single-line";
    COIL_SET = CoilSet "coil_set", "Latching relay coil, set";
    COIL_RESET = CoilReset "coil_reset", "Latching relay coil, reset";
    CAPACITOR = Capacitor "capacitor", "Capacitor";
    CAPACITORPOL = Capacitorpol "capacitorpol", "Capacitor, polarised";
    POTENTIOMETER = Potentiometer "potentiometer", "Potentiometer";
    INDUCTOR = Inductor "inductor", "Inductor or choke";
    BRIDGE = Bridge "bridge", "Bridge rectifier";
    RC = Rc "rc", "RC suppressor";
    SURGE = Surge "surge", "Surge arrester";
    LED = Led "led", "LED";
    AMMETER = Ammeter "ammeter", "Ammeter";
    VOLTMETER = Voltmeter "voltmeter", "Voltmeter";
    HOURMETER = Hourmeter "hourmeter", "Hour meter";
    CT = Ct "ct", "Current transformer";
    EARTHFE = Earthfe "earthfe", "Functional earth";
    FRAME = Frame "frame", "Connection to the frame";
    USBCONE = Usbcone "usbcone", "USB-C bulkhead, one cable";
    USBC = Usbc "usbc", "USB-C bulkhead";
}

// ---------------------------------------------------------------- the builder

/// The point grid connection points of a new symbol snap to:
/// 5 mm, 2.5 mm allowed for dense pin rows. The key uses `_`, as every registry key (the key rule).
pub static POINT_GRID: Entry = Entry {
    key: "symbol.point_grid",
    label: "Symbol connection point grid",
    group: "Symbols",

    kind: Kind::Length { min: 1.0, max: 10.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Entries (listed in [`crate::defaults::data::LISTS`]).
pub static BUILDER_ENTRIES: &[&Entry] = &[&POINT_GRID];

/// The point grid of `doc`, millimetres.
pub fn point_grid(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &POINT_GRID, Scope::project()).number()
}

// ---------------------------------------------------------------- family entries

/// A field of a symbol's family entries, `symbol.<key>.<field>`: one entry per
/// symbol the project can place. A starter's prefix is its static entry above; the other fields,
/// and every field of a project symbol, resolve through [`resolve_for`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Prefix,
    Description,
    Rating,
    Join,
}

impl Field {
    pub const ALL: [Field; 4] = [Field::Prefix, Field::Description, Field::Rating, Field::Join];

    /// The last part of its key.
    pub fn word(self) -> &'static str {
        match self {
            Field::Prefix => "prefix",
            Field::Description => "description",
            Field::Rating => "rating",
            Field::Join => "join",
        }
    }

    /// Its words on the Standard page and in `defaults`.
    pub fn label(self) -> &'static str {
        match self {
            Field::Prefix => "Tag prefix",
            Field::Description => "Description",
            Field::Rating => "Rating",
            Field::Join => "Joins a device as",
        }
    }

    /// Most characters of a value.
    pub fn max_chars(self) -> usize {
        match self {
            Field::Prefix => crate::devices::prefixes::MAX_PREFIX_LETTERS + 1,
            Field::Description => 200,
            Field::Rating => 40,
            Field::Join => 6,
        }
    }

    /// Whether a project level may override it (`join` is the definition's only).
    pub fn overridable(self) -> bool {
        self != Field::Join
    }

    /// Whether `value` is a valid value of this field, trimmed.
    pub fn accepts(self, value: &str) -> bool {
        let v = value.trim();
        let plain = !v.is_empty() && v.chars().count() <= self.max_chars() && !v.chars().any(char::is_control);
        plain
            && match self {
                Field::Prefix => crate::devices::prefixes::valid_prefix(v).is_some(),
                Field::Join => v.eq_ignore_ascii_case("device") || v.eq_ignore_ascii_case("part"),
                Field::Description | Field::Rating => true,
            }
    }
}

/// The key `symbol.<key>.<field>` of a family entry.
pub fn family_key(symbol: &str, field: Field) -> String {
    format!("symbol.{symbol}.{}", field.word())
}

/// A family entry's key split into the symbol's key and the field, when `key` names one of a
/// symbol the project can place (a starter, or a project symbol's newest version).
pub fn family(doc: &Document, key: &str) -> Option<(String, Field)> {
    let rest = key.trim().strip_prefix("symbol.")?;
    let (symbol, field) = rest.rsplit_once('.')?;
    let field = Field::ALL.into_iter().find(|f| f.word() == field)?;
    if let Some(s) = crate::symbols::catalogue::by_key(symbol) {
        // A starter's prefix is its static entry; a starter has no `join`.
        return (field != Field::Join
            && field != Field::Prefix
            && !matches!(s.kind, crate::symbols::Kind::Tagless | crate::symbols::Kind::CableMark))
        .then(|| (s.key.to_string(), field));
    }
    let v = crate::symbols::project::project_by_key(doc, symbol)?;
    Some((v.key()?.to_string(), field))
}

/// The family entries `defaults` lists: every field of every project symbol (newest version), by
/// name; (symbol key, field).
pub fn family_lines(doc: &Document) -> Vec<(String, Field)> {
    crate::symbols::project::project_symbols(doc)
        .into_iter()
        .filter_map(|v| v.key().map(str::to_string))
        .flat_map(|k| Field::ALL.into_iter().map(move |f| (k.clone(), f)))
        .collect()
}

/// The project property a family entry's project level is stored under (description and rating):
/// `symbol.<id>.<field>`, the symbol named by its identity ([`SymbolId`]'s written form), so a
/// renamed project symbol keeps it. A prefix is stored in `settings.tag_prefixes` under the same
/// identity. `None` for another field, or when `symbol` names no symbol the project can place.
///
/// [`SymbolId`]: ecad_model::naming::prefix::SymbolId
pub fn family_property(doc: &Document, symbol: &str, field: Field) -> Option<String> {
    let id = crate::symbols::catalogue::symbol_named(doc, symbol)?;
    matches!(field, Field::Description | Field::Rating).then(|| override_key(id, field))
}

/// The stored key of a symbol's project override of `field`: `symbol.<id>.<field>`.
pub(crate) fn override_key(id: ecad_model::naming::prefix::SymbolId, field: Field) -> String {
    format!("symbol.{id}.{}", field.word())
}

/// The symbol and field a stored override key names ([`override_key`]), if it is one.
pub(crate) fn override_of(key: &str) -> Option<(ecad_model::naming::prefix::SymbolId, Field)> {
    let (id, field) = key.strip_prefix("symbol.")?.rsplit_once('.')?;
    let field = Field::ALL.into_iter().find(|f| f.word() == field && matches!(f, Field::Description | Field::Rating))?;
    Some((ecad_model::naming::prefix::SymbolId::parse(id)?, field))
}

/// The value of `symbol`'s `field` and where it came from: the project's
/// override, else the definition's own value of a project symbol ([`Source::Definition`](ecad_model::registry::Source::Definition)),
/// else a starter's built-in (its prefix, its name as description). `None` when nothing gives one.
/// A hostile stored value counts as absent.
pub fn resolve_for(doc: &Document, symbol: &str, field: Field) -> Option<(String, ecad_model::registry::Source)> {
    project_value(doc, symbol, field).map(|v| (v, ecad_model::registry::Source::Project)).or_else(|| own_value(doc, symbol, field))
}

/// The project's override of `symbol`'s `field`, if it holds a valid one.
pub fn project_value(doc: &Document, symbol: &str, field: Field) -> Option<String> {
    if !field.overridable() {
        return None;
    }
    match field {
        Field::Prefix => crate::symbols::catalogue::symbol_named(doc, symbol).and_then(|id| doc.settings().prefix_of(id)).map(|p| p.to_string()),
        _ => family_property(doc, symbol, field).and_then(|k| doc.display().get(&k)).filter(|v| field.accepts(v)).map(|v| v.trim().to_string()),
    }
}

/// `field` of definition `d` itself (a project symbol's own default), if valid.
pub fn definition_value(d: &ecad_model::Definition, field: Field) -> Option<String> {
    match field {
        Field::Join => Some(crate::symbols::project::join_of(d).word().to_string()),
        Field::Prefix => d.defaults.prefix.as_ref().map(|t| t.as_str()).and_then(crate::devices::prefixes::valid_prefix),
        Field::Description => d.defaults.description.as_ref().map(|t| t.as_str()).filter(|v| field.accepts(v)).map(|v| v.trim().to_string()),
        Field::Rating => d.defaults.rating.as_ref().map(|t| t.as_str()).filter(|v| field.accepts(v)).map(|v| v.trim().to_string()),
    }
}

/// `symbol`'s own value of `field`, without the project's override: a starter's built-in, or a
/// project symbol's definition value.
pub fn own_value(doc: &Document, symbol: &str, field: Field) -> Option<(String, ecad_model::registry::Source)> {
    let ok = |v: &str| field.accepts(v).then(|| v.trim().to_string());
    if let Some(s) = crate::symbols::catalogue::by_key(symbol) {
        return match field {
            Field::Prefix => prefix_entry(s.key)
                .map(|e| (builtin_prefix(doc, e).to_string(), ecad_model::registry::Source::Builtin))
                .filter(|(p, _)| !p.is_empty()),
            Field::Description => Some((s.name.to_string(), ecad_model::registry::Source::Builtin)),
            Field::Rating | Field::Join => None,
        };
    }
    let v = crate::symbols::project::project_by_key(doc, symbol)?;
    let own = match field {
        Field::Prefix => v.def.defaults.prefix.as_ref().map(|t| t.as_str()).and_then(ok).and_then(|p| crate::devices::prefixes::valid_prefix(&p)),
        Field::Join => Some(crate::symbols::project::join_of(v.def).word().to_string()),
        Field::Description => v.def.defaults.description.as_ref().map(|t| t.as_str()).and_then(ok),
        Field::Rating => v.def.defaults.rating.as_ref().map(|t| t.as_str()).and_then(ok),
    };
    own.map(|x| (x, ecad_model::registry::Source::Definition))
}

/// The tag prefix a new device of project symbol `key` gets: the project's override,
/// else the symbol's own; empty when neither gives one.
pub fn project_prefix(doc: &Document, key: &str) -> String {
    resolve_for(doc, key, Field::Prefix).map(|(p, _)| p).unwrap_or_default()
}

/// The tag prefix a new device of starter `key` gets in this project (letters, upper case, without
/// `-`): the project's `tag_prefixes`, else the built-in. Empty for a tagless symbol (a
/// continuation). A hostile stored value that is not a prefix counts as absent.
pub fn prefix(doc: &Document, key: crate::symbols::StarterKey) -> String {
    let Some(entry) = prefix_entry(key) else {
        return resolve_for(doc, ecad_model::Word::word(key), Field::Prefix).map(|(p, _)| p).unwrap_or_default();
    };
    let resolved = ecad_model::registry::resolve(doc, entry, Scope::project()).text();
    crate::devices::prefixes::valid_prefix(&resolved).unwrap_or_else(|| builtin_prefix(doc, entry).to_string())
}

/// The tag letters of the symbols as a file of values, from the list of the ISO library.
pub(super) fn letters() -> &'static str {
    static TEXT: LazyLock<String> = LazyLock::new(|| {
        let mut out = String::from("[values]\n");
        for s in ecad_iso::symbols().iter().filter(|s| !s.letter.is_empty()) {
            let entry = <crate::symbols::StarterKey as ecad_model::Word>::parse(&s.key).and_then(prefix_entry);
            let key = entry.map_or_else(|| format!("symbol.{}.prefix", s.key), |e| e.key.to_string());
            let _ = writeln!(out, "{key:?} = {:?}", s.letter);
        }
        out
    });
    &TEXT
}

/// The prefix that the libraries of `doc` give `symbol`, whatever the project itself says.
pub fn library_prefix<'a>(doc: &'a Document, symbol: &crate::symbols::Starter) -> &'a str {
    prefix_entry(symbol.key).map_or("", |e| builtin_prefix(doc, e))
}

/// The prefix that the libraries of `doc` give an entry of this file (empty for any other entry).
pub fn builtin_prefix<'a>(doc: &'a Document, entry: &Entry) -> &'a str {
    match ecad_model::registry::default_of(doc, entry) {
        Value::Text(t) => t,
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbols::Kind as SymbolKind;
    use crate::symbols::catalogue::STARTERS;

    #[test]
    fn every_tagged_symbol_has_one_prefix_entry_and_no_other() {
        for s in STARTERS.iter() {
            let e = prefix_entry(s.key);
            assert_eq!(e.is_some(), !matches!(s.kind, SymbolKind::Tagless | SymbolKind::CableMark | SymbolKind::SlotTerminal), "{}", s.key);
            // Its starters' prefixes are in the `connection_point` area.
            // Its new starters' prefixes are in the `plc` area.
            let plc = crate::defaults::plc::prefix_entry(s.key).is_some();
            let area = if crate::terminal_strips::terminal_blocks::is_level_starter(s.key) {
                "terminal_block"
            } else if plc {
                "plc"
            } else {
                "symbol"
            };
            if let Some(e) = e {
                assert_eq!(e.key, format!("{area}.{}.prefix", s.key));
                let list = match area {
                    "terminal_block" => crate::defaults::terminal_blocks::ENTRIES,
                    "plc" => crate::defaults::plc::ENTRIES,
                    _ => ENTRIES,
                };
                assert!(list.iter().any(|x| std::ptr::eq(*x, e)), "{}", s.key);
            }
        }
        assert_eq!(
            ENTRIES.len(),
            STARTERS
                .iter()
                .filter(|s| !matches!(s.kind, SymbolKind::Tagless | SymbolKind::CableMark | SymbolKind::SlotTerminal)
                    && !crate::terminal_strips::terminal_blocks::is_level_starter(s.key)
                    && crate::defaults::plc::prefix_entry(s.key).is_none())
                .count()
        );
    }

    #[test]
    fn the_project_level_is_tag_prefixes_and_hostile_values_fall_back() {
        use ecad_model::naming::prefix::TagPrefix;
        let mut doc = Document::default();
        assert_eq!(prefix(&doc, crate::symbols::StarterKey::Fusebank8), "F");
        doc.edit_parts(|parts| {
            parts.settings.tag_prefixes.insert(crate::symbols::catalogue::by_key("fusebank8").unwrap().symbol(), TagPrefix::typed("FB").unwrap());
        });
        assert_eq!(prefix(&doc, crate::symbols::StarterKey::Fusebank8), "FB");
        assert_eq!(ecad_model::registry::resolve(&doc, &FUSEBANK8, Scope::project()).from, ecad_model::registry::Source::Project);
        // A project property of the same key is never read: one project path.
        doc.edit_parts(|parts| parts.settings.tag_prefixes.clear());
        doc.edit_parts(|parts| {
            parts.display.insert("symbol.fusebank8.prefix".into(), "ZZ".into());
        });
        assert_eq!(prefix(&doc, crate::symbols::StarterKey::Fusebank8), "F");
        let long = "x".repeat(10_000);
        // A hostile value cannot be stored: the prefix type refuses it.
        for bad in ["", "K1", long.as_str(), "K\u{7}", "-"] {
            assert!(TagPrefix::typed(bad).is_none(), "{bad:?}");
        }
        assert_eq!(prefix(&doc, crate::symbols::StarterKey::Continuation), "");
    }
}
