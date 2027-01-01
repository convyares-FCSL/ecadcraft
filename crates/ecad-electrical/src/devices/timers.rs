//! What the timer of a device does: on-delay, off-delay, pulse or flashing.
//!
//! # Semantics
//! - It is said in one place: by the device, else by its main part, else by the symbol of its coil
//!   ([`Behaviour`](ecad_model::objects::behaviour::Behaviour)). A delayed contact of its list
//!   ([`ContactEntry::delayed`](ecad_model::objects::devices::ContactEntry::delayed)) says only that it waits for that timer.
//! - The delayed outputs of a safety relay open after its time: they are off-delay.
//! - A delayed contact that is placed is drawn with the symbol for what the timer does ([`crate::symbols::delayed`]). Where nothing says it,
//!   the person chooses the symbol, and the device keeps what that says ([`set_by_symbol`]).
//! - When what the timer does is changed, the delayed contacts drawn with the built-in symbols and the coil of that device are drawn anew
//!   ([`redrawn`](crate::devices::commands::timer::redrawn)); no other device is looked at.
//!
//! Excludes: when a contact moves in a trial (`ecad-simulation`); setting it ([`crate::devices::commands::timer`]).

use ecad_model::objects::behaviour::{Behaviour, FunctionKind, Said, TimerFunction};
use ecad_model::{Device, DeviceId, Document, ObjectRef, Op, RepresentationId, Subject, Word};

use crate::checks::{Fill, Sentence};
use crate::devices::polarity::AS_SYMBOL;
use crate::properties::{DevicePlace, Row};
use crate::symbols::StarterKey as K;
use crate::symbols::delayed;

/// The `setprop` key of what a device's timer does.
pub const FUNCTION_KEY: &str = "timer.function";
/// The `setprop` key of its time.
pub const TIME_KEY: &str = "timer.time";

/// What is known of a device as a timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    /// It is a timer, or has delayed outputs, and does this.
    Does(TimerFunction),
    /// It is a timer, and nothing says which.
    Unset,
    /// Nothing says that it is a timer.
    NotSaid,
    /// It, or its part, says that it is something else.
    Other(FunctionKind),
}

impl Timer {
    /// What it does, where that is known.
    pub fn does(self) -> Option<TimerFunction> {
        if let Timer::Does(does) = self { Some(does) } else { None }
    }

    /// Whether it can have delayed contacts: an on-delay or off-delay timer, or one of which nothing says yet what it does. What gives a
    /// pulse, flashes or latches moves its plain contacts.
    pub(crate) fn may_delay(self) -> bool {
        match self {
            Timer::Does(does) => matches!(does, TimerFunction::OnDelay | TimerFunction::OffDelay),
            Timer::Unset => true,
            Timer::NotSaid | Timer::Other(_) => false,
        }
    }
}

/// What the device and its part say of it, the device first.
fn said_of(d: &Device) -> Said {
    let part = d.main.as_ref().and_then(|line| line.behaviour.as_deref());
    match (d.behaviour.as_deref(), part) {
        (Some(own), Some(part)) => own.over(part),
        (Some(one), None) | (None, Some(one)) => one.clone(),
        (None, None) => Said::default(),
    }
}

/// What the symbols of device `c` say of it: the one that says a kind. Before one is drawn, the one it is made with.
fn symbol_says(doc: &Document, c: DeviceId, d: &Device) -> Option<Behaviour> {
    let drawn = doc.representations_of(Subject::Device(c)).filter_map(|(_, r)| crate::devices::tags::rep_definition(doc, r).map(|(d, _)| d));
    let made_with = || d.definition.and_then(|x| doc.definitions().get(&x));
    let says = drawn.map(|d| &*d.behaviour).find(|b| b.main.kind.is_some());
    says.or_else(|| made_with().map(|d| &*d.behaviour)).cloned()
}

/// What `device`, which is `c`, does: as it, its part and its symbols say together.
pub(crate) fn whole(doc: &Document, c: DeviceId, device: &Device) -> Behaviour {
    symbol_says(doc, c, device).unwrap_or_default().with(&said_of(device))
}

/// What is known of `device`, which is `c`, as a timer. O(its symbols).
pub(crate) fn known(doc: &Document, c: DeviceId, device: &Device) -> Timer {
    let said = said_of(device);
    let whole = symbol_says(doc, c, device).unwrap_or_default().with(&said);
    match whole.main.kind {
        Some(FunctionKind::Timer) => whole.main.figures.timing.map_or(Timer::Unset, Timer::Does),
        Some(FunctionKind::SafetyRelay) => Timer::Does(TimerFunction::OffDelay),
        Some(other) => Timer::Other(other),
        None => Timer::NotSaid,
    }
}

/// What is known of device `c` as a timer. O(its symbols).
pub fn of(doc: &Document, c: DeviceId) -> Timer {
    doc.devices().get(&c).map_or(Timer::NotSaid, |d| known(doc, c, d))
}

/// What a timer does in words: `on-delay`.
pub fn words(does: TimerFunction) -> &'static str {
    match does {
        TimerFunction::OnDelay => "on-delay",
        TimerFunction::OffDelay => "off-delay",
        TimerFunction::Pulse => "pulse",
        TimerFunction::Flashing => "flashing",
    }
}

/// Whether `a` and `b` of one device say different things of its timer, for what is kept of it.
pub(crate) fn said_differs(a: &Device, b: &Device) -> bool {
    let of = |d: &Device| {
        let said = said_of(d).main;
        (said.kind, said.figures.timing)
    };
    of(a) != of(b)
}

/// `device` with its timer doing `does`; `None`: as its part or its symbol says.
pub(crate) fn with_function(doc: &Document, c: DeviceId, device: &Device, does: Option<TimerFunction>) -> Device {
    let mut out = device.clone();
    let mut said = out.behaviour.take().map(|b| *b).unwrap_or_default();
    said.main.figures.timing = does;
    if does.is_none() && said.main.kind == Some(FunctionKind::Timer) {
        said.main.kind = None;
    }
    let is_timer = |said: &Said| {
        let with = Device { behaviour: Some(Box::new(said.clone())), ..device.clone() };
        matches!(known(doc, c, &with), Timer::Does(_) | Timer::Unset)
    };
    if does.is_some() && !is_timer(&said) {
        said.main.kind = Some(FunctionKind::Timer);
    }
    out.behaviour = (!said.is_empty()).then(|| Box::new(said));
    out
}

/// Adds to `ops` the edit that makes device `c` the timer that symbol `key` draws a contact of, when that contact, `labels`, is delayed in its
/// list and nothing says yet what its timer does. What it does now, when it was set.
pub(crate) fn set_by_symbol(doc: &Document, c: DeviceId, key: K, labels: &[String], ops: &mut Vec<Op>) -> Option<TimerFunction> {
    let (_, does) = delayed::delayed_contact(key)?;
    let (_, offer) = crate::references::devices::parse::offer_of(doc, c)?;
    if !matches!(of(doc, c), Timer::Unset | Timer::NotSaid) || !offer.iter().any(|o| o.delayed && o.labels == labels) {
        return None;
    }
    let before = doc.devices().get(&c)?;
    let edited = ops.iter_mut().find_map(|op| if let Op::ModifyDevice { id, after, .. } = op { (*id == c).then_some(after) } else { None });
    if let Some(after) = edited {
        *after = with_function(doc, c, after, Some(does));
    } else {
        ops.push(Op::ModifyDevice { id: c, before: before.clone(), after: with_function(doc, c, before, Some(does)) });
    }
    Some(does)
}

// ---------------------------------------------------------------- its two properties

/// Whether device `c` has the two properties: it is a timer, or has a delayed contact in its list or on a page.
pub(crate) fn has_rows(doc: &Document, c: DeviceId) -> bool {
    let Some(d) = doc.devices().get(&c) else { return false };
    let all = whole(doc, c, d);
    let listed = || crate::references::devices::parse::offer_of(doc, c).is_some_and(|(_, o)| o.iter().any(|p| p.delayed));
    let drawn = || {
        let mut keys = doc.representations_of(Subject::Device(c)).filter_map(|(_, r)| crate::devices::tags::rep_starter(doc, r));
        keys.any(|s| delayed::delayed_contact(s.key).is_some())
    };
    match all.main.kind {
        Some(FunctionKind::Timer) => true,
        _ => listed() || drawn(),
    }
}

/// A time as it is typed and shown: `500 ms`, `5 s`.
fn time_text(ms: u32) -> String {
    use ecad_model::geometry::units::number_text;
    if ms < 1_000 { number_text(f64::from(ms), "ms") } else { number_text(f64::from(ms) / 1_000.0, "s") }
}

/// The rows of device `c` for what its timer does and its time; none for a device that has nothing to do with one.
pub(crate) fn rows(doc: &Document, c: DeviceId) -> Vec<Row> {
    let Some(d) = doc.devices().get(&c).filter(|_| has_rows(doc, c)) else { return Vec::new() };
    let all = whole(doc, c, d);
    let own = d.behaviour.as_deref().map(|b| &b.main.figures);
    let reads = |(word, shown): (&str, &'static str)| (word.to_string(), Sentence::new("{subject}").with("subject", Fill::Word(shown)));
    let function = Row {
        place: DevicePlace::Rating,
        inherited: own.is_none_or(|f| f.timing.is_none()),
        choices: TimerFunction::ALL.iter().map(|f| f.word()).chain(own.and_then(|f| f.timing).map(|_| AS_SYMBOL)).map(String::from).collect(),
        says: TimerFunction::ALL.iter().map(|f| (f.word(), words(*f))).chain([(AS_SYMBOL, "as its part or symbol says")]).map(reads).collect(),
        ..Row::rw(FUNCTION_KEY, "Timer function", of(doc, c).does().map_or_else(String::new, |f| f.word().to_string()))
    };
    let time = Row {
        place: DevicePlace::Rating,
        inherited: own.is_none_or(|f| f.time_ms.is_none()),
        ..Row::rw(TIME_KEY, "Timer time", all.main.figures.time_ms.map(time_text).unwrap_or_default())
    };
    // The delayed outputs of a safety relay do one thing only.
    if all.main.kind == Some(FunctionKind::SafetyRelay) { vec![time] } else { vec![function, time] }
}

/// Whether `key` on `object` is one of the two.
pub(crate) fn is_key(doc: &Document, object: ObjectRef, key: &str) -> bool {
    matches!(object, ObjectRef::Device(c) if matches!(key, FUNCTION_KEY | TIME_KEY) && doc.devices().contains_key(&c))
}

/// The value of one of the two as it is stored on device `c` now.
pub(crate) fn value(doc: &Document, c: DeviceId, key: &str) -> Option<String> {
    rows(doc, c).into_iter().find(|r| r.key == key).map(|r| r.value).filter(|v| !v.is_empty())
}

// ---------------------------------------------------------------- the check

/// The symbols of device `c` that draw a delayed contact for another timer than it has, and what each is drawn for. O(its symbols).
pub(crate) fn misdrawn(doc: &Document, c: DeviceId) -> Vec<(RepresentationId, TimerFunction)> {
    let drawn = doc.representations_of(Subject::Device(c)).filter_map(|(id, r)| {
        let (_, drawn_for) = delayed::delayed_contact(crate::devices::tags::rep_starter(doc, r)?.key)?;
        Some((id, drawn_for))
    });
    let mut all: Vec<_> = drawn.collect();
    if !all.is_empty() {
        let does = of(doc, c).does();
        all.retain(|(_, drawn_for)| does != Some(*drawn_for));
    }
    all
}
