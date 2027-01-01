//! The signal list's channel data: a channel's PLC variable and safe state,
//! what it drives, the Test column's states, and **Make PLC variables**.
//!
//! # Semantics
//! - A channel's **PLC variable** is the slot property `plc.ch.<i>.plc_variable`, at most [`MAX_VARIABLE`]
//!   characters with no control character, unique per PLC compared without case
//!   ([`variable_holder`]). A PLC is a node with its slots; the slots in no node are one PLC together.
//! - A channel's **safe state** is `plc.ch.<i>.safe`, for outputs only: a digital output
//!   `off`, `on` or `hold`; an analogue (or IO-Link) output `hold`, `min`, `max` or a value of at
//!   most [`MAX_SAFE`] characters. Unset, the registry's `plc.safe.dq` / `plc.safe.ao` at the slot's
//!   level applies ([`safe_default`]). What the part fixes ([`safe_fixed`]) wins over both and is not set.
//! - **Drives** ([`drives`]) are the channel's targets (the tagged devices on its nets) less
//!   the pass-through devices: terminals and connector halves. Checked against the code (house rule
//!   3): a terminal's two sides and a plug's mating halves are one net already, joined by their
//!   definition's bridges (`ecad_model::connectivity`, join 3), so the end device is on the
//!   channel's own net and no hop across a pass-through is needed. With no other target the last
//!   pass-through is shown.
//! - [`TestState`] is defined here for later; only `None` is produced for now.

use crate::CmdError;
use std::collections::BTreeSet;

use ecad_model::{DeviceId, Document, Op, PageId, Pt};

use crate::checks::Sentence;
use crate::defaults::plc::SafeState;
use crate::defaults::{self};
use crate::language::{Language, Prints};
use crate::plc::node::{self, NodeRef};
use ecad_model::objects::plc::{Channel, ChannelKind, ChannelSafety, PlcSlot, Signal};
use ecad_model::objects::signal_range::{CUSTOM_UNIT, EngineeringUnit, RangeEnd, RangeError, SignalRange};
use ecad_model::registry::Scope;

/// The field names of a channel's PLC variable and safe state (`plc.ch.<i>.plc_variable`, `plc.ch.<i>.safe`).
pub const PLC_VARIABLE: &str = "plc_variable";
pub const SAFE: &str = "safe";
/// Those of its signal, the kind of its signal, and whether it is stated not used.
pub const SIGNAL: &str = "signal";
pub const KIND: &str = "kind";
pub const NOT_USED: &str = "not_used";
/// Those of what its value stands for: the whole range (`0..10 bar`), and each part of it.
pub const RANGE: &str = "range";
pub const MIN: &str = "min";
pub const MAX: &str = "max";
pub const UNIT: &str = "unit";
/// That of its being a safety channel or an ordinary one.
pub const SAFETY: &str = "safety";
/// What gives a channel's safety back to its slot, where a word says it.
pub const AS_SLOT: &str = "slot";
/// Longest PLC variable.
pub(crate) const MAX_VARIABLE: usize = 128;
/// Longest safe value.
pub(crate) const MAX_SAFE: usize = 16;
/// The safe words of a digital output.
pub(crate) const DQ_SAFE: &[&str] = <SafeState as ecad_model::Word>::WORDS;
/// The safe words of an analogue output (besides a value).
pub(crate) const AO_SAFE: [&str; 3] = ["hold", "min", "max"];
/// Most channels **Make PLC variables** fills in one call (bounded by the slots' channel counts anyway).
pub(crate) const MAX_MADE: usize = 20_000;

/// The value check of a PLC variable: trimmed, 1 to [`MAX_VARIABLE`] characters, no control
/// character. Empty clears.
///
/// # Errors
/// Too long, or a control character.
pub(crate) fn variable_value(value: Option<&str>) -> Result<Option<String>, CmdError> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    if v.chars().count() > MAX_VARIABLE || v.chars().any(char::is_control) {
        return Err(CmdError::refused(format!("A PLC variable is 1 to {MAX_VARIABLE} characters, with no control characters.")));
    }
    Ok(Some(v.to_string()))
}

/// The signal of `kind` that `text` names, or the refusal that lists them.
///
/// # Errors
/// No signal of that name.
pub fn signal_named(kind: ChannelKind, text: &str) -> Result<Signal, CmdError> {
    Signal::parse(kind, text).ok_or_else(|| {
        let words: Vec<String> = kind.signals().iter().map(Signal::text).collect();
        let own = if kind == ChannelKind::IoLink { "" } else { ", or `custom:` and its name" };
        CmdError::refused(format!("`{}` is not a signal of {}: {}{own}.", text.trim(), kind_noun(kind), words.join(", ")))
    })
}

/// The refusal of a unit no list has, naming those there are.
fn no_unit(text: &str) -> CmdError {
    let units: Vec<&str> = EngineeringUnit::LISTED.iter().map(EngineeringUnit::label).collect();
    CmdError::refused(format!("`{text}` is not a unit: {}, or `{CUSTOM_UNIT}` and its name.", units.join(", ")))
}

/// The refusal of a range for a channel of `kind`.
pub(crate) fn no_range(kind: ChannelKind) -> CmdError {
    CmdError::refused(format!("{} has no range: only an analogue, a position or a measurement channel has one.", capital(kind_noun(kind))))
}

/// Range `now` with `what` of it ([`RANGE`], [`MIN`], [`MAX`] or [`UNIT`]) as `value` says; `None` clears that. The name
/// of a unit of the person's own that it has already needs no `custom:`.
///
/// # Errors
/// A value that is not a number, or a unit that is not listed.
pub(crate) fn range_with(now: SignalRange, what: &str, value: Option<&str>) -> Result<SignalRange, CmdError> {
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    let own = now.unit.clone().filter(|u| u.quantity().is_none());
    let end = |t: &str| {
        RangeEnd::parse(t).ok_or_else(|| CmdError::refused(format!("`{}` is not a value of a range: a number, as `0` or `2.5`.", t.trim())))
    };
    let unit = |t: &str| {
        let same = own.clone().filter(|u| u.label() == t.trim());
        EngineeringUnit::parse(t).or(same).ok_or_else(|| no_unit(t.trim()))
    };
    Ok(match what {
        MIN => SignalRange { min: value.map(end).transpose()?, ..now },
        MAX => SignalRange { max: value.map(end).transpose()?, ..now },
        UNIT => SignalRange { unit: value.map(unit).transpose()?, ..now },
        _ => {
            let text = value.unwrap_or_default();
            let kept = own.as_ref().and_then(|u| text.trim_end().strip_suffix(u.label()));
            match (SignalRange::parse(text), kept) {
                (Ok(r), _) => r,
                (Err(_), Some(ends)) if SignalRange::parse(ends).is_ok_and(|r| r.unit.is_none()) => {
                    SignalRange { unit: own, ..SignalRange::parse(ends).unwrap_or_default() }
                }
                (Err(RangeError::Unit(u)), _) => return Err(no_unit(&u)),
                (Err(RangeError::Value(v)), _) => {
                    return Err(CmdError::refused(format!("`{v}` is not a value of a range: write both ends and the unit, as `0..10 bar`.")));
                }
            }
        }
    })
}

/// What `text` says of a channel's safety: `safety`, `standard`, or `None` for what its slot says ([`AS_SLOT`]).
///
/// # Errors
/// Any other word, with those there are.
pub(crate) fn safety_named(text: &str) -> Result<Option<ChannelSafety>, CmdError> {
    use ecad_model::Word;
    if ["", AS_SLOT, AS_ITS_SLOT].iter().any(|w| text.trim().eq_ignore_ascii_case(w)) {
        return Ok(None);
    }
    // As Properties offers it: `Safety channel`.
    let word = text.trim().trim_end_matches("channel");
    ChannelSafety::parse(word).map(Some).ok_or_else(|| {
        let words = ChannelSafety::WORDS.join(", ");
        CmdError::refused(format!("`{}` is not what a channel's safety can be: {words}, or `{AS_SLOT}` for as its slot is.", text.trim()))
    })
}

/// [`AS_SLOT`] as a list offers it.
pub const AS_ITS_SLOT: &str = "As its slot";

/// A channel's safety as a list offers it, where nothing beside it says what it is of.
pub fn safety_choice(s: ChannelSafety) -> &'static str {
    match s {
        ChannelSafety::Safety => "Safety channel",
        ChannelSafety::Standard => "Standard channel",
    }
}

/// `noun` with a capital, to begin a sentence.
fn capital(noun: &str) -> String {
    noun.get(..1).unwrap_or_default().to_uppercase() + noun.get(1..).unwrap_or_default()
}

/// The code of a channel's kind, as a slot of only such channels is called (`DI`).
pub fn kind_code(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::DigitalIn => "DI",
        ChannelKind::DigitalOut => "DQ",
        ChannelKind::AnalogIn => "AI",
        ChannelKind::AnalogOut => "AO",
        ChannelKind::IoLink => "IOL",
        ChannelKind::Position => "Position",
        ChannelKind::Measurement => "Measurement",
    }
}

/// `4 DI, 2 DQ, 2 AI`: how many channels of each kind carry `signals`, the kinds in the order they come.
pub fn kind_counts<'a>(signals: impl IntoIterator<Item = &'a Signal>) -> Vec<(ChannelKind, u32)> {
    let mut counts: Vec<(ChannelKind, u32)> = Vec::new();
    for kind in signals.into_iter().map(Signal::kind) {
        match counts.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => counts.push((kind, 1)),
        }
    }
    counts
}

/// [`kind_counts`] in words: `4 DI, 2 DQ, 2 AI`.
pub fn counts_words(counts: &[(ChannelKind, u32)]) -> String {
    counts_in(Language::English, counts)
}

/// [`counts_words`] in `lang`.
pub(crate) fn counts_in(lang: Language, counts: &[(ChannelKind, u32)]) -> String {
    counts.iter().map(|(k, n)| format!("{n} {}", lang.say(kind_code(*k)))).collect::<Vec<_>>().join(", ")
}

/// The signal's name in `lang`; one of a person's own as they typed it.
pub(crate) fn signal_words(lang: Language, s: &Signal) -> &str {
    if s.text().starts_with(ecad_model::objects::plc::CUSTOM_SIGNAL) { s.label() } else { lang.say(s.label()) }
}

/// What a channel of `kind` is, in a list: `Digital input`.
pub fn kind_name(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::DigitalIn => "Digital input",
        ChannelKind::DigitalOut => "Digital output",
        ChannelKind::AnalogIn => "Analogue input",
        ChannelKind::AnalogOut => "Analogue output",
        ChannelKind::IoLink => "IO-Link port",
        ChannelKind::Position => "Position",
        ChannelKind::Measurement => "Measurement",
    }
}

/// `a digital input`.
pub fn kind_noun(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::DigitalIn => "a digital input",
        ChannelKind::DigitalOut => "a digital output",
        ChannelKind::AnalogIn => "an analogue input",
        ChannelKind::AnalogOut => "an analogue output",
        ChannelKind::IoLink => "an IO-Link port",
        ChannelKind::Position => "a position input",
        ChannelKind::Measurement => "a measurement input",
    }
}

/// The kind `text` names: its code (`DQ`, `DO`) or its word (`digital_out`), in any case.
///
/// # Errors
/// No kind of that name, with those there are.
pub fn kind_named(text: &str) -> Result<ChannelKind, CmdError> {
    use ecad_model::Word;
    let t = text.trim();
    let t = if t.eq_ignore_ascii_case("do") { "DQ" } else { t };
    ChannelKind::ALL.iter().copied().find(|k| kind_code(*k).eq_ignore_ascii_case(t) || k.word().eq_ignore_ascii_case(t)).ok_or_else(|| {
        let codes: Vec<&str> = ChannelKind::ALL.iter().map(|k| kind_code(*k)).collect();
        CmdError::refused(format!("`{t}` is not what a channel can be: {}.", codes.join(", ")))
    })
}

/// The safe states a slot's outputs take when they have none of their own, as the project sets them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SafeDefaults {
    digital: Option<String>,
    other: Option<String>,
}

impl SafeDefaults {
    /// Those of slot `c`: the registry's at the slot's level.
    pub fn of(doc: &Document, c: DeviceId) -> SafeDefaults {
        let at = Scope { component: Some(c), ..Scope::project() };
        let read = |e| Some(ecad_model::registry::resolve(doc, e, at).text()).filter(|w| !w.is_empty());
        SafeDefaults { digital: read(&defaults::plc::SAFE_DQ), other: read(&defaults::plc::SAFE_AO) }
    }

    /// The one a channel of `kind` takes; `None` for an input.
    pub fn for_kind(&self, kind: ChannelKind) -> Option<&str> {
        match kind {
            ChannelKind::DigitalOut => self.digital.as_deref(),
            ChannelKind::AnalogOut | ChannelKind::IoLink => self.other.as_deref(),
            ChannelKind::DigitalIn | ChannelKind::AnalogIn | ChannelKind::Position | ChannelKind::Measurement => None,
        }
    }
}

/// The value check of a safe state for a channel of `kind` (`None`: any output, for a channel whose signal is not
/// known). Words are stored in lower case; a value is kept as typed,
/// trimmed. Empty clears.
///
/// # Errors
/// An input, a word the kind does not take, too long, or a control character.
pub fn safe_value(kind: Option<ChannelKind>, value: Option<&str>) -> Result<Option<String>, CmdError> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    if let Some(k) = kind
        && !k.direction().sets()
    {
        let noun = capital(kind_noun(k));
        return Err(CmdError::refused(format!("{noun} has no safe state; only outputs have one.")));
    }
    let lower = v.to_lowercase();
    if kind == Some(ChannelKind::DigitalOut) {
        return DQ_SAFE
            .iter()
            .find(|w| **w == lower)
            .map(|w| Some((*w).to_string()))
            .ok_or_else(|| CmdError::refused("A digital output's safe state is Off, On or Hold."));
    }
    if let Some(w) = DQ_SAFE.iter().chain(AO_SAFE.iter()).find(|w| **w == lower) {
        // `on` and `off` are a digital output's words; an analogue output takes a value instead.
        let digital_only = <SafeState as ecad_model::Word>::parse(w).is_some_and(|s| s != SafeState::Hold);
        if kind == Some(ChannelKind::AnalogOut) && digital_only {
            return Err(CmdError::refused("An analogue output's safe state is Hold, Min, Max or a value (`4 mA`)."));
        }
        return Ok(Some((*w).to_string()));
    }
    if v.chars().count() > MAX_SAFE || v.chars().any(char::is_control) {
        return Err(CmdError::refused(format!("A safe value is 1 to {MAX_SAFE} characters, with no control characters.")));
    }
    Ok(Some(v.to_string()))
}

/// Take from `ch` what a channel of `kind` cannot hold: a safe state of another kind, a range.
pub(crate) fn drop_what_does_not_fit(ch: &mut Channel, kind: Option<ChannelKind>) {
    if ch.safe.as_ref().is_some_and(|s| safe_value(kind, Some(&s.to_string())).is_err()) {
        ch.safe = None;
    }
    if !kind.is_some_and(ChannelKind::has_range) {
        ch.range = None;
    }
}

/// The safe state the part fixes for a channel of `kind` that is a `safety` channel, which nothing typed changes: a
/// safety output switches off. `None`: the part fixes none.
pub fn safe_fixed(kind: ChannelKind, safety: Option<ChannelSafety>) -> Option<&'static str> {
    (kind == ChannelKind::DigitalOut && safety == Some(ChannelSafety::Safety)).then_some("off")
}

/// Who states that a slot is safety-rated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SafetyRated {
    /// Nobody: "not stated", not "not a safety slot".
    #[default]
    NotStated,
    /// The slot, where a person said so.
    Slot,
    /// Its part: the library symbol it is made from. It wins, and nothing set on the slot changes it.
    Part,
}

impl SafetyRated {
    /// Whether the slot is safety-rated, whoever says so.
    pub fn is_rated(self) -> bool {
        self != SafetyRated::NotStated
    }
}

/// Who states that slot `c` is safety-rated.
pub fn safety_of(doc: &Document, c: DeviceId) -> SafetyRated {
    let part = doc.devices().get(&c).and_then(|d| d.definition).and_then(|id| doc.definitions().get(&id));
    if let Some(ecad_model::DeviceType::PlcSlot(m)) = part.map(|d| &d.device_type)
        && m.attributes.safety_rated
    {
        return SafetyRated::Part;
    }
    match crate::plc::edit::slot_of(doc, c) {
        Some(m) if m.attributes.safety_rated => SafetyRated::Slot,
        _ => SafetyRated::NotStated,
    }
}

/// [`safe_value`] for channel `i` of slot `c`, which is now as `m` says: the value it may take there.
///
/// # Errors
/// Those of [`safe_value`], and a value other than the one the part fixes. Clearing is always taken.
pub(crate) fn safe_value_on(doc: &Document, c: DeviceId, m: &PlcSlot, i: u32, value: Option<&str>) -> Result<Option<String>, CmdError> {
    let kind = m.signal_of(i).map(Signal::kind);
    let v = safe_value(kind, value)?;
    let safety = m.safety_of(i, safety_of(doc, c) == SafetyRated::Part);
    match (kind.and_then(|k| safe_fixed(k, safety)), &v) {
        (Some(fixed), Some(w)) if w != fixed => Err(CmdError::refused(format!(
            "{} is safety-rated: the part fixes its safe state at {}.",
            crate::plc::channels::channel_words(doc, c, i),
            safe_words(fixed)
        ))),
        _ => Ok(v),
    }
}

/// A safe value in words: `Off`, `On`, `Hold`, `Min`, `Max`, or the value as stored.
pub fn safe_words(v: &str) -> String {
    safe_word(v).unwrap_or(v).to_string()
}

/// The word of ECAD's own for safe value `v`; `None` for a value of a person's own.
fn safe_word(v: &str) -> Option<&'static str> {
    match <SafeState as ecad_model::Word>::parse(v) {
        Some(SafeState::Off) => return Some("Off"),
        Some(SafeState::On) => return Some("On"),
        Some(SafeState::Hold) => return Some("Hold"),
        None => {}
    }
    match v {
        "min" => Some("Min"),
        "max" => Some("Max"),
        _ => None,
    }
}

/// [`safe_words`] to be said in any language: a value of a person's own stays as they typed it.
pub(crate) fn safe_said(v: &str) -> Sentence {
    safe_word(v).map_or_else(|| Sentence::subject(v), Sentence::new)
}

/// The PLC a slot belongs to: its node's CPU, or `None` for the slots in no node (one PLC together).
pub(crate) fn plc_of(doc: &Document, c: DeviceId) -> Option<DeviceId> {
    match node::node_ref(doc, c) {
        NodeRef::Node(r) => Some(node::cpu_of(doc, r)),
        _ => None,
    }
}

/// The name compared for uniqueness (PLC tools compare names without case).
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The PLC variables of every channel in the PLC `plc` (a CPU's node, or `None`: the slots in no node), as (slot,
/// index, PLC variable). One walk over the project's devices.
pub(crate) fn variables_of_plc(doc: &Document, plc: Option<DeviceId>) -> Vec<(DeviceId, u32, String)> {
    let mut out = Vec::new();
    for (id, x) in doc.devices() {
        let ecad_model::DeviceType::PlcSlot(m) = &x.device_type else { continue };
        let names: Vec<(u32, String)> = m.channels().into_iter().filter_map(|(i, ch)| ch.plc_variable.as_ref().map(|t| (i, t.to_string()))).collect();
        if names.is_empty() || plc_of(doc, *id) != plc {
            continue;
        }
        out.extend(names.into_iter().map(|(i, t)| (*id, i, t)));
    }
    out
}

/// Another channel of the same PLC as slot `c` that holds PLC variable `name` (compared without case), other than
/// channel `i` of `c`.
pub(crate) fn variable_holder(doc: &Document, c: DeviceId, i: u32, name: &str) -> Option<(DeviceId, u32)> {
    let key = name_key(name);
    variables_of_plc(doc, plc_of(doc, c)).into_iter().find(|(x, j, t)| !(*x == c && *j == i) && name_key(t) == key).map(|(x, j, _)| (x, j))
}

/// `PLC variable "Valve_Inlet" is already -N01S02 channel 2 (%Q2.2).`
pub(crate) fn duplicate_words(doc: &Document, name: &str, holder: (DeviceId, u32)) -> String {
    let (c, j) = holder;
    let (auto, _) = crate::plc::address::of_channel(doc, c, j, None, &mut std::collections::BTreeMap::new());
    let (addr, _) = crate::plc::address::shown(doc, c, j, auto);
    let at = addr.map(|a| format!(" ({a})")).unwrap_or_default();
    format!("PLC variable \"{name}\" is already {}{at}.", crate::plc::channels::channel_words(doc, c, j))
}

/// A PLC variable made from a description: spaces and dashes become `_`, other characters
/// are dropped, a digit first gets `_` before it. `None` when nothing is left.
pub(crate) fn make_tag(description: &str) -> Option<String> {
    let mut s = String::new();
    for ch in description.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
        } else if (ch == ' ' || ch == '-' || ch == '_') && !s.ends_with('_') && !s.is_empty() {
            s.push('_');
        }
        if s.len() >= MAX_VARIABLE {
            break;
        }
    }
    let s = s.trim_end_matches('_').to_string();
    if s.is_empty() {
        return None;
    }
    let s = if s.starts_with(|c: char| c.is_ascii_digit()) { format!("_{s}") } else { s };
    Some(s.chars().take(MAX_VARIABLE).collect())
}

/// `base`, else `base_2`, `base_3`… : the first not in `taken` (keys without case).
pub(crate) fn unique_tag(base: &str, taken: &BTreeSet<String>) -> String {
    if !taken.contains(&name_key(base)) {
        return base.to_string();
    }
    for n in 2..100_000u32 {
        let suffix = format!("_{n}");
        let keep = MAX_VARIABLE.saturating_sub(suffix.len());
        let t = format!("{}{suffix}", base.chars().take(keep).collect::<String>());
        if !taken.contains(&name_key(&t)) {
            return t;
        }
    }
    base.to_string()
}

/// Whether device `c` passes a conductor through (a terminal or a connector half): it is not what a
/// channel drives.
pub fn is_pass_through(doc: &Document, c: DeviceId) -> bool {
    use ecad_model::DeviceType;
    doc.devices().get(&c).is_some_and(|d| matches!(d.device_type, DeviceType::TerminalStrip(_) | DeviceType::Connector(_)))
}

/// What a channel drives, from its row's targets: the targets that are not
/// pass-throughs; with none of those, the last pass-through (shown faint).
pub fn drives(targets: &[Target]) -> (Vec<&Target>, bool) {
    let kept: Vec<&Target> = targets.iter().filter(|t| !t.through).collect();
    if !kept.is_empty() {
        return (kept, false);
    }
    (targets.iter().rev().take(1).collect(), true)
}

/// `-K03:A1`, `-K03:A1 +1`; empty when nothing.
pub fn drives_words(targets: &[Target]) -> String {
    let (d, _) = drives(targets);
    match d.as_slice() {
        [] => String::new(),
        [one] => format!("{}:{}", one.device, one.point),
        [first, rest @ ..] => format!("{}:{} +{}", first.device, first.point, rest.len()),
    }
}

/// The Test column's state of a channel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TestState {
    /// No test yet: `—`.
    #[default]
    None,
    /// Passed at a revision: `✓ C`.
    Passed(String),
    /// Passed, then something it depends on changed: `↻ retest`.
    Retest,
    /// The last result failed: `⊘ failed`.
    Failed,
    /// Cannot run yet: `⊘ blocked`.
    Blocked,
}

impl TestState {
    /// The cell's words.
    pub fn words(&self) -> String {
        match self {
            TestState::None => "\u{2014}".into(),
            TestState::Passed(rev) => format!("\u{2713} {rev}"),
            TestState::Retest => "\u{21bb} retest".into(),
            TestState::Failed => "\u{2298} failed".into(),
            TestState::Blocked => "\u{2298} blocked".into(),
        }
    }
}

/// The ops of **Make PLC variables** on `slots`: every used or reserved channel with no PLC variable, not stated not used, gets one from its
/// description, unique in its PLC. Returns the ops and how many per slot.
pub(crate) fn make_variables_ops(doc: &Document, slots: &[DeviceId]) -> (Vec<Op>, Vec<(DeviceId, usize)>) {
    let mut ops = Vec::new();
    let mut made = 0usize;
    let mut counts = Vec::new();
    let mut taken_by_plc: std::collections::BTreeMap<Option<DeviceId>, BTreeSet<String>> = std::collections::BTreeMap::new();
    for c in slots {
        let plc = plc_of(doc, *c);
        let taken = taken_by_plc.entry(plc).or_insert_with(|| variables_of_plc(doc, plc).into_iter().map(|(_, _, t)| name_key(&t)).collect());
        let chans = crate::plc::channel_data(doc, *c);
        let mut n = 0;
        for (i, ch) in &chans {
            if made >= MAX_MADE {
                break;
            }
            if ch.not_used || ch.plc_variable.is_some() || ch.state().is_free() {
                continue;
            }
            let Some(base) = ch.text.as_deref().and_then(make_tag) else { continue };
            let t = unique_tag(&base, taken);
            taken.insert(name_key(&t));
            if crate::plc::channels::set_field(doc, &mut ops, *c, *i, PLC_VARIABLE, Some(&t)).is_err() {
                continue;
            }
            n += 1;
            made += 1;
        }
        counts.push((*c, n));
    }
    (ops, counts)
}

/// What a channel is wired to: another connection point on its nets.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub device: String,
    pub point: String,
    pub place: String,
    /// A terminal or connector half, which the channel passes through.
    pub through: bool,
    /// Where it is drawn (a go-to).
    pub page: Option<PageId>,
    pub at: Option<Pt>,
}
