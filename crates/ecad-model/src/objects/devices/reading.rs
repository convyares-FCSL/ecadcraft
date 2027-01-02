//! Reading a rating text into a device's rating fields: one reader for every group, over one
//! grammar. A value goes to a field by the field's type, so a new field needs no reader code.
//!
//! # Semantics
//! - The text is split into lower-case pieces ([`pieces`]) at white space, `,` and `;`; a comma
//!   between digits is a decimal comma (`0,5 kW` is `0.5 kW`). Numbers read as [`decimal`] says, the
//!   same in a rating and in a field edited on its own.
//! - From each piece on, the longest run of pieces (up to eight) that one field's type reads is that
//!   field's value (`7.5 kW`, `230 V AC / 24 V DC`, `soft start`). A field with a [`Marker::Needed`]
//!   takes a value only after its marker (`eff 91 %`). A field from the datasheet is never read
//!   from the rating text: it is set by itself.
//! - When two fields read a value, the one whose own unit it is wins (`10 kA` is a breaking
//!   capacity, not a current); when that leaves several, the text is asked about ([`Reading::Ask`]):
//!   a bare number needs its unit.
//! - A field given twice, a value this kind of device does not have, or a value out of the group's
//!   range is refused ([`Reading::Refused`]). A value without its marker, a marker without its
//!   value, a value missing what its type needs (a voltage without AC or DC) and a rating missing
//!   what its kind needs (an MCB's curve) are asked about.
//! - Text with a piece no field reads is no rating ([`Reading::NotARating`]): the device's note.
//! - What was read is shown back from the fields, and reading that text again gives the same fields.
//!
//! Every input is hostile: at most [`MAX_CHARS`] characters are read, nothing is indexed, and a
//! number that is not finite is no number.
//!
//! This module excludes where a rating is stored and how a command reports what it read
//! (`ecad-electrical`).

// Rating text is typed or imported: no indexing or slicing that can panic.
#![deny(clippy::indexing_slicing)]

use super::fields::FieldError;
use super::{DeviceType, FieldSource, Fuse, Marker, Protection, RatingField};

/// Most characters a rating text is read from: a whole nameplate typed back (a motor's runs to
/// about 100).
pub const MAX_CHARS: usize = 160;
/// Most pieces one value is read from (`in 230 V AC out 24 V DC`).
const MAX_SPAN: usize = 8;
/// Most pieces a value is looked at for a question when no field reads it.
const MAX_ASKED: usize = 4;

/// The largest rated current of a miniature circuit breaker, in amperes (IEC 60898-1).
const MCB_AMPS: f64 = 125.0;

/// What a rating text reads as.
#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// The device's type with the fields the text gives (its other rating fields empty).
    Rating(Box<DeviceType>),
    /// Ambiguous or incomplete: what is missing, as a question (`the curve (B, C, D, K or Z)…`).
    Ask(String),
    /// A value this device does not have, given twice, or out of range.
    Refused(String),
    /// Not a rating: the text is the device's note.
    NotARating,
}

/// A plain decimal number: digits with one `.` or `,` (`3,2` is 3.2), an optional leading `-`.
/// No exponent, no `inf`/`nan`, no `+`.
pub fn decimal(t: &str) -> Option<f64> {
    let t = t.trim();
    let body = t.strip_prefix('-').unwrap_or(t);
    let (mut sep, mut digits) = (0, 0);
    for c in body.chars() {
        match c {
            '0'..='9' => digits += 1,
            '.' | ',' => sep += 1,
            _ => return None,
        }
    }
    if digits == 0 || sep > 1 {
        return None;
    }
    let x: f64 = t.replace(',', ".").parse().ok()?;
    x.is_finite().then_some(x)
}

/// `text` split into lower-case pieces at white space, `,` and `;`. A comma between digits is a
/// decimal comma (`0,5 kW` reads as `0.5 kW`), not a separator.
pub fn pieces(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().take(MAX_CHARS + 1).collect();
    let text: String = chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(char::is_ascii_digit);
            if *c == ',' && digit(i.checked_sub(1)) && digit(Some(i + 1)) { '.' } else { *c }
        })
        .collect();
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()).map(str::to_lowercase).collect()
}

/// Lower-case `text` read as a number and what follows it, untrimmed (`7.5kw` gives 7.5 and `kw`,
/// `24 v` gives 24 and ` v`); `None` when it does not start with a [`decimal`] number.
pub fn number_unit(lower: &str) -> Option<(f64, &str)> {
    let split = lower.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',' || c == '-')).unwrap_or(lower.len());
    let (num, unit) = lower.split_at(split);
    Some((decimal(num)?, unit))
}

/// Read `text` as the rating of a device of type `t`: its kind kept (a DC motor, a
/// protective device's kind), its rating fields from the text.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::reading::{Reading, read};
/// use ecad_model::objects::devices::{DeviceType, Motor, MotorKind};
/// let m = DeviceType::Motor(Motor::empty(MotorKind::ThreePhase));
/// let Reading::Rating(r) = read(&m, "7,5kW 15.2A DOL") else { panic!() };
/// assert_eq!(r.rating().as_deref(), Some("7.5 kW, 15.2 A, DOL"));
/// assert!(matches!(read(&m, "7.5"), Reading::Ask(_)));
/// assert_eq!(read(&m, "see datasheet"), Reading::NotARating);
/// ```
pub fn read(t: &DeviceType, text: &str) -> Reading {
    let text = text.trim();
    let fields = t.group().rating_fields();
    if text.is_empty() || text.chars().nth(MAX_CHARS).is_some() || fields.is_empty() {
        return Reading::NotARating;
    }
    // A kind with none of its group's rating fields (a contact sensor): its text is the note.
    if !t.rating_fields().any(in_the_text) {
        return Reading::NotARating;
    }
    let ps = expand(t, pieces(text));
    let mut out = t.unrated();
    let mut given: Vec<&'static str> = Vec::new();
    let mut i = 0;
    while i < ps.len() {
        let mut took = 0;
        for n in (1..=MAX_SPAN.min(ps.len() - i)).rev() {
            let span = span(&ps, i, n);
            // A number whose unit follows it (`91 %`, `400/24 V`), or a voltage whose AC or DC
            // follows it, is never read without them.
            let next = ps.get(i + n).map(String::as_str);
            // A number with a word no field reads after it (`7.5 hp`): no rating.
            let unknown = |p: &str| {
                p.starts_with(|c: char| c.is_alphabetic())
                    && !fields.iter().any(|f| (f.reads)(p) || f.marker.words().iter().any(|w| w.split(' ').next() == Some(p)))
            };
            let joins = next.is_some_and(|p| fields.iter().any(|f| (f.reads)(&format!("{span} {p}"))));
            if n == 1
                && number_unit(&span).is_some_and(|(_, u)| u.is_empty())
                && next.is_some_and(|p| unknown(p) && !unit_word(fields, p) && p != "ac" && p != "dc")
                && !joins
            {
                return Reading::NotARating;
            }
            let unit_next = next.is_some_and(|p| unit_word(fields, p)) || joins;
            if (span.ends_with(|c: char| c.is_ascii_digit()) && unit_next) || matches!(next, Some("ac" | "dc")) {
                continue;
            }
            match takers(&out, fields, &span).as_slice() {
                [] => continue,
                [f] => {
                    if given.contains(&f.word) {
                        return Reading::Refused(format!("'{text}' does not read: it gives the {} twice", named(f.label)));
                    }
                    let before = out.problem();
                    if (f.set)(&mut out, Some(&span)).is_err() {
                        return Reading::NotARating;
                    }
                    if before.is_none()
                        && let Some(p) = out.problem()
                    {
                        return Reading::Refused(format!("{}: {p}", f.label));
                    }
                    given.push(f.word);
                    took = n;
                    break;
                }
                several => return Reading::Ask(which(&span, several)),
            }
        }
        if took == 0 {
            return (1..=MAX_ASKED.min(ps.len() - i)).rev().find_map(|n| asked(t, &out, fields, &span(&ps, i, n))).unwrap_or(Reading::NotARating);
        }
        i += took;
    }
    match missing(&out) {
        Some(q) => Reading::Ask(q.to_string()),
        None => Reading::Rating(Box::new(out)),
    }
}

/// Why text did not read as one fuse; each says it as the end of a sentence.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FuseReadError {
    /// The text is unclear: what it needs (`the rated current`).
    #[error("it needs {0}")]
    Ask(String),
    /// The text gives a value a fuse refuses, in [`read`]'s words.
    #[error("{0}")]
    Refused(String),
    /// The text is no fuse rating at all.
    #[error("it is not a fuse rating; write it as 4 A or 6.3 A T")]
    NotAFuse,
}

/// Read `text` as one fuse (of a bank's output or a strip's fuse position).
///
/// # Errors
/// [`FuseReadError`]: what [`read`] asks or refuses, or that the text is no fuse rating.
pub fn read_fuse(text: &str) -> Result<Fuse, FuseReadError> {
    match read(&DeviceType::Protection(Protection::Fuse(super::SingleFuse::default())), text) {
        Reading::Rating(t) => {
            if let DeviceType::Protection(Protection::Fuse(f)) = *t
                && f.rating != Fuse::default()
            {
                Ok(f.rating)
            } else {
                Err(FuseReadError::NotAFuse)
            }
        }
        Reading::Ask(q) => Err(FuseReadError::Ask(q)),
        Reading::Refused(m) => Err(FuseReadError::Refused(m)),
        Reading::NotARating => Err(FuseReadError::NotAFuse),
    }
}

/// Pieces `i..i + n` joined by spaces.
fn span(ps: &[String], i: usize, n: usize) -> String {
    ps.get(i..i + n).map(|s| s.join(" ")).unwrap_or_default()
}

/// The pieces with a protective device's curve and current written together split apart: `C16`
/// is `C` and `16 A`; an electronic circuit protector's currents by channel are one piece (`1: 4 a; 2: 6 a`); a DC motor's
/// voltage without its `DC`, which says nothing more (`24 V DC`, `24 VDC`).
fn expand(t: &DeviceType, ps: Vec<String>) -> Vec<String> {
    if t.as_protection().is_some_and(|p| p.as_electronic().is_some()) {
        return by_channel(ps);
    }
    if matches!(t, DeviceType::Motor(m) if m.kind == super::MotorKind::Dc) {
        let volts = |p: String| p.strip_suffix("vdc").map(|n| format!("{n}v")).unwrap_or(p);
        return ps.into_iter().filter(|p| p != "dc").map(volts).collect();
    }
    if !matches!(t, DeviceType::Protection(_)) {
        return ps;
    }
    let mut out = Vec::with_capacity(ps.len());
    for p in ps {
        let curve = p.get(..1).filter(|c| matches!(*c, "b" | "c" | "d" | "k" | "z"));
        let rest =
            p.get(1..).filter(|r| r.starts_with(|d: char| d.is_ascii_digit()) && number_unit(r).is_some_and(|(_, u)| u.is_empty() || u == "a"));
        match (curve, rest) {
            (Some(c), Some(r)) => {
                out.push(c.to_string());
                out.push(if r.ends_with('a') { r.to_string() } else { format!("{r}a") });
            }
            _ => out.push(p),
        }
    }
    out
}

/// `ps` with the pieces that give a current by channel (`1:`, `4`, `a`) joined into one, a `;` between two channels.
fn by_channel(ps: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(ps.len());
    let mut open = false;
    for p in ps {
        let starts = p.split_once(':').is_some_and(|(n, _)| crate::naming::words::is_digits(n));
        // After `n:` its number, and after a number its unit.
        let goes_on = open
            && out.last().is_some_and(|l| match l.rsplit([':', ' ']).next() {
                Some("") => decimal(&p).is_some() || number_unit(&p).is_some_and(|(_, u)| matches!(u, "a" | "ma")),
                Some(last) => decimal(last).is_some() && matches!(p.as_str(), "a" | "ma"),
                None => false,
            });
        match out.last_mut() {
            Some(l) if open && starts => *l = format!("{l}; {p}"),
            Some(l) if goes_on => *l = format!("{l} {p}"),
            _ => {
                open = starts;
                out.push(p);
            }
        }
    }
    out
}

/// Whether field `f` is one a rating text gives: the nameplate's and the design's; the others are set by themselves.
fn in_the_text(f: &RatingField) -> bool {
    matches!(f.source, FieldSource::Plate | FieldSource::Design)
}

/// The fields of the rating text that read `span` on `out`. When `span`'s unit is some field's own
/// unit (`mA`), only such fields may take it, even where this kind has none of them (an MCB's
/// `30 mA` is no current).
fn takers<'f>(out: &DeviceType, fields: &'f [RatingField], span: &str) -> Vec<&'f RatingField> {
    let unit = number_unit(span).map(|(_, u)| u.trim().to_string()).filter(|u| !u.is_empty());
    let own = |f: &RatingField| unit.as_deref().is_some_and(|u| u == f.ty.unit().to_lowercase());
    let open: Vec<&RatingField> = fields.iter().filter(|f| in_the_text(f) && admits(f, span)).collect();
    let any_own = fields.iter().any(|f| admits(f, span) && own(f));
    open.into_iter().filter(|f| !any_own || own(f)).filter(|f| (f.set)(&mut out.clone(), Some(span)).is_ok()).collect()
}

/// Whether field `f` may take `span` in a rating text: after its marker when it needs one.
fn admits(f: &RatingField, span: &str) -> bool {
    match f.marker {
        Marker::Needed(_) => f.marker.starts(span),
        // Two bare numbers may be two voltages (`230/400`): as a frequency they need their unit.
        Marker::None | Marker::Allowed(_) => f.ty != super::fields::FieldType::Frequency || decimal(span).is_some() || span.ends_with("hz"),
    }
}

/// Whether `piece` is the unit of a number before it: one of `fields`' units starts it (`vdc`, `%`).
fn unit_word(fields: &[RatingField], piece: &str) -> bool {
    fields.iter().any(|f| {
        let unit = f.ty.unit().to_lowercase();
        !unit.is_empty() && piece.starts_with(&unit)
    }) || fields.iter().any(|f| f.ty.reads_voltages()) && piece.starts_with('v')
}

/// The question when several fields read `span`: its unit for a bare number, else which field.
fn which(span: &str, fields: &[&RatingField]) -> String {
    let names = |f: &&RatingField, unit: bool| {
        if unit && !f.ty.unit().is_empty() { format!("{} ({})", f.ty.unit(), named(f.label)) } else { named(f.label) }
    };
    let bare = number_unit(span).is_some_and(|(_, u)| u.trim().is_empty());
    let listed: Vec<String> = fields.iter().map(|f| names(f, bare)).collect();
    if bare { format!("a unit for {span}: {}?", or_list(&listed)) } else { format!("which {span} is: {}?", or_list(&listed)) }
}

/// `label` inside a sentence: its first letter lower case unless it starts an abbreviation (`AC-3
/// current` stays).
fn named(label: &str) -> String {
    let mut c = label.chars();
    match (c.next(), c.next()) {
        (Some(first), Some(second)) if !second.is_uppercase() && second != '-' => first.to_lowercase().chain(label.chars().skip(1)).collect(),
        _ => label.to_string(),
    }
}

/// `a`, `a or b`, `a, b or c`.
fn or_list(items: &[String]) -> String {
    match items.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

/// What to ask or refuse when no field of the rating text reads `span`; `None` when it is no
/// rating word at all.
fn asked(t: &DeviceType, out: &DeviceType, fields: &[RatingField], span: &str) -> Option<Reading> {
    let example = |f: &RatingField| match f.marker.words().first() {
        Some(m) => format!("{m} {}", f.ty.example()),
        None => f.ty.example().to_string(),
    };
    // A marker with a value its type refuses (`cos φ 1.2`).
    if let Some((f, reason)) = fields
        .iter()
        .filter(|f| matches!(f.marker, Marker::Needed(_)) && f.marker.starts(span) && !f.marker.words().contains(&span))
        .find_map(|f| match (f.set)(&mut out.clone(), Some(span)) {
            Err(FieldError::Bad(reason)) => Some((f, reason)),
            Ok(()) | Err(_) => None,
        })
    {
        return Some(Reading::Ask(format!("the {} as {reason}", named(f.label))));
    }
    // A marker with no value after it.
    if let Some(f) = fields.iter().find(|f| f.marker.words().contains(&span)) {
        return Some(Reading::Ask(format!("the {}, for example {}", named(f.label), example(f))));
    }
    // A bare number no field of the rating text takes as it is: its unit is asked for.
    if number_unit(span).is_some_and(|(_, u)| u.is_empty()) {
        let units: Vec<String> = fields
            .iter()
            .filter(|f| in_the_text(f) && (f.set)(&mut out.clone(), None) != Err(FieldError::NotHere))
            .filter(|f| !f.ty.unit().is_empty() || f.ty.reads_voltages())
            .map(|f| format!("{} ({})", f.ty.example(), named(f.label)))
            .collect();
        return (!units.is_empty()).then(|| Reading::Ask(format!("a unit for {span}, for example {}", or_list(&units))));
    }
    // A value of a field set by itself.
    if let Some(f) = fields.iter().find(|f| f.source == FieldSource::Datasheet && (f.reads)(span) && (f.set)(&mut out.clone(), Some(span)).is_ok()) {
        return Some(Reading::Refused(format!("the {} comes from the datasheet: set it by itself (rating.{})", named(f.label), f.word)));
    }
    // A current for a channel the device does not have.
    if let Some((f, Err(FieldError::Bad(reason)))) = fields
        .iter()
        .find(|f| f.ty == super::fields::FieldType::ChannelCurrents && (f.reads)(span))
        .map(|f| (f, (f.set)(&mut out.clone(), Some(span))))
    {
        return Some(Reading::Ask(format!("the {} as {reason}", named(f.label))));
    }
    // A value this kind of device does not have.
    if let Some(f) = fields.iter().find(|f| admits(f, span) && (f.reads)(span) && (f.set)(&mut out.clone(), Some(span)) == Err(FieldError::NotHere)) {
        return Some(Reading::Refused({
            let who = who(t);
            let a = if who.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            format!("{} is not a rating of {a} {who}", named(f.label))
        }));
    }
    // A number with a field's unit that its type refuses (a voltage without AC or DC).
    let unit = number_unit(span).map(|(_, u)| u.trim().to_string()).filter(|u| !u.is_empty());
    let refused = unit.and_then(|unit| {
        fields.iter().filter(|f| in_the_text(f) && admits(f, span)).find_map(|f| {
            let own = f.ty.unit().to_lowercase();
            let near =
                if own.is_empty() { f.ty.reads_voltages() && (unit.starts_with('v') || unit.starts_with('/')) } else { unit.starts_with(&own) };
            match (f.set)(&mut out.clone(), Some(span)) {
                Err(FieldError::Bad(reason)) if near => Some(Reading::Ask(format!("the {} as {reason}", named(f.label)))),
                Ok(()) | Err(_) => None,
            }
        })
    });
    if refused.is_some() {
        return refused;
    }
    // A value without its marker.
    let unmarked: Vec<&RatingField> = fields
        .iter()
        .filter(|f| in_the_text(f) && matches!(f.marker, Marker::Needed(_)) && (f.reads)(span))
        .filter(|f| (f.set)(&mut out.clone(), Some(span)).is_ok())
        .collect();
    let marked = |f: &&RatingField| {
        let mut shown = out.clone();
        let text = f.marker.words().first().map_or_else(|| span.to_string(), |m| format!("{m} {span}"));
        match (f.set)(&mut shown, Some(&text)) {
            Ok(()) => (f.get)(&shown).unwrap_or(text),
            Err(_) => text,
        }
    };
    match unmarked.as_slice() {
        [] => None,
        [f] => Some(Reading::Ask(format!("whether {span} is the {}; write {}", named(f.label), marked(f)))),
        several => {
            let ways: Vec<String> = several.iter().map(|f| format!("{} ({})", marked(f), named(f.label))).collect();
            Some(Reading::Ask(format!("which {span} is: write {}", or_list(&ways))))
        }
    }
}

/// What a rating of `t`'s kind must give and does not, as a question.
fn missing(t: &DeviceType) -> Option<&'static str> {
    const CURVE: &str = "the curve (B, C, D, K or Z), for example C16";
    const AMPS: &str = "the rated current, for example 16 A";
    const RANGE: &str = "the current setting range, for example 2.5–4 A";
    match t {
        DeviceType::Protection(Protection::Fuse(f) | Protection::FuseTerminalBlock(f)) => f.rating.rated_current.is_none().then_some(AMPS),
        // A moulded-case breaker has no curve: its text gives its breaking capacity, or a current no MCB has.
        DeviceType::Protection(Protection::Mcb(b))
            if b.curve.is_none() && b.breaking.is_none() && b.rated_current.is_none_or(|a| a.0 <= MCB_AMPS) =>
        {
            Some(CURVE)
        }
        DeviceType::Protection(Protection::Mcb(b)) => b.rated_current.is_none().then_some(AMPS),
        DeviceType::Protection(Protection::Rcbo(b)) if b.curve.is_none() => Some(CURVE),
        DeviceType::Protection(Protection::Rcbo(b)) => b.rated_current.is_none().then_some(AMPS),
        DeviceType::Protection(Protection::Rcd(r)) => r.residual.is_none().then_some("the residual current, for example 30 mA"),
        DeviceType::Protection(Protection::MotorBreaker(m)) => m.current_range.is_none().then_some(RANGE),
        DeviceType::Protection(Protection::Overload(o)) => o.current_range.is_none().then_some(RANGE),
        DeviceType::Protection(Protection::FuseBank(_) | Protection::ElectronicProtector(_))
        | DeviceType::PowerSupply(_)
        | DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => None,
    }
}

/// The kind of device `t` is, in words (`fuse`, `transformer`, `manual switch`).
fn who(t: &DeviceType) -> String {
    match t {
        DeviceType::Protection(p) => p.kind().label().to_string(),
        DeviceType::PowerSupply(super::PowerSupply::Psu(_)) => "power supply".into(),
        DeviceType::PowerSupply(super::PowerSupply::Transformer(_)) => "transformer".into(),
        DeviceType::Switching(s) if s.control().is_none() => "manual switch".into(),
        DeviceType::Motor(m) => m.kind.label().to_string(),
        DeviceType::Switching(_)
        | DeviceType::Sensor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => t.group().label().to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::devices::{
        ElectronicProtector, FuseBank, Indicator, Load, Motor, MotorKind, OperatorKind, Output, PowerSupply, ProtectionKind as K, Sensing, Sensor,
        SignalType, Transformer,
    };

    fn shown(t: &DeviceType, text: &str) -> String {
        match read(t, text) {
            Reading::Rating(r) => r.rating().unwrap_or_default(),
            Reading::Ask(q) => format!("ask: {q}"),
            Reading::Refused(m) => format!("refused: {m}"),
            Reading::NotARating => "note".into(),
        }
    }

    fn kind(k: &str) -> DeviceType {
        match k {
            "motor" => DeviceType::Motor(Motor::empty(MotorKind::ThreePhase)),
            "dc motor" => DeviceType::Motor(Motor::empty(MotorKind::Dc)),
            "mcb" => DeviceType::Protection(K::Mcb.empty()),
            "rcd" => DeviceType::Protection(K::Rcd.empty()),
            "rcbo" => DeviceType::Protection(K::Rcbo.empty()),
            "mpcb" => DeviceType::Protection(K::MotorBreaker.empty()),
            "overload" => DeviceType::Protection(K::Overload.empty()),
            "ecp" => DeviceType::Protection(Protection::ElectronicProtector(ElectronicProtector { channels: 4, ..Default::default() })),
            "fuse" => DeviceType::Protection(K::Fuse.empty()),
            "fuse terminal" => DeviceType::Protection(K::FuseTerminalBlock.empty()),
            "psu" => DeviceType::PowerSupply(PowerSupply::default()),
            "transformer" => DeviceType::PowerSupply(PowerSupply::Transformer(Transformer::default())),
            "coil" => DeviceType::Switching(OperatorKind::Coil.empty()),
            "ssr" => DeviceType::Switching(OperatorKind::SolidState.empty()),
            "manual" => DeviceType::Switching(OperatorKind::Manual.empty()),
            "load" => DeviceType::Load(Load::default()),
            "lamp" => DeviceType::Indicator(Indicator::empty(SignalType::Steady)),
            "meter" => DeviceType::Indicator(Indicator::empty(SignalType::Meter)),
            "ct" => DeviceType::Sensor(Box::new(Sensor::empty(Sensing::CurrentTransformer, Output::Signal))),
            "pnp" => DeviceType::Sensor(Box::new(Sensor::empty(Sensing::Proximity, Output::Pnp))),
            other => panic!("no kind {other}"),
        }
    }

    /// Every group's rating reads into its fields by their types, and what is shown reads back the same.
    #[test]
    fn a_rating_reads_into_fields_by_type_and_back() {
        for (k, text, want) in [
            ("motor", "7,5kW 15.2A DOL", "7.5 kW, 15.2 A, DOL"),
            ("motor", "370 W", "0.37 kW"),
            ("dc motor", "250 W 24 VDC 13 A 3000 rpm eff 80 %", "0.25 kW, 24 V, 13 A, 3000 rpm, eff 80 %"),
            ("dc motor", "24 V DC 13 A", "24 V, 13 A"),
            ("mpcb", "2.5-4 A 50 kA", "2.5–4 A, 50 kA"),
            ("mpcb", "2,5–4A", "2.5–4 A"),
            ("overload", "2.5 A - 4 A class 10", "2.5–4 A, class 10"),
            ("overload", "0.4..0.63 A, class 20", "0.4–0.63 A, class 20"),
            ("motor", "cos phi 0,85", "cos φ 0.85"),
            ("motor", "PF 0.85", "cos φ 0.85"),
            ("motor", "η 91%", "eff 91 %"),
            ("motor", "Y-D", "star-delta"),
            ("motor", "soft start", "soft start"),
            ("motor", "VSD", "VFD"),
            ("motor", "400VAC", "400 V"),
            ("motor", "1450 1/min", "1450 rpm"),
            ("motor", "Y/Δ", "Y/Δ"),
            ("motor", "IP 55", "IP55"),
            ("ecp", "2-10 A 24VDC 1P", "2–10 A, 1P, 24 V DC"),
            ("ecp", "1:4A 2: 6 A, 4: 0,5 A; 1-10 A", "1: 4 A; 2: 6 A; 4: 0.5 A, 1–10 A"),
            ("motor", "50/60 Hz", "50/60 Hz"),
            ("motor", "4 kW 60/50Hz 1450 rpm", "4 kW, 50/60 Hz, 1450 rpm"),
            ("psu", "230 V AC / 24 V DC, 5 A, 47-63 Hz", "230 V AC / 24 V DC, 5 A, 47–63 Hz"),
            ("psu", "24 V DC 47..63 Hz", "24 V DC, 47–63 Hz"),
            ("transformer", "400/24 V 250 VA 50/60 Hz", "400 V AC / 24 V AC, 250 VA, 50/60 Hz"),
            (
                "motor",
                "7.5 kW 400 V 15.2 A 50 Hz 1460 rpm cos φ 0.85 eff 91 % IE3 Δ S1 class F IP55 star-delta",
                "7.5 kW, 400 V, 15.2 A, 50 Hz, 1460 rpm, cos φ 0.85, eff 91 %, IE3, Δ, S1, class F, IP55, star-delta",
            ),
            ("mcb", "B16", "curve B, 16 A"),
            ("mcb", "C 16 A", "curve C, 16 A"),
            ("mcb", "16A C", "curve C, 16 A"),
            ("mcb", "C16 6kA 2P", "curve C, 16 A, 6 kA, 2P"),
            ("mcb", "curve B, 16 A", "curve B, 16 A"),
            ("mcb", "250 A 36 kA", "250 A, 36 kA"),
            ("mcb", "36kA 250A 3P", "250 A, 36 kA, 3P"),
            ("mcb", "160 A", "160 A"),
            ("mcb", "C16 6kA 1P+N 230V AC", "curve C, 16 A, 6 kA, 1P+N, 230 V AC"),
            ("rcbo", "13A C 30mA", "curve C, 13 A, 30 mA"),
            ("rcbo", "C13 30mA type AC 6kA", "curve C, 13 A, 30 mA, type AC, 6 kA"),
            ("rcd", "40A 30mA type A Inc 10 kA 4P 400VAC", "40 A, 30 mA, type A, Inc 10 kA, 4P, 400 V AC"),
            ("rcd", "30 mA TYPE b", "30 mA, type B"),
            ("fuse", "6.3 A T", "6.3 A, T"),
            ("fuse", "6,3A", "6.3 A"),
            ("fuse", "NH00 63A gG 120kA 500VAC", "63 A, gG, NH00, 120 kA, 500 V AC"),
            ("fuse", "2 A F 6.3x32", "2 A, F, 6.3x32"),
            ("fuse terminal", "6,3 A T 5x20 250 V AC", "6.3 A, T, 5x20, 250 V AC"),
            ("psu", "24VDC 500mA", "24 V DC, 0.5 A"),
            ("psu", "230VAC / 24VDC, 10A", "230 V AC / 24 V DC, 10 A"),
            ("psu", "in 230 V AC out 24 V DC", "230 V AC / 24 V DC"),
            ("psu", "out 24 V DC in 230 V AC", "230 V AC / 24 V DC"),
            ("psu", "in 230 V AC", "in 230 V AC"),
            ("psu", "1,2 kW 24 V DC", "24 V DC, 1.2 kW"),
            ("transformer", "400/24 V 250 VA 50 Hz uk 4 %", "400 V AC / 24 V AC, 250 VA, 50 Hz, uk 4 %"),
            ("transformer", "11 kV / 400 V 1000 kVA Dyn11 uk 6 %", "11 kV AC / 400 V AC, 1000 kVA, uk 6 %, Dyn11"),
            ("transformer", "11/0.4 kV 1.6 MVA dyn11", "11 kV AC / 400 V AC, 1600 kVA, Dyn11"),
            ("transformer", "in 6,6 kV", "in 6.6 kV AC"),
            ("transformer", "400/230 V 10 kVA 3~", "400 V AC / 230 V AC, 10 kVA, 3~"),
            ("transformer", "400/24 V 250 VA 10,4 A", "400 V AC / 24 V AC, 10.4 A, 250 VA"),
            ("transformer", "in 400 V out 230 V", "400 V AC / 230 V AC"),
            ("transformer", "out 24 V", "out 24 V AC"),
            ("coil", "24VDC", "coil 24 V DC"),
            ("coil", "coil 24 V DC, 3 W", "coil 24 V DC, 3 W"),
            ("coil", "24V DC AC-3 9A 4kW", "coil 24 V DC, AC-3 9 A, 4 kW"),
            ("coil", "24 V DC AC-3 9 A 4 kW Ue 400 V Ith 20 A Ui 690 V", "coil 24 V DC, AC-3 9 A, 4 kW, Ue 400 V, Ith 20 A, Ui 690 V"),
            ("coil", "Ui 690V Ue 400 V AC 230 V AC", "coil 230 V AC, Ue 400 V, Ui 690 V"),
            ("ssr", "24 V DC", "input 24 V DC"),
            ("manual", "ITH 16A", "Ith 16 A"),
            ("load", "9 kW 400VAC 13A 3ph", "9 kW, 400 V AC, 13 A, 3~"),
            ("load", "three-phase 9 kW", "9 kW, 3~"),
            ("load", "0,5 kW", "500 W"),
            ("lamp", "RD, rotating, 24 V DC, 2 W", "red, rotating, 24 V DC, 2 W"),
            ("lamp", "yel", "yellow"),
            ("meter", "400/5 A", "meter, 400/5 A"),
            ("ct", "400/5A", "400/5 A"),
            ("ct", "1000 A / 1 A", "1000/1 A"),
            ("pnp", "supply 24 V DC", "24 V DC"),
            ("pnp", "12,5 V DC", "12.5 V DC"),
        ] {
            let t = kind(k);
            let got = shown(&t, text);
            assert_eq!(got, want, "{k}: {text}");
            assert_eq!(shown(&t, &got), want, "{k}: {got} reads back");
        }
    }

    /// Ambiguous text is asked about, wrong values refused, other words left as the note.
    #[test]
    fn unclear_text_is_asked_wrong_text_refused_and_other_text_kept_as_note() {
        for (k, text, start) in [
            ("motor", "7.5", "ask: a unit for 7.5: W (rated power), V (rated voltage), A (rated current), Hz"),
            ("motor", "91 %", "ask: whether 91 % is the efficiency; write eff 91 %"),
            ("motor", "cos φ", "ask: the power factor, for example cos φ"),
            ("motor", "24 VDC", "ask: the rated voltage as"),
            ("dc motor", "24 V 50 Hz", "refused: "),
            ("motor", "400 V 230 V", "refused: '400 V 230 V' does not read: it gives the rated voltage twice"),
            ("motor", "cos φ 1.2", "ask: the power factor as a number more than 0 and at most 1"),
            ("motor", "20000 A", "refused: Rated current: a rating value of a three-phase motor is out of range"),
            ("motor", "class", "ask: the insulation class"),
            ("mcb", "16 A", "ask: the curve"),
            ("mcb", "C", "ask: the rated current"),
            ("mcb", "36 kA", "ask: the rated current"),
            ("psu", "11 kV AC / 24 V DC", "refused: Voltages: a rating value of a power supply is out of range"),
            ("psu", "Dyn11", "refused: vector group is not a rating of a power supply"),
            ("lamp", "400/5 A", "refused: ratio is not a rating of an indicator"),
            ("ecp", "9: 4 A", "ask: the set currents as currents by channel, such as 1: 4 A; 2: 6 A (the channels are 1 to 4)"),
            ("ecp", "4 A", "refused: rated current is not a rating of an electronic circuit protector"),
            ("mcb", "C16 B", "refused: 'C16 B' does not read: it gives the trip curve twice"),
            ("mcb", "C16 230 V", "ask: the rated voltage as a voltage with AC or DC"),
            ("mcb", "C16 30mA", "refused: residual current is not a rating of a MCB"),
            ("fuse", "C16", "refused: trip curve is not a rating of a fuse"),
            ("fuse", "4 A type A", "refused: residual type is not a rating of a fuse"),
            ("fuse", "4", "ask: a unit for 4: A (rated current) or kA (breaking capacity)?"),
            ("rcd", "30", "ask: a unit for 30: A (rated current) or mA (residual current)?"),
            ("rcd", "40 A", "ask: the residual current"),
            ("coil", "24 V", "ask: the control as"),
            ("coil", "9 A", "ask: which 9 a is: write AC-3 9 A (AC-3 current) or Ith 9 A (thermal current)"),
            ("coil", "AC-3", "ask: the AC-3 current"),
            ("manual", "24 V DC", "refused: control is not a rating of a manual switch"),
            ("psu", "230 V AC", "ask: the voltages as both sides, or whether 230 v ac is the input or the output"),
            ("pnp", "24", "ask: a unit for 24"),
            ("motor", "230/400", "note"),
            ("motor", "63-47 Hz", "note"),
            ("motor", "50/6000 Hz", "refused: Rated frequency"),
            ("transformer", "400/24 V DC", "ask: the voltages as AC voltages"),
            ("transformer", "400/24 V 4 %", "ask: whether 4 % is the impedance voltage; write uk 4 %"),
            ("transformer", "250 W", "refused: rated power is not a rating of a transformer"),
            ("lamp", "20 mA", "refused: the rated current comes from the datasheet"),
        ] {
            let got = shown(&kind(k), text);
            assert!(got.starts_with(start), "{k}: {text}: {got}");
        }
        for text in ["see datasheet", "IE6", "S11", "IP75", "7.5 hp", "", "NaN kW", &"1".repeat(170)] {
            assert_eq!(shown(&kind("motor"), text), "note", "{text}");
        }
    }

    /// For every group, each field takes the same words in a whole rating text and set on its own:
    /// its example, and its example after each of its marker's words (`pf 0.85`, `η 91 %`).
    /// One grammar: a word added to a marker or a type is read by both.
    #[test]
    fn the_reader_and_a_field_set_on_its_own_take_the_same_words() {
        // What a rating of the kind must give besides the field, and the fields that gives.
        let base = |k: &str| match k {
            "mcb" | "rcbo" => &[("C", "curve"), ("16 A", "current")][..],
            "fuse" | "fuse terminal" => &[("16 A", "current")][..],
            "rcd" => &[("30 mA", "residual")][..],
            _ => &[][..],
        };
        let mut compared = 0;
        for k in [
            "motor",
            "mcb",
            "rcd",
            "rcbo",
            "fuse",
            "fuse terminal",
            "psu",
            "transformer",
            "coil",
            "ssr",
            "manual",
            "load",
            "lamp",
            "meter",
            "ct",
            "pnp",
        ] {
            let t = kind(k);
            for f in t.group().rating_fields().iter().filter(|f| in_the_text(f)) {
                let example = f.ty.example();
                // A needed marker is written in a rating text; set on its own, the field also takes
                // the value alone.
                let mut forms = if matches!(f.marker, Marker::Needed(_)) { Vec::new() } else { vec![example.to_string()] };
                forms.extend(f.marker.words().iter().map(|m| format!("{m} {example}")));
                for text in forms {
                    let mut alone = t.clone();
                    if (f.set)(&mut alone, Some(&text)).is_err() {
                        // Not on this kind (a transformer's power in watts).
                        assert!((f.set)(&mut t.clone(), Some(example)).is_err(), "{k} {}: {text} refused alone", f.word);
                        continue;
                    }
                    let extra: Vec<&str> = base(k).iter().filter(|(_, w)| *w != f.word).map(|(t, _)| *t).collect();
                    let whole = if extra.is_empty() { text.clone() } else { format!("{} {text}", extra.join(" ")) };
                    let Reading::Rating(read) = read(&t, &whole) else { panic!("{k} {}: '{whole}' does not read: {:?}", f.word, read(&t, &whole)) };
                    assert_eq!((f.get)(&read), (f.get)(&alone), "{k} {}: '{text}'", f.word);
                    compared += 1;
                }
            }
        }
        assert!(compared > 60, "{compared}");
    }

    /// The list fields are set on their own, read back as they show, and refuse what is not a list.
    #[test]
    fn a_list_field_is_set_on_its_own() {
        for (k, word, text, want) in [
            ("psu", "voltages", "230VAC/24VDC", Some("230 V AC / 24 V DC")),
            ("psu", "voltages", "24 V DC", Some("24 V DC")),
            ("psu", "voltages", "out 24 V AC", Some("out 24 V AC")),
            ("psu", "voltages", "230 V AC", None),
            ("psu", "frequency", "50/60", Some("50/60 Hz")),
            ("transformer", "frequency", "47-63", Some("47–63 Hz")),
            ("psu", "frequency", "50/50 Hz", None),
            ("transformer", "voltages", "400/24 V", Some("400 V AC / 24 V AC")),
            ("coil", "control", "24 V DC, 3 W", Some("coil 24 V DC, 3 W")),
            ("ssr", "control", "input 24VDC", Some("input 24 V DC")),
            ("coil", "control", "3 W", None),
            ("manual", "control", "24 V DC", None),
            ("ecp", "channels", "6", Some("6")),
            ("ecp", "channels", "0", None),
            ("ecp", "settings", "1: 4 A; 4: 10 A", Some("1: 4 A; 4: 10 A")),
            ("ecp", "settings", "5: 4 A", None),
            ("ecp", "settings", "1: 4 A; 1: 6 A", None),
            ("mcb", "channels", "6", None),
        ] {
            let mut t = kind(k);
            let f = t.group().rating_field(word).unwrap();
            let r = (f.set)(&mut t, Some(text));
            assert_eq!(r.is_ok(), want.is_some(), "{k} {word} {text}: {r:?}");
            if let Some(w) = want {
                assert_eq!((f.get)(&t).as_deref(), Some(w), "{k} {word} {text}");
                assert!((f.reads)(w), "{w} reads");
            }
        }
        let mut bank = DeviceType::Protection(Protection::FuseBank(FuseBank { ways: 3, ..Default::default() }));
        let f = bank.group().rating_field("outputs").unwrap();
        assert!((f.set)(&mut bank, Some("1: 4 A; 3: 6,3 A T")).is_ok());
        assert_eq!((f.get)(&bank).as_deref(), Some("1: 4 A; 3: 6.3 A, T"));
        for bad in ["4: 4 A", "1: 4 A; 1: 6 A", "4 A", "1: see datasheet", "0: 4 A"] {
            assert!(matches!((f.set)(&mut bank.clone(), Some(bad)), Err(FieldError::Bad(_))), "{bad}");
        }
        assert!((f.set)(&mut bank, None).is_ok());
        assert_eq!((f.get)(&bank), None);
    }
}
