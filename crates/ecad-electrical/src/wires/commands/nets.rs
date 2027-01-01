//! The net, wire number, potential, wire type, wire settings, renumber and check commands: params in, a typed
//! reply out. Generic ([`crate::commands::run`]); the rules are in [`super::wires`].
//!
//! Excludes: `wire` and `joinwires`, which draw (the engine's session commands).

use std::collections::BTreeSet;

use ecad_model::connectivity::number_pattern::NUMBER_PATTERN_KEY;
use ecad_model::connectivity::wiring;
use ecad_model::geometry::colour::ColourWords;
use ecad_model::objects::styles::wire::LineLook;
use ecad_model::objects::test_pulse::TestPulse;
use ecad_model::{AidId, ConnectionPointId, ObjectRef, Op, PageId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::order::WireRun;
use super::wires::{self as rules, Conflict, NetChoice, Numbered, PotentialRow, WireSettingsChange, Wires};
use crate::checks::CheckRow;
use crate::commands::input::MAX_HANDLES;
use crate::commands::input::{Bounded, TextOrNumber, nullable};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::wires::followed::PotentialRewired;

// ---------------------------------------------------------------- nets and net

/// The project's nets, a page at a time. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NetsParams {
    /// Only nets drawn on this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Every net with this wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The net of this wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// The net of this connection point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// Also nets without a wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all: Option<bool>,
    /// At most this many (default 200, at most 2000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// The cursor `next` gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// One page of the project's nets.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetsReply {
    /// The nets, in listing order.
    pub nets: Vec<NetReply>,
    /// The cursor for the next page (absent: this is the last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
impl Reply for NetsReply {}

/// `nets`: the project's nets, a page at a time.
pub enum Nets {}
impl Request for Nets {
    const ID: &'static str = "nets";
    type Params = NetsParams;
    type Reply = NetsReply;
}

/// One net, by a wire, a connection point or a wire number. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NetParams {
    /// The net of this wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// The net of this connection point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The (first) net with this wire number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
}

/// A wire type as a net shows it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireTypeName {
    /// Its ID.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// A device connection point of a net.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetPoint {
    /// The connection point.
    pub connection_point: ConnectionPointId,
    /// It in words (`-K01:A1`).
    pub label: String,
}

/// A page a net is drawn on.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetPage {
    /// The page number as shown.
    pub page: String,
    /// The column of the net's first route start there.
    pub column: Option<String>,
}

/// One net.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetReply {
    /// Its wire number (none: not numbered yet).
    pub number: Option<String>,
    /// Whether its number is fixed.
    pub fixed: bool,
    /// Its potential.
    pub potential: Option<String>,
    /// The wire type every wire of the net has (none: there is none, or they differ).
    pub wire_type: Option<WireTypeName>,
    /// The wire types, when the net's wires resolve to different ones or some have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_types: Option<Vec<WireTypeName>>,
    /// Its wires.
    pub wires: Vec<WireId>,
    /// Its device connection points (not continuations).
    pub points: Vec<NetPoint>,
    /// The names of its continuations.
    pub continuations: BTreeSet<String>,
    /// The pages it is drawn on, in page order.
    pub pages: Vec<NetPage>,
    /// The order it is wired in: one run of wires, or one for each part a jumper bar or a bridge joins
    /// (`wireorder` changes it).
    pub runs: Vec<WireRun>,
}
impl Reply for NetReply {}

/// `net`: one net.
pub enum Net {}
impl Request for Net {
    const ID: &'static str = "net";
    type Params = NetParams;
    type Reply = NetReply;
}

// ---------------------------------------------------------------- wirenumber

/// What to do when another net uses the number.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ConflictParam {
    /// That net takes this one's number.
    Swap,
    /// This net takes the next free number.
    Another,
    /// Join the nets with a continuation pair named for the number.
    Merge,
}

/// Fixes a net's number (`value`; null releases it), or fixes or releases its current one (`{conductor, fixed}`).
/// The net is named by a wire, a connection point or its number; where the project numbers each wire, the number is that wire's alone. A number another net uses needs `conflict`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WirenumberParams {
    /// A wire of the net.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// A connection point of the net.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The net's current number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The number to fix, or null to release the fixed number.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub value: Option<Option<String>>,
    /// Without `value`: true fixes the net's current number, false releases it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<bool>,
    /// When another net uses the number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictParam>,
}

/// What `wirenumber` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WirenumberReply {
    /// The net's number now.
    pub number: String,
    /// Whether it is fixed.
    pub fixed: bool,
    /// How many wires the net has (absent when nets were merged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<usize>,
    /// False when nothing changed (the number was not fixed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    /// The number the other net took (`conflict: "swap"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swapped: Option<String>,
    /// True when the nets were joined (`conflict: "merge"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged: Option<bool>,
    /// The continuation pair that joins them (`conflict: "merge"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continuations: Option<Vec<AidId>>,
}
impl Reply for WirenumberReply {}

impl WirenumberReply {
    fn of(number: String, fixed: bool, conductors: usize) -> WirenumberReply {
        WirenumberReply { number, fixed, wires: Some(conductors), changed: None, swapped: None, merged: None, continuations: None }
    }
}

/// `wirenumber`: fix or release a net's number.
pub enum Wirenumber {}
impl Request for Wirenumber {
    const ID: &'static str = "wirenumber";
    type Params = WirenumberParams;
    type Reply = WirenumberReply;
}

// ---------------------------------------------------------------- potential

/// Sets the potential of a wire's whole net, or clears it with null. Give `wire`, `wires` (the net of each, in one step), or
/// `line`: a drawn line sets the net of the wire it carries, and a line with a free end (no wire yet) keeps the potential until the
/// wire it becomes takes it.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PotentialParams {
    /// A wire of the net.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// Wires whose nets all take it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<Bounded<WireId, 1, { MAX_HANDLES }>>,
    /// A drawn line (a route).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<ecad_model::RouteId>,
    /// The potential (24V, L1…), or null to clear it.
    #[serde(deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    #[schemars(required, with = "crate::commands::input::OrNull<String>")]
    pub value: Option<Option<String>>,
}

/// The wires that change with the ones named, since they are of the same nets.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NetFollowed {
    /// How many.
    pub wires: usize,
    /// How many pages they are drawn on.
    pub pages: usize,
    /// How many of all the wires that change have a type, a colour or a size set by hand, and keep it.
    pub by_hand: usize,
    /// The first few, by number and ends.
    pub named: Vec<String>,
}

/// What `potential` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PotentialReply {
    /// The net's potential now (none: cleared).
    pub potential: Option<String>,
    /// How many wires the nets have.
    pub wires: usize,
    /// The number of the wire now, the first of several.
    pub number: Option<String>,
    /// The wires not named that changed with the ones that were (absent: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<NetFollowed>,
    /// The renumbering the potential brought, in words (`Wire 02 is now 24V-01: …`), when the number changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl Reply for PotentialReply {}

/// `potential`: set or clear a net's potential.
pub enum Potential {}
impl Request for Potential {
    const ID: &'static str = "potential";
    type Params = PotentialParams;
    type Reply = PotentialReply;
}

// ---------------------------------------------------------------- wire type

/// Sets the wire type of one wire, of a wire's whole net (`net`) or of several wires, or clears the wires'
/// own with null. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WiretypeParams {
    /// One wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// A wire whose whole net takes the wire type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<WireId>,
    /// These wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<Bounded<WireId, 0, { MAX_HANDLES }>>,
    /// The wire type (its ID or name), `custom` for values of each wire's own (`customtype` types them), or null to
    /// clear the wires' own.
    #[serde(deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    #[schemars(required, with = "crate::commands::input::OrNull<String>")]
    pub value: Option<Option<String>>,
}

/// What `wiretype` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WiretypeReply {
    /// Whether any wire changed.
    pub changed: bool,
    /// How many wires it acted on.
    pub wires: usize,
    /// The wire type set, its ID (none: cleared).
    pub wire_type: Option<String>,
}
impl Reply for WiretypeReply {}

/// `wiretype`: set or clear wires' type.
pub enum Wiretype {}
impl Request for Wiretype {
    const ID: &'static str = "wiretype";
    type Params = WiretypeParams;
    type Reply = WiretypeReply;
}

// ---------------------------------------------------------------- wiresettings

/// A supply as typed text or as fields.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum SupplyInput {
    /// As typed (`"400/230 V 3~ 50 Hz"`).
    Text(String),
    /// As fields.
    Fields(ecad_model::connectivity::supply::Supply),
}

/// One row of the potentials table.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PotentialRowParam {
    /// The potential's name (24V, L1, PE…).
    #[serde(default)]
    pub name: String,
    /// The prefix of its wire numbers.
    #[serde(default)]
    pub prefix: String,
    /// Whether its wires are numbered (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbered: Option<bool>,
    /// What feeds it, as typed (`"400/230 V 3~ 50 Hz"`, `"230 V 1~"`, `"120/240 V 1~ 60 Hz"`, `"24 V DC"`) or as fields
    /// (`{system: "ac3", line_to_line: 400, line_to_neutral?: 230, frequency?: 50}`,
    /// `{system: "ac1", line_to_neutral: 120, line_to_line?: 240, frequency?: 60}`, `{system: "dc", nominal: 24}`).
    /// One below 0 V has its minus (`"-10 V DC"`); `"0 V DC"` makes it a DC 0 V.
    /// Absent: not known. It is the potential's own, also when it is the same as the project's incoming supply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<SupplyInput>,
    /// true: its supply is the project's incoming one and changes with it; leave `supply` out. An earth
    /// (`kind` `earth`) never follows it; a PEN (`pen`) may. Absent: its supply is its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows_incoming: Option<bool>,
    /// false: left out of the checks on supplies and joins (short circuits, voltage, volt drop). Absent: checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    /// true: its name is drawn past each open end of its lines. Absent: not drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_at_ends: Option<bool>,
    /// What it is in a circuit. Absent: not known, and Power walks it as one that feeds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<wiring::PotentialKind>,
    /// The device that feeds it (a tag such as `-G01`, or a device ID), for nets of it that reach no
    /// source on their own wires. Absent: Power finds the source from the wires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fed_by: Option<String>,
    /// What its own supply is protected at (`"32 A"`): every wire and cable from it up to the first protective device drawn
    /// is sized for that. Only with a `supply` of its own. Absent: not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_at: Option<TextOrNumber>,
    /// The wire type its wires take, by name or ID. Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<String>,
    /// The colour its wires take (`BU`, `GN/YE`, `Dark blue`). Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// The size its wires take, and the smallest they should have: mm² or AWG (`0.75`, `18 AWG`). Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smallest_size: Option<TextOrNumber>,
    /// How its lines are drawn, each part over its wire type's. Absent: as the wire type says.
    #[serde(default, skip_serializing_if = "LineLook::is_empty")]
    pub look: LineLook,
    /// The test pulse its nets carry where the output that gives it is not drawn. Only on a safety potential. Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<PulseParam>,
    /// What you say of it (`55-0-55, centre tapped`), one line; nothing reads it. Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A test pulse, as a potential names it.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PulseParam {
    /// Its name (`T1`).
    pub name: String,
    /// The device that sends it, by tag or ID (absent: not said).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// The project's wire numbering and label settings. No parameters reads them. Colours are IEC 60757 codes by
/// default; free text is allowed.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WiresettingsParams {
    /// How wires are numbered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<SchemeWord>,
    /// Digits of a wire number's sequence, 1 to 6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digits: Option<u64>,
    /// The prefix of wires of no potential.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unclassified_prefix: Option<String>,
    /// The whole potentials table, in the order of the phases: a potential left out goes, and so does a field left out of its row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potentials: Option<Vec<PotentialRowParam>>,
    /// How colours are written: code2 (BN, BU, GN/YE), code3 (BRN, BLU, GRN/YEL) or name (Brown,
    /// Blue, Green/Yellow).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour_style: Option<ColourWords>,
    /// Wire label height in mm, 0.5 to 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_height: Option<f64>,
    /// Which wires get a label: net (one label per net per page) or each (every wire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_rule: Option<wiring::LabelRule>,
    /// The shortest labelled wire in mm, 0 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_min_length: Option<f64>,
    /// What one wire number counts: net (every wire of a net shows the net's number) or
    /// conductor (every wire its own). Switching renumbers every net in the same edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_by: Option<wiring::NumberBy>,
    /// The one connection point where the project joins neutral to earth on purpose: its ID or its name (`-X1:4`). Empty:
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral_earth_bond: Option<String>,
}

ecad_model::word_enum! {
    /// How wires are numbered (`wiresettings`'s `scheme`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SchemeWord {
        /// `24V-07`: one sequence per prefix, project-wide.
        Potential,
        /// `24V-105.03`: one sequence per prefix and page.
        Page,
        /// `105C.1`: one sequence per prefix, page and column.
        #[strum(serialize = "page-column")]
        PageColumn,
    }
}

impl From<SchemeWord> for wiring::Scheme {
    fn from(w: SchemeWord) -> Self {
        match w {
            SchemeWord::Potential => wiring::Scheme::Potential,
            SchemeWord::Page => wiring::Scheme::Page,
            SchemeWord::PageColumn => wiring::Scheme::PageColumn,
        }
    }
}

impl From<wiring::Scheme> for SchemeWord {
    fn from(s: wiring::Scheme) -> Self {
        match s {
            wiring::Scheme::Potential => SchemeWord::Potential,
            wiring::Scheme::Page => SchemeWord::Page,
            wiring::Scheme::PageColumn => SchemeWord::PageColumn,
        }
    }
}

/// One row of the potentials table, as `wiresettings` shows it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PotentialSetting {
    /// The potential's name.
    pub name: wiring::PotentialName,
    /// The prefix of its wire numbers (none: no prefix).
    #[serde(default)]
    pub prefix: Option<wiring::NumberPrefix>,
    /// Whether its wires are numbered.
    pub numbered: bool,
    /// What feeds it (none: not known).
    pub supply: Option<ecad_model::connectivity::supply::Supply>,
    /// Whether that is the project's incoming supply, and changes with it.
    #[serde(default)]
    pub follows_incoming: bool,
    /// Whether the checks on supplies and joins count it.
    pub checked: bool,
    /// Whether its name is drawn past each open end of its lines.
    #[serde(default)]
    pub name_at_ends: bool,
    /// What it is in a circuit (none: not known, and Power walks it as one that feeds).
    pub kind: Option<wiring::PotentialKind>,
    /// The tag of the device typed as feeding it (none: not typed, or that device is gone).
    pub fed_by: Option<String>,
    /// What its own supply is protected at, in amperes (none: not typed, or it follows the incoming supply).
    #[serde(default)]
    pub protected_at: Option<ecad_model::geometry::units::Amps>,
    /// The ID of the wire type its wires take (none: not chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<String>,
    /// The colour its wires take (none: not chosen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<ecad_model::objects::wire::Colours>,
    /// The size its wires take, and the smallest they should have (none: not typed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smallest_size: Option<ecad_model::objects::wire::WireSize>,
    /// What it says of its lines over its wire type.
    #[serde(default, skip_serializing_if = "LineLook::is_empty")]
    pub look: LineLook,
    /// The test pulse its nets carry (none: not typed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<PulseParam>,
    /// What a person says of it (none: nothing typed).
    #[serde(default)]
    pub description: Option<wiring::PotentialText>,
}

/// The project's wire numbering and label settings (the label rule as resolved).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WiresettingsReply {
    /// How wires are numbered.
    pub scheme: SchemeWord,
    /// The project's own wire number (`{potential}.{page}-{n}`), used instead of `scheme`; `setdefault` with the key
    /// `wiring.number_pattern` sets it, and setting `scheme` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_pattern: Option<String>,
    /// How colours are written.
    pub colour_style: ColourWords,
    /// Wire label height in mm.
    pub label_height: f64,
    /// Which wires get a label.
    pub label_rule: wiring::LabelRule,
    /// The shortest labelled wire in mm.
    pub label_min_length: f64,
    /// Digits of a wire number's sequence.
    pub digits: usize,
    /// What one wire number counts.
    pub number_by: wiring::NumberBy,
    /// The connection point marked as the neutral and earth bond (`-X1:4`); left out when none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral_earth_bond: Option<String>,
    /// The prefix of wires of no potential (none: no prefix).
    #[serde(default)]
    pub unclassified_prefix: Option<wiring::NumberPrefix>,
    /// What feeds the mains potentials; `setdefault` with the key `wiring.incoming_supply` sets it, and the rows that
    /// follow it change with it.
    #[serde(default)]
    pub incoming: crate::wires::incoming::IncomingSetting,
    /// The potentials table.
    pub potentials: Vec<PotentialSetting>,
    /// What the change of a potential's wire does to the wires that take it, for each potential (empty: no wire changes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rewired: Vec<PotentialRewired>,
}
impl Reply for WiresettingsReply {}

/// `wiresettings`: read or change the wire numbering and label settings.
pub enum Wiresettings {}
impl Request for Wiresettings {
    const ID: &'static str = "wiresettings";
    type Params = WiresettingsParams;
    type Reply = WiresettingsReply;
}

// ---------------------------------------------------------------- renumberwires

/// Which wires `renumberwires` renumbers.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Only wires without a number (the default).
    Unnumbered,
    /// Every wire without a fixed number.
    All,
}

/// Numbers the wires, potential first, then page, then place (`wiring.number_order`): every wire of the project, or those
/// `wires` or `page` names. Fixed numbers never change unless `clear_fixed`. With `take_off` it takes numbers off instead.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RenumberwiresParams {
    /// Which wires (default "unnumbered").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    /// Clear and renumber: take every number off first, typed (fixed) ones too, then number every wire. Only with
    /// `scope` "all", or with `take_off`: the fixed ones come off too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_fixed: Option<bool>,
    /// Only these wires, and the others that show the same numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<Vec<WireId>>,
    /// Only the wires with an end on this page, and the others that show the same numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Take the automatic numbers off and give none. Refused while the project numbers wires as they are drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take_off: Option<bool>,
}

/// What `renumberwires` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RenumberwiresReply {
    /// How many nets were numbered, or lost their number.
    pub renumbered: usize,
    /// How many wires that is.
    pub wires: usize,
    /// How many fixed numbers there are among the wires asked for, left as they were.
    pub fixed_kept: usize,
}
impl Reply for RenumberwiresReply {}

/// `renumberwires`: number the wires.
pub enum Renumberwires {}
impl Request for Renumberwires {
    const ID: &'static str = "renumberwires";
    type Params = RenumberwiresParams;
    type Reply = RenumberwiresReply;
}

// ---------------------------------------------------------------- fixwirenumbers

/// Fixes the numbers wires show, so that renumbering leaves them alone, or frees them: each number stays as it is. A wire
/// with no number is left out. `wirenumber` gives a wire another number.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FixwirenumbersParams {
    /// The wires; the others that show the same numbers go with them.
    pub wires: Vec<WireId>,
    /// True fixes the numbers, false frees them.
    pub fixed: bool,
}

/// What `fixwirenumbers` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FixwirenumbersReply {
    /// How many numbers were fixed, or freed.
    pub numbers: usize,
}
impl Reply for FixwirenumbersReply {}

/// `fixwirenumbers`: keep the numbers of wires as they are, or let them go.
pub enum Fixwirenumbers {}
impl Request for Fixwirenumbers {
    const ID: &'static str = "fixwirenumbers";
    type Params = FixwirenumbersParams;
    type Reply = FixwirenumbersReply;
}

// ---------------------------------------------------------------- checks

/// The Checks rows, a page at a time, the rows a person ignored, the checks that are off and the potentials left out.
/// Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ChecksParams {
    /// Only these kinds of check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<String>>,
    /// At most this many (default 200, at most 2000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// Skip this many (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<usize>,
}

/// One page of the Checks rows.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ChecksReply {
    /// The open rows, in book order.
    pub checks: Vec<CheckRow>,
    /// How many open rows there are in all.
    pub total: usize,
    /// The rows a person ignored, with why, on the first page only: they are in no count and hold no release.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<IgnoredCheck>,
    /// The checks turned off (`checkrules`), so nothing says whether they would find anything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// The potentials left out of the checks on supplies and joins (`wiresettings`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub potentials_not_checked: Vec<String>,
    /// The `after` of the next page (absent: this is the last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl Reply for ChecksReply {}

/// An ignored row.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct IgnoredCheck {
    #[serde(flatten)]
    pub row: CheckRow,
    /// Why it is ignored, when a reason was given.
    pub reason: Option<String>,
}

/// `checks`: the Checks rows.
pub enum Checks {}
impl Request for Checks {
    const ID: &'static str = "checks";
    type Params = ChecksParams;
    type Reply = ChecksReply;
}

// ---------------------------------------------------------------- the commands

impl Generic for Nets {
    const TITLE: &'static str = "List Nets";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: NetsParams, cx: &mut Cx<'_>) -> Result<Outcome<NetsReply>, CmdError> {
        let q = rules::NetsQuery {
            page: p.page,
            choice: NetChoice { conductor: p.wire, connection_point: p.connection_point, number: p.number },
            all: p.all.unwrap_or(false),
            limit: p.limit.unwrap_or(rules::DEFAULT_LIMIT).clamp(1, rules::MAX_LIMIT),
            after: p.after,
        };
        let found = rules::nets(cx.doc, &q)?;
        Ok(Outcome::answer(NetsReply { nets: found.nets, next: found.next }))
    }
}

impl Generic for Net {
    const TITLE: &'static str = "Show Net";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: NetParams, cx: &mut Cx<'_>) -> Result<Outcome<NetReply>, CmdError> {
        let choice = NetChoice { conductor: p.wire, connection_point: p.connection_point, number: p.number };
        Ok(Outcome::answer(rules::net(cx.doc, &choice)?))
    }
}

impl Generic for Wirenumber {
    const TITLE: &'static str = "Edit Wire Number";

    fn check(p: &WirenumberParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        if p.value.is_none() && p.fixed.is_none() {
            return Err(CmdError::refused("`value` (text, or null) is required"));
        }
        if let Some(Some(v)) = &p.value {
            wiring::valid_number(v).map_err(|e| CmdError::refused(e.to_string()))?;
        }
        Ok(())
    }

    fn run(p: WirenumberParams, cx: &mut Cx<'_>) -> Result<Outcome<WirenumberReply>, CmdError> {
        Self::check(&p, cx.registry)?;
        let choice = NetChoice { conductor: p.wire, connection_point: p.connection_point, number: p.number };
        // `fixed` alone (the Properties panel's Fixed box): fix the net's current number, or
        // release it.
        let value = match (p.value, p.fixed) {
            (Some(v), _) => Some(v),
            (None, Some(false)) => Some(None),
            _ => None,
        };
        let value = match value {
            Some(Some(v)) => Some(Some(wiring::valid_number(&v).map_err(|e| CmdError::refused(e.to_string()))?)),
            other => other,
        };
        let conflict = p.conflict.map(|c| match c {
            ConflictParam::Swap => Conflict::Swap,
            ConflictParam::Another => Conflict::Another,
            ConflictParam::Merge => Conflict::Merge,
        });
        let doc = cx.doc;
        let value = match value {
            Some(v) => v,
            None => Some(wiring::valid_number(&rules::current_number(doc, &choice)?)?),
        };
        let done = rules::wirenumber(doc, cx.ids, cx.plain.clone(), &choice, value.as_deref(), conflict)?;
        let (ops, label) = done.ops();
        let (ops, label) = (ops.to_vec(), label);
        let reply = match done {
            Numbered::Released { ops, number, conductors } if ops.is_empty() => {
                WirenumberReply { changed: Some(false), ..WirenumberReply::of(number, false, conductors) }
            }
            Numbered::Released { number, conductors, .. } => WirenumberReply::of(number, false, conductors),
            Numbered::Fixed { number, conductors, .. } | Numbered::Another { number, conductors, .. } => {
                WirenumberReply::of(number, true, conductors)
            }
            Numbered::Swapped { number, conductors, swapped, .. } => {
                WirenumberReply { swapped: Some(swapped), ..WirenumberReply::of(number, true, conductors) }
            }
            Numbered::Merged { number, continuations, .. } => WirenumberReply {
                number,
                fixed: true,
                wires: None,
                changed: None,
                swapped: None,
                merged: Some(true),
                continuations: Some(continuations),
            },
        };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}

impl Generic for Potential {
    const TITLE: &'static str = "Set Potential";

    fn run(p: PotentialParams, cx: &mut Cx<'_>) -> Result<Outcome<PotentialReply>, CmdError> {
        let value = match p.value.flatten() {
            Some(v) => wiring::valid_text("potential", Some(&v)).map_err(|e| CmdError::refused(e.to_string()))?,
            None => None,
        };
        let named = match (p.wire, p.wires, p.line) {
            (Some(c), None, None) => Ok(vec![c]),
            (None, Some(wires), None) => Ok(wires.0),
            (None, None, Some(r)) => Err(r),
            _ => return Err(CmdError::input("Give one of `wire`, `wires` or `line`.")),
        };
        let (ops, conductors, named) = match named {
            Ok(named) => {
                let (ops, wires) = rules::potential(cx.doc, &named, value.as_deref())?;
                (ops, wires.len(), named)
            }
            Err(r) => {
                let (ops, n, wire) = rules::line_potential(cx.doc, r, value.as_deref())?;
                (ops, n, wire.into_iter().collect())
            }
        };
        let wire = named.first().copied();
        let follow = rules::follow(cx.doc, &named, &ops);
        // The number is read after the transaction (the numbering pass runs in it): a change is said in words.
        let before = wire.and_then(|c| rules::number_of(cx.doc, c));
        if ops.is_empty() {
            return Ok(Outcome::answer(PotentialReply { potential: value, wires: conductors, number: before, follow, message: None }));
        }
        Ok(Outcome::edit_then("Set potential", ops, move |doc| {
            let number = wire.and_then(|c| rules::number_of(doc, c));
            let message = rules::renumber_words(before.as_deref(), number.as_deref(), value.as_deref());
            PotentialReply { potential: value, wires: conductors, number, follow, message }
        })
        .echo_message())
    }
}

impl Generic for Wiretype {
    const TITLE: &'static str = "Wire Type";

    fn run(p: WiretypeParams, cx: &mut Cx<'_>) -> Result<Outcome<WiretypeReply>, CmdError> {
        let value = p.value.flatten();
        let which = match (p.wire, p.net, p.wires.map(|b| b.0)) {
            (Some(c), None, None) => Wires::One(c),
            (None, Some(c), None) => Wires::Net(c),
            (None, None, Some(v)) => Wires::Many(v),
            _ => return Err(CmdError::input("Give one of `wire`, `net` or `wires`.")),
        };
        let done = rules::wire_type(cx.doc, cx.ids, which, value.as_deref())?;
        let reply = WiretypeReply { changed: !done.ops.is_empty(), wires: done.wires, wire_type: done.wire_type.map(|i| i.text()) };
        Ok(Outcome::edit_if_any(done.label, done.ops, reply))
    }
}

impl Generic for Wiresettings {
    const TITLE: &'static str = "Wire Settings";

    fn run(p: WiresettingsParams, cx: &mut Cx<'_>) -> Result<Outcome<WiresettingsReply>, CmdError> {
        let rows = p
            .potentials
            .map(|rows| {
                rows.into_iter()
                    .map(|r| {
                        let mut kind = r.kind;
                        let supply = match r.supply {
                            None => None,
                            Some(SupplyInput::Fields(s)) => Some(s),
                            Some(SupplyInput::Text(t)) if crate::devices::supply::is_zero(cx.doc, &t) => {
                                kind = Some(wiring::PotentialKind::Dc0V);
                                None
                            }
                            Some(SupplyInput::Text(t)) => Some(
                                crate::devices::supply::read(&t)
                                    .map_err(|e| CmdError::refused(format!("{}: '{t}' does not read: {e}", r.name.trim())))?,
                            ),
                        };
                        let fed_by = match r.fed_by.as_deref().map(str::trim) {
                            None | Some("") => None,
                            Some(t) => Some(crate::devices::tags::device_named(cx.doc, t)?),
                        };
                        let protected_at = match r.protected_at.as_ref().map(TextOrNumber::text) {
                            Some(t) if !t.trim().is_empty() => {
                                crate::wires::incoming::read_amps(&t).map_err(|e| CmdError::refused(format!("{}: {e}", r.name.trim())))?
                            }
                            _ => None,
                        };
                        let row = |e: CmdError| CmdError::refused(format!("{}: {e}", r.name.trim()));
                        let typed = |t: &Option<String>| t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
                        let wire_type =
                            typed(&r.wire_type).map(|t| crate::styles::find(cx.doc, &crate::styles::wire::CATALOGUE, &t)).transpose().map_err(row)?;
                        let colours = typed(&r.colour).map(|t| crate::wires::minimum::read_colour(&t)).transpose().map_err(row)?;
                        let size = r.smallest_size.as_ref().map(TextOrNumber::text).filter(|t| !t.trim().is_empty());
                        let smallest_size = size.map(|t| crate::wires::minimum::read(&t)).transpose().map_err(row)?;
                        let test_pulse = match &r.test_pulse {
                            None => None,
                            Some(p) => Some(TestPulse {
                                name: crate::devices::commands::test_pulse::pulse_name(&p.name)?,
                                from: typed(&p.from).map(|t| crate::devices::tags::device_named(cx.doc, &t)).transpose()?,
                            }),
                        };
                        Ok(PotentialRow {
                            protected_at,
                            wire_type,
                            colours,
                            smallest_size,
                            look: r.look,
                            test_pulse,
                            name: r.name,
                            prefix: r.prefix,
                            numbered: r.numbered,
                            supply,
                            follows_incoming: r.follows_incoming.unwrap_or(false),
                            checked: r.checked.unwrap_or(true),
                            name_at_ends: r.name_at_ends.unwrap_or(false),
                            kind,
                            fed_by,
                            description: r.description.unwrap_or_default(),
                        })
                    })
                    .collect::<Result<Vec<_>, CmdError>>()
            })
            .transpose()?;
        let neutral_earth_bond = match p.neutral_earth_bond.as_deref().map(str::trim) {
            None => None,
            Some("") => Some(None),
            Some(t) => Some(Some(crate::devices::tags::point_named(cx.doc, t)?)),
        };
        let change = WireSettingsChange {
            neutral_earth_bond,
            scheme: p.scheme.map(wiring::Scheme::from),
            digits: p.digits,
            colour_style: p.colour_style,
            label_height: p.label_height,
            label_rule: p.label_rule,
            label_min_length: p.label_min_length,
            number_by: p.number_by,
            unclassified_prefix: p.unclassified_prefix,
            potentials: rows,
        };
        if change == WireSettingsChange::default() {
            return Ok(Outcome::answer(rules::settings(cx.doc, cx.registry)));
        }
        let pattern = cx.doc.display().get(NUMBER_PATTERN_KEY).filter(|_| change.scheme.is_some()).cloned();
        let before = cx.doc.settings().clone();
        let after = rules::wire_settings(&before, crate::wires::incoming::chosen(cx.doc).0, &change)?;
        super::potentials::removed_rows(cx.doc, &after)?;
        let rewiring = cx.derived.before_rewiring(cx.doc, &after);
        let mut ops = if after != before { vec![Op::SetProjectSettings { before, after }] } else { Vec::new() };
        // A scheme chosen is the one used: the project's own pattern goes.
        ops.extend(pattern.map(|p| Op::SetProperty { object: ObjectRef::Project, key: NUMBER_PATTERN_KEY.into(), before: Some(p), after: None }));
        let registry = cx.registry;
        Ok(Outcome::edit_then("Wire settings", ops, move |doc| WiresettingsReply {
            rewired: rewiring.map(|r| r.rewired(doc)).unwrap_or_default(),
            ..rules::settings(doc, registry)
        }))
    }
}

impl Generic for Renumberwires {
    const TITLE: &'static str = "Renumber Wires";

    fn run(p: RenumberwiresParams, cx: &mut Cx<'_>) -> Result<Outcome<RenumberwiresReply>, CmdError> {
        let all = p.scope == Some(Scope::All);
        let clear = p.clear_fixed.unwrap_or(false);
        let off = p.take_off.unwrap_or(false);
        if off && p.scope.is_some() {
            return Err(CmdError::input("`take_off` gives no numbers: leave `scope` out."));
        }
        if clear && !all && !off {
            return Err(CmdError::input("`clear_fixed` clears every number: give `scope` \"all\" with it."));
        }
        let doc = cx.doc;
        let only = match (p.wires, p.page) {
            (Some(_), Some(_)) => return Err(CmdError::input("Give `wires` or `page`, not both.")),
            (Some(wires), None) => {
                if let Some(w) = wires.iter().find(|w| !doc.wires().contains_key(w)) {
                    return Err(CmdError::not_found("wire", format!("No wire {}.", w.hex())));
                }
                Some(wires.into_iter().collect())
            }
            (None, Some(page)) => {
                if !doc.pages().contains_key(&page) {
                    return Err(CmdError::NotFound(ecad_model::Noun::Page));
                }
                Some(rules::wires_on(doc, page))
            }
            (None, None) => None,
        };
        let only = only.as_ref();
        if clear && !off && only.is_some() {
            return Err(CmdError::input("`clear_fixed` with `scope` \"all\" clears every number: leave `wires` and `page` out."));
        }
        let (ops, renumbered) = if off {
            rules::take_off(doc, only, clear)?
        } else if clear {
            rules::renumber_cleared(doc)
        } else {
            rules::renumber(doc, all, only)
        };
        let fixed_kept = if clear { 0 } else { rules::numbers(doc, only).fixed };
        let label = match (off, all) {
            (true, _) => "Take wire numbers off",
            (_, true) => "Renumber wires",
            _ => "Number wires",
        };
        let reply = RenumberwiresReply { renumbered, wires: ops.len(), fixed_kept };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}

impl Generic for Fixwirenumbers {
    const TITLE: &'static str = "Fix Wire Numbers";

    fn run(p: FixwirenumbersParams, cx: &mut Cx<'_>) -> Result<Outcome<FixwirenumbersReply>, CmdError> {
        if let Some(w) = p.wires.iter().find(|w| !cx.doc.wires().contains_key(w)) {
            return Err(CmdError::not_found("wire", format!("No wire {}.", w.hex())));
        }
        let (ops, numbers) = rules::fix_numbers(cx.doc, &p.wires.into_iter().collect(), p.fixed);
        Ok(Outcome::edit_if_any(if p.fixed { "Fix wire numbers" } else { "Free wire numbers" }, ops, FixwirenumbersReply { numbers }))
    }
}

impl Generic for Checks {
    const TITLE: &'static str = "Checks";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn check(p: &ChecksParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        for k in p.kinds.iter().flatten() {
            if crate::checks::Kind::parse(k).is_none() {
                return Err(CmdError::refused(format!("unknown check kind {k:?}")));
            }
        }
        Ok(())
    }

    fn run(p: ChecksParams, cx: &mut Cx<'_>) -> Result<Outcome<ChecksReply>, CmdError> {
        Self::check(&p, cx.registry)?;
        let kinds: Option<BTreeSet<_>> = p.kinds.map(|words| words.iter().filter_map(|k| crate::checks::Kind::parse(k)).collect());
        let limit = p.limit.unwrap_or(crate::checks::DEFAULT_LIMIT).clamp(1, crate::checks::MAX_LIMIT);
        let after = p.after.unwrap_or(0);
        let asked = |k: crate::checks::Kind| kinds.as_ref().is_none_or(|kinds| kinds.contains(&k));
        let kept = cx.derived.checks(cx.doc, cx.tolerance);
        let mut all = crate::checks::Listed { open: kept.rows().cloned().collect(), ignored: kept.ignored().collect() };
        all.sort(cx.doc);
        let mut places = ecad_model::naming::numbering::Places::new(cx.doc);
        let rows: Vec<_> = all.open.into_iter().filter(|c| asked(c.kind)).collect();
        let ignored = all.ignored.into_iter().filter(|r| after == 0 && asked(r.check.kind));
        let ignored = ignored.take(crate::checks::MAX_LIMIT).map(|r| IgnoredCheck { row: r.check.row(&mut places), reason: r.reason }).collect();
        let off = crate::checks::choice::off(cx.doc).into_iter().filter(|k| asked(*k)).map(|k| k.name().to_string()).collect();
        let potentials_not_checked = crate::checks::choice::potentials_left_out(cx.doc).iter().map(ToString::to_string).collect();
        let checks = rows.iter().skip(after).take(limit).map(|c| c.row(&mut places)).collect();
        let next = (rows.len() > after + limit).then_some(after + limit);
        Ok(Outcome::answer(ChecksReply { checks, total: rows.len(), ignored, off, potentials_not_checked, next }))
    }
}
