//! The wire and net defaults: append `pub static` entries and list them in
//! [`ENTRIES`].
//!
//! Read them through `crate::wires::commands::wires::join_by_default`, `wires::label_rule::label_rule`, `wires::label_rule::label_rule_word` and
//! `wires::label_rule::label_min_length`, not by key. Their built-ins are data (`defaults/wires.toml`, brief;
//! a project's chosen value is its `settings.wiring` field, absent when it chose none; `wiring.label_form` is a project
//! property, read through [`label_form`].

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Value};

/// Standard and project.
const SP: &[Level] = &[Level::Standard, Level::Project];

/// `wire.join`: whether `wire` joins ends that meet other wires when `join` is not given, and the
/// Wire tool's starting state (on).
pub static WIRE_JOIN: Entry = Entry {
    key: "wire.join",
    label: "Join wire ends that meet",
    group: "Wires",

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

ecad_model::word_enum! {
    /// How a T is drawn: a dot, or the line turning into the way its wire goes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum TeeForm {
        #[default]
        Dot,
        Angle,
    }
}

/// `wiring.tee_form`: how a T is drawn, `dot` or `angle` ([`TeeForm`]).
pub static WIRING_TEE_FORM: Entry = Entry {
    key: "wiring.tee_form",
    label: "T's drawn as",
    group: "Wires",

    kind: Kind::Choice(<TeeForm as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's [`WIRING_TEE_FORM`].
pub fn tee_form(doc: &ecad_model::Document) -> TeeForm {
    ecad_model::registry::resolve(doc, &WIRING_TEE_FORM, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// `wire.set_spacing`: how far apart the wires of Multi-wire are in an empty place, until a person picks another.
pub static WIRE_SET_SPACING: Entry = Entry {
    key: "wire.set_spacing",
    label: "Spacing of several wires",
    group: "Wires",

    kind: Kind::Length { min: 1.0, max: 100.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's [`WIRE_SET_SPACING`], in its length unit.
pub fn set_spacing(doc: &ecad_model::Document) -> f64 {
    ecad_model::registry::resolve(doc, &WIRE_SET_SPACING, ecad_model::registry::Scope::project()).length(doc)
}

/// The label rule words, as registered.
const LABEL_RULES: &[&str] = <ecad_model::connectivity::wiring::LabelRule as ecad_model::Word>::WORDS;

/// The keys of the wire-label settings (the Standard page's Wire labels group): how labels
/// write colours, which wires get one and the shortest labelled wire. A wire's Properties lists
/// them with its own values.
pub fn wire_label_keys() -> [&'static str; 11] {
    [
        crate::defaults::settings::COLOUR_STYLE.key,
        WIRING_LABEL_RULE.key,
        WIRING_LABEL_MIN_LENGTH.key,
        WIRING_LABEL_FORM.key,
        WIRING_LABEL_BOX.key,
        WIRING_LABEL_POTENTIAL.key,
        WIRING_LABEL_SIZE.key,
        WIRING_LABEL_COLOUR.key,
        WIRING_LABEL_ENDS.key,
        WIRING_LABEL_ROW.key,
        WIRING_LABEL_COPY_COLOUR.key,
    ]
}

/// The label rule the project chose in `settings.wiring`, as a registered word; `None` when it
/// chose none, so it resolves as the built-in.
fn label_rule_setting(s: &ecad_model::ProjectSettings) -> Option<Value<'_>> {
    s.wiring.label_rule.map(|r| Value::Choice(ecad_model::Word::word(r)))
}

/// `wiring.label_rule`: which wires get a label, `net` (one per net per page) or `each`;
/// `net` for every project.
pub static WIRING_LABEL_RULE: Entry = Entry {
    key: "wiring.label_rule",
    label: "Wire labels",
    group: "Wire labels",

    kind: Kind::Choice(LABEL_RULES),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Settings(label_rule_setting),
};

/// `wiring.label_form`: how conductor labels are drawn, `above` (one run, the default) or `inline` (the number in a
/// gap of the wire); a wire type may say otherwise.
pub static WIRING_LABEL_FORM: Entry = Entry {
    key: "wiring.label_form",
    label: "Wire label form",
    group: "Wire labels",

    kind: Kind::Choice(<ecad_model::connectivity::wiring::LabelForm as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's label form ([`WIRING_LABEL_FORM`]).
pub fn label_form(doc: &ecad_model::Document) -> ecad_model::connectivity::wiring::LabelForm {
    ecad_model::registry::resolve(doc, &WIRING_LABEL_FORM, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// `wiring.label_box`: whether an inline number has a box round it; without one the wire stops short of the number at each
/// end. For the whole project.
pub static WIRING_LABEL_BOX: Entry = Entry {
    key: "wiring.label_box",
    label: "Box round an inline number",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Whether the project's inline numbers have a box ([`WIRING_LABEL_BOX`]).
pub fn label_box(doc: &ecad_model::Document) -> bool {
    on(doc, &WIRING_LABEL_BOX)
}

/// `wiring.label_potential`: whether a wire label shows the potential its number does not say already.
pub static WIRING_LABEL_POTENTIAL: Entry = Entry {
    key: "wiring.label_potential",
    label: "Potential on the wire label",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.label_size`: whether a wire label shows the cross-section.
pub static WIRING_LABEL_SIZE: Entry = Entry {
    key: "wiring.label_size",
    label: "Size on the wire label",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.label_colour`: whether a wire label shows the colour.
pub static WIRING_LABEL_COLOUR: Entry = Entry {
    key: "wiring.label_colour",
    label: "Colour on the wire label",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.label_ends`: whether each end of a wire shows where its other end goes (point to point).
pub static WIRING_LABEL_ENDS: Entry = Entry {
    key: "wiring.label_ends",
    label: "Destination at each wire end",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.label_row`: whether the labels of the wires on a PLC slot stand in one row, at one distance from it.
pub static WIRING_LABEL_ROW: Entry = Entry {
    key: "wiring.label_row",
    label: "Wire labels in one row at a PLC slot",
    group: "Wire labels",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.label_copy_colour`: the colour of a copy of a wire's number, so the number itself is told from its copies: a
/// colour code, `#rrggbb`, or `none` to draw a copy as the number is.
pub static WIRING_LABEL_COPY_COLOUR: Entry = Entry {
    key: "wiring.label_copy_colour",
    label: "Colour of a copied number",
    group: "Wire labels",
    kind: Kind::Parsed { max_chars: 16, parse: colour_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

fn colour_ok(t: &str) -> bool {
    ecad_model::objects::styles::StyleColour::parse(t).is_some()
}

/// The project's colour for a copy of a wire's number ([`WIRING_LABEL_COPY_COLOUR`]), as it is written.
pub fn label_copy_colour(doc: &ecad_model::Document) -> String {
    ecad_model::registry::resolve(doc, &WIRING_LABEL_COPY_COLOUR, ecad_model::registry::Scope::project()).text()
}

/// What a wire label shows after the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelShows {
    pub potential: bool,
    pub size: bool,
    pub colour: bool,
    /// Beside the label: at each end, where the other end goes.
    pub ends: bool,
    /// Whether the labels of the wires on a PLC slot stand in one row.
    pub row: bool,
}

impl Default for LabelShows {
    fn default() -> Self {
        LabelShows { potential: true, size: true, colour: true, ends: false, row: true }
    }
}

/// Whether the project shows what the switch `e` is for.
fn on(doc: &ecad_model::Document, e: &'static Entry) -> bool {
    ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).flag()
}

/// What the project's wire labels show.
pub fn label_shows(doc: &ecad_model::Document) -> LabelShows {
    LabelShows {
        potential: on(doc, &WIRING_LABEL_POTENTIAL),
        size: on(doc, &WIRING_LABEL_SIZE),
        colour: on(doc, &WIRING_LABEL_COLOUR),
        ends: on(doc, &WIRING_LABEL_ENDS),
        row: on(doc, &WIRING_LABEL_ROW),
    }
}

/// The shortest labelled wire the project chose, `None` when it chose none.
fn label_min_length_setting(s: &ecad_model::ProjectSettings) -> Option<Value<'_>> {
    s.wiring.label_min_length.map(Value::Length)
}

/// `wiring.label_min_length`: with `each`, the shortest labelled wire, millimetres
pub static WIRING_LABEL_MIN_LENGTH: Entry = Entry {
    key: "wiring.label_min_length",
    label: "Shortest labelled wire",
    group: "Wire labels",

    kind: Kind::Length {
        min: *ecad_model::connectivity::wiring::LABEL_MIN_LENGTHS.start(),
        max: *ecad_model::connectivity::wiring::LABEL_MIN_LENGTHS.end(),
    },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Settings(label_min_length_setting),
};

/// The longest drain label.
pub const MAX_DRAIN_LABEL: usize = 8;

fn drain_label_ok(t: &str) -> bool {
    let n = t.chars().count();
    (1..=MAX_DRAIN_LABEL).contains(&n) && t.trim() == t && !t.chars().any(char::is_control)
}

/// `wiring.cable_drain_label`: what a drain core shows where a core label goes (`SLD`), 1 to
/// [`MAX_DRAIN_LABEL`] characters.
pub static CABLE_DRAIN_LABEL: Entry = Entry {
    key: "wiring.cable_drain_label",
    label: "Drain core label",
    group: "Cables",

    kind: Kind::Parsed { max_chars: MAX_DRAIN_LABEL, parse: drain_label_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's drain label ([`CABLE_DRAIN_LABEL`]).
pub fn drain_label(doc: &ecad_model::Document) -> String {
    let t = ecad_model::registry::resolve(doc, &CABLE_DRAIN_LABEL, ecad_model::registry::Scope::project()).text();
    if drain_label_ok(&t) { t } else { "SLD".to_string() }
}

ecad_model::word_enum! {
    /// Whether a cable shows its length (`LEN = 2m`): under its tag at a slash, beside its core line when drawn as text.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum SlashLength {
        #[default]
        Show,
        Hide,
    }
}

/// `wiring.cable_length`: whether a cable shows its length, at its slash or drawn as text ([`SlashLength`]).
pub static CABLE_SLASH_LENGTH: Entry = Entry {
    key: "wiring.cable_length",
    label: "Cable length at the slash",
    group: "Cables",

    kind: Kind::Choice(<SlashLength as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's [`CABLE_SLASH_LENGTH`].
pub fn slash_length(doc: &ecad_model::Document) -> SlashLength {
    ecad_model::registry::resolve(doc, &CABLE_SLASH_LENGTH, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// `wiring.cable_type`: whether a cable's type (else its cores) is under its tag at a slash.
pub static CABLE_SLASH_TYPE: Entry = Entry {
    key: "wiring.cable_type",
    label: "Cable type at the slash",
    group: "Cables",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.cable_core_size`: whether each core of a cable drawn as text reads its size.
pub static CABLE_CORE_SIZE: Entry = Entry {
    key: "wiring.cable_core_size",
    label: "Core size in a cable's text",
    group: "Cables",
    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Whether a cable's type is under its tag at a slash ([`CABLE_SLASH_TYPE`]).
pub(crate) fn slash_type(doc: &ecad_model::Document) -> bool {
    on(doc, &CABLE_SLASH_TYPE)
}

/// Whether a core of a cable drawn as text reads its size ([`CABLE_CORE_SIZE`]).
pub(crate) fn core_size_shown(doc: &ecad_model::Document) -> bool {
    on(doc, &CABLE_CORE_SIZE)
}

/// `wiring.cable_form`: how a cable with no form of its own is drawn, `slash` or `text` ([`ecad_model::CableForm`]).
pub static CABLE_FORM: Entry = Entry {
    key: "wiring.cable_form",
    label: "Cables drawn as",
    group: "Cables",

    kind: Kind::Choice(<ecad_model::CableForm as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.cable_weight`: the line of a whole cable, against its cores' (a cable's bar on a terminal strip page too).
pub static CABLE_WEIGHT: Entry = look("wiring.cable_weight", "Cable line weight", super::LINE_WEIGHT);

ecad_model::word_enum! {
    /// The line of a cable.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum CableLine {
        #[default]
        Dashed,
        Continuous,
    }
}

/// `wiring.cable_line`: the line of a cable, at its slash and along its trunk; its cores keep their own ([`CableLine`]).
pub static CABLE_LINE: Entry = Entry {
    key: "wiring.cable_line",
    label: "Cable line",
    group: "Wires",
    kind: Kind::Choice(<CableLine as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The canvas linetype of a cable's line ([`CABLE_LINE`]).
pub fn cable_linetype(doc: &ecad_model::Document) -> &'static str {
    crate::styles::wire::linetype(ecad_model::registry::resolve(doc, &CABLE_LINE, ecad_model::registry::Scope::project()).word())
}

/// `wiring.busbar_weight`: a busbar's line.
pub static BUSBAR_WEIGHT: Entry = look("wiring.busbar_weight", "Busbar line weight", super::LINE_WEIGHT);

/// `wiring.junction_dot`: how wide the dot is where a wire ends on another, and a jumper bar's.
pub static JUNCTION_DOT: Entry = look("wiring.junction_dot", "Junction dot diameter", Kind::Length { min: 0.5, max: 3.0 });

const fn look(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: "Wires", kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// The radius of the dot of a T, and of a jumper bar's, in `doc`'s drawing units.
pub fn dot_radius(doc: &ecad_model::Document) -> f64 {
    ecad_model::registry::resolve(doc, &JUNCTION_DOT, ecad_model::registry::Scope::project()).length(doc) / 2.0
}

/// How cable `k` is drawn: its own form, else the project's ([`CABLE_FORM`]).
pub fn cable_form(doc: &ecad_model::Document, k: ecad_model::CableId) -> ecad_model::CableForm {
    #[cfg(feature = "test-counts")]
    crate::dev::count(crate::dev::Counted::CableForm);
    doc.cables()
        .get(&k)
        .and_then(|c| c.form)
        .unwrap_or_else(|| ecad_model::registry::resolve(doc, &CABLE_FORM, ecad_model::registry::Scope::project()).choice().unwrap_or_default())
}

/// `wiring.incoming_supply`: what feeds the project's mains potentials (`400/230 V 3~ 50 Hz`), or `none`
/// ([`crate::wires::incoming`]); no built-in choice, as countries differ.
pub static INCOMING_SUPPLY: Entry = Entry {
    key: "wiring.incoming_supply",
    label: "Incoming supply",
    group: "Wires",
    kind: Kind::Parsed { max_chars: 64, parse: |s| crate::wires::supplies::read(s).is_ok() },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `wiring.incoming_protected_at`: what the protective device ahead of the incoming supply is rated (`32 A`), or `none`
/// ([`crate::wires::incoming`]); not known until it is typed.
pub static INCOMING_PROTECTED_AT: Entry = Entry {
    key: "wiring.incoming_protected_at",
    label: "Incoming supply protected at",
    group: "Wires",
    kind: Kind::Parsed { max_chars: 16, parse: |s| crate::wires::supplies::read_amps(s).is_ok() },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project only: the numbering pass in `ecad_model` reads these three from the project
/// ([`ecad_model::connectivity::wiring::Numbering`]), so a standard may not set them.
const PROJECT: &[Level] = &[Level::Project];

/// `wiring.number_auto`: whether drawing wires numbers them; `no` (a numbering run numbers them).
pub static WIRING_NUMBER_AUTO: Entry = Entry {
    key: ecad_model::connectivity::wiring::NUMBER_AUTO_KEY,
    label: "Number wires as they are drawn",
    group: "Wire numbers",

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: PROJECT,
    project: ProjectSource::Property,
};

/// `wiring.number_cores`: whether cable cores carry wire numbers; `no`.
pub static WIRING_NUMBER_CORES: Entry = Entry {
    key: ecad_model::connectivity::wiring::NUMBER_CORES_KEY,
    label: "Number cable cores",
    group: "Wire numbers",

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: PROJECT,
    project: ProjectSource::Property,
};

/// `wiring.number_order`: where a numbering run goes on a page after the potential and the page, `columns` (top to
/// bottom, then left to right) or `rows` (left to right, then down).
pub static WIRING_NUMBER_ORDER: Entry = Entry {
    key: ecad_model::connectivity::wiring::NUMBER_ORDER_KEY,
    label: "Numbering order",
    group: "Wire numbers",

    kind: Kind::Choice(<ecad_model::connectivity::wiring::NumberOrder as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: PROJECT,
    project: ProjectSource::Property,
};

/// `wiring.number_pattern`: the project's own wire number as a pattern of fields
/// ([`ecad_model::connectivity::number_pattern`]); `none`, so the numbering scheme says.
pub static WIRING_NUMBER_PATTERN: Entry = Entry {
    key: ecad_model::connectivity::number_pattern::NUMBER_PATTERN_KEY,
    label: "Custom wire number",
    group: "Wire numbers",
    kind: Kind::Parsed { max_chars: ecad_model::connectivity::number_pattern::MAX_PATTERN_CHARS, parse: is_number_pattern },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: PROJECT,
    project: ProjectSource::Property,
};

/// Whether `text` is a wire number pattern, or `none`.
fn is_number_pattern(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case("none") || ecad_model::connectivity::number_pattern::NumberPattern::parse(text).is_some()
}

/// What a wire number pattern is, for a person whose own did not read.
pub(crate) const NUMBER_PATTERN_RULE: &str = "A custom wire number is text with {potential}, {page} and {column} where you want them, and ends in \
     {n}, the count. Put a mark that is no digit before {n}: {potential}.{page}-{n}. Write none to number by the scheme.";

/// `wire.cable_text.leg_min`: a text cable on a wire prints on each leg at least this long (millimetres); a wire with no
/// such leg prints it once, on its longest.
pub static CABLE_TEXT_LEG_MIN: Entry = Entry {
    key: "wire.cable_text.leg_min",
    label: "Shortest leg with its own cable text",
    group: "Cables",
    kind: Kind::Length { min: 1.0, max: 1000.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: &[Level::Standard, Level::Project],
    project: ProjectSource::Property,
};

/// Every entry of this file, in the order `defaults` lists them.
pub static ENTRIES: &[&Entry] = &[
    &WIRE_JOIN,
    &WIRING_TEE_FORM,
    &WIRE_SET_SPACING,
    &INCOMING_SUPPLY,
    &INCOMING_PROTECTED_AT,
    &WIRING_LABEL_RULE,
    &WIRING_LABEL_MIN_LENGTH,
    &WIRING_LABEL_FORM,
    &WIRING_LABEL_BOX,
    &WIRING_LABEL_POTENTIAL,
    &WIRING_LABEL_SIZE,
    &WIRING_LABEL_COLOUR,
    &WIRING_LABEL_ENDS,
    &WIRING_LABEL_ROW,
    &WIRING_LABEL_COPY_COLOUR,
    &WIRING_NUMBER_AUTO,
    &WIRING_NUMBER_CORES,
    &WIRING_NUMBER_ORDER,
    &WIRING_NUMBER_PATTERN,
    &CABLE_FORM,
    &CABLE_DRAIN_LABEL,
    &CABLE_SLASH_LENGTH,
    &CABLE_SLASH_TYPE,
    &CABLE_CORE_SIZE,
    &CABLE_TEXT_LEG_MIN,
    &CABLE_WEIGHT,
    &CABLE_LINE,
    &BUSBAR_WEIGHT,
    &JUNCTION_DOT,
];

/// The project's label rule word, `net` or `each` (the registered `wiring.label_rule`; a stored
/// value it does not know resolves as the default).
pub fn label_rule_word(doc: &ecad_model::Document) -> &'static str {
    ecad_model::registry::resolve(doc, &WIRING_LABEL_RULE, ecad_model::registry::Scope::project()).word()
}

/// The project's shortest labelled wire, millimetres (the registered `wiring.label_min_length`;
/// out of range resolves as the default).
pub fn label_min_length(doc: &ecad_model::Document) -> f64 {
    ecad_model::registry::resolve(doc, &WIRING_LABEL_MIN_LENGTH, ecad_model::registry::Scope::project()).number()
}
