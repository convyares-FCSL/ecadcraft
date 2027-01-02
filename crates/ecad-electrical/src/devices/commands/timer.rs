//! Setting what the timer of a device does and its time, and drawing its symbols anew with it ([`crate::devices::timers`]).

use std::collections::BTreeMap;

use ecad_model::objects::behaviour::{FunctionKind, TimerFunction};
use ecad_model::{DefinitionId, Device, DeviceId, Document, IdAllocator, ItemKind, Op, RepresentationId, Subject, Word};

use crate::devices::polarity::AS_SYMBOL;
use crate::devices::timers::{FUNCTION_KEY, Timer, has_rows, known, of, whole, with_function};
use crate::error::CmdError;
use crate::symbols::StarterKey as K;
use crate::symbols::delayed;

/// The longest time it takes, as the model stores it: milliseconds.
const LONGEST_MS: f64 = 4_294_967_000.0;

/// The ops drawing the timer symbols of device `c` anew once it is `after`: its delayed contacts and its coil, each that is drawn for another
/// function and has a symbol for this one. Empty while what its timer does stays. O(its symbols).
///
/// # Errors
/// A symbol that could not be read.
pub fn redrawn(doc: &Document, ids: &mut IdAllocator, c: DeviceId, after: &Device) -> Result<Vec<Op>, CmdError> {
    let Some(does) = known(doc, c, after).does().filter(|does| of(doc, c).does() != Some(*does)) else { return Ok(Vec::new()) };
    let mut to: BTreeMap<K, Vec<(DefinitionId, RepresentationId)>> = BTreeMap::new();
    for (rep, r) in doc.representations_of(Subject::Device(c)) {
        let Some(s) = crate::devices::tags::rep_starter(doc, r) else { continue };
        let new = match delayed::delayed_contact(s.key) {
            Some((kind, _)) => delayed::symbol_of(kind, does),
            None if matches!(s.key, K::CoilOnDelay | K::CoilOffDelay | K::CoilPulse) => delayed::coil_of(does),
            None => None,
        };
        let item = r.items.first().and_then(|i| doc.items().get(i));
        if let Some(new) = new.filter(|new| *new != s.key)
            && let Some(ItemKind::Symbol(drawn)) = item.map(|i| &i.kind)
        {
            to.entry(new).or_default().push((drawn.definition, rep));
        }
    }
    let mut ops = Vec::new();
    for (key, reps) in to {
        let s = crate::symbols::catalogue::starter(key);
        let id = crate::symbols::drawn::definition_for(doc, ids, s, &mut ops)?;
        ops.extend(crate::symbols::commands::drawn_with(doc, ids, &reps, id, &*crate::symbols::drawn::drawn(doc, s)?)?);
    }
    Ok(ops)
}

/// The milliseconds of a typed time: `500 ms`, `5 s`, `5`, `2 min`, `1 h`.
///
/// # Errors
/// It is none, or is no longer than nothing.
fn read_time(text: &str) -> Result<u32, CmdError> {
    let t = text.trim().to_ascii_lowercase();
    let units = [("ms", 1.0), ("min", 60_000.0), ("s", 1_000.0), ("h", 3_600_000.0), ("", 1_000.0)];
    let number = units.iter().find_map(|(unit, ms)| t.strip_suffix(unit).map(|n| (n.trim().replace(',', "."), ms)));
    let ms = number.and_then(|(n, ms)| n.parse::<f64>().ok().map(|n| (n * ms).round())).filter(|ms| (1.0..=LONGEST_MS).contains(ms));
    let refused = || {
        CmdError::refused(format!("\"{}\" is not a time. Write it like 5 s, 500 ms, 2 min or 1 h.", text.trim().chars().take(40).collect::<String>()))
    };
    ms.map(|ms| ms as u32).ok_or_else(refused)
}

/// `setprop` of one of the two: what the timer of device `c` does, its symbols drawn anew with it, or its time.
///
/// # Errors
/// A word or a time that does not read; a device that is something else by what it or its part says, or has no timer.
pub(crate) fn typed(doc: &Document, ids: &mut IdAllocator, c: DeviceId, key: &str, value: Option<&str>) -> Result<Vec<Op>, CmdError> {
    let before = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let who = || crate::devices::tags::tag_words(doc, c);
    let value = value.map(str::trim).filter(|v| !v.is_empty() && *v != AS_SYMBOL);
    if let Timer::Other(kind) = of(doc, c) {
        return Err(CmdError::refused(format!("{} is a {}, not a timer.", who(), kind.name().to_lowercase())));
    }
    if !has_rows(doc, c) {
        return Err(CmdError::refused(format!(
            "{} is no timer: draw it with a timer coil, or list a delayed contact (setprop `contacts`, as 17/18 NO delayed).",
            who()
        )));
    }
    let after = if key == FUNCTION_KEY {
        if whole(doc, c, before).main.kind == Some(FunctionKind::SafetyRelay) {
            return Err(CmdError::refused(format!("{} is a safety relay: its delayed outputs are always off-delay.", who())));
        }
        let word = |v: &str| {
            let word = v.to_ascii_lowercase().replace(['-', ' '], "_");
            TimerFunction::parse(&word)
                .ok_or_else(|| CmdError::refused(ecad_model::naming::words::unknown_word_message(v, "timer function", TimerFunction::WORDS)))
        };
        with_function(doc, c, before, value.map(word).transpose()?)
    } else {
        let mut after = before.clone();
        let mut said = after.behaviour.take().map(|b| *b).unwrap_or_default();
        said.main.figures.time_ms = value.map(read_time).transpose()?;
        after.behaviour = (!said.is_empty()).then(|| Box::new(said));
        after
    };
    if after == *before {
        return Ok(Vec::new());
    }
    let drawn = redrawn(doc, ids, c, &after)?;
    let mut ops = vec![Op::ModifyDevice { id: c, before: before.clone(), after }];
    ops.extend(drawn);
    Ok(ops)
}
