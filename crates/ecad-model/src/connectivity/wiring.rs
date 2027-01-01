//! Wire numbers, potentials and conductor label texts.
//!
//! The net carries the wire number; it is stored on every conductor of the net as the conductor
//! property [`WIRE_NUMBER`](super::WIRE_NUMBER) (wire numbers are stable labels people mark on real
//! wires, so they are user data, not derived state). The **numbering pass** ([`assign`]) runs
//! inside every ECAD commit, after the command's own ops, on the nets the transaction touched only,
//! and returns `SetProperty` ops for the same transaction. It never runs on undo, redo, replay or
//! open.
//!
//! # Rules, per touched net, in order of its lowest conductor ID
//! | Situation | Result |
//! | --- | --- |
//! | New net (no conductor carries a number) | the next free number of its scope |
//! | Wire added to a numbered net | it gets the net's number |
//! | Merge, both automatic | the lower number wins, one of the net's own potential before any other ([`kept_of`]) |
//! | Merge, one fixed | the fixed number wins, written fixed on all |
//! | Merge, two different fixed | nothing is rewritten (a Checks error); the net shows the lower |
//! | Split, automatic | the part with more conductors keeps it (tie: the part first in drawing order); the other gets the next free |
//! | Split, fixed | both keep it (a Checks error) |
//! | Its potential changed and the automatic number has another prefix | the next free of the new potential |
//! | A terminal block it runs through is numbered `new_number` | the wires on the block's clamp 2 take a number of their own, from the potential's sequence |
//! | Settings changed | nothing until Renumber Wires, except `wiring.number_by` (below) |
//!
//! A project may write numbers its own way instead of by a scheme: [`NumberPattern`], `wiring.number_pattern`.
//!
//! **Automatic numbering** is the project property `wiring.number_auto` (absent: off; [`Numbering`]). Off, the pass
//! never hands out a number: where a rule above says "the next free", the group is left unnumbered instead (its
//! automatic number cleared), and a new net stays unnumbered until a numbering run ([`renumber`]). A wire joining a
//! numbered net still takes the net's number, and fixed numbers follow their rules either way.
//!
//! **Cable cores** carry wire numbers only when `wiring.number_cores` is on: off (the default), [`units`] leaves every
//! core out, so neither the pass nor a run numbers it, a net made only of cores has no number, and the pass takes the
//! automatic number off a core in a net it touches (a wire that became a core). A typed (fixed) number stays.
//!
//! `wiring.number_by` says what one number counts: per net (the rules above), or
//! per conductor, where each wire of a net is its own group ([`units`]) in net order and the
//! rules apply to each group alone. Switching it renumbers every net in the same edit, keeping
//! each number on the group that ranks first for it.
//!
//! This module reads the document and returns ops; it changes nothing itself.

use crate::connectivity::number_pattern::NumberPattern;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::Document;
use crate::connectivity::{self, NetData, NetKey, Node, split_number};
use crate::document::op::Op;
use crate::geometry::colour::ColourWords;
use crate::naming::id::{PageId, WireId};
use crate::naming::text::Text;
use crate::objects::styles::wire::LineLook;
use crate::objects::wire::{Colours, NumberKind, WireNumber};

pub use crate::connectivity::{POTENTIAL as POTENTIAL_KEY, WIRE_NUMBER as WIRE_NUMBER_KEY};

/// Wire property: the colour shown on its label (`BU`, IEC 60757; free text allowed).
pub const COLOUR: &str = "colour";
/// Longest wire number, cross-section, colour, potential name or number prefix, in characters.
pub const MAX_VALUE_CHARS: usize = 24;

/// A potential's name in the potentials table (`L1`, `24V`).
pub type PotentialName = Text<MAX_VALUE_CHARS>;
/// The text automatic wire numbers start with (`L1-`, `PE`).
pub type NumberPrefix = Text<MAX_VALUE_CHARS>;

/// How automatic wire numbers are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Scheme {
    /// `{p}{n}`, sequence per prefix, project-wide (`24V-07`).
    #[default]
    #[serde(rename = "potential")]
    Potential,
    /// `{p}{page}.{n}`, sequence per prefix and page (`24V-105.03`).
    #[serde(rename = "page")]
    Page,
    /// `{p}{page}{col}.{k}`, sequence per prefix, page and column (`105C.1`).
    #[serde(rename = "page-column")]
    PageColumn,
}

impl Scheme {
    /// The written name (`potential`, `page`, `page-column`).
    pub fn name(self) -> &'static str {
        match self {
            Scheme::Potential => "potential",
            Scheme::Page => "page",
            Scheme::PageColumn => "page-column",
        }
    }

    /// The scheme a name gives, case-insensitively.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "potential" => Some(Scheme::Potential),
            "page" => Some(Scheme::Page),
            "page-column" | "pagecolumn" | "page_column" => Some(Scheme::PageColumn),
            _ => None,
        }
    }
}

fn yes() -> bool {
    true
}

/// One row of the potentials table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct PotentialDef {
    /// Its id: what wires, routes and wire types store ([`WiringSettings::new_potential_id`]). Renaming the row keeps it.
    #[merge(target)]
    pub id: crate::naming::id::PotentialId,
    pub name: PotentialName,
    /// The number prefix; `None` numbers this potential's nets with no prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<NumberPrefix>,
    /// `false`: every net of this potential is numbered with the prefix alone, shared and exempt
    /// from the duplicate check (`PE`).
    pub numbered: bool,
    /// What feeds it, when known: filled in from its name when it is made ([`super::potential_names`]), then as typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<super::supply::Supply>,
    /// Its supply is the project's incoming one and changes with it, whatever voltage that is; left out when its supply is
    /// its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[merge(label = "follows the incoming supply")]
    pub follows_incoming: bool,
    /// `false`: left out of the checks on supplies and joins; left out of the file when it is checked.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub checked: bool,
    /// Its name is drawn past each open end of its lines; left out of the file when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[merge(label = "name at open ends")]
    pub name_at_ends: bool,
    /// What it is in a circuit, when typed: a load list is walked only from one that feeds ([`PotentialKind::feeds`]) and
    /// from one with no kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<PotentialKind>,
    /// The device that feeds it, when typed: nets of this potential that reach no source on their own
    /// wires are fed by it. A device since deleted feeds nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "fed by")]
    pub fed_by: Option<crate::DeviceId>,
    /// What the protective device ahead of its own supply is rated, when typed: what comes from it is sized for that up to
    /// the first protective device drawn. One that follows the incoming supply goes by that one's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "protected at")]
    pub protected_at: Option<crate::geometry::units::Amps>,
    /// The wire type its wires take, when chosen. A wire's own comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<crate::StyleRef>,
    /// The colour its wires take, when chosen. A wire's own comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "colour")]
    pub colours: Option<Colours>,
    /// The size its wires take, and the smallest they should have, when typed. A wire's own comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smallest_size: Option<crate::objects::wire::WireSize>,
    /// How its wires are drawn, each part it says over its wire type's.
    #[serde(default, skip_serializing_if = "LineLook::is_empty")]
    #[merge(nested)]
    pub look: LineLook,
    /// The test pulse a safety potential carries, where the output that gives it is not drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_pulse: Option<crate::objects::test_pulse::TestPulse>,
    /// What a person says of it (`55-0-55, centre tapped`): shown in the table, read for nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<PotentialText>,
}

/// What a person says of a potential, one line.
pub type PotentialText = crate::naming::text::Text<255>;

impl PotentialDef {
    /// Whether it carries current back to its supply, by its kind.
    pub fn goes_back(&self) -> bool {
        self.kind.is_some_and(PotentialKind::goes_back)
    }

    /// Whether it feeds, as far as is known: its kind does, or it has none.
    pub fn may_feed(&self) -> bool {
        self.kind.is_none_or(PotentialKind::feeds)
    }
}

crate::word_enum! {
    /// What a potential is in a circuit. Whether a phase, a control or a safety potential is AC or DC is its supply's to say.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PotentialKind {
        /// It carries an AC supply out to loads (`L1`).
        Phase,
        /// It carries an AC supply's current back (`N`).
        Neutral,
        /// The positive side of a DC supply (`24V`).
        DcPlus,
        /// The negative side of a DC supply (`-10V`). Its volts are signed, against the supply's return.
        DcMinus,
        /// It carries a DC supply's current back (`0V`).
        #[strum(serialize = "dc_0v")]
        Dc0V,
        /// Protective or functional earth (`PE`): it carries no load current.
        Earth,
        /// Protective earth and neutral in one conductor (`PEN`, IEC 60445): earth, and it carries an AC supply's current back.
        Pen,
        /// It feeds a control circuit.
        Control,
        /// It carries a signal: in no load list and no volt drop, and never a source.
        Signal,
        /// It feeds a safety circuit.
        Safety,
        /// None of these: its description says what it is. It is read as one with no kind.
        Custom,
    }
}

impl PotentialKind {
    /// Whether it carries current out to loads.
    pub fn feeds(self) -> bool {
        match self {
            PotentialKind::Phase | PotentialKind::DcPlus | PotentialKind::DcMinus | PotentialKind::Control | PotentialKind::Safety => true,
            // As far as is known, as with no kind.
            PotentialKind::Custom => true,
            PotentialKind::Neutral | PotentialKind::Dc0V | PotentialKind::Earth | PotentialKind::Pen | PotentialKind::Signal => false,
        }
    }

    /// Whether it carries current back to its supply: a neutral, a DC 0 V or a PEN.
    pub fn goes_back(self) -> bool {
        matches!(self, PotentialKind::Neutral | PotentialKind::Dc0V | PotentialKind::Pen)
    }

    /// Whether it is earth: a protective or functional one, or a PEN.
    pub fn is_earth(self) -> bool {
        matches!(self, PotentialKind::Earth | PotentialKind::Pen)
    }
}

/// The defaults-registry key choosing the wire type for the project or the
/// standard. A wire's own type is its field [`crate::objects::wire::Wire::wire_type`].
pub const WIRE_TYPE: &str = "wire.type";

/// A colour as labels write it in `words`: a known colour (any form, any case) in those words;
/// anything else (free text) as typed.
pub fn colour_text(words: ColourWords, value: &str) -> String {
    let v = value.trim();
    match Colours::parse(v) {
        Some(c) => c.shown(words),
        None => v.to_string(),
    }
}

crate::word_enum! {
    /// What one wire number counts, the project setting `wiring.number_by`:
    /// every wire of a net shows the net's number (potential numbering), or every wire its own.
    /// The number's text follows the scheme either way.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum NumberBy {
        /// One number per net (today's behaviour).
        #[default]
        Net,
        /// One number per conductor.
        Conductor,
    }
}

impl NumberBy {
    /// Whether it is the default, per net (left out of the file).
    pub fn is_net(&self) -> bool {
        *self == NumberBy::Net
    }
}

/// Project wiring settings: `ProjectSettings.wiring`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WiringSettings {
    pub scheme: Scheme,
    /// Digits the sequence is padded to (1-6; the `page-column` scheme does not pad), when the
    /// project chose (`None` follows the built-in, [`WiringSettings::digits`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digits: Option<u8>,
    /// The prefix of a net with no potential; `None` numbers it with no prefix (`07`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unclassified_prefix: Option<NumberPrefix>,
    /// The potentials. Their order here is the order of the phases (`L1`, `L2`, `L3`): a list shown sorted never changes it.
    pub potentials: Vec<PotentialDef>,
    /// How label colours are written, when the project chose (`None` follows the
    /// built-in, [`WiringSettings::colour_style`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour_style: Option<ColourWords>,
    /// Text height of conductor labels, millimetres, when the project chose one
    /// (`None` follows the built-in, the registry's `text.wire_label.height`; a chosen value is kept
    /// even when it equals the built-in). Read through the registry, which keeps it in range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_height: Option<f64>,
    /// Which wires get a label, when the project chose (`None` follows the registry's
    /// `wiring.label_rule`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_rule: Option<LabelRule>,
    /// With `each`, the shortest labelled wire (its longest segment),
    /// millimetres, in [`LABEL_MIN_LENGTHS`], when the project chose one (`None`
    /// follows the registry's `wiring.label_min_length`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_min_length: Option<f64>,
    /// What one wire number counts: per net, or per conductor.
    #[serde(skip_serializing_if = "NumberBy::is_net")]
    pub number_by: NumberBy,
    /// The one connection point where the project joins neutral to earth on purpose, when one is marked. A point since
    /// deleted marks nothing ([`WiringSettings::bond`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neutral_earth_bond: Option<crate::ConnectionPointId>,
}

crate::word_enum! {
    /// Which wires get a conductor label: the project setting `wiring.label_rule`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum LabelRule {
        /// One label per net per page.
        #[default]
        Net,
        /// A label on every wire long enough.
        Each,
    }
}
crate::word_enum! {
    /// How a conductor label is drawn: all of it in one run above the wire, or inline, its number in a box across the
    /// wire and its size and colour beside the box. The project's `wiring.label_form`, which a wire
    /// type may override, and a line its type.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum LabelForm {
        /// One run above (or beside) the wire: `L1-04 2.5 BN`.
        #[default]
        Above,
        /// The number in a box across the wire, size and colour beside it.
        Inline,
    }
}

/// The shortest labelled wire lengths a project may set, millimetres.
pub const LABEL_MIN_LENGTHS: std::ops::RangeInclusive<f64> = 0.0..=100.0;

/// The label heights a project may set, millimetres.
pub const LABEL_HEIGHTS: std::ops::RangeInclusive<f64> = 0.5..=10.0;

/// The words of the colour setting ([`ColourWords`]): `code2`, `code3`, `name`.
pub const COLOUR_STYLE_WORDS: &[&str] = <ColourWords as crate::naming::words::Word>::WORDS;
/// The most digits a sequence is padded to.
pub const MAX_DIGITS: u8 = 6;

/// Project property: whether drawing wires numbers them (yes/no; absent is no). See [`Numbering`].
pub const NUMBER_AUTO_KEY: &str = "wiring.number_auto";
/// Project property: whether cable cores carry wire numbers (yes/no; absent is no). See [`Numbering`].
pub const NUMBER_CORES_KEY: &str = "wiring.number_cores";
/// Project property: where a numbering run goes on a page ([`NumberOrder`]; absent is `columns`).
pub const NUMBER_ORDER_KEY: &str = "wiring.number_order";

crate::word_enum! {
    /// Where a numbering run goes on a page, after the potential and the page: the project's `wiring.number_order`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum NumberOrder {
        /// Down each column of the frame grid (top to bottom), then the next column to the right.
        #[default]
        Columns,
        /// Along each row of the frame grid (left to right), then the next row down.
        Rows,
    }
}

/// How a project gives wire numbers: its three numbering properties, read together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Numbering {
    /// Drawing a wire numbers it ([`NUMBER_AUTO_KEY`]); off, only a numbering run or a typed number does.
    pub auto: bool,
    /// Cable cores carry wire numbers ([`NUMBER_CORES_KEY`]).
    pub cores: bool,
    /// The run's order on a page ([`NUMBER_ORDER_KEY`]).
    pub order: NumberOrder,
}

impl Numbering {
    /// The project's numbering properties; a value that does not read is absent (off, `columns`).
    pub fn of(doc: &Document) -> Numbering {
        let flag = |k: &str| doc.display.get(k).and_then(|v| crate::naming::words::flag(v.as_str())).unwrap_or(false);
        let order = doc.display.get(NUMBER_ORDER_KEY).and_then(|v| <NumberOrder as crate::Word>::parse(v.as_str().trim())).unwrap_or_default();
        Numbering { auto: flag(NUMBER_AUTO_KEY), cores: flag(NUMBER_CORES_KEY), order }
    }
}

/// The id a default-table row named `name` has (a built-in wire type names its potential by it).
pub fn default_potential_id(name: &str) -> crate::naming::id::PotentialId {
    named_id(name, 0)
}

/// The id made from potential name `name` and `salt` (FNV-1a, 128 bits): [`WiringSettings::new_potential_id`].
fn named_id(name: &str, salt: u32) -> crate::naming::id::PotentialId {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let mut h = OFFSET;
    for b in name.trim().bytes().chain(salt.to_le_bytes()) {
        h ^= u128::from(b);
        h = h.wrapping_mul(PRIME);
    }
    crate::naming::id::PotentialId(h)
}

fn row(name: PotentialName, prefix: NumberPrefix, numbered: bool) -> PotentialDef {
    let said = super::potential_names::said_by(name.as_str());
    PotentialDef {
        id: named_id(name.as_str(), 0),
        name,
        prefix: Some(prefix),
        numbered,
        supply: said.supply,
        follows_incoming: said.kind == Some(PotentialKind::Pen),
        checked: true,
        name_at_ends: false,
        kind: said.kind,
        fed_by: None,
        protected_at: None,
        wire_type: None,
        colours: None,
        smallest_size: None,
        look: LineLook::default(),
        test_pulse: None,
        description: None,
    }
}

/// The wire type the potentials of a new project name: the built-in one, with no figures.
pub const PANEL_WIRE: &str = "panel";

/// The default potentials table (IEC 60445 and 60204-1 practice), each with the kind and the voltage its name says, and the
/// wire its nets take: the panel wire ([`PANEL_WIRE`]) in the usual colour and size, a mains line drawn thicker and in ink.
pub fn default_potentials() -> Vec<PotentialDef> {
    use crate::geometry::colour::ConductorColour::{Black, Blue, Brown, Green, Grey, Yellow};
    use crate::geometry::units::{Mm, Mm2};
    use crate::objects::styles::wire::LineColour;
    use crate::objects::wire::WireSize;
    let wired = |row: PotentialDef, colours: Vec<_>, mm2: f64, look: LineLook| PotentialDef {
        wire_type: Some(crate::StyleRef::Builtin(PANEL_WIRE.into())),
        colours: Colours::new(colours),
        smallest_size: Some(WireSize::Mm2(Mm2(mm2))),
        look,
        ..row
    };
    let mains = |row, colour| {
        let look = LineLook { line_colour: Some(LineColour::Ink), line_weight: Some(Mm(0.35)), ..LineLook::default() };
        wired(row, vec![colour], 2.5, look)
    };
    let fine = |row| wired(row, vec![Blue], 0.5, LineLook::default());
    vec![
        mains(row(crate::text!(PotentialName, "L"), crate::text!(NumberPrefix, "L-"), true), Brown),
        mains(row(crate::text!(PotentialName, "L1"), crate::text!(NumberPrefix, "L1-"), true), Brown),
        mains(row(crate::text!(PotentialName, "L2"), crate::text!(NumberPrefix, "L2-"), true), Black),
        mains(row(crate::text!(PotentialName, "L3"), crate::text!(NumberPrefix, "L3-"), true), Grey),
        mains(row(crate::text!(PotentialName, "N"), crate::text!(NumberPrefix, "N-"), true), Blue),
        wired(row(crate::text!(PotentialName, "PE"), crate::text!(NumberPrefix, "PE"), false), vec![Green, Yellow], 2.5, LineLook::default()),
        fine(row(crate::text!(PotentialName, "24V"), crate::text!(NumberPrefix, "24V-"), true)),
        fine(row(crate::text!(PotentialName, "0V"), crate::text!(NumberPrefix, "0V-"), true)),
    ]
}

impl Default for WiringSettings {
    fn default() -> Self {
        Self {
            scheme: Scheme::default(),
            digits: None,
            unclassified_prefix: None,
            potentials: default_potentials(),
            colour_style: None,
            label_height: None,
            label_rule: None,
            label_min_length: None,
            number_by: NumberBy::Net,
            neutral_earth_bond: None,
        }
    }
}

impl WiringSettings {
    /// The connection point marked as the neutral and earth bond, while it is in `doc`.
    pub fn bond(&self, doc: &crate::Document) -> Option<crate::ConnectionPointId> {
        self.neutral_earth_bond.filter(|t| doc.connection_points().contains_key(t))
    }

    /// The row with id `id`.
    pub fn by_id(&self, id: crate::naming::id::PotentialId) -> Option<&PotentialDef> {
        self.potentials.iter().find(|p| p.id == id)
    }

    /// The name of the row with id `id`; `?` for an id no row has.
    pub fn potential_name(&self, id: crate::naming::id::PotentialId) -> String {
        self.by_id(id).map_or_else(|| "?".to_string(), |p| p.name.as_str().to_string())
    }

    /// The id a new row named `name` takes: made from the name (FNV-1a, 128 bits), so two branches that each add the
    /// same potential make the same row and a merge keeps one; while an existing row (one renamed since) holds it, a
    /// counter is mixed in. Stored once made: renaming the row keeps it.
    pub fn new_potential_id(&self, name: &str) -> crate::naming::id::PotentialId {
        let mut salt = 0u32;
        loop {
            let id = named_id(name, salt);
            if self.by_id(id).is_none() {
                return id;
            }
            salt = salt.wrapping_add(1);
        }
    }

    /// The label height the project chose, if it chose one in range ([`LABEL_HEIGHTS`]); `None`
    /// follows the built-in.
    pub fn label_height(&self) -> Option<f64> {
        self.label_height.filter(|h| LABEL_HEIGHTS.contains(h))
    }

    /// `value` as a label writes it ([`colour_text`] in this project's style).
    pub fn colour(&self, value: &str) -> String {
        colour_text(self.colour_style(), value)
    }

    /// The table row of potential `name`, case-insensitively.
    pub fn potential(&self, name: &str) -> Option<&PotentialDef> {
        let n = name.trim();
        self.potentials.iter().find(|p| p.name.as_str().eq_ignore_ascii_case(n))
    }

    /// The colour style: the project's choice, else the built-in ([`crate::naming::builtins`]).
    pub fn colour_style(&self) -> ColourWords {
        self.colour_style.unwrap_or_else(|| crate::naming::builtins::builtins().colour_style)
    }

    /// Digits clamped to 1..=[`MAX_DIGITS`]: the project's choice, else the built-in.
    pub fn digits(&self) -> usize {
        usize::from(self.digits.unwrap_or_else(|| crate::naming::builtins::builtins().wire_digits).clamp(1, MAX_DIGITS))
    }
}

/// A net's potential and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetPotential {
    /// The potential's name, `None` when the net has none.
    pub name: Option<String>,
    /// Its row of the table, `None` when the net has none.
    pub id: Option<crate::naming::id::PotentialId>,
    /// The name came from a continuation, not from the conductors.
    pub from_continuation: bool,
    /// The conductors carry more than one potential (Checks: mixed potentials).
    pub mixed: bool,
    /// The number prefix: the table's, or the unclassified prefix.
    pub prefix: String,
    /// `false` for an unnumbered potential (`PE`).
    pub numbered: bool,
}

/// The potential of `net`, first match wins: the potential its conductors carry
/// most (ties: the first by name); the name of a continuation in it that is in the table; none.
pub fn net_potential(doc: &Document, net: &NetData) -> NetPotential {
    let w = &doc.settings.wiring;
    let mixed = net.potentials.len() > 1;
    // The most carried; ties: the first by name.
    let carried =
        net.potentials.iter().map(|(id, n)| (w.potential_name(*id), *n)).max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(name, _)| name);
    let (name, from_continuation) = match carried {
        Some(n) => (Some(n), false),
        None => {
            let named = net.names.iter().find_map(|k| w.potential(k).map(|p| p.name.to_string()));
            let from = named.is_some();
            (named, from)
        }
    };
    let row = name.as_deref().and_then(|n| w.potential(n));
    let prefix = match (&name, row) {
        (_, Some(r)) => r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
        (Some(n), None) => format!("{n}-"),
        (None, None) => w.unclassified_prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
    };
    NetPotential { numbered: row.is_none_or(|r| r.numbered), id: row.map(|r| r.id), name, from_continuation, mixed, prefix }
}

/// The number a net shows: its fixed number (of two, the lower); else the one [`kept_of`] its wires' automatic
/// numbers. `None` when no conductor carries one.
pub fn net_number(doc: &Document, net: &NetData) -> Option<String> {
    lower_fixed(net).or_else(|| kept_of(doc, net))
}

/// The number a person sees `net` by ([`net_number`]): not one that only a cable's core has while the project does not number
/// cores ([`own_number`]).
pub fn number_seen(doc: &Document, net: &NetData) -> Option<String> {
    if net.numbers.is_empty() {
        return None;
    }
    net_number(doc, seen(doc, net)?.as_ref())
}

/// The fixed numbers a person sees on `net`, as [`number_seen`].
pub fn fixed_seen(doc: &Document, net: &NetData) -> Vec<String> {
    seen(doc, net).map(|n| n.fixed.keys().cloned().collect()).unwrap_or_default()
}

/// `net` with the wires whose numbers are shown; `None` when it has none.
pub fn seen<'a>(doc: &Document, net: &'a NetData) -> Option<Cow<'a, NetData>> {
    if Numbering::of(doc).cores {
        return Some(Cow::Borrowed(net));
    }
    without_cores(doc, Cow::Borrowed(net))
}

/// Whether the net's number is fixed by hand.
pub fn net_fixed(net: &NetData) -> bool {
    !net.fixed.is_empty()
}

/// The lower of `net`'s fixed numbers.
fn lower_fixed(net: &NetData) -> Option<String> {
    net.fixed.keys().min_by_key(|n| lower(n)).cloned()
}

/// The number `net` keeps of those its wires carry, when several nets joined into it: one no other net carries (a wire
/// moved here from a net that still has its number does not bring it), then one of the net's own potential, then the
/// lower. It never depends on an id or on how many wires carry a number, so the same join keeps the same number.
fn kept_of(doc: &Document, net: &NetData) -> Option<String> {
    if net.numbers.len() < 2 {
        return net.numbers.keys().next().cloned();
    }
    let conn = doc.connectivity();
    let here = net.first_conductor().and_then(|w| conn.net_of_conductor(w));
    let prefix = net_potential(doc, net).prefix;
    let elsewhere = |n: &str| conn.nets_numbered(n).any(|(id, _)| Some(id) != here);
    net.numbers.keys().min_by_key(|n| (elsewhere(n), !has_prefix(doc, n, &prefix), lower(n))).cloned()
}

/// Orders wire numbers low to high: by their sequence number, then as text; one with no sequence comes last.
fn lower(number: &str) -> (u64, &str) {
    (split_number(number).map_or(u64::MAX, |(_, n)| n), number)
}

/// Whether `number` belongs to `prefix` and not to a longer potential prefix of the table.
fn has_prefix(doc: &Document, number: &str, prefix: &str) -> bool {
    if !number.starts_with(prefix) {
        return false;
    }
    !doc.settings.wiring.potentials.iter().filter_map(|p| p.prefix.as_deref()).any(|p| p.len() > prefix.len() && number.starts_with(p))
}

/// Where `at` lies on `page`: the page's shown number and its frame's column and row.
pub fn place(doc: &Document, page: PageId, at: crate::geometry::geom::Pt) -> Option<crate::connectivity::derive::Place> {
    let grid = crate::document::sheet::Grid::of(doc, page);
    crate::connectivity::derive::place_on(&grid, &crate::document::book::page_number(doc, page), at)
}

/// Where a net is, for the page schemes: the shown page number and the frame column label of
/// where its first wire in net order starts ([`crate::connectivity::derive::wire_start`]; `1` and the first
/// column's label when it has none).
pub fn net_place(doc: &Document, net: &NetData) -> (String, String) {
    let first_column = |page: Option<PageId>| match page {
        Some(p) => crate::document::sheet::Grid::of(doc, p).column_label(1),
        None => doc.settings.sheet().column_labels.label(1),
    };
    let Some((page, at)) = first_wire(doc, net).and_then(|w| crate::connectivity::derive::wire_start(doc, w)) else {
        return ("1".to_string(), first_column(None));
    };
    match place(doc, page, at) {
        Some(p) => (p.page, p.column_label),
        None => (crate::document::book::page_number(doc, page), first_column(Some(page))),
    }
}

/// The first wire of `net` in net order (ties and wires gone: the lower ID).
pub(crate) fn first_wire(doc: &Document, net: &NetData) -> Option<WireId> {
    net.wires.iter().min_by_key(|w| (doc.wires.get(w).map_or(u16::MAX, |x| x.net_order), **w)).copied()
}

/// The groups of wires that each carry one number under the project's `wiring.number_by`:
/// the whole net, or each of its wires alone, in net order. Per net, a terminal block numbered
/// [`TerminalNumbering::NewNumber`](crate::objects::devices::TerminalNumbering) splits it: the wires on
/// its clamp 2 are a group of their own ([`split_at_terminals`]). A wire's group keeps the net's
/// potentials and continuation names, so its prefix is the net's.
///
/// With `wiring.number_cores` off ([`Numbering`]) every cable core is left out of its group, and a group left with no
/// wire is no group.
pub fn units<'a>(doc: &Document, net: &'a NetData) -> Vec<Cow<'a, NetData>> {
    crate::connectivity::wire_order::walked(net.wires.len());
    let all = units_all(doc, net);
    if Numbering::of(doc).cores {
        return all;
    }
    all.into_iter().filter_map(|u| without_cores(doc, u)).collect()
}

/// Whether wire `c` is a core of a cable.
pub fn is_core(doc: &Document, c: WireId) -> bool {
    !doc.cables_of(c).is_empty()
}

/// Group `u` without its cable cores, counted again; `None` when only cores were in it.
fn without_cores<'a>(doc: &Document, u: Cow<'a, NetData>) -> Option<Cow<'a, NetData>> {
    if !u.wires.iter().any(|c| is_core(doc, *c)) {
        return Some(u);
    }
    let mut out = NetData { names: u.names.clone(), potentials: u.potentials.clone(), ..NetData::default() };
    for c in u.wires.iter().filter(|c| !is_core(doc, **c)) {
        let Some(w) = doc.wires.get(c) else { continue };
        out.connection_points.extend(w.ends.iter().copied());
        out.wires.insert(*c);
        if let Some(n) = w.number_text() {
            *out.numbers.entry(n.to_string()).or_default() += 1;
            if w.number_fixed() {
                *out.fixed.entry(n.to_string()).or_default() += 1;
            }
        }
    }
    (!out.wires.is_empty()).then_some(Cow::Owned(out))
}

/// [`units`] with every wire, cores included.
fn units_all<'a>(doc: &Document, net: &'a NetData) -> Vec<Cow<'a, NetData>> {
    if doc.settings.wiring.number_by == NumberBy::Net || net.wires.len() < 2 {
        return split_at_terminals(doc, net);
    }
    let mut wires: Vec<(u16, WireId, &crate::objects::wire::Wire)> =
        net.wires.iter().filter_map(|id| doc.wires.get(id).map(|w| (w.net_order, *id, w))).collect();
    wires.sort_by_key(|x| (x.0, x.1));
    wires.into_iter().map(|(_, id, w)| Cow::Owned(unit_of(net, id, w))).collect()
}

/// Where a wire end lands for numbering: one clamp of a new-number terminal block (the block's strip, position and
/// level, and whether the clamp is clamp 2 or later, which takes the new number), else the connection point itself.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Landing {
    Clamp { strip: crate::naming::id::DeviceId, position: String, level: u32, renumbered: bool },
    Point(crate::naming::id::ConnectionPointId),
}

fn landing(doc: &Document, p: crate::naming::id::ConnectionPointId) -> Landing {
    use crate::objects::devices::{DeviceType, TerminalNumbering};
    let Some(cp) = doc.connection_points.get(&p) else { return Landing::Point(p) };
    let (Some(key), crate::ConnectionPointOwner::Device(d)) = (&cp.key, cp.owner) else { return Landing::Point(p) };
    let (Some(clamp), Some((level, _))) = (key.clamp_number(), crate::connectivity::jumper_bars::level_of_key(Some(key))) else {
        return Landing::Point(p);
    };
    let Some(DeviceType::TerminalStrip(s)) = doc.devices.get(&d).map(|x| &x.device_type) else { return Landing::Point(p) };
    let Some(position) = cp.label.as_ref().map(|l| l.as_str().to_string()) else { return Landing::Point(p) };
    if s.numbering_of(&position) != TerminalNumbering::NewNumber {
        return Landing::Point(p);
    }
    Landing::Clamp { strip: d, position, level, renumbered: clamp >= 2 }
}

/// `net` as its numbering groups when numbering per net: the whole net, or, where a new-number terminal block
/// splits it, the wires joined without passing through such a block. The group holding the net's first wire
/// with no end on a clamp 2 keeps the net's number; every other group gives that number up, so it is
/// numbered anew (from the potential's sequence when the net carries one). A fixed number stays where it is.
fn split_at_terminals<'a>(doc: &Document, net: &'a NetData) -> Vec<Cow<'a, NetData>> {
    let wires: Vec<(u16, WireId, &crate::objects::wire::Wire)> =
        net.wires.iter().filter_map(|id| doc.wires.get(id).map(|w| (w.net_order, *id, w))).collect();
    let lands: Vec<[Landing; 2]> = wires.iter().map(|(_, _, w)| w.ends.map(|e| landing(doc, e))).collect();
    if !lands.iter().flatten().any(|l| matches!(l, Landing::Clamp { .. })) {
        return vec![Cow::Borrowed(net)];
    }
    // Groups: wires sharing a landing are one group.
    let mut order: Vec<usize> = (0..wires.len()).collect();
    order.sort_by_key(|i| wires.get(*i).map(|x| (x.0, x.1)));
    let mut group: Vec<usize> = (0..wires.len()).collect();
    fn root(g: &[usize], mut i: usize) -> usize {
        while let Some(&p) = g.get(i) {
            if p == i {
                break;
            }
            i = p;
        }
        i
    }
    let mut seen: BTreeMap<&Landing, usize> = BTreeMap::new();
    for (i, ends) in lands.iter().enumerate() {
        for l in ends {
            match seen.get(l) {
                Some(&j) => {
                    let (a, b) = (root(&group, i), root(&group, j));
                    if let Some(x) = group.get_mut(a.max(b)) {
                        *x = a.min(b);
                    }
                }
                None => {
                    seen.insert(l, i);
                }
            }
        }
    }
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &i in &order {
        members.entry(root(&group, i)).or_default().push(i);
    }
    let renumbered = |i: &usize| lands.get(*i).is_some_and(|ends| ends.iter().any(|l| matches!(l, Landing::Clamp { renumbered: true, .. })));
    let keeper = order.iter().map(|i| root(&group, *i)).find(|r| members.get(r).is_some_and(|m| !m.iter().any(renumbered)));
    let mut groups: Vec<(usize, NetData)> = members
        .into_iter()
        .map(|(r, idx)| {
            let mut u = NetData { names: net.names.clone(), potentials: net.potentials.clone(), ..NetData::default() };
            for i in idx {
                let Some((_, id, w)) = wires.get(i) else { continue };
                u.connection_points.extend(w.ends.iter().copied());
                u.wires.insert(*id);
                if let Some(n) = w.number_text() {
                    *u.numbers.entry(n.to_string()).or_default() += 1;
                    if w.number_fixed() {
                        *u.fixed.entry(n.to_string()).or_default() += 1;
                    }
                }
            }
            (r, u)
        })
        .collect();
    // The keeping group's number is its own; no other group keeps it unless fixed there.
    let kept = groups.iter().find(|(r, _)| Some(*r) == keeper).and_then(|(_, u)| kept_of(doc, u));
    for (r, u) in &mut groups {
        if Some(*r) != keeper
            && let Some(k) = &kept
            && !u.fixed.contains_key(k)
        {
            u.numbers.remove(k);
        }
    }
    groups.into_iter().map(|(_, u)| Cow::Owned(u)).collect()
}

/// Wire `id` alone as a numbering group of `net`.
fn unit_of(net: &NetData, id: WireId, w: &crate::objects::wire::Wire) -> NetData {
    let mut u = NetData {
        connection_points: w.ends.iter().copied().collect(),
        wires: [id].into_iter().collect(),
        names: net.names.clone(),
        potentials: net.potentials.clone(),
        ..NetData::default()
    };
    if let Some(n) = w.number_text() {
        u.numbers.insert(n.to_string(), 1);
        if w.number_fixed() {
            u.fixed.insert(n.to_string(), 1);
        }
    }
    u
}

/// The number stored on wire `c`, where it has one to show: a cable's core has none while the project does not number cores
/// ([`Numbering::cores`]), and what is stored on it comes back when it does.
pub fn own_number(doc: &Document, c: WireId) -> Option<&str> {
    let n = doc.wires.get(&c)?.number_text()?;
    (!is_core(doc, c) || Numbering::of(doc).cores).then_some(n)
}

/// The number each wire of `net` shows ([`wire_number`]), the net's groups worked out once for all of them.
pub fn shown_on(doc: &Document, net: &NetData) -> Vec<(WireId, String)> {
    let run = |c: &WireId| doc.wires.get(c).is_some_and(|w| w.busbar.is_some());
    match doc.settings.wiring.number_by {
        NumberBy::Net => units(doc, net)
            .into_iter()
            .filter_map(|u| Some((net_number(doc, &u)?, u)))
            .flat_map(|(n, u)| u.wires.iter().filter(|c| !run(c)).map(|c| (*c, n.clone())).collect::<Vec<_>>())
            .collect(),
        NumberBy::Conductor => net.wires.iter().filter(|c| !run(c)).filter_map(|c| Some((*c, own_number(doc, *c)?.to_string()))).collect(),
    }
}

/// The number wire `c` of `net` shows ([`wire_number`]) where its own says it: the only one on the net, or numbering per conductor.
/// `None` where the net has to be gone through, or the wire shows none.
pub fn number_at_once<'a>(doc: &'a Document, net: &NetData, c: WireId) -> Option<&'a str> {
    let own = own_number(doc, c).filter(|_| doc.wires.get(&c).is_some_and(|w| w.busbar.is_none()))?;
    (net.numbers.len() == 1 || doc.settings.wiring.number_by == NumberBy::Conductor).then_some(own)
}

/// The number wire `c` shows on its page and in every list: its net's ([`net_number`]), or its group's where a new-number
/// terminal block splits the net ([`units`]), when numbering per net; its own when numbering per conductor. A busbar run has
/// none. What a sentence names the wire by is [`number_known`].
pub fn wire_number(doc: &Document, c: WireId) -> Option<String> {
    if doc.wires.get(&c).is_some_and(|w| w.busbar.is_some()) {
        return None;
    }
    match doc.settings.wiring.number_by {
        NumberBy::Net => {
            let conn = doc.connectivity();
            let net = conn.net(conn.net_of_conductor(c)?)?;
            if net.numbers.is_empty() {
                return None;
            }
            // A new-number terminal block splits a net: the wire shows its own group's number.
            let of_its_group = || units(doc, net).into_iter().find(|u| u.wires.contains(&c)).and_then(|u| net_number(doc, &u));
            number_at_once(doc, net, c).map(str::to_string).or_else(of_its_group)
        }
        NumberBy::Conductor => own_number(doc, c).map(str::to_string),
    }
}

/// Whether the number wire `c` shows ([`wire_number`]) is fixed by hand: its net's when numbering per net, its own when numbering
/// per conductor.
pub fn wire_number_fixed(doc: &Document, c: WireId) -> bool {
    let conn = doc.connectivity();
    match doc.settings.wiring.number_by {
        NumberBy::Net => conn.net_of_conductor(c).and_then(|n| conn.net(n)).is_some_and(net_fixed),
        NumberBy::Conductor => doc.wires.get(&c).is_some_and(|w| w.number_fixed()),
    }
}

/// The number a sentence names wire `c` by: the one it shows ([`wire_number`]), else the one stored on it, as of a cable's core
/// while cores are not numbered; `None` when it has neither.
pub fn number_known(doc: &Document, c: WireId) -> Option<String> {
    wire_number(doc, c).or_else(|| doc.wires.get(&c)?.number_text().map(str::to_string))
}

/// The sequence prefix (scope) of a new number for a net with number prefix `prefix` on page
/// `page` (its shown number), column `col` (its label).
fn scope(doc: &Document, prefix: &str, page: &str, col: &str) -> String {
    match doc.settings.wiring.scheme {
        Scheme::Potential => prefix.to_string(),
        Scheme::Page => format!("{prefix}{page}."),
        Scheme::PageColumn => page_column_scope(prefix, page, col),
    }
}

/// The page-column scheme's scope: `1A.` on a grid lettered across the top; `1.12.` when the
/// columns are numbered (the default grid), so that page 1 column 12 and page 11 column 2
/// never share a scope.
fn page_column_scope(prefix: &str, page: &str, col: &str) -> String {
    if col.chars().next().is_some_and(|c| c.is_ascii_digit()) { format!("{prefix}{page}.{col}.") } else { format!("{prefix}{page}{col}.") }
}

/// Number `n` of sequence scope `scope`, as the project writes numbers.
pub fn format_in(doc: &Document, scope: &str, n: u64) -> String {
    format_digits(doc, scope, n, None)
}

/// A number `n` in sequence scope `scope`, padded to `digits` (default: the project's wire
/// digits; the page-column scheme is never padded, a pattern always is).
pub(crate) fn format_digits(doc: &Document, scope: &str, n: u64, digits: Option<usize>) -> String {
    match doc.settings.wiring.scheme {
        Scheme::PageColumn if NumberPattern::of(doc).is_none() => format!("{scope}{n}"),
        _ => format!("{scope}{n:0width$}", width = digits.unwrap_or_else(|| doc.settings.wiring.digits())),
    }
}

/// The sequence scope a new number of `net` (with potential `pot`) belongs to: by the project's own pattern
/// ([`NumberPattern`]) when it has one, else by its scheme.
pub(crate) fn scope_of(doc: &Document, net: &NetData, pot: &NetPotential) -> String {
    if let Some(p) = NumberPattern::of(doc) {
        let (page, col) = if p.says_place() { net_place(doc, net) } else { (String::new(), String::new()) };
        return p.scope(pot.name.as_deref(), &page, &col);
    }
    let (page, col) = match doc.settings.wiring.scheme {
        Scheme::Potential => (String::new(), String::new()),
        _ => net_place(doc, net),
    };
    scope(doc, &pot.prefix, &page, &col)
}

/// The number net `id` keeps when numbering only nets without one: the one it carries ([`kept_of`]), if
/// no other net has a better claim to it.
pub(crate) fn kept_number(doc: &Document, id: NetKey, net: &NetData) -> Option<String> {
    kept_of(doc, net).filter(|w| keeps(doc, id, net, w))
}

/// Next free numbers handed out by one pass, so two new nets never get the same one.
#[derive(Debug, Default)]
pub struct Allocator {
    taken: BTreeMap<String, u64>,
}

impl Allocator {
    /// The next free number for `net` (with potential `pot`): highest used in its scope plus one.
    pub fn next(&mut self, doc: &Document, net: &NetData, pot: &NetPotential) -> String {
        let sc = scope_of(doc, net, pot);
        let used = doc.connectivity().next_in(&sc);
        let n = self.taken.get(&sc).map_or(used, |t| used.max(t.saturating_add(1)));
        self.taken.insert(sc.clone(), n);
        format_in(doc, &sc, n)
    }
}

/// `ModifyWire` ops writing `number` and its kind on every wire of `net` that does not already carry it: fixed, or
/// written by the numbering pass ([`auto_kind`]). A number that is not a valid wire number writes nothing.
pub fn write_ops(doc: &Document, net: &NetData, number: &str, fixed: bool) -> Vec<Op> {
    let Ok(text) = Text::new(number) else { return Vec::new() };
    let kind = if fixed { NumberKind::Fixed } else { auto_kind(doc, net) };
    let want = WireNumber { text, kind };
    let mut ops = Vec::new();
    for c in &net.wires {
        let Some(cond) = doc.wires.get(c) else { continue };
        // A busbar run is not a wire to cut: it carries no number.
        if cond.busbar.is_some() {
            continue;
        }
        if cond.number.as_ref() != Some(&want) {
            let mut after = cond.clone();
            after.number = Some(want.clone());
            ops.push(Op::ModifyWire { id: *c, before: cond.clone(), after });
        }
    }
    ops
}

/// `ModifyWire` ops taking the automatic number off every wire of `net` that carries one (fixed numbers stay).
pub fn clear_ops(doc: &Document, net: &NetData) -> Vec<Op> {
    let mut ops = Vec::new();
    for c in &net.wires {
        let Some(cond) = doc.wires.get(c) else { continue };
        if cond.number.is_some() && !cond.number_fixed() {
            let mut after = cond.clone();
            after.number = None;
            ops.push(Op::ModifyWire { id: *c, before: cond.clone(), after });
        }
    }
    ops
}

/// The kind of number the numbering pass writes on `net`: from its potential's sequence when it carries one
/// (`24V-01`), else from the plain sequence.
pub fn auto_kind(doc: &Document, net: &NetData) -> NumberKind {
    net_potential(doc, net).name.and_then(|n| Text::new(&n).ok()).map_or(NumberKind::Auto, NumberKind::AutoFrom)
}

/// Whether every conductor of `net` already carries `number` (fixed or not as `fixed` says), read
/// from the net's counts without visiting its conductors.
fn carries(net: &NetData, number: &str, fixed: bool) -> bool {
    let n = u32::try_from(net.wires.len()).unwrap_or(u32::MAX);
    let all = net.numbers.len() == 1 && net.numbers.get(number) == Some(&n);
    let flags = if fixed { net.fixed.len() == 1 && net.fixed.get(number) == Some(&n) } else { net.fixed.is_empty() };
    all && flags
}

/// Whether a strip's terminal numbering differs between `before` and `after`.
fn numbering_changed(before: &crate::Device, after: &crate::Device) -> bool {
    use crate::objects::devices::DeviceType;
    match (&before.device_type, &after.device_type) {
        (DeviceType::TerminalStrip(a), DeviceType::TerminalStrip(b)) => a.numbering != b.numbering || a.own_numbering() != b.own_numbering(),
        _ => false,
    }
}

/// The nets a transaction's ops touched, in the state after them.
pub(crate) fn nets_touched(doc: &Document, ops: &[Op]) -> (BTreeSet<NetKey>, BTreeSet<NetKey>) {
    let conn = doc.connectivity();
    let mut nets = BTreeSet::new();
    let mut potential = BTreeSet::new();
    let mut owners = BTreeSet::new();
    let add = |n: Node, nets: &mut BTreeSet<NetKey>| {
        if let Some(id) = conn.net_of(&n) {
            nets.insert(id);
        }
    };
    for op in ops {
        match op {
            Op::CreateWire { id, .. } => add(Node::Wire(*id), &mut nets),
            Op::DeleteWire { wire, .. } => {
                for t in &wire.ends {
                    add(Node::ConnectionPoint(*t), &mut nets);
                }
            }
            Op::ModifyWire { id, before, after } => {
                if before.potential != after.potential {
                    add(Node::Wire(*id), &mut potential);
                }
                if before.potential != after.potential || before.number != after.number || before.busbar != after.busbar {
                    add(Node::Wire(*id), &mut nets);
                }
            }
            // A strip's numbering changed: the nets through its terminal blocks split or join.
            Op::ModifyDevice { id, before, after } if numbering_changed(before, after) => {
                for (t, _) in doc.connection_points_of(*id) {
                    add(Node::ConnectionPoint(t), &mut nets);
                }
            }
            // A jumper bar edit touches the nets of its old and new terminals, so the
            // numbering pass merges or splits their numbers in the same transaction.
            Op::ModifyDevice { id, before, after } => {
                let mut bars = crate::connectivity::jumper_bars::changed(before, after);
                bars.extend(crate::connectivity::jumper_bars::changed(after, before));
                for t in crate::connectivity::jumper_bars::connection_points_named(doc, *id, bars) {
                    add(Node::ConnectionPoint(t), &mut nets);
                }
            }
            // Another definition may bridge other points.
            Op::SetDeviceDefinition { id, .. } => {
                for (t, _) in doc.connection_points_of(*id) {
                    add(Node::ConnectionPoint(t), &mut nets);
                }
            }
            Op::AddConnectionPoint { id, connection_point } | Op::RemoveConnectionPoint { id, connection_point } => {
                add(Node::ConnectionPoint(*id), &mut nets);
                // Once for each owner, not for each of its points.
                if owners.insert(connection_point.owner) {
                    for (t, _) in doc.connection_points_of(connection_point.owner) {
                        add(Node::ConnectionPoint(t), &mut nets);
                    }
                }
            }
            Op::CreateDevice { id, .. } | Op::DeleteDevice { id, .. } => {
                for (t, _) in doc.connection_points_of(*id) {
                    add(Node::ConnectionPoint(t), &mut nets);
                }
            }
            // A continuation added, removed, renamed or linked: its points, its name
            // groups and the end it is linked with carry its potential.
            Op::CreateAid { id, aid } | Op::DeleteAid { id, aid } => {
                for (t, _) in doc.connection_points_of(*id) {
                    add(Node::ConnectionPoint(t), &mut nets);
                    add(Node::ConnectionPoint(t), &mut potential);
                }
                if let Some(k) = connectivity::continuation_key(aid) {
                    add(Node::Name(k.clone()), &mut nets);
                    add(Node::Name(k), &mut potential);
                }
                for (t, _) in aid.continuation_link().into_iter().flat_map(|a| doc.connection_points_of(a)) {
                    add(Node::ConnectionPoint(t), &mut nets);
                    add(Node::ConnectionPoint(t), &mut potential);
                }
            }
            Op::ModifyAid { id, before, after } if connectivity::joins_differ(before, after) => {
                for (t, _) in doc.connection_points_of(*id) {
                    add(Node::ConnectionPoint(t), &mut nets);
                    add(Node::ConnectionPoint(t), &mut potential);
                }
                for k in [before, after].into_iter().filter_map(connectivity::continuation_key) {
                    add(Node::Name(k.clone()), &mut nets);
                    add(Node::Name(k), &mut potential);
                }
                for (t, _) in [before, after].into_iter().filter_map(|a| a.continuation_link()).flat_map(|a| doc.connection_points_of(a)) {
                    add(Node::ConnectionPoint(t), &mut nets);
                    add(Node::ConnectionPoint(t), &mut potential);
                }
            }
            // Switching what a number counts renumbers every net in the same edit.
            Op::SetProjectSettings { before, after } if before.wiring.number_by != after.wiring.number_by => {
                nets.extend(conn.nets().filter(|(_, n)| !n.wires.is_empty()).map(|(id, _)| id));
            }
            // A bridged level symbol joins or parts its position's levels.
            Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => {
                for t in crate::connectivity::Connectivity::bridged_shown(doc, rep) {
                    add(Node::ConnectionPoint(t), &mut nets);
                }
            }
            Op::EmbedDefinition { id, .. } | Op::RemoveDefinition { id, .. } => {
                for comp in doc.components_using(*id) {
                    for (t, _) in doc.connection_points_of(comp) {
                        add(Node::ConnectionPoint(t), &mut nets);
                    }
                }
            }
            _ => {}
        }
    }
    (nets, potential)
}

/// What orders nets carrying one number: fixed first, then more conductors. Two alike go by [`drawn_before`].
fn net_rank(net: &NetData, number: &str) -> (bool, usize) {
    (net.fixed.contains_key(number), net.wires.len())
}

/// Whether the wires `a` come before `b` in drawing order; at one place, or drawn nowhere, the lower first ID.
fn drawn_before(doc: &Document, a: &BTreeSet<WireId>, b: &BTreeSet<WireId>) -> bool {
    let mut places = crate::naming::numbering::Places::new(doc);
    (places.first_landing(a), a.first()) < (places.first_landing(b), b.first())
}

/// Whether `unit` (a group of net `id`, [`units`]) keeps `number` among every group carrying it:
/// per net, against the other nets ([`net_rank`], then the drawing); per conductor, against every other wire
/// carrying it (fixed first, then the earlier in its net's order, then the drawing).
fn keeps(doc: &Document, id: NetKey, unit: &NetData, number: &str) -> bool {
    let conn = doc.connectivity();
    match doc.settings.wiring.number_by {
        NumberBy::Net => {
            let Some(me) = conn.net(id) else { return true };
            let mine = net_rank(me, number);
            // A net that only just got a wire carrying it, and keeps its own number, has no claim.
            let claims = |o: &NetData| units(doc, o).iter().any(|u| net_number(doc, u).as_deref() == Some(number));
            conn.nets_numbered(number).filter(|(n, _)| *n != id).filter_map(|(n, _)| conn.net(n)).all(|o| match net_rank(o, number).cmp(&mine) {
                Ordering::Less => true,
                Ordering::Equal => drawn_before(doc, &me.wires, &o.wires) || !claims(o),
                Ordering::Greater => !claims(o),
            })
        }
        NumberBy::Conductor => {
            let rank = |w: WireId| doc.wires.get(&w).map(|x| (x.number_fixed(), std::cmp::Reverse(x.net_order)));
            let Some((me, mine)) = unit.first_conductor().and_then(|w| Some((w, rank(w)?))) else { return true };
            conn.nets_numbered(number)
                .filter_map(|(n, _)| conn.net(n))
                .flat_map(|n| n.wires.iter().copied())
                .filter(|w| !unit.wires.contains(w) && doc.wires.get(w).and_then(|x| x.number_text()) == Some(number))
                .all(|w| {
                    rank(w).is_none_or(|o| match o.cmp(&mine) {
                        Ordering::Equal => drawn_before(doc, &BTreeSet::from([me]), &BTreeSet::from([w])),
                        other => other.is_lt(),
                    })
                })
        }
    }
}

/// The numbering pass: `SetProperty` ops numbering the nets `ops` touched in
/// `doc` (the state after `ops`). Empty when nothing needs a number. Nets of lines drawn in one go are numbered in the
/// order of their lines in `ops`, as if they were drawn one by one.
pub fn assign(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let (touched, potential_changed) = nets_touched(doc, ops);
    let drawn: BTreeMap<crate::naming::id::RouteId, usize> =
        ops.iter().filter_map(|op| if let Op::AddRoute { id, .. } = op { Some(*id) } else { None }).zip(0..).collect();
    let conn = doc.connectivity();
    let first_drawn = |n: &NetData| match drawn.is_empty() {
        true => None,
        false => n.routes.iter().filter_map(|r| drawn.get(r)).min().copied(),
    };
    let mut order: Vec<(Option<usize>, WireId, NetKey)> =
        touched.iter().filter_map(|id| conn.net(*id).and_then(|n| Some((first_drawn(n), n.first_conductor()?, *id)))).collect();
    order.sort();
    let mut alloc = Allocator::default();
    let mut out = Vec::new();
    let off = crate::document::sheet::checks_off_pages(doc);
    let rules = Numbering::of(doc);
    let auto = rules.auto;
    for (_, _, id) in order {
        let Some(net) = conn.net(id) else { continue };
        // A net drawn only on Plain pages is not numbered.
        if !off.is_empty() && only_on(doc, net, &off) {
            continue;
        }
        // Cores carry no automatic number while cores are not numbered (a wire that became a core gives its up).
        if !rules.cores {
            let cores = NetData { wires: net.wires.iter().copied().filter(|c| is_core(doc, *c)).collect(), ..NetData::default() };
            out.extend(clear_ops(doc, &cores));
        }
        for unit in units(doc, net) {
            match decide(doc, id, &unit, potential_changed.contains(&id), auto, &mut alloc) {
                Some(Decision::Number(number, fixed)) if !carries(&unit, &number, fixed) => {
                    out.extend(write_ops(doc, &unit, &number, fixed));
                }
                Some(Decision::Clear) => out.extend(clear_ops(doc, &unit)),
                _ => {}
            }
        }
    }
    out
}

/// Whether every route of `net`'s conductors is on a page of `pages` (and it has one).
fn only_on(doc: &Document, net: &NetData, pages: &std::collections::BTreeSet<crate::naming::id::PageId>) -> bool {
    let mut any = false;
    // A wire is drawn by the routes at its ends.
    for c in &net.wires {
        let Some(w) = doc.wires.get(c) else { continue };
        for r in w.ends.iter().flat_map(|t| doc.routes_at(*t)).filter_map(|r| doc.routes.get(&r)) {
            if !pages.contains(&r.page) {
                return false;
            }
            any = true;
        }
    }
    any
}

/// What the numbering pass does to one group.
enum Decision {
    /// It carries this number, fixed or not.
    Number(String, bool),
    /// Its automatic number comes off (automatic numbering off, where it would take the next free).
    Clear,
}

/// What `net` (net `id`, or one group of it, [`units`]) should carry; `None` to leave it as it is. With `auto`
/// off, a group that would take the next free number is cleared instead.
fn decide(doc: &Document, id: NetKey, net: &NetData, potential_changed: bool, auto: bool, alloc: &mut Allocator) -> Option<Decision> {
    if net.wires.is_empty() {
        return None;
    }
    match net.fixed.len() {
        0 => {}
        1 => return lower_fixed(net).map(|f| Decision::Number(f, true)),
        // A number fixed by hand is never dropped for the person: Checks reports the two.
        _ => return None,
    }
    let pot = net_potential(doc, net);
    if !pot.numbered {
        return Some(Decision::Number(pot.prefix.clone(), false));
    }
    let mut next = || if auto { Decision::Number(alloc.next(doc, net, &pot), false) } else { Decision::Clear };
    // With provisional tags on, or automatic numbering off, a new net stays unnumbered (`24V-?`) until Finalise or a
    // numbering run.
    let Some(winner) = kept_of(doc, net) else {
        if !auto || crate::naming::numbering::provisional_on(doc) {
            return None;
        }
        return Some(next());
    };
    if potential_changed && !has_prefix(doc, &winner, &pot.prefix) {
        return Some(next());
    }
    // An unnumbered potential's shared number (`PE`) is never kept by a numbered net.
    let shared_exempt = doc.settings.wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(winner.as_str()));
    if shared_exempt || !keeps(doc, id, net, &winner) {
        return Some(next());
    }
    Some(Decision::Number(winner, false))
}

/// Renumber Wires: every net with no number (`all == false`),
/// or every automatic number (`all == true`), in drawing order (page in book order, column, row,
/// then top to bottom and left to right; [`crate::naming::numbering`]), of the wires `only` names (`None`: every
/// wire's). Fixed numbers never change.
pub fn renumber(doc: &Document, all: bool, only: Option<&BTreeSet<WireId>>) -> Vec<Op> {
    let scope = if all { crate::naming::numbering::Scope::All } else { crate::naming::numbering::Scope::Provisional };
    plan_ops(doc, scope, false, only)
}

/// The group of `net` that a number typed for wire `c` is for: the wires that show one number with it ([`units`]). It passes over
/// the cores of cables while the project does not number them, unless `c` is one.
pub fn unit_with<'a>(doc: &Document, net: &'a NetData, c: WireId) -> Option<Cow<'a, NetData>> {
    let unit = units_all(doc, net).into_iter().find(|u| u.wires.contains(&c))?;
    if is_core(doc, c) || Numbering::of(doc).cores { Some(unit) } else { without_cores(doc, unit) }
}

/// The groups of wires that show one number each ([`units`]), of the wires `only` names (`None`: every wire's).
pub fn units_of<'a>(doc: &'a Document, only: Option<&BTreeSet<WireId>>) -> Vec<Cow<'a, NetData>> {
    let conn = doc.connectivity();
    let Some(only) = only else { return conn.nets().flat_map(|(_, n)| units(doc, n)).collect() };
    let nets: BTreeSet<NetKey> = only.iter().filter_map(|w| conn.net_of_conductor(*w)).collect();
    let asked = |u: &Cow<'a, NetData>| u.wires.iter().any(|w| only.contains(w));
    nets.into_iter().filter_map(|id| conn.net(id)).flat_map(|n| units(doc, n)).filter(asked).collect()
}

/// Whether the number `unit` shows can be taken off: an automatic one of a potential that is numbered (`PE` is the name
/// of its wires, and comes back), or a fixed one.
pub fn can_take_off(doc: &Document, unit: &NetData) -> bool {
    net_fixed(unit) || !unit.numbers.is_empty() && net_potential(doc, unit).numbered
}

/// `ModifyWire` ops taking the numbers off the wires `only` names (`None`: every wire), and off the others that show the
/// same ones: the automatic numbers, and with `fixed` the fixed ones too.
pub fn take_off(doc: &Document, only: Option<&BTreeSet<WireId>>, fixed: bool) -> Vec<Op> {
    let units = units_of(doc, only);
    let wires = units.iter().filter(|u| can_take_off(doc, u) && (fixed || !net_fixed(u))).flat_map(|u| &u.wires);
    wires
        .filter_map(|c| {
            let before = doc.wires.get(c).filter(|w| w.number.is_some())?;
            let after = crate::objects::wire::Wire { number: None, ..before.clone() };
            Some(Op::ModifyWire { id: *c, before: before.clone(), after })
        })
        .collect()
}

/// Clear and renumber: every number taken off (fixed ones too), then every wire numbered as [`renumber`] numbers all,
/// as one set of ops from `doc` (one `ModifyWire` per wire whose number changes).
pub fn renumber_cleared(doc: &Document) -> Vec<Op> {
    plan_ops(doc, crate::naming::numbering::Scope::All, true, None)
}

/// The numbering planner's ops for the wires in `scope`.
fn plan_ops(doc: &Document, scope: crate::naming::numbering::Scope, clear_fixed: bool, only: Option<&BTreeSet<WireId>>) -> Vec<Op> {
    let req = crate::naming::numbering::Request {
        kinds: [crate::naming::numbering::Kind::Wires].into_iter().collect(),
        scope,
        start: None,
        digits: None,
        strips: Default::default(),
        positions: Default::default(),
        clear_fixed,
        only: only.cloned(),
    };
    crate::naming::numbering::plan(doc, &req, &crate::naming::tag::HighWater::new()).map(|p| p.ops).unwrap_or_default()
}

pub(crate) fn unnumbered(doc: &Document, c: WireId) -> bool {
    doc.wires.get(&c).is_some_and(|x| x.number.is_none())
}

/// How many nets with conductors carry no number at all.
pub fn unnumbered_nets(doc: &Document) -> usize {
    doc.connectivity().nets().filter(|(_, n)| !n.wires.is_empty() && n.numbers.is_empty() && !units(doc, n).is_empty()).count()
}

/// A typed wire number, checked: trimmed, 1-24 characters, no spaces or
/// control characters.
///
/// # Errors
/// The rule it breaks, in words.
pub fn valid_number(text: &str) -> Result<String, crate::ParseError> {
    let t = text.trim();
    if t.is_empty() {
        return Err(crate::ParseError::invalid(crate::Parsed::WireNumber, "A wire number needs at least one character."));
    }
    if t.chars().count() > MAX_VALUE_CHARS {
        return Err(crate::ParseError::invalid(crate::Parsed::WireNumber, format!("A wire number is at most {MAX_VALUE_CHARS} characters.")));
    }
    if t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(crate::ParseError::invalid(crate::Parsed::WireNumber, "A wire number has no spaces or control characters."));
    }
    Ok(t.to_string())
}

/// A cross-section or colour as typed: trimmed, at most 24 characters, no control characters;
/// empty clears (`None`).
///
/// # Errors
/// Too long, or a control character ([`ValueTextError`]).
pub fn valid_text(what: &'static str, text: Option<&str>) -> Result<Option<String>, ValueTextError> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    if t.chars().count() > MAX_VALUE_CHARS {
        return Err(ValueTextError::TooLong { what });
    }
    if t.chars().any(char::is_control) {
        return Err(ValueTextError::Control { what });
    }
    Ok(Some(t.to_string()))
}

/// A potential's name or a number prefix as typed: trimmed, at most 24 characters, no control
/// or hidden characters; empty clears (`None`).
///
/// # Errors
/// Too long, or a control or hidden character ([`ValueTextError`]).
pub fn valid_value(what: &'static str, text: Option<&str>) -> Result<Option<Text<MAX_VALUE_CHARS>>, ValueTextError> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    Text::new(t).map(Some).map_err(|e| match e {
        crate::naming::text::TextError::TooLong { .. } => ValueTextError::TooLong { what },
        crate::naming::text::TextError::Empty | crate::naming::text::TextError::Hidden { .. } | crate::naming::text::TextError::Lines => {
            ValueTextError::Control { what }
        }
    })
}

/// Why [`valid_text`] or [`valid_value`] refuses a value; `what` names the value (`potential`, `prefix`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ValueTextError {
    #[error("A {what} is at most {MAX_VALUE_CHARS} characters.")]
    TooLong { what: &'static str },
    #[error("A {what} has no control or hidden characters.")]
    Control { what: &'static str },
}

/// A conductor's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The number, the cross-section and the colour, [`PART_GAP`] between them, missing parts left out; `?` for no number
    /// yet: the parts below in one run.
    pub text: String,
    /// The number, with the potential when it shows (`11 24V`, `24V-01`); `?` for no number yet; empty when the wire
    /// shows no number (automatic numbering off and none given, or a core when cores are not numbered).
    pub number: String,
    /// The cross-section, when it shows.
    pub size: Option<String>,
    /// The colour as the project writes it, when it shows.
    pub colour: Option<String>,
    /// The net is in a number error (two nets share it, or two fixed numbers): drawn in
    /// `ecad.orphan`.
    pub error: bool,
    /// The net has no number while provisional tags are on: `24V-?`, drawn in
    /// `ecad.provisional`.
    pub provisional: bool,
}

/// What stands between a label's number, cross-section and colour, wherever it is drawn: twice the space between two words,
/// so that `24V-01` and `0.5` are not read as one number, and three wires 5 mm apart still have room for their labels.
pub const PART_GAP: &str = "  ";

/// The label of conductor `c`, the same everywhere it is shown: its net's number (never dropped; `?` when it has
/// none), its net's potential unless the number came from that potential's sequence ([`NumberKind::AutoFrom`]),
/// then its own cross-section and colour (`11 24V 0.5 BU`, `24V-01 0.5 BU`). A cable core shows its number and
/// potential only. A busbar run has no label. With automatic numbering off ([`Numbering`]) a wire with no number shows
/// no number part (no `?`): its size and colour only, and no label when it has neither. A core when cores are not
/// numbered shows no number part either, so no label. The app labels with [`label_with`] and the wire's
/// wire type (its colour and cross-section when the conductor has none of its own).
pub fn label(doc: &Document, c: WireId) -> Option<Label> {
    let w = doc.wires.get(&c)?;
    label_with(doc, c, w.size.map(|s| s.to_string()), w.colours.as_ref().map(ToString::to_string), true)
}

/// [`label`] with the cross-section and colour (a colour code, written in the project's colour
/// style) given by the caller, which resolves them (the wire type's); `potential`: whether it shows the potential.
pub fn label_with(doc: &Document, c: WireId, cross_section: Option<String>, colour: Option<String>, potential: bool) -> Option<Label> {
    label_numbered(doc, c, wire_number(doc, c), cross_section, colour, potential)
}

/// [`label_with`] with the number wire `c` shows ([`wire_number`]) given by the caller, which reads each net once for
/// all its wires ([`shown_on`]).
pub fn label_numbered(
    doc: &Document, c: WireId, number: Option<String>, cross_section: Option<String>, colour: Option<String>, potential: bool,
) -> Option<Label> {
    let cond = doc.wires.get(&c)?;
    // A busbar run shows its busbar, not a wire label.
    if cond.busbar.is_some() {
        return None;
    }
    let conn = doc.connectivity();
    let net = conn.net_of_conductor(c).and_then(|id| conn.net(id).map(|n| (id, n)));
    // With provisional tags on, an unnumbered net shows its prefix and `?` (`24V-?`).
    let provisional = number.is_none() && crate::naming::numbering::provisional_on(doc);
    let rules = Numbering::of(doc);
    let core = !doc.cables_of(c).is_empty();
    // A wire shows a number part when it has a number, or `?` while one is due: provisional, or drawn with automatic
    // numbering on (a core only when cores are numbered).
    let shows_number = (number.is_some() || provisional || rules.auto) && (rules.cores || !core);
    let unnumbered = match net {
        Some((_, n)) if provisional => {
            let pot = net_potential(doc, n);
            if pot.name.is_some() && pot.numbered { format!("{}?", pot.prefix) } else { "?".into() }
        }
        _ => "?".into(),
    };
    // Number, potential, size, colour: the potential once, left out when the number came from its sequence (its
    // kind says so) or begins with the potential's name (a hand-set `24V-00`): one rule for both kinds.
    let mut words = Vec::new();
    if shows_number {
        words.push(number.clone().unwrap_or(unnumbered));
        let said = cond.number.as_ref().map(|n| &n.kind);
        if potential
            && let Some(p) = net.and_then(|(_, n)| net_potential(doc, n).name)
            && !matches!(said, Some(NumberKind::AutoFrom(from)) if from.as_str() == p)
            && !number.as_deref().is_some_and(|n| n.len() >= p.len() && n.is_char_boundary(p.len()) && n[..p.len()].eq_ignore_ascii_case(&p))
        {
            words.push(p);
        }
    }
    let number_part = words.join(" ");
    let (mut size, mut colour_part) = (None, None);
    if !core {
        size = cross_section.filter(|v| !v.trim().is_empty());
        colour_part = colour.filter(|v| !v.trim().is_empty()).map(|c| doc.settings.wiring.colour(&c));
    }
    let error = match (net, number.as_deref()) {
        (Some((id, n)), Some(num)) => match doc.settings.wiring.number_by {
            NumberBy::Net => number_error(doc, id, n, num),
            NumberBy::Conductor => wire_number_error(doc, num),
        },
        _ => false,
    };
    let parts: Vec<&str> =
        [Some(number_part.as_str()).filter(|n| !n.is_empty()), size.as_deref(), colour_part.as_deref()].into_iter().flatten().collect();
    if parts.is_empty() {
        return None;
    }
    Some(Label { text: parts.join(PART_GAP), number: number_part, size, colour: colour_part, error, provisional })
}

/// Whether net `id` (showing `number`) is in a number error: two different fixed numbers, or
/// another net carrying the same number (unless it is an unnumbered potential's shared prefix).
pub(crate) fn number_error(doc: &Document, id: NetKey, net: &NetData, number: &str) -> bool {
    if net.fixed.len() > 1 {
        return true;
    }
    let exempt = doc.settings.wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(number));
    !exempt && doc.connectivity().nets_numbered(number).any(|(n, _)| n != id)
}

/// Numbering per conductor: whether `number` is carried by more than one wire (unless it is an
/// unnumbered potential's shared prefix).
pub(crate) fn wire_number_error(doc: &Document, number: &str) -> bool {
    let exempt = doc.settings.wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(number));
    !exempt && doc.connectivity().nets_numbered(number).map(|(_, n)| n).sum::<u32>() > 1
}

/// The nets that share `number` with another net (for Checks), when it is not exempt.
pub fn sharing(doc: &Document, number: &str) -> Vec<NetKey> {
    let exempt = doc.settings.wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(number));
    if exempt {
        return Vec::new();
    }
    let nets: Vec<NetKey> = doc.connectivity().nets_numbered(number).map(|(n, _)| n).collect();
    if nets.len() > 1 { nets } else { Vec::new() }
}

/// The continuation name keys of `net` that disagree with its potential, or with each other
/// (Checks: "net joins 24V and 0V"): the distinct potentials named, when more than one.
pub fn joined_potentials(doc: &Document, net: &NetData) -> Vec<String> {
    let w = &doc.settings.wiring;
    let mut named: BTreeSet<String> = net.names.iter().filter_map(|k| w.potential(k).map(|p| p.name.to_string())).collect();
    for p in net.potentials.keys() {
        if let Some(r) = w.by_id(*p)
            && !named.is_empty()
        {
            named.insert(r.name.to_string());
        }
    }
    if named.len() > 1 { named.into_iter().collect() } else { Vec::new() }
}

/// For tests and debugging: [`connectivity::split_number`] re-exported.
pub fn sequence_of(number: &str) -> Option<(&str, u64)> {
    connectivity::split_number(number)
}

#[cfg(test)]
mod uiv3_tests {
    use super::page_column_scope;

    /// Numbered columns are separated from the page number.
    #[test]
    fn numbered_columns_get_a_scope_of_their_own() {
        assert_ne!(page_column_scope("", "1", "12"), page_column_scope("", "11", "2"));
        assert_eq!(page_column_scope("", "1", "12"), "1.12.");
        assert_eq!(page_column_scope("L", "2", "3"), "L2.3.");
        assert_eq!(page_column_scope("", "1", "A"), "1A.", "a lettered column keeps the old scope");
    }
}
